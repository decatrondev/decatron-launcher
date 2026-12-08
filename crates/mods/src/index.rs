//! Los mods de una instancia: lo que hay en su carpeta `mods/`, reconocido por la huella en Modrinth.
//! Un índice chico (`instances/<carpeta>/mods.json`, fuera de la carpeta del juego) guarda lo que se
//! averiguó, para no volver a calcular huellas ni preguntar, y para listar sin conexión.

use crate::api::{Modrinth, Project};
use crate::Target;
use launcher_core::layout::Layout;
use launcher_core::modrinth::{fits, mod_file, MrVersion};
use launcher_meta::download::file_sha1;
use launcher_meta::Error;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Entry {
    /// Nombre del `.jar` (sin «.disabled»).
    pub file: String,
    pub size: u64,
    pub modified: u64,
    pub sha1: String,
    /// Ya se preguntó a Modrinth (si `version` es `None`, no es de Modrinth: se agregó a mano).
    #[serde(default)]
    pub checked: bool,
    #[serde(default)]
    pub version: Option<MrVersion>,
    #[serde(default)]
    pub project: Option<Project>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Index {
    #[serde(default)]
    pub mods: Vec<Entry>,
}

pub fn mods_dir(l: &Layout, folder: &str) -> PathBuf {
    l.instance_game_dir(folder).join("mods")
}

pub fn index_path(l: &Layout, folder: &str) -> PathBuf {
    l.instance_dir(folder).join("mods.json")
}

pub fn read_index(l: &Layout, folder: &str) -> Index {
    std::fs::read(index_path(l, folder)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn write_index(l: &Layout, folder: &str, idx: &Index) -> Result<(), Error> {
    let path = index_path(l, folder);
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(idx)?)?;
    std::fs::rename(tmp, path)?;
    Ok(())
}

/// Un mod en pantalla.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModRow {
    pub file: String,
    pub enabled: bool,
    pub size: u64,
    /// «modrinth», «manual» (no está en Modrinth) o «unknown» (sin conexión, todavía no se sabe).
    pub source: &'static str,
    pub project_id: Option<String>,
    pub slug: Option<String>,
    pub title: Option<String>,
    pub icon_url: Option<String>,
    pub version_id: Option<String>,
    pub version_number: Option<String>,
    pub version_type: Option<String>,
    /// ¿Sirve para el loader y la versión de la instancia? `None` si no se sabe.
    pub fits: Option<bool>,
}

struct Found {
    file: String,
    enabled: bool,
    size: u64,
    modified: u64,
}

/// Archivos de mods en la carpeta (encendidos y apagados), ordenados por nombre.
fn scan(dir: &Path) -> Vec<Found> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    let mut out: Vec<Found> = rd
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| {
            let (file, enabled) = mod_file(&e.file_name().to_string_lossy())?;
            let meta = e.metadata().ok()?;
            let modified = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
            Some(Found { file, enabled, size: meta.len(), modified })
        })
        .collect();
    out.sort_by_key(|f| f.file.to_lowercase());
    // Si están «a.jar» y «a.jar.disabled» a la vez, se muestra el encendido.
    out.dedup_by(|b, a| a.file == b.file);
    out
}

/// Lista los mods. Con `online`, pregunta a Modrinth por los archivos nuevos; sin conexión (o si falla)
/// los muestra igual, como «sin saber todavía». Nunca falla por la red: la lista es lo principal.
pub async fn list(m: Option<&Modrinth>, t: Target<'_>, cancel: &CancellationToken) -> Result<Vec<ModRow>, Error> {
    let Target { layout: l, folder, mc, tags } = t;
    let dir = mods_dir(l, folder);
    let found = scan(&dir);
    let old = read_index(l, folder);
    let by_file: HashMap<&str, &Entry> = old.mods.iter().map(|e| (e.file.as_str(), e)).collect();
    let by_sha: HashMap<&str, &Entry> = old.mods.iter().filter(|e| e.checked).map(|e| (e.sha1.as_str(), e)).collect();

    let mut entries = Vec::with_capacity(found.len());
    for f in &found {
        let path = dir.join(if f.enabled { f.file.clone() } else { launcher_core::modrinth::disabled_name(&f.file) });
        let mut e = match by_file.get(f.file.as_str()) {
            Some(e) if e.size == f.size && e.modified == f.modified => (*e).clone(),
            _ => {
                let sha1 = file_sha1(&path).await.unwrap_or_default();
                // Mismo archivo con otro nombre o fecha: se aprovecha lo ya averiguado.
                let known = by_sha.get(sha1.as_str()).map(|e| (*e).clone()).unwrap_or_default();
                Entry { file: f.file.clone(), size: f.size, modified: f.modified, sha1, ..known }
            }
        };
        e.file = f.file.clone();
        entries.push(e);
    }

    if let Some(m) = m {
        let unknown: Vec<String> = entries.iter().filter(|e| !e.checked && !e.sha1.is_empty()).map(|e| e.sha1.clone()).collect();
        if !unknown.is_empty() {
            if let Ok(found) = m.by_hashes(&unknown, cancel).await {
                let ids: Vec<String> = found.values().map(|v| v.project_id.clone()).collect::<HashSet<_>>().into_iter().collect();
                let projects: HashMap<String, Project> = m.projects(&ids, cancel).await.unwrap_or_default().into_iter().map(|p| (p.id.clone(), p)).collect();
                for e in entries.iter_mut().filter(|e| !e.checked && !e.sha1.is_empty()) {
                    e.version = found.get(&e.sha1).cloned();
                    e.project = e.version.as_ref().and_then(|v| projects.get(&v.project_id).cloned());
                    e.checked = true;
                }
            }
        }
    }

    // El índice es una ayuda: si no se puede escribir, la lista se muestra igual.
    let _ = std::fs::create_dir_all(l.instance_dir(folder));
    let _ = write_index(l, folder, &Index { mods: entries.clone() });

    Ok(found
        .iter()
        .zip(entries)
        .map(|(f, e)| {
            let source = match (&e.version, e.checked) {
                (Some(_), _) => "modrinth",
                (None, true) => "manual",
                (None, false) => "unknown",
            };
            ModRow {
                file: f.file.clone(),
                enabled: f.enabled,
                size: f.size,
                source,
                project_id: e.version.as_ref().map(|v| v.project_id.clone()),
                slug: e.project.as_ref().map(|p| p.slug.clone()),
                title: e.project.as_ref().map(|p| p.title.clone()),
                icon_url: e.project.as_ref().and_then(|p| p.icon_url.clone()),
                version_id: e.version.as_ref().map(|v| v.id.clone()),
                version_number: e.version.as_ref().map(|v| v.version_number.clone()),
                version_type: e.version.as_ref().map(|v| v.version_type.clone()),
                fits: e.version.as_ref().map(|v| fits(v, mc, tags)),
            }
        })
        .collect())
}
