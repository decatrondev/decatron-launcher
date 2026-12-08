//! Qué Java pide cada versión, la lista de Java de Mojang y cómo leer `java -version`.

use crate::model::{Download, VersionJson};
use crate::platform::{Os, Platform};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JavaReq {
    /// Nombre del paquete de Java en la lista de Mojang («java-runtime-delta»).
    pub component: String,
    pub major: u32,
}

/// Las versiones antiguas no dicen qué Java piden: el launcher oficial usa Java 8 («jre-legacy»).
pub fn required(v: &VersionJson) -> JavaReq {
    match &v.java_version {
        Some(j) => JavaReq { component: j.component.clone(), major: j.major_version },
        None => JavaReq { component: "jre-legacy".into(), major: 8 },
    }
}

/// Lista de Java de Mojang: equipo → paquete → entradas (la primera es la vigente).
pub type RuntimeIndex = BTreeMap<String, BTreeMap<String, Vec<RuntimeEntry>>>;

#[derive(Clone, Debug, Deserialize)]
pub struct RuntimeEntry {
    pub manifest: Download,
    pub version: RuntimeVersion,
}

#[derive(Clone, Debug, Deserialize)]
pub struct RuntimeVersion {
    pub name: String,
}

pub fn pick<'a>(idx: &'a RuntimeIndex, platform_key: &str, component: &str) -> Option<&'a RuntimeEntry> {
    idx.get(platform_key)?.get(component)?.first()
}

/// Archivos de un paquete de Java.
#[derive(Clone, Debug, Deserialize)]
pub struct RuntimeManifest {
    pub files: BTreeMap<String, RuntimeFile>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum RuntimeFile {
    File {
        downloads: RuntimeDownloads,
        #[serde(default)]
        executable: bool,
    },
    Directory,
    Link {
        target: String,
    },
}

#[derive(Clone, Debug, Deserialize)]
pub struct RuntimeDownloads {
    pub raw: Download,
}

impl RuntimeManifest {
    /// Bytes a descargar (archivos sin comprimir).
    pub fn download_size(&self) -> u64 {
        self.files
            .values()
            .map(|f| match f {
                RuntimeFile::File { downloads, .. } => downloads.raw.size,
                _ => 0,
            })
            .sum()
    }
}

/// El ejecutable con el que se abre el juego (en Windows, sin ventana de consola).
pub fn game_binary(runtime_dir: &Path, p: &Platform) -> PathBuf {
    match p.os {
        Os::Windows => runtime_dir.join("bin").join("javaw.exe"),
        _ => runtime_dir.join("bin").join("java"),
    }
}

/// El ejecutable para comprobar la versión (`java -version`).
pub fn check_binary(runtime_dir: &Path, p: &Platform) -> PathBuf {
    match p.os {
        Os::Windows => runtime_dir.join("bin").join("java.exe"),
        _ => runtime_dir.join("bin").join("java"),
    }
}

/// Lee la salida de `java -version`: `openjdk version "21.0.5"` → ("21.0.5", 21); `"1.8.0_202"` → 8.
pub fn parse_version_output(out: &str) -> Option<(String, u32)> {
    let start = out.find("version \"")? + "version \"".len();
    let rest = &out[start..];
    let version = &rest[..rest.find('"')?];
    let mut parts = version.split(['.', '_', '-', '+']);
    let first: u32 = parts.next()?.parse().ok()?;
    let major = if first == 1 { parts.next()?.parse().ok()? } else { first };
    Some((version.to_string(), major))
}

/// Cómo encaja un Java elegido a mano con lo que pide la versión.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JavaFit {
    Exact,
    /// Más nuevo: suele funcionar en versiones nuevas, puede fallar en las antiguas.
    Newer,
    /// Más viejo: el juego no abre.
    Older,
}

pub fn fit(found_major: u32, required_major: u32) -> JavaFit {
    match found_major.cmp(&required_major) {
        std::cmp::Ordering::Equal => JavaFit::Exact,
        std::cmp::Ordering::Greater => JavaFit::Newer,
        std::cmp::Ordering::Less => JavaFit::Older,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_output() {
        let j21 = "openjdk version \"21.0.5\" 2024-10-15 LTS\nOpenJDK Runtime Environment";
        assert_eq!(parse_version_output(j21), Some(("21.0.5".into(), 21)));
        let j8 = "java version \"1.8.0_202\"\nJava(TM) SE Runtime Environment";
        assert_eq!(parse_version_output(j8), Some(("1.8.0_202".into(), 8)));
        assert_eq!(parse_version_output("openjdk version \"25\" 2025-09-16"), Some(("25".into(), 25)));
        assert_eq!(parse_version_output("openjdk version \"17-ea\""), Some(("17-ea".into(), 17)));
        assert_eq!(parse_version_output("no es java"), None);
    }

    #[test]
    fn fits() {
        assert_eq!(fit(21, 21), JavaFit::Exact);
        assert_eq!(fit(25, 21), JavaFit::Newer);
        assert_eq!(fit(17, 21), JavaFit::Older);
    }
}
