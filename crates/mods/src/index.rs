//! Lo que hay en la carpeta de cada tipo (`mods/`, `resourcepacks/` o `shaderpacks/`), reconocido por la
//! huella en Modrinth. Un índice chico por tipo (`instances/<carpeta>/mods.json` y sus pares, fuera de la carpeta del juego) guarda lo que se
//! averiguó, para no volver a calcular huellas ni preguntar, y para listar sin conexión.

use crate::active;
use crate::api::{Modrinth, Project};
use crate::Target;
use launcher_core::modrinth::{fits, mod_file, safe_content_name, Content, MrVersion};
use launcher_core::packs::safe_pack_name;
use launcher_meta::download::file_sha1;
use launcher_meta::Error;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Entry {
    /// Nombre del archivo (sin «.disabled»).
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

pub fn index_path(t: Target<'_>) -> PathBuf {
    t.layout.instance_dir(t.folder).join(format!("{}.json", t.kind.dir()))
}

pub fn read_index(t: Target<'_>) -> Index {
    std::fs::read(index_path(t)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn write_index(t: Target<'_>, idx: &Index) -> Result<(), Error> {
    let path = index_path(t);
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(idx)?)?;
    std::fs::rename(tmp, path)?;
    Ok(())
}

/// Un mod, paquete de recursos o shader en pantalla.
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
    /// Una carpeta suelta: no tiene huella, así que no se busca en Modrinth.
    folder: bool,
}

/// Paquetes de la carpeta: los `.zip` y las carpetas sueltas que el juego (o el mod de shaders) reconoce.
fn is_pack(kind: Content, path: &Path, name: &str) -> bool {
    if path.is_dir() {
        let inside = if kind == Content::Shader { "shaders" } else { "pack.mcmeta" };
        safe_pack_name(name) && path.join(inside).exists()
    } else {
        safe_content_name(name, kind)
    }
}

/// Lo que hay en la carpeta (activo o no), ordenado por nombre; en los paquetes de recursos, primero los
/// activos y en su orden: el de arriba manda.
fn scan(t: Target<'_>) -> Vec<Found> {
    let dir = &t.dir();
    let active = if t.kind == Content::Mod { vec![] } else { active::read(t) };
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    let mut out: Vec<Found> = rd
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let meta = std::fs::metadata(e.path()).ok()?;
            let (file, enabled) = match t.kind {
                Content::Mod => mod_file(&name).filter(|_| meta.is_file())?,
                kind => is_pack(kind, &e.path(), &name).then(|| (name.clone(), active.contains(&name)))?,
            };
            let modified = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
            Some(Found { file, enabled, size: if meta.is_file() { meta.len() } else { 0 }, modified, folder: meta.is_dir() })
        })
        .collect();
    let place = |f: &Found| active.iter().position(|a| *a == f.file).filter(|_| t.kind == Content::ResourcePack).unwrap_or(usize::MAX);
    out.sort_by_key(|f| (place(f), f.file.to_lowercase()));
    // Si están «a.jar» y «a.jar.disabled» a la vez, se muestra el encendido.
    out.dedup_by(|b, a| a.file == b.file);
    out
}

/// Lista lo de ese tipo. Con `online`, pregunta a Modrinth por los archivos nuevos; sin conexión (o si falla)
/// los muestra igual, como «sin saber todavía». Nunca falla por la red: la lista es lo principal.
pub async fn list(m: Option<&Modrinth>, t: Target<'_>, cancel: &CancellationToken) -> Result<Vec<ModRow>, Error> {
    let (dir, mc, tags) = (t.dir(), t.mc, t.tags());
    let found = scan(t);
    let old = read_index(t);
    let by_file: HashMap<&str, &Entry> = old.mods.iter().map(|e| (e.file.as_str(), e)).collect();
    let by_sha: HashMap<&str, &Entry> = old.mods.iter().filter(|e| e.checked).map(|e| (e.sha1.as_str(), e)).collect();

    let mut entries = Vec::with_capacity(found.len());
    for f in &found {
        let path = dir.join(if f.enabled || t.kind != Content::Mod { f.file.clone() } else { launcher_core::modrinth::disabled_name(&f.file) });
        let mut e = match by_file.get(f.file.as_str()) {
            Some(e) if e.size == f.size && e.modified == f.modified => (*e).clone(),
            _ if f.folder => Entry { modified: f.modified, checked: true, ..Default::default() },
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
    let _ = std::fs::create_dir_all(t.layout.instance_dir(t.folder));
    let _ = write_index(t, &Index { mods: entries.clone() });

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
                fits: e.version.as_ref().map(|v| fits(v, mc, &tags)),
            }
        })
        .collect())
}
