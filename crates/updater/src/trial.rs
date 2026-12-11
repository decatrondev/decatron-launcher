//! Prueba de la versión recién instalada y vuelta atrás si no arranca.
//!
//! Tras reemplazar el programa, la versión anterior **no** abre la nueva directamente: deja una
//! copia de sí misma como vigilante (`.update/watch`), que abre la nueva con [`TRIAL_FLAG`] y
//! espera a que avise que pintó su ventana ([`mark_healthy`]). Si la nueva se cierra antes o no
//! avisa a tiempo, el vigilante la cierra, pone de nuevo el programa anterior ([`rollback`]),
//! anota la versión fallida para no reintentarla enseguida ([`skipped`]) y abre la anterior.
//!
//! El vigilante es siempre código de la versión que ya demostró andar: una versión nueva rota no
//! puede impedir su propia vuelta atrás.

use std::path::{Path, PathBuf};
use std::process::Child;
use std::time::{Duration, Instant};

use crate::apply::{write_receipt_version, Install};
use crate::UpdateError;

/// Argumento con el que el vigilante abre la versión nueva.
pub const TRIAL_FLAG: &str = "--update-trial";
/// Cuánto se deja de ofrecer una versión que no arrancó (luego se reintenta, por si fue un
/// cierre casual y no una versión rota).
pub const SKIP_FOR: Duration = Duration::from_secs(24 * 60 * 60);
const HEALTHY: &str = "trial-ok";
const SKIP: &str = ".update-skip.json";

fn now_unix() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Marca que deja la versión nueva cuando ya pintó su ventana.
pub fn healthy_path(install: &Install) -> PathBuf {
    install.staging().join(HEALTHY)
}

/// La versión nueva avisa que arrancó bien.
pub fn mark_healthy(install: &Install, version: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(install.staging())?;
    std::fs::write(healthy_path(install), version)
}

fn is_healthy(install: &Install, version: &str) -> bool {
    std::fs::read_to_string(healthy_path(install)).map(|v| v.trim() == version).unwrap_or(false)
}

/// Dónde va la copia del programa anterior que hace de vigilante.
pub fn watch_path(install: &Install) -> PathBuf {
    install.staging().join(if cfg!(windows) { "watch.exe" } else { "watch" })
}

/// Copia el programa anterior (ya renombrado a `.old`) como vigilante. Se copia en vez de usar
/// `.old` directo para no depender de abrir un ejecutable con otra extensión en Windows y para
/// que la vuelta atrás pueda renombrar `.old` sin tocar el proceso en marcha.
pub fn prepare_watch(install: &Install) -> Result<PathBuf, UpdateError> {
    let to = watch_path(install);
    std::fs::create_dir_all(install.staging())?;
    let _ = std::fs::remove_file(&to);
    std::fs::copy(install.old(), &to)?;
    Ok(to)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Pintó su ventana: queda puesta.
    Healthy,
    /// Se cerró sola antes de avisar.
    Exited,
    /// No avisó a tiempo.
    TimedOut,
}

/// Espera el aviso de la versión nueva. No cierra el proceso: eso lo decide quien llama.
pub fn supervise(child: &mut Child, install: &Install, version: &str, timeout: Duration) -> Outcome {
    let start = Instant::now();
    loop {
        if is_healthy(install, version) {
            return Outcome::Healthy;
        }
        if let Ok(Some(_)) = child.try_wait() {
            // Pudo avisar justo antes de cerrarse.
            return if is_healthy(install, version) { Outcome::Healthy } else { Outcome::Exited };
        }
        if start.elapsed() >= timeout {
            return Outcome::TimedOut;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// Renombra con reintentos: en Windows el archivo de un proceso recién cerrado queda tomado unos
/// instantes.
fn rename_retry(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut last = None;
    for _ in 0..20 {
        match std::fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e) => last = Some(e),
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Err(last.expect("al menos un intento"))
}

/// Pone de nuevo el programa anterior (`.old`) en su lugar, anota su versión en el recibo y deja
/// la versión fallida en pausa. El programa fallido queda como `.failed` hasta la próxima limpieza.
pub fn rollback(install: &Install, previous_version: &str, failed_version: &str) -> Result<(), UpdateError> {
    let swap = |e: std::io::Error| UpdateError::Swap(e.to_string());
    let old = install.old();
    if !old.is_file() {
        return Err(UpdateError::Swap("no está la versión anterior para volver".into()));
    }
    let failed = install.failed();
    let _ = std::fs::remove_file(&failed);
    if install.exe.exists() {
        rename_retry(&install.exe, &failed).map_err(swap)?;
    }
    if let Err(e) = rename_retry(&old, &install.exe) {
        // Que al menos quede un programa: se devuelve el que estaba.
        let _ = std::fs::rename(&failed, &install.exe);
        return Err(swap(e));
    }
    if let Err(e) = write_receipt_version(install, previous_version) {
        tracing::warn!(error = %e, "no se pudo anotar la versión anterior en el recibo");
    }
    #[cfg(windows)]
    crate::apply::update_registered_version(install, previous_version);
    let skip = serde_json::json!({ "version": failed_version, "untilUnix": now_unix() + SKIP_FOR.as_secs() });
    if let Err(e) = std::fs::write(install.dir.join(SKIP), skip.to_string()) {
        tracing::warn!(error = %e, "no se pudo anotar la versión en pausa");
    }
    let _ = std::fs::remove_file(&failed); // en Windows puede seguir tomado: lo borra la limpieza
    let _ = std::fs::remove_file(healthy_path(install));
    Ok(())
}

/// La versión que no arrancó, mientras siga en pausa.
pub fn skipped(install: &Install) -> Option<String> {
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(install.dir.join(SKIP)).ok()?).ok()?;
    let until = v.get("untilUnix")?.as_u64()?;
    if now_unix() >= until {
        return None;
    }
    v.get("version")?.as_str().map(str::to_string)
}
