//! Comandos para actualizar un modpack (L12): qué versiones nuevas hay, el resumen de lo que cambiaría y la
//! actualización como una tarea con avance en «Descargas». El trabajo está en `launcher_import::update`.

use crate::commands::{err, start_task, R};
use crate::import::{OWN, BlockedFile, LoaderPreview, OptionalFile, PackVersionRow};
use crate::state::AppState;
use launcher_core::packup::{newer, suggested, Line};
use launcher_import::update::{apply, compare, prepare, Apply, Prepared};
use launcher_import as imp;
use launcher_instances::{self as inst, Instance};
use launcher_loaders::Endpoints;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, State};
use tokio_util::sync::CancellationToken;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackUpdates {
    /// Modrinth ya no tiene la versión instalada: no hay con qué comparar.
    gone: bool,
    /// Más nuevas que la instalada, de la más nueva a la más vieja.
    versions: Vec<PackVersionRow>,
    /// La que se propone.
    suggested: Option<String>,
}

/// Versiones nuevas del modpack de esta instancia. Sin ids de Modrinth no hay ninguna.
#[tauri::command]
pub async fn pack_updates(s: State<'_, AppState>, id: String) -> R<PackUpdates> {
    let i = inst::load(&s.layout(), &id)?;
    let Some((project, version)) = i.config.pack.as_ref().filter(|p| p.source != OWN).and_then(|p| Some((p.project_id.clone()?, p.version_id.clone()?))) else {
        return Ok(PackUpdates { gone: false, versions: vec![], suggested: None });
    };
    let all = s.modrinth.all_versions(&project, &CancellationToken::new()).await?;
    let Some(list) = newer(&all, &version, &i.config.version) else {
        return Ok(PackUpdates { gone: true, versions: vec![], suggested: None });
    };
    let current = all.iter().find(|v| v.id == version).map_or("release", |v| v.version_type.as_str());
    let suggested = suggested(&list, current).map(|v| v.id.clone());
    Ok(PackUpdates { gone: false, versions: list.into_iter().cloned().map(Into::into).collect(), suggested })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackChange {
    /// Nombre del mod o del paquete; sin él se muestra el del archivo.
    title: Option<String>,
    from: Option<String>,
    to: Option<String>,
}

/// Lo que cambiaría, antes de tocar nada.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackUpdatePreview {
    minecraft: String,
    loader: Option<LoaderPreview>,
    loader_error: Option<&'static str>,
    loader_wanted: Option<String>,
    updated: Vec<PackChange>,
    added: Vec<PackChange>,
    removed: Vec<PackChange>,
    left_out: Vec<PackChange>,
    optional: Vec<OptionalFile>,
    blocked: Vec<BlockedFile>,
    /// Ajustes que cambian y archivos de la persona que se guardan aparte.
    settings: usize,
    saved: Vec<String>,
    /// Cuántos agregó la persona (se quedan) y los mods que quizás no sirvan.
    own: usize,
    unfit: Vec<String>,
    download_size: u64,
    instance_size: u64,
}

async fn loader_of(s: &AppState, p: &Prepared) -> Result<Option<launcher_core::loader::LoaderRef>, launcher_meta::Error> {
    match &p.plan().loader {
        None => Ok(None),
        Some(raw) => imp::resolve_loader(&s.ctx(), &Endpoints::default(), &p.plan().minecraft, raw).await.map(Some),
    }
}

/// No con el juego abierto ni con otra tarea sobre la instancia.
pub fn idle(s: &AppState, id: &str) -> R<Instance> {
    if ["instance", "mod", "import"].iter().any(|k| s.busy(&format!("{k}:{id}"))) {
        return Err(err("busy"));
    }
    s.games.free(id)?;
    Ok(inst::load(&s.layout(), id)?)
}

#[tauri::command]
pub async fn pack_update_preview(s: State<'_, AppState>, id: String, version_id: String) -> R<PackUpdatePreview> {
    let i = idle(&s, &id)?;
    let p = prepare(&s.modrinth, &s.layout(), &i, &version_id, &[], &CancellationToken::new()).await?;
    let loader = loader_of(&s, &p).await;
    let (plan, c) = (p.plan(), &p.changes);
    let rows = |v: &[Line]| v.iter().map(|x| PackChange { title: p.title(x).map(str::to_string), from: x.from.clone(), to: x.to.clone() }).collect();
    Ok(PackUpdatePreview {
        loader_wanted: plan.loader.as_ref().map(|(_, v)| v.clone()),
        loader_error: loader.as_ref().err().map(|e| e.code()),
        loader: loader.ok().flatten().map(|l| LoaderPreview::new(l, &plan.minecraft)),
        minecraft: plan.minecraft.clone(),
        updated: rows(&c.updated),
        added: rows(&c.added),
        removed: rows(&c.removed),
        left_out: rows(&c.left_out),
        optional: c.optional.iter().map(|(path, size)| OptionalFile { path: path.clone(), size: *size }).collect(),
        blocked: plan.blocked.iter().map(|(p, r)| BlockedFile { path: p.clone(), reason: *r }).collect(),
        settings: c.settings,
        saved: c.save.clone(),
        own: c.own.len(),
        unfit: p.unfit.clone(),
        download_size: p.download_bytes(),
        instance_size: p.instance_bytes,
    })
}

/// Actualiza: vuelve a comparar (no se confía en lo que muestra la pantalla) y hace el cambio. Instalar la
/// versión de Minecraft y el loader nuevos lo pide después la interfaz, como al importar.
#[tauri::command]
pub async fn pack_update_start(app: AppHandle, s: State<'_, AppState>, id: String, version_id: String, optional: Vec<String>, backup: Option<String>) -> R<u64> {
    crate::instances::not_managed(&s, &id)?;
    if optional.len() > launcher_core::import::PACK_FILES_MAX {
        return Err(err("bad_data"));
    }
    if backup.as_deref().is_some_and(|b| launcher_core::instance::clean_name(b).is_none()) {
        return Err(err("bad_name"));
    }
    start(app, &s, id, version_id, optional, backup)
}

/// La tarea que actualiza (también la usa la instancia de una serie).
pub fn start(app: AppHandle, s: &AppState, id: String, version_id: String, optional: Vec<String>, backup: Option<String>) -> R<u64> {
    run(app, s, id, version_id, optional, backup, None)
}

/// Actualiza el modpack propio de una serie con el archivo ya bajado. El instalado está guardado con la instancia.
pub fn start_own(app: AppHandle, s: &AppState, id: String, version_id: String, file: PathBuf) -> R<u64> {
    run(app, s, id, version_id, vec![], None, Some(file))
}

fn run(app: AppHandle, s: &AppState, id: String, version_id: String, optional: Vec<String>, backup: Option<String>, own: Option<PathBuf>) -> R<u64> {
    let i = idle(s, &id)?;
    let (m, l) = (s.modrinth.clone(), s.layout());
    // Con la clave de «importar»: mientras dura no se puede jugar, copiar, borrar ni cambiar los mods.
    start_task(app, s, "import", id, move |ctx, emit, cancel| async move {
        let dir = l.instance_dir(&i.folder);
        let old = i.config.pack.as_ref().and_then(|p| p.version_id.as_deref()).map(|v| imp::kept_pack(&dir, v)).unwrap_or_default();
        let p = match &own {
            Some(file) => compare(&m, &l, &i, (old.clone(), file.clone()), &version_id, &optional, &cancel).await?,
            None => prepare(&m, &l, &i, &version_id, &optional, &cancel).await?,
        };
        let kept = imp::kept_pack(&dir, &version_id);
        if let Some(file) = &own {
            // Antes de cambiar nada: si se corta a mitad, no puede faltar el de la versión que quede.
            std::fs::copy(file, &kept)?;
        }
        let loader = match &p.plan().loader {
            None => None,
            Some(raw) => Some(imp::resolve_loader(&ctx, &Endpoints::default(), &p.plan().minecraft, raw).await?),
        };
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let result = apply(&m, &l, &p, Apply { loader, backup: backup.as_deref(), now }, emit as Arc<dyn launcher_meta::Reporter>, &cancel).await;
        match (&result, own.is_some()) {
            // Borra los dos bajados; en el propio, el viejo que ya no hace falta.
            (Ok(()), _) => p.clean(),
            (Err(_), true) => drop(std::fs::remove_file(&kept)),
            _ => {}
        }
        result
    })
}
