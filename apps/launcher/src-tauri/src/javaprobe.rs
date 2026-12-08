//! Comprueba un Java ejecutando `java -version` (para el Java elegido a mano y tras instalar uno).

use launcher_core::java::parse_version_output;
use std::path::Path;

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Probe {
    pub version: String,
    pub major: u32,
}

/// En Windows `javaw.exe` no escribe nada: para comprobar se usa `java.exe` de la misma carpeta.
pub async fn probe(path: &Path) -> Option<Probe> {
    let mut exe = path.to_path_buf();
    if exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case("javaw.exe")) {
        exe.set_file_name("java.exe");
    }
    if !exe.is_file() {
        return None;
    }
    let mut cmd = tokio::process::Command::new(&exe);
    cmd.arg("-version").kill_on_drop(true);
    #[cfg(windows)]
    {
        // Sin abrir una ventana de consola.
        cmd.creation_flags(0x0800_0000);
    }
    let out = tokio::time::timeout(std::time::Duration::from_secs(10), cmd.output()).await.ok()?.ok()?;
    let text = format!("{}{}", String::from_utf8_lossy(&out.stderr), String::from_utf8_lossy(&out.stdout));
    parse_version_output(&text).map(|(version, major)| Probe { version, major })
}
