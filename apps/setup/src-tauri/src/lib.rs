//! Núcleo del instalador (sin ventana, para poder probarlo): copia la app al perfil del usuario,
//! crea sus accesos y deja un recibo (`install.json`) que usan el actualizador y el desinstalador.
//!
//! Todo es **por usuario**: nada pide permisos de administrador ni escribe fuera de la carpeta del
//! usuario. La app llega comprimida dentro de este mismo ejecutable (ver `build.rs`).

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

mod platform;
pub mod uninstall;
pub mod webview2;
pub use platform::{AppDirs, Layout, UNINSTALL_ARG};

pub const BRAND_NAME: &str = env!("SETUP_BRAND_NAME");
/// Nombre corto sin espacios (carpeta y programa en Linux, copia temporal del desinstalador).
pub const BRAND_SLUG: &str = env!("SETUP_BRAND_SLUG");
pub const BRAND_WEBSITE: &str = env!("SETUP_BRAND_WEBSITE");
pub const BRAND_ORG: &str = env!("SETUP_BRAND_ORG");
/// El mismo identificador que la app (nombra su carpeta de datos y su registro en Windows).
pub const APP_IDENTIFIER: &str = env!("SETUP_APP_IDENTIFIER");
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const LOGO_PNG: &[u8] = include_bytes!("../../../launcher/src-tauri/icons/icon.png");

/// La app a instalar: comprimida, con el tamaño y el sha256 del archivo ya descomprimido.
pub struct Payload<'a> {
    pub gz: &'a [u8],
    pub sha256: &'a str,
    pub size: u64,
}

pub fn embedded_payload() -> Payload<'static> {
    Payload {
        gz: include_bytes!(concat!(env!("OUT_DIR"), "/payload.gz")),
        sha256: env!("SETUP_PAYLOAD_SHA256"),
        size: env!("SETUP_PAYLOAD_SIZE").parse().unwrap_or(0),
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SetupError {
    /// El archivo de la app que viene en el instalador no coincide con su huella.
    #[error("el instalador está dañado: descárgalo de nuevo")]
    PayloadCorrupt,
    /// Windows no deja reemplazar un programa en uso.
    #[error("{BRAND_NAME} está abierto: ciérralo y vuelve a intentar")]
    AppRunning,
    /// Windows no pudo mandar las instancias a la papelera: no se borra nada.
    #[error("no se pudo mover a la papelera: {0}")]
    Trash(String),
    #[error("no se pudo escribir en el equipo: {0}")]
    Io(String),
    /// No hay una instalación hecha por este instalador (falta `install.json`).
    #[error("{BRAND_NAME} no está instalado con este instalador")]
    NotInstalled,
}

impl SetupError {
    /// Código estable que la pantalla traduce a un texto.
    pub fn code(&self) -> &'static str {
        match self {
            SetupError::PayloadCorrupt => "PAYLOAD_CORRUPT",
            SetupError::AppRunning => "APP_RUNNING",
            SetupError::Trash(_) => "TRASH",
            SetupError::Io(_) => "IO",
            SetupError::NotInstalled => "NOT_INSTALLED",
        }
    }
}

impl From<std::io::Error> for SetupError {
    fn from(e: std::io::Error) -> Self {
        SetupError::Io(e.to_string())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Copy,
    Shortcuts,
    Prepare,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub percent: u8,
    pub phase: Phase,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    pub desktop_shortcut: bool,
}

/// Lo que queda escrito en `install.json`, junto al programa.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Receipt {
    pub schema: u32,
    pub version: String,
    pub brand: String,
    pub identifier: String,
    pub platform: String,
    pub installed_at_unix: u64,
    pub install_dir: PathBuf,
    pub exe: PathBuf,
    /// Accesos creados (menú, escritorio).
    pub shortcuts: Vec<PathBuf>,
    /// Copia del instalador que sirve de desinstalador (la usa «Aplicaciones instaladas»).
    #[serde(default)]
    pub uninstaller: Option<PathBuf>,
    pub desktop_shortcut: bool,
}

pub const RECEIPT_FILE: &str = "install.json";

pub fn read_receipt(install_dir: &Path) -> Option<Receipt> {
    serde_json::from_slice(&std::fs::read(install_dir.join(RECEIPT_FILE)).ok()?).ok()
}

/// Lo que el instalador real agrega y las pruebas dejan apagado.
#[derive(Default, Clone, Copy)]
pub struct Extras<'a> {
    /// Este mismo instalador (se copia junto al programa como desinstalador).
    pub uninstaller_src: Option<&'a Path>,
    /// Registrarlo en «Aplicaciones instaladas» (solo Windows).
    pub register_in_system: bool,
}

/// Instala. `on` recibe el avance (0–100) y la fase; se llama muchas veces, solo sube.
pub fn install(
    layout: &Layout,
    opts: &Options,
    payload: &Payload<'_>,
    extras: &Extras<'_>,
    on: &mut dyn FnMut(Progress),
) -> Result<Receipt, SetupError> {
    let mut last = 0u8;
    let mut report = |percent: u8, phase: Phase| {
        let p = percent.max(last).min(100);
        if p != last || percent == 0 {
            last = p;
            on(Progress { percent: p, phase });
        }
    };
    report(0, Phase::Copy);
    std::fs::create_dir_all(&layout.install_dir)?;
    let exe = layout.exe();
    if app_running(&exe) {
        return Err(SetupError::AppRunning);
    }
    // Restos del actualizador (una versión a medio bajar o en pausa): se parte de cero.
    let _ = std::fs::remove_dir_all(layout.install_dir.join(".update"));
    let _ = std::fs::remove_file(layout.install_dir.join(".update-skip.json"));
    copy_payload(&exe, payload, &mut |frac| report((frac * 80.0) as u8, Phase::Copy))?;
    if layout.uses_icon_file() {
        write_atomic(&layout.icon_file(), LOGO_PNG)?;
    }

    report(80, Phase::Shortcuts);
    let mut shortcuts = vec![];
    let wanted = [(layout.menu_entry(), true), (layout.desktop_entry(), opts.desktop_shortcut)];
    for (entry, want) in wanted {
        let Some(path) = entry else { continue };
        if want {
            platform::create_launcher(layout, &path)?;
            shortcuts.push(path);
        } else if path.exists() {
            // Un acceso que este instalador creó antes y que ahora el usuario no quiere.
            let _ = std::fs::remove_file(&path);
        }
    }
    // El desinstalador: una copia de este instalador, para que se pueda quitar la app sin él.
    let uninstaller = match extras.uninstaller_src {
        Some(src) => {
            copy_atomic(src, &layout.uninstaller())?;
            if extras.register_in_system {
                platform::register_uninstall(layout)?;
            }
            Some(layout.uninstaller())
        }
        None => None,
    };
    report(95, Phase::Shortcuts);

    report(96, Phase::Prepare);
    let receipt = Receipt {
        schema: 1,
        version: VERSION.to_string(),
        brand: BRAND_NAME.to_string(),
        identifier: APP_IDENTIFIER.to_string(),
        platform: platform::NAME.to_string(),
        installed_at_unix: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
        install_dir: layout.install_dir.clone(),
        exe,
        shortcuts,
        uninstaller,
        desktop_shortcut: opts.desktop_shortcut,
    };
    write_atomic(&layout.install_dir.join(RECEIPT_FILE), &serde_json::to_vec_pretty(&receipt).map_err(|e| SetupError::Io(e.to_string()))?)?;
    report(100, Phase::Prepare);
    Ok(receipt)
}

/// ¿Está abierto el programa? Linux: algún proceso con ese ejecutable. Windows: no deja abrirlo
/// para escribir mientras corre.
pub fn app_running(exe: &Path) -> bool {
    #[cfg(unix)]
    {
        let Ok(target) = exe.canonicalize() else { return false };
        let Ok(dir) = std::fs::read_dir("/proc") else { return false };
        dir.flatten().any(|e| {
            e.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit())
                && std::fs::read_link(e.path().join("exe")).is_ok_and(|p| p == target)
        })
    }
    #[cfg(windows)]
    {
        exe.exists() && std::fs::OpenOptions::new().write(true).open(exe).is_err()
    }
}

/// Descomprime la app a un archivo temporal, comprueba tamaño y sha256 y lo deja en su lugar de
/// un solo paso: nunca queda un programa a medias.
fn copy_payload(exe: &Path, payload: &Payload<'_>, progress: &mut dyn FnMut(f32)) -> Result<(), SetupError> {
    let dir = exe.parent().ok_or_else(|| SetupError::Io("ruta sin carpeta".into()))?;
    let tmp = dir.join(format!(".{}.new", exe.file_name().and_then(|n| n.to_str()).unwrap_or("app")));
    let result = (|| -> Result<(), SetupError> {
        let mut out = std::fs::File::create(&tmp)?;
        let mut dec = flate2::read::GzDecoder::new(payload.gz);
        let (mut hasher, mut written) = (Sha256::new(), 0u64);
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            let n = dec.read(&mut buf).map_err(|_| SetupError::PayloadCorrupt)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            out.write_all(&buf[..n])?;
            written += n as u64;
            if payload.size > 0 {
                progress((written as f32 / payload.size as f32).min(1.0));
            }
        }
        if written != payload.size || !hex::encode(hasher.finalize()).eq_ignore_ascii_case(payload.sha256) {
            return Err(SetupError::PayloadCorrupt);
        }
        out.sync_all()?;
        drop(out);
        platform::make_executable(&tmp)?;
        std::fs::rename(&tmp, exe).map_err(|e| {
            // En Windows, un programa en uso no se puede reemplazar.
            if exe.exists() && e.kind() == std::io::ErrorKind::PermissionDenied {
                SetupError::AppRunning
            } else {
                SetupError::Io(e.to_string())
            }
        })
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Copia un archivo de un solo paso (temporal + renombrar), ejecutable.
fn copy_atomic(src: &Path, dest: &Path) -> Result<(), SetupError> {
    let tmp = dest.with_extension("new");
    let result = (|| -> Result<(), SetupError> {
        std::fs::copy(src, &tmp)?;
        platform::make_executable(&tmp)?;
        std::fs::rename(&tmp, dest).map_err(|e| {
            if dest.exists() && e.kind() == std::io::ErrorKind::PermissionDenied {
                SetupError::AppRunning
            } else {
                SetupError::Io(e.to_string())
            }
        })
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Escritura atómica: archivo temporal + renombrar.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), SetupError> {
    let tmp = path.with_extension("tmp");
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests;
