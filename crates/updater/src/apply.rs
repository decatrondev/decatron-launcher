//! Reemplazo del programa instalado. Solo se actualiza una instalación hecha por el instalador
//! propio (la que dejó `install.json` junto al programa): un ejecutable suelto o de desarrollo
//! nunca se toca.
//!
//! El reemplazo es renombrar, no copiar: `programa` → `programa.old` y el nuevo → `programa`.
//! Windows deja renombrar un programa en uso (no borrarlo ni sobrescribirlo), y en Linux renombrar
//! sobre un binario en uso es normal. Si el segundo paso falla, se deshace el primero.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::UpdateError;

const RECEIPT: &str = "install.json";
const STAGING: &str = ".update";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Install {
    pub dir: PathBuf,
    pub exe: PathBuf,
}

impl Install {
    /// Carpeta donde se baja lo que está por instalarse (dentro de la instalación: mismo disco,
    /// así que el renombrado es atómico).
    pub fn staging(&self) -> PathBuf {
        self.dir.join(STAGING)
    }
    /// El programa anterior mientras la versión nueva demuestra que arranca.
    pub fn old(&self) -> PathBuf {
        self.sibling(".old")
    }
    /// La versión nueva que no arrancó, hasta que se pueda borrar.
    pub fn failed(&self) -> PathBuf {
        self.sibling(".failed")
    }
    fn sibling(&self, suffix: &str) -> PathBuf {
        let mut n = self.exe.file_name().map(|n| n.to_os_string()).unwrap_or_default();
        n.push(suffix);
        self.dir.join(n)
    }
}

/// La instalación a la que pertenece este ejecutable, si el instalador propio la dejó.
pub fn detect_install(current_exe: &Path) -> Option<Install> {
    let exe = current_exe.canonicalize().ok()?;
    let dir = exe.parent()?.to_path_buf();
    let receipt: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join(RECEIPT)).ok()?).ok()?;
    let recorded = PathBuf::from(receipt.get("exe")?.as_str()?).canonicalize().ok()?;
    (recorded == exe).then_some(Install { dir, exe })
}

/// Reemplaza el programa por `staged` (ya verificado) y anota la versión en el recibo.
pub fn apply(install: &Install, staged: &Path, new_version: &str) -> Result<(), UpdateError> {
    let swap = |e: std::io::Error| UpdateError::Swap(e.to_string());
    if !staged.is_file() {
        return Err(UpdateError::Swap("la actualización descargada no está".into()));
    }
    let old = install.old();
    let _ = std::fs::remove_file(&old); // resto de una actualización anterior
    std::fs::rename(&install.exe, &old).map_err(swap)?;
    if let Err(e) = std::fs::rename(staged, &install.exe) {
        let _ = std::fs::rename(&old, &install.exe); // vuelta atrás: el programa queda como estaba
        return Err(swap(e));
    }
    // El recibo ya no es lo más importante: si falla, el programa nuevo igual quedó puesto.
    if let Err(e) = write_receipt_version(install, new_version) {
        tracing::warn!(error = %e, "no se pudo anotar la versión nueva en el recibo");
    }
    #[cfg(windows)]
    update_registered_version(install, new_version);
    Ok(())
}

/// «Aplicaciones instaladas» de Windows muestra la versión del registro: se mantiene al día.
#[cfg(windows)]
pub(crate) fn update_registered_version(install: &Install, version: &str) {
    use std::os::windows::process::CommandExt;
    let Some(identifier) = std::fs::read(install.dir.join(RECEIPT))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| v.get("identifier").and_then(|i| i.as_str().map(str::to_string)))
    else {
        return;
    };
    let key = format!(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{identifier}");
    let _ = std::process::Command::new("reg")
        .args(["add", &key, "/v", "DisplayVersion", "/t", "REG_SZ", "/d", version, "/f"])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .status();
}

pub(crate) fn write_receipt_version(install: &Install, version: &str) -> std::io::Result<()> {
    let path = install.dir.join(RECEIPT);
    let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    v["version"] = serde_json::Value::String(version.to_string());
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(&v)?)?;
    std::fs::rename(&tmp, &path)
}

/// Al arrancar con la versión nueva: borra el programa viejo, el que no arrancó y lo que quedó
/// bajado (incluida la copia del vigilante y su marca).
/// Devuelve `true` si venía de una actualización.
pub fn cleanup_after_update(install: &Install) -> bool {
    let had_old = install.old().exists();
    let _ = std::fs::remove_file(install.old());
    let _ = std::fs::remove_file(install.failed());
    let _ = std::fs::remove_dir_all(install.staging());
    had_old
}

/// Espera a que un proceso termine (el programa que se está reemplazando), para no abrir dos
/// instancias a la vez. `true` si ya no existe.
pub fn wait_for_exit(pid: u32, timeout: Duration) -> bool {
    let start = std::time::Instant::now();
    while process_alive(pid) {
        if start.elapsed() >= timeout {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    true
}

#[cfg(unix)]
fn process_alive(pid: u32) -> bool {
    // Un proceso terminado pero no recogido por su padre (zombi) ya no corre: no cuenta.
    match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
        Ok(s) => s.rsplit(')').next().map(|r| !r.trim_start().starts_with('Z')).unwrap_or(false),
        Err(_) => false,
    }
}

#[cfg(windows)]
fn process_alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_TIMEOUT};
    use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
    // SAFETY: llamadas simples a la API de Windows; el handle se cierra siempre.
    unsafe {
        let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if h.is_null() {
            return false;
        }
        let alive = WaitForSingleObject(h, 0) == WAIT_TIMEOUT;
        CloseHandle(h);
        alive
    }
}
