//! Desinstalación. Lo que borra sale de la propia plataforma (`Layout`, `AppDirs`), nunca de rutas que
//! diga un archivo; la única excepción es la carpeta de datos elegida a mano en Ajustes, y de ahí solo
//! se tocan las carpetas que crea el launcher, siempre a la papelera.
//!
//! Siempre se quitan el programa y las sesiones de las cuentas. Las instancias y los mundos, solo si la
//! persona lo pide, y a la papelera.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{app_running, platform, AppDirs, Layout, SetupError, APP_IDENTIFIER, RECEIPT_FILE};

const INSTANCES: &str = "instances";
/// Archivos del juego: se vuelven a descargar. Los nombres son los de `launcher-core::layout`.
const GAME_FILES: [&str; 7] = ["versions", "libraries", "assets", "runtime", "loaders", "imports", "looks"];
const SESSION_FILES: [&str; 3] = ["accounts.json", "accounts.key", "accounts.json.tmp"];

/// Lo que la pantalla necesita para explicar qué se va a hacer.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub version: String,
    /// Dónde están las instancias y los archivos del juego, si hay.
    pub data_dir: Option<PathBuf>,
    /// El programa está abierto: no se puede quitar.
    pub running: bool,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum UPhase {
    Data,
    Sessions,
    App,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UProgress {
    pub percent: u8,
    pub phase: UPhase,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UninstallOptions {
    /// Mandar las instancias y los mundos a la papelera y borrar los archivos del juego.
    pub remove_data: bool,
}

/// Lo que toca el sistema y las pruebas reemplazan.
pub struct System<'a> {
    pub trash: &'a dyn Fn(&Path) -> Result<(), String>,
    /// Quita la llave de las cuentas del almacén seguro.
    pub forget_key: &'a dyn Fn(),
}

/// La carpeta de datos en uso y si es la que eligió la persona.
fn data_dir(dirs: &AppDirs) -> (PathBuf, bool) {
    let chosen = std::fs::read(dirs.config.join("settings.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| v["dataDir"].as_str().map(PathBuf::from))
        .filter(|p| p.is_absolute() && *p != dirs.data);
    match chosen {
        Some(p) => (p, true),
        None => (dirs.data.clone(), false),
    }
}

/// Carpeta de verdad (no un enlace).
fn real_dir(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink())
}

pub fn read_plan(layout: &Layout, dirs: Option<&AppDirs>) -> Result<Plan, SetupError> {
    let receipt = crate::read_receipt(&layout.install_dir).ok_or(SetupError::NotInstalled)?;
    let data = dirs.map(|d| data_dir(d).0).filter(|d| real_dir(&d.join(INSTANCES)) || GAME_FILES.iter().any(|n| real_dir(&d.join(n))));
    Ok(Plan { version: receipt.version, data_dir: data, running: app_running(&layout.exe()) })
}

fn gone(r: std::io::Result<()>) -> Result<(), SetupError> {
    match r {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        other => other.map_err(SetupError::from),
    }
}

pub fn uninstall(
    layout: &Layout,
    dirs: Option<&AppDirs>,
    opts: &UninstallOptions,
    sys: &System<'_>,
    on: &mut dyn FnMut(UProgress),
) -> Result<(), SetupError> {
    if !layout.install_dir.join(RECEIPT_FILE).is_file() {
        return Err(SetupError::NotInstalled);
    }
    if app_running(&layout.exe()) {
        return Err(SetupError::AppRunning);
    }
    let mut report = |percent: u8, phase: UPhase| on(UProgress { percent, phase });

    // 1. Los datos, primero: es lo que puede fallar (un juego abierto, sin papelera) y así queda todo como estaba.
    report(0, UPhase::Data);
    if let (true, Some(dirs)) = (opts.remove_data, dirs) {
        remove_data(dirs, sys)?;
    }
    report(60, UPhase::Data);

    // 2. Las sesiones de las cuentas, siempre.
    report(61, UPhase::Sessions);
    if let Some(dirs) = dirs {
        for f in SESSION_FILES {
            gone(std::fs::remove_file(dirs.config.join(f)))?;
        }
        (sys.forget_key)();
        if let Some(w) = dirs.webview.as_deref().filter(|w| w.file_name().is_some_and(|n| n == APP_IDENTIFIER) && real_dir(w)) {
            // Idioma, tema y caché del navegador incrustado: si queda algo no impide desinstalar.
            let _ = std::fs::remove_dir_all(w);
        }
        // Las carpetas de la app, solo si quedaron vacías.
        let _ = std::fs::remove_dir(&dirs.data);
        let _ = std::fs::remove_dir(&dirs.config);
    }
    report(70, UPhase::Sessions);

    // 3. El programa: el recibo va al final (si algo falla se puede reintentar).
    report(71, UPhase::App);
    for entry in [layout.menu_entry(), layout.desktop_entry()].into_iter().flatten() {
        gone(std::fs::remove_file(&entry))?;
    }
    for e in std::fs::read_dir(&layout.install_dir)?.flatten() {
        if e.file_name() == RECEIPT_FILE {
            continue;
        }
        let is_dir = e.file_type().is_ok_and(|t| t.is_dir());
        gone(if is_dir { std::fs::remove_dir_all(e.path()) } else { std::fs::remove_file(e.path()) })?;
    }
    platform::unregister_uninstall();
    gone(std::fs::remove_file(layout.install_dir.join(RECEIPT_FILE)))?;
    let _ = std::fs::remove_dir(&layout.install_dir);
    report(100, UPhase::App);
    Ok(())
}

fn remove_data(dirs: &AppDirs, sys: &System<'_>) -> Result<(), SetupError> {
    let (root, chosen) = data_dir(dirs);
    let trash = |p: &Path| (sys.trash)(p).map_err(SetupError::Trash);
    let instances = root.join(INSTANCES);
    if real_dir(&instances) {
        trash(&instances)?;
    }
    for n in GAME_FILES {
        let p = root.join(n);
        if !real_dir(&p) {
            continue;
        }
        // En una carpeta elegida a mano podría haber cosas de otro programa: a la papelera.
        if chosen {
            trash(&p)?;
        } else {
            gone(std::fs::remove_dir_all(&p))?;
        }
    }
    // Ajustes y registros del launcher.
    gone(std::fs::remove_file(dirs.config.join("settings.json")))?;
    let logs = dirs.data.join("logs");
    if real_dir(&logs) {
        gone(std::fs::remove_dir_all(&logs))?;
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests;
