//! La lista de archivos a bajar para una versión o para un Java, con su huella.

use crate::assets::{self, AssetIndex};
use crate::java::{RuntimeFile, RuntimeManifest};
use crate::layout::Layout;
use crate::library::{self, LibRole};
use crate::model::VersionJson;
use crate::platform::Platform;
use crate::rules::Features;
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileJob {
    pub url: String,
    pub path: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub executable: bool,
}

impl FileJob {
    fn new(url: impl Into<String>, path: PathBuf, sha1: Option<String>, size: Option<u64>) -> Self {
        FileJob { url: url.into(), path, sha1, size, executable: false }
    }
}

/// Archivos de una versión: el juego, sus bibliotecas, sus recursos y la configuración de registros.
/// `resources_base` es el servidor de recursos (en pruebas, un servidor falso).
pub fn version_files(l: &Layout, v: &VersionJson, idx: &AssetIndex, p: &Platform, f: &Features, resources_base: &str) -> Vec<FileJob> {
    let mut jobs = vec![FileJob::new(
        &v.downloads.client.url,
        l.version_jar(&v.id),
        Some(v.downloads.client.sha1.clone()),
        Some(v.downloads.client.size),
    )];
    for lib in library::resolve(&v.libraries, p, f) {
        if lib.url.is_empty() || !assets::safe_name(&lib.path) {
            continue;
        }
        jobs.push(FileJob::new(lib.url, l.library(&lib.path), lib.sha1, lib.size));
    }
    // Varios nombres pueden apuntar al mismo objeto: se baja una vez.
    let mut seen = std::collections::BTreeSet::new();
    for obj in idx.objects.values() {
        if let Some(rel) = assets::object_path(&obj.hash) {
            if seen.insert(obj.hash.clone()) {
                let url = format!("{}/{rel}", resources_base.trim_end_matches('/'));
                jobs.push(FileJob::new(url, l.asset_object(&rel), Some(obj.hash.clone()), Some(obj.size)));
            }
        }
    }
    if let Some(log) = v.logging.as_ref().and_then(|g| g.client.as_ref()) {
        if crate::layout::valid_id(&log.file.id) {
            jobs.push(FileJob::new(&log.file.url, l.log_config(&log.file.id), Some(log.file.sha1.clone()), Some(log.file.size)));
        }
    }
    jobs
}

/// Bibliotecas nativas del formato antiguo que hay que descomprimir, con lo que se excluye.
pub fn natives_to_extract(l: &Layout, v: &VersionJson, p: &Platform, f: &Features) -> Vec<(PathBuf, Vec<String>)> {
    library::resolve(&v.libraries, p, f)
        .into_iter()
        .filter_map(|lib| match lib.role {
            LibRole::Native { exclude } if assets::safe_name(&lib.path) => Some((l.library(&lib.path), exclude)),
            _ => None,
        })
        .collect()
}

#[derive(Clone, Debug, Default)]
pub struct RuntimePlan {
    pub files: Vec<FileJob>,
    pub dirs: Vec<PathBuf>,
    /// (enlace, destino relativo). Solo se crean en Linux; Windows no trae enlaces.
    pub links: Vec<(PathBuf, String)>,
}

/// Archivos de un paquete de Java dentro de `dir`. Las rutas que salen de la carpeta se descartan.
pub fn runtime_files(dir: &Path, m: &RuntimeManifest) -> RuntimePlan {
    let mut plan = RuntimePlan::default();
    for (name, file) in &m.files {
        if !assets::safe_name(name) {
            continue;
        }
        let path = name.split('/').fold(dir.to_path_buf(), |p, s| p.join(s));
        match file {
            RuntimeFile::Directory => plan.dirs.push(path),
            RuntimeFile::File { downloads, executable } => plan.files.push(FileJob {
                url: downloads.raw.url.clone(),
                path,
                sha1: Some(downloads.raw.sha1.clone()),
                size: Some(downloads.raw.size),
                executable: *executable,
            }),
            RuntimeFile::Link { target } => {
                if link_stays_inside(name, target) {
                    plan.links.push((path, target.clone()));
                }
            }
        }
    }
    plan
}

/// ¿El destino del enlace (relativo a la carpeta del enlace) queda dentro del paquete?
fn link_stays_inside(name: &str, target: &str) -> bool {
    if target.starts_with('/') || target.contains('\\') || target.contains(':') {
        return false;
    }
    let mut depth: i64 = name.split('/').count() as i64 - 1;
    for c in Path::new(target).components() {
        match c {
            Component::ParentDir => depth -= 1,
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
            _ => return false,
        }
        if depth < 0 {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_must_stay_inside() {
        assert!(link_stays_inside("legal/java.compiler/LICENSE", "../java.base/LICENSE"));
        assert!(!link_stays_inside("legal/LICENSE", "../../etc/passwd"));
        assert!(!link_stays_inside("a", "/etc/passwd"));
        assert!(link_stays_inside("bin/x", "y"));
    }

    #[test]
    fn runtime_plan_skips_unsafe_paths() {
        let m: RuntimeManifest = serde_json::from_str(
            r#"{"files":{
              "bin":{"type":"directory"},
              "bin/java":{"type":"file","executable":true,"downloads":{"raw":{"sha1":"aa","size":3,"url":"http://x/java"}}},
              "../fuera":{"type":"file","downloads":{"raw":{"sha1":"bb","size":1,"url":"http://x/f"}}},
              "lib/l":{"type":"link","target":"../bin/java"},
              "lib/m":{"type":"link","target":"../../../fuera"}
            }}"#,
        )
        .unwrap();
        let plan = runtime_files(Path::new("/r"), &m);
        assert_eq!(plan.dirs, vec![PathBuf::from("/r/bin")]);
        assert_eq!(plan.files.len(), 1);
        assert!(plan.files[0].executable);
        assert_eq!(plan.links, vec![(PathBuf::from("/r/lib/l"), "../bin/java".to_string())]);
        assert_eq!(m.download_size(), 4);
    }
}
