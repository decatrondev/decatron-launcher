//! Instalar (con dependencias obligatorias), actualizar, encender, apagar y quitar mods de una instancia.

use crate::api::{Modrinth, Project};
use crate::Target;
use crate::index::{mods_dir, read_index, write_index, Entry, Index};
use launcher_core::layout::Layout;
use launcher_core::modrinth::{disabled_name, fits, incompatible, is_update, pick_version, primary_file, required, safe_file_name, MrVersion, Needed};
use launcher_core::plan::FileJob;
use launcher_meta::{download, Error, Options, Phase, Reporter};
use serde::Serialize;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use tokio_util::sync::CancellationToken;

/// Máximo de mods en un solo plan (el mod más sus dependencias), por si una cadena no termina.
const MAX_ITEMS: usize = 50;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanItem {
    pub project_id: String,
    pub title: String,
    pub icon_url: Option<String>,
    pub version_id: String,
    pub version_number: String,
    pub version_type: String,
    pub size: u64,
    /// `true`: lo pide otro mod del plan.
    pub dependency: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallPlan {
    /// Lo que se va a instalar: primero el mod pedido y después sus dependencias.
    pub items: Vec<PlanItem>,
    /// Dependencias obligatorias que no tienen versión para esta instancia (nombre del mod).
    pub missing: Vec<String>,
    /// Mods ya instalados con los que alguno del plan dice no funcionar (nombre del mod).
    pub conflicts: Vec<String>,
}

fn project_of(q: &VecDeque<(MrVersion, bool)>) -> String {
    q.front().map(|(v, _)| v.project_id.clone()).unwrap_or_default()
}

fn installed_projects(idx: &Index) -> HashSet<String> {
    idx.mods.iter().filter_map(|e| e.version.as_ref().map(|v| v.project_id.clone())).collect()
}

/// Qué hay que instalar para tener `project` en la instancia.
pub async fn plan(m: &Modrinth, t: Target<'_>, project: &str, cancel: &CancellationToken) -> Result<InstallPlan, Error> {
    let Target { layout: l, folder, mc, tags } = t;
    let idx = read_index(l, folder);
    let mut have = installed_projects(&idx);
    let root = m.versions(project, mc, tags, cancel).await?;
    let root = pick_version(&root, mc, tags).cloned().ok_or(Error::ModUnavailable)?;

    let mut chosen: Vec<(MrVersion, bool)> = vec![];
    let mut missing: Vec<String> = vec![];
    let mut queue: VecDeque<(MrVersion, bool)> = VecDeque::from([(root, false)]);
    have.insert(project_of(&queue));
    // Cada mod entra a `have` al ponerlo en la cola, así ninguno se planea dos veces.
    while let Some((v, dep)) = queue.pop_front() {
        if chosen.len() >= MAX_ITEMS {
            break;
        }
        for need in required(&v, &have) {
            let next = match &need {
                Needed::Version(id) => {
                    let exact = m.versions_by_id(std::slice::from_ref(id), cancel).await?.into_iter().next();
                    match exact {
                        Some(e) if fits(&e, mc, tags) && primary_file(&e).is_some() => Some(e),
                        // La versión exacta no sirve aquí: se busca la mejor del mismo mod.
                        Some(e) => pick_version(&m.versions(&e.project_id, mc, tags, cancel).await?, mc, tags).cloned(),
                        None => None,
                    }
                }
                Needed::Project(p) => pick_version(&m.versions(p, mc, tags, cancel).await?, mc, tags).cloned(),
            };
            match next {
                Some(n) if !have.contains(&n.project_id) => {
                    have.insert(n.project_id.clone());
                    queue.push_back((n, true));
                }
                Some(_) => {}
                None => missing.push(match need {
                    Needed::Project(p) => p,
                    Needed::Version(id) => id,
                }),
            }
        }
        chosen.push((v, dep));
    }

    // Choques: un mod del plan contra uno instalado, o al revés.
    let planned: HashSet<&str> = chosen.iter().map(|(v, _)| v.project_id.as_str()).collect();
    let installed = installed_projects(&idx);
    let mut conflicts: HashSet<String> = chosen.iter().flat_map(|(v, _)| incompatible(v)).filter(|p| installed.contains(p)).collect();
    for v in idx.mods.iter().filter_map(|e| e.version.as_ref()) {
        if incompatible(v).iter().any(|p| planned.contains(p.as_str())) {
            conflicts.insert(v.project_id.clone());
        }
    }

    // Nombres para mostrar.
    let mut ids: Vec<String> = chosen.iter().map(|(v, _)| v.project_id.clone()).collect();
    ids.extend(missing.iter().cloned());
    ids.extend(conflicts.iter().cloned());
    let names: HashMap<String, Project> = m.projects(&ids, cancel).await?.into_iter().map(|p| (p.id.clone(), p)).collect();
    let title = |id: &str| names.get(id).map_or_else(|| id.to_string(), |p| p.title.clone());

    Ok(InstallPlan {
        items: chosen
            .iter()
            .map(|(v, dep)| PlanItem {
                project_id: v.project_id.clone(),
                title: title(&v.project_id),
                icon_url: names.get(&v.project_id).and_then(|p| p.icon_url.clone()),
                version_id: v.id.clone(),
                version_number: v.version_number.clone(),
                version_type: v.version_type.clone(),
                size: primary_file(v).map_or(0, |f| f.size),
                dependency: *dep,
            })
            .collect(),
        missing: missing.iter().map(|id| title(id)).collect(),
        conflicts: conflicts.iter().map(|id| title(id)).collect(),
    })
}

fn file_path(dir: &Path, e: &Entry) -> Option<PathBuf> {
    let on = dir.join(&e.file);
    let off = dir.join(disabled_name(&e.file));
    if on.is_file() {
        Some(on)
    } else if off.is_file() {
        Some(off)
    } else {
        None
    }
}

fn stamp(path: &Path) -> (u64, u64) {
    let meta = std::fs::metadata(path).ok();
    let size = meta.as_ref().map_or(0, |m| m.len());
    let modified = meta.and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    (size, modified)
}

/// Baja esas versiones (las de un plan o actualizaciones) a la carpeta `mods/`. Si ya había otra versión
/// del mismo mod, se reemplaza y se mantiene encendido o apagado como estaba. Lo que se pide se vuelve a
/// leer de Modrinth: no se confía en direcciones que lleguen de afuera.
pub async fn install(m: &Modrinth, t: Target<'_>, version_ids: &[String], r: &dyn Reporter, cancel: &CancellationToken) -> Result<(), Error> {
    let Target { layout: l, folder, mc, tags } = t;
    r.phase(Phase::Metadata);
    let versions = m.versions_by_id(version_ids, cancel).await?;
    if versions.len() != version_ids.len() {
        return Err(Error::ModUnavailable);
    }
    let dir = mods_dir(l, folder);
    let mut jobs = vec![];
    for v in &versions {
        let f = primary_file(v).filter(|_| fits(v, mc, tags)).ok_or(Error::ModUnavailable)?;
        jobs.push(FileJob { url: m.download_url(&f.url), path: dir.join(&f.filename), sha1: Some(f.hashes.sha1.clone()), size: Some(f.size), executable: false });
    }
    let projects: HashMap<String, Project> = {
        let ids: Vec<String> = versions.iter().map(|v| v.project_id.clone()).collect();
        m.projects(&ids, cancel).await?.into_iter().map(|p| (p.id.clone(), p)).collect()
    };

    r.phase(Phase::Files);
    tokio::fs::create_dir_all(&dir).await?;
    download::fetch_all(&m.client, jobs, &Options::default(), cancel, &|p| r.progress(p)).await?;

    r.phase(Phase::Finishing);
    let mut idx = read_index(l, folder);
    for v in &versions {
        let f = primary_file(v).expect("revisado arriba");
        let mut enabled = true;
        // La versión anterior del mismo mod (si había) se borra; el nuevo hereda si estaba apagado.
        let old: Vec<Entry> = idx.mods.iter().filter(|e| e.version.as_ref().is_some_and(|o| o.project_id == v.project_id)).cloned().collect();
        for o in &old {
            if let Some(p) = file_path(&dir, o) {
                enabled &= !p.to_string_lossy().ends_with(launcher_core::modrinth::DISABLED_SUFFIX);
                if o.file != f.filename {
                    tokio::fs::remove_file(&p).await?;
                }
            }
        }
        idx.mods.retain(|e| !old.iter().any(|o| o.file == e.file) && e.file != f.filename);
        let mut path = dir.join(&f.filename);
        if !enabled {
            let off = dir.join(disabled_name(&f.filename));
            tokio::fs::rename(&path, &off).await?;
            path = off;
        }
        let (size, modified) = stamp(&path);
        idx.mods.push(Entry {
            file: f.filename.clone(),
            size,
            modified,
            sha1: f.hashes.sha1.clone(),
            checked: true,
            version: Some(v.clone()),
            project: projects.get(&v.project_id).cloned(),
        });
    }
    write_index(l, folder, &idx)
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Update {
    pub file: String,
    pub version_id: String,
    pub version_number: String,
}

/// Actualizaciones de los mods de Modrinth de la instancia (según el último listado).
pub async fn update_check(m: &Modrinth, t: Target<'_>, cancel: &CancellationToken) -> Result<Vec<Update>, Error> {
    let Target { layout: l, folder, mc, tags } = t;
    let idx = read_index(l, folder);
    let current: Vec<&Entry> = idx.mods.iter().filter(|e| e.version.is_some()).collect();
    let hashes: Vec<String> = current.iter().map(|e| e.sha1.clone()).collect();
    if hashes.is_empty() {
        return Ok(vec![]);
    }
    let latest = m.latest(&hashes, mc, tags, cancel).await?;
    Ok(current
        .iter()
        .filter_map(|e| {
            let cur = e.version.as_ref()?;
            let new = latest.get(&e.sha1)?;
            (is_update(cur, new) && fits(new, mc, tags) && primary_file(new).is_some()).then(|| Update {
                file: e.file.clone(),
                version_id: new.id.clone(),
                version_number: new.version_number.clone(),
            })
        })
        .collect())
}

/// Enciende o apaga un mod (renombra «mod.jar» ↔ «mod.jar.disabled», como los demás launchers).
pub fn set_enabled(l: &Layout, folder: &str, file: &str, enabled: bool) -> Result<(), Error> {
    if !safe_file_name(file) {
        return Err(Error::BadData("archivo".into()));
    }
    let dir = mods_dir(l, folder);
    let (on, off) = (dir.join(file), dir.join(disabled_name(file)));
    let (from, to) = if enabled { (off, on) } else { (on, off) };
    if to.exists() {
        return Ok(());
    }
    std::fs::rename(from, &to)?;
    // El índice guarda tamaño y fecha: se actualiza para no recalcular la huella.
    let mut idx = read_index(l, folder);
    if let Some(e) = idx.mods.iter_mut().find(|e| e.file == file) {
        (e.size, e.modified) = stamp(&to);
        let _ = write_index(l, folder, &idx);
    }
    Ok(())
}

/// Quita un mod con `remove` (en la app, a la papelera).
pub fn remove_with(l: &Layout, folder: &str, file: &str, remove: impl FnOnce(&Path) -> Result<(), Error>) -> Result<(), Error> {
    if !safe_file_name(file) {
        return Err(Error::BadData("archivo".into()));
    }
    let dir = mods_dir(l, folder);
    let entry = Entry { file: file.to_string(), ..Default::default() };
    let path = file_path(&dir, &entry).ok_or_else(|| Error::BadData("no existe".into()))?;
    remove(&path)?;
    let mut idx = read_index(l, folder);
    idx.mods.retain(|e| e.file != file);
    let _ = write_index(l, folder, &idx);
    Ok(())
}
