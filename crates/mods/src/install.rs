//! Instalar (con dependencias obligatorias), actualizar, activar, desactivar y quitar mods, paquetes de
//! recursos y shaders de una instancia.

use crate::api::{Modrinth, Project};
use crate::index::{list, read_index, write_index, Entry};
use crate::{active, Target};
use launcher_core::modrinth::{disabled_name, fits, incompatible, is_update, pick_version, primary_file, required, safe_file_name, Content, MrVersion, Needed};
use launcher_core::packs::{safe_pack_name, shader_mod};
use launcher_core::plan::FileJob;
use launcher_meta::{download, Error, Options, Phase, Reporter};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use tokio_util::sync::CancellationToken;

/// Máximo de mods en un solo plan (el mod más sus dependencias), por si una cadena no termina.
const MAX_ITEMS: usize = 50;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanItem {
    pub kind: Content,
    pub project_id: String,
    pub title: String,
    pub icon_url: Option<String>,
    pub version_id: String,
    pub version_number: String,
    pub version_type: String,
    pub size: u64,
    /// `true`: lo pide otro mod del plan.
    pub dependency: bool,
    /// Es del mod de shaders que falta: solo se instala si la persona acepta.
    pub shader_mod: bool,
}

/// Cómo está el mod que hace falta para ver shaders.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ShaderState {
    Ready,
    /// Está, pero apagado.
    Off,
    /// No está; se puede instalar.
    Missing,
    /// No tiene versión para esta instancia.
    Unavailable,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShaderNeed {
    /// Id del mod en Modrinth.
    pub project: &'static str,
    pub name: &'static str,
    pub state: ShaderState,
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
    /// En los shaders, el mod que hace falta (`None`: la instancia no tiene loader).
    pub shader_mod: Option<ShaderNeed>,
}

/// Lo instalado de todos los tipos, según el último listado.
fn installed(t: Target<'_>) -> Vec<(Content, Entry)> {
    Content::ALL.into_iter().flat_map(|k| read_index(t.with(k)).mods.into_iter().map(move |e| (k, e))).collect()
}

fn project_ids(entries: &[(Content, Entry)]) -> HashSet<String> {
    entries.iter().filter_map(|(_, e)| e.version.as_ref().map(|v| v.project_id.clone())).collect()
}

/// De qué tipo es una versión en esta instancia: la primera opción que encaja (mods antes que paquetes).
fn kind_of(v: &MrVersion, t: Target<'_>) -> Option<Content> {
    Content::ALL.into_iter().find(|&k| fits(v, t.mc, &k.tags(t.loader, t.mc)) && primary_file(v, k).is_some())
}

/// La mejor versión de algo que otro necesita, sin saber de qué tipo es.
async fn best_of(m: &Modrinth, t: Target<'_>, project: &str, cancel: &CancellationToken) -> Result<Option<(MrVersion, Content)>, Error> {
    let tags: Vec<&str> = Content::ALL.iter().flat_map(|k| k.tags(t.loader, t.mc)).collect();
    let all = m.versions(project, t.mc, &tags, cancel).await?;
    Ok(Content::ALL.into_iter().find_map(|k| pick_version(&all, k, t.mc, &k.tags(t.loader, t.mc)).map(|v| (v.clone(), k))))
}

/// Cómo está el mod de shaders en la instancia (con `online`, también si se puede instalar).
pub async fn shader_state(m: Option<&Modrinth>, t: Target<'_>, cancel: &CancellationToken) -> Result<Option<ShaderNeed>, Error> {
    let Some(sm) = shader_mod(t.loader, t.mc) else { return Ok(None) };
    let mods = t.with(Content::Mod);
    let row = list(m, mods, cancel).await?.into_iter().find(|r| r.project_id.as_deref() == Some(sm.project));
    let state = match row {
        Some(r) if r.enabled => ShaderState::Ready,
        Some(_) => ShaderState::Off,
        None => match m {
            // Sin conexión no se afirma que no exista.
            Some(m) => match m.versions(sm.project, t.mc, &mods.tags(), cancel).await {
                Ok(v) if pick_version(&v, Content::Mod, t.mc, &mods.tags()).is_none() => ShaderState::Unavailable,
                _ => ShaderState::Missing,
            },
            None => ShaderState::Missing,
        },
    };
    Ok(Some(ShaderNeed { project: sm.project, name: sm.name, state }))
}

struct Chosen {
    v: MrVersion,
    kind: Content,
    dependency: bool,
    shader_mod: bool,
}

/// Qué hay que instalar para tener `project` (del tipo de `t`) en la instancia.
pub async fn plan(m: &Modrinth, t: Target<'_>, project: &str, cancel: &CancellationToken) -> Result<InstallPlan, Error> {
    let need = if t.kind == Content::Shader { shader_state(Some(m), t, cancel).await? } else { None };
    if t.kind == Content::ResourcePack {
        // Puede necesitar mods: se mira qué hay.
        list(Some(m), t.with(Content::Mod), cancel).await?;
    }
    let entries = installed(t);
    let have_now = project_ids(&entries);
    let mut have = have_now.clone();
    let tags = t.tags();
    let root = m.versions(project, t.mc, &tags, cancel).await?;
    let root = pick_version(&root, t.kind, t.mc, &tags).cloned().ok_or(Error::ModUnavailable)?;

    let mut chosen: Vec<Chosen> = vec![];
    let mut missing: Vec<String> = vec![];
    have.insert(root.project_id.clone());
    let mut queue = VecDeque::from([Chosen { v: root, kind: t.kind, dependency: false, shader_mod: false }]);
    let mut shader = need.as_ref().filter(|n| n.state == ShaderState::Missing).and(shader_mod(t.loader, t.mc));
    // Cada proyecto entra a `have` al ponerlo en la cola, así ninguno se planea dos veces.
    loop {
        let Some(c) = queue.pop_front() else {
            // Al final, el mod de shaders que falta y lo que él necesite.
            match shader.take() {
                Some(sm) if !have.contains(sm.project) => {
                    if let Some((v, kind)) = best_of(m, t, sm.project, cancel).await? {
                        have.insert(v.project_id.clone());
                        queue.push_back(Chosen { v, kind, dependency: true, shader_mod: true });
                    }
                    continue;
                }
                _ => break,
            }
        };
        if chosen.len() >= MAX_ITEMS {
            break;
        }
        for need in required(&c.v, &have) {
            let next = match &need {
                Needed::Version(id) => {
                    let exact = m.versions_by_id(std::slice::from_ref(id), cancel).await?.into_iter().next();
                    match exact {
                        Some(e) => match kind_of(&e, t) {
                            Some(k) => Some((e, k)),
                            // La versión exacta no sirve aquí: se busca la mejor del mismo proyecto.
                            None => best_of(m, t, &e.project_id, cancel).await?,
                        },
                        None => None,
                    }
                }
                Needed::Project(p) => best_of(m, t, p, cancel).await?,
            };
            match next {
                Some((n, kind)) if !have.contains(&n.project_id) => {
                    have.insert(n.project_id.clone());
                    queue.push_back(Chosen { v: n, kind, dependency: true, shader_mod: c.shader_mod });
                }
                Some(_) => {}
                None => missing.push(match need {
                    Needed::Project(p) => p,
                    Needed::Version(id) => id,
                }),
            }
        }
        chosen.push(c);
    }

    // Choques: algo del plan contra algo instalado, o al revés.
    let planned: HashSet<&str> = chosen.iter().map(|c| c.v.project_id.as_str()).collect();
    let mut conflicts: HashSet<String> = chosen.iter().flat_map(|c| incompatible(&c.v)).filter(|p| have_now.contains(p)).collect();
    for v in entries.iter().filter_map(|(_, e)| e.version.as_ref()) {
        if incompatible(v).iter().any(|p| planned.contains(p.as_str())) {
            conflicts.insert(v.project_id.clone());
        }
    }

    // Nombres para mostrar.
    let mut ids: Vec<String> = chosen.iter().map(|c| c.v.project_id.clone()).collect();
    ids.extend(missing.iter().cloned());
    ids.extend(conflicts.iter().cloned());
    let names: HashMap<String, Project> = m.projects(&ids, cancel).await?.into_iter().map(|p| (p.id.clone(), p)).collect();
    let title = |id: &str| names.get(id).map_or_else(|| id.to_string(), |p| p.title.clone());

    Ok(InstallPlan {
        items: chosen
            .iter()
            .map(|c| PlanItem {
                kind: c.kind,
                project_id: c.v.project_id.clone(),
                title: title(&c.v.project_id),
                icon_url: names.get(&c.v.project_id).and_then(|p| p.icon_url.clone()),
                version_id: c.v.id.clone(),
                version_number: c.v.version_number.clone(),
                version_type: c.v.version_type.clone(),
                size: primary_file(&c.v, c.kind).map_or(0, |f| f.size),
                dependency: c.dependency,
                shader_mod: c.shader_mod,
            })
            .collect(),
        missing: missing.iter().map(|id| title(id)).collect(),
        conflicts: conflicts.iter().map(|id| title(id)).collect(),
        shader_mod: need,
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

/// Una versión a instalar y como qué.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Wanted {
    pub version_id: String,
    pub kind: Content,
}

/// Baja esas versiones (las de un plan o actualizaciones), cada una a la carpeta de su tipo. Si ya había otra
/// versión de lo mismo, se reemplaza y queda activa o no como estaba; un paquete nuevo queda activo. Lo que
/// se pide se vuelve a leer de Modrinth: no se confía en direcciones que lleguen de afuera.
pub async fn install(m: &Modrinth, t: Target<'_>, wanted: &[Wanted], r: &dyn Reporter, cancel: &CancellationToken) -> Result<(), Error> {
    r.phase(Phase::Metadata);
    let ids: Vec<String> = wanted.iter().map(|w| w.version_id.clone()).collect();
    let versions = m.versions_by_id(&ids, cancel).await?;
    let mut picked: Vec<(&MrVersion, Target<'_>)> = vec![];
    let mut jobs = vec![];
    for w in wanted {
        let v = versions.iter().find(|v| v.id == w.version_id).ok_or(Error::ModUnavailable)?;
        let to = t.with(w.kind);
        let f = primary_file(v, w.kind).filter(|_| fits(v, t.mc, &to.tags())).ok_or(Error::ModUnavailable)?;
        jobs.push(FileJob { url: m.download_url(&f.url), path: to.dir().join(&f.filename), sha1: Some(f.hashes.sha1.clone()), size: Some(f.size), executable: false });
        picked.push((v, to));
    }
    let projects: HashMap<String, Project> = {
        let ids: Vec<String> = versions.iter().map(|v| v.project_id.clone()).collect();
        m.projects(&ids, cancel).await?.into_iter().map(|p| (p.id.clone(), p)).collect()
    };

    r.phase(Phase::Files);
    for (_, to) in &picked {
        tokio::fs::create_dir_all(to.dir()).await?;
    }
    download::fetch_all(&m.client, jobs, &Options::default(), cancel, &|p| r.progress(p)).await?;

    r.phase(Phase::Finishing);
    for (v, to) in picked {
        let f = primary_file(v, to.kind).expect("revisado arriba");
        let dir = to.dir();
        let mut idx = read_index(to);
        // La versión anterior de lo mismo (si había) se borra; la nueva hereda si estaba activa.
        let old: Vec<Entry> = idx.mods.iter().filter(|e| e.version.as_ref().is_some_and(|o| o.project_id == v.project_id)).cloned().collect();
        let mut path = dir.join(&f.filename);
        if to.kind == Content::Mod {
            let mut enabled = true;
            for o in &old {
                if let Some(p) = file_path(&dir, o) {
                    enabled &= !p.to_string_lossy().ends_with(launcher_core::modrinth::DISABLED_SUFFIX);
                    if o.file != f.filename {
                        tokio::fs::remove_file(&p).await?;
                    }
                }
            }
            if !enabled {
                let off = dir.join(disabled_name(&f.filename));
                tokio::fs::rename(&path, &off).await?;
                path = off;
            }
        } else {
            let mut replaced = false;
            for o in old.iter().filter(|o| o.file == f.filename || dir.join(&o.file).is_file()) {
                replaced = true;
                if o.file != f.filename {
                    active::rename(to, &o.file, &f.filename)?;
                    tokio::fs::remove_file(dir.join(&o.file)).await?;
                }
            }
            // En las versiones donde no se puede, queda instalado y se activa desde el juego.
            if !replaced && active::possible(to) {
                active::set(to, &f.filename, true)?;
            }
        }
        idx.mods.retain(|e| !old.iter().any(|o| o.file == e.file) && e.file != f.filename);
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
        write_index(to, &idx)?;
    }
    active::sync(t)
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Update {
    pub file: String,
    pub version_id: String,
    pub version_number: String,
}

/// Actualizaciones de lo de ese tipo que vino de Modrinth (según el último listado).
pub async fn update_check(m: &Modrinth, t: Target<'_>, cancel: &CancellationToken) -> Result<Vec<Update>, Error> {
    let (mc, tags) = (t.mc, t.tags());
    let idx = read_index(t);
    let current: Vec<&Entry> = idx.mods.iter().filter(|e| e.version.is_some()).collect();
    let hashes: Vec<String> = current.iter().map(|e| e.sha1.clone()).collect();
    if hashes.is_empty() {
        return Ok(vec![]);
    }
    let latest = m.latest(&hashes, mc, &tags, cancel).await?;
    Ok(current
        .iter()
        .filter_map(|e| {
            let cur = e.version.as_ref()?;
            let new = latest.get(&e.sha1)?;
            (is_update(cur, new) && fits(new, mc, &tags) && primary_file(new, t.kind).is_some()).then(|| Update {
                file: e.file.clone(),
                version_id: new.id.clone(),
                version_number: new.version_number.clone(),
            })
        })
        .collect())
}

fn check_name(kind: Content, file: &str) -> Result<(), Error> {
    let ok = if kind == Content::Mod { safe_file_name(file) } else { safe_pack_name(file) };
    ok.then_some(()).ok_or_else(|| Error::BadData("archivo".into()))
}

/// Activa o desactiva. Un mod se renombra («mod.jar» ↔ «mod.jar.disabled», como los demás launchers); un
/// paquete se pone o se saca de los ajustes del juego.
pub fn set_enabled(t: Target<'_>, file: &str, enabled: bool) -> Result<(), Error> {
    check_name(t.kind, file)?;
    let dir = t.dir();
    if t.kind != Content::Mod {
        if enabled && !dir.join(file).exists() {
            return Err(Error::BadData("no existe".into()));
        }
        active::set(t, file, enabled)?;
        return active::sync(t);
    }
    let (on, off) = (dir.join(file), dir.join(disabled_name(file)));
    let (from, to) = if enabled { (off, on) } else { (on, off) };
    if to.exists() {
        return Ok(());
    }
    std::fs::rename(from, &to)?;
    // El índice guarda tamaño y fecha: se actualiza para no recalcular la huella.
    let mut idx = read_index(t);
    if let Some(e) = idx.mods.iter_mut().find(|e| e.file == file) {
        (e.size, e.modified) = stamp(&to);
        let _ = write_index(t, &idx);
    }
    Ok(())
}

/// Quita algo con `remove` (en la app, a la papelera).
pub fn remove_with(t: Target<'_>, file: &str, remove: impl FnOnce(&Path) -> Result<(), Error>) -> Result<(), Error> {
    check_name(t.kind, file)?;
    let dir = t.dir();
    let path = if t.kind == Content::Mod {
        file_path(&dir, &Entry { file: file.to_string(), ..Default::default() })
    } else {
        Some(dir.join(file)).filter(|p| p.exists())
    };
    remove(&path.ok_or_else(|| Error::BadData("no existe".into()))?)?;
    if t.kind != Content::Mod {
        active::set(t, file, false)?;
    }
    let mut idx = read_index(t);
    idx.mods.retain(|e| e.file != file);
    let _ = write_index(t, &idx);
    Ok(())
}
