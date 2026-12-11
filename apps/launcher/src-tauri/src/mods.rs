//! Comandos de los mods (L4): buscar en Modrinth, ver versiones, planear e instalar (con dependencias),
//! listar los de una instancia, actualizar, encender, apagar y quitar a la papelera.
//! Lo que baja y toca el disco está en `launcher-mods`.

use crate::commands::{err, start_task, R};
use crate::state::AppState;
use launcher_core::layout::Layout;
use launcher_core::modrinth::loader_tags;
use launcher_instances as inst;
use launcher_meta::Error;
use launcher_mods::{self as mods, InstallPlan, ModRow, SearchPage, Sort, Target, Update};
use serde::Serialize;
use tauri::{AppHandle, State};
use tokio_util::sync::CancellationToken;

/// Versión de Minecraft y etiquetas de loader de la instancia. Sin loader no hay mods.
struct Spec {
    mc: String,
    tags: Vec<&'static str>,
}

fn spec(l: &Layout, folder: &str) -> R<Spec> {
    let i = inst::load(l, folder)?;
    let mc = i.config.version.clone();
    let tags = loader_tags(i.config.loader.as_ref().map(|x| x.kind), &mc);
    Ok(Spec { mc, tags })
}

fn needs_loader(s: &Spec) -> R<()> {
    if s.tags.is_empty() {
        return Err(err("needs_loader"));
    }
    Ok(())
}

#[tauri::command]
pub async fn mods_search(s: State<'_, AppState>, folder: String, query: String, sort: Sort, offset: u64) -> R<SearchPage> {
    let sp = spec(&s.layout(), &folder)?;
    needs_loader(&sp)?;
    let query: String = query.chars().take(100).collect();
    Ok(s.modrinth.search(&query, &sp.mc, &sp.tags, sort, offset, &CancellationToken::new()).await?)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionRow {
    id: String,
    version_number: String,
    version_type: String,
    date: String,
}

/// Versiones del mod que sirven para la instancia, de la más nueva a la más vieja.
#[tauri::command]
pub async fn mod_versions(s: State<'_, AppState>, folder: String, project: String) -> R<Vec<VersionRow>> {
    let sp = spec(&s.layout(), &folder)?;
    needs_loader(&sp)?;
    let mut list = s.modrinth.versions(&project, &sp.mc, &sp.tags, &CancellationToken::new()).await?;
    list.sort_by(|a, b| b.date_published.cmp(&a.date_published));
    Ok(list
        .into_iter()
        .map(|v| VersionRow { id: v.id, version_number: v.version_number, version_type: v.version_type, date: v.date_published })
        .collect())
}

#[tauri::command]
pub async fn mod_plan(s: State<'_, AppState>, folder: String, project: String) -> R<InstallPlan> {
    let l = s.layout();
    let sp = spec(&l, &folder)?;
    needs_loader(&sp)?;
    let t = Target { layout: &l, folder: &folder, mc: &sp.mc, tags: &sp.tags };
    Ok(mods::plan(&s.modrinth, t, &project, &CancellationToken::new()).await?)
}

/// Instala (o actualiza) esas versiones en la instancia, como una tarea con avance en «Descargas».
#[tauri::command]
pub fn mod_install(app: AppHandle, s: State<AppState>, folder: String, versions: Vec<String>) -> R<u64> {
    let l = s.layout();
    let sp = spec(&l, &folder)?;
    needs_loader(&sp)?;
    if versions.is_empty() || versions.len() > 100 || s.busy(&format!("instance:{folder}")) {
        return Err(err("busy"));
    }
    s.games.free(&folder)?;
    let m = s.modrinth.clone();
    let target = folder.clone();
    start_task(app, &s, "mod", target, move |_ctx, emit, cancel| async move {
        let t = Target { layout: &l, folder: &folder, mc: &sp.mc, tags: &sp.tags };
        mods::install(&m, t, &versions, emit.as_ref(), &cancel).await
    })
}

/// Los mods de la instancia. Sin conexión sale igual (los nuevos, «sin saber todavía»).
#[tauri::command]
pub async fn mods_list(s: State<'_, AppState>, folder: String) -> R<Vec<ModRow>> {
    let l = s.layout();
    let sp = spec(&l, &folder)?;
    let t = Target { layout: &l, folder: &folder, mc: &sp.mc, tags: &sp.tags };
    Ok(mods::list(Some(&s.modrinth), t, &CancellationToken::new()).await?)
}

#[tauri::command]
pub async fn mods_updates(s: State<'_, AppState>, folder: String) -> R<Vec<Update>> {
    let l = s.layout();
    let sp = spec(&l, &folder)?;
    needs_loader(&sp)?;
    let t = Target { layout: &l, folder: &folder, mc: &sp.mc, tags: &sp.tags };
    Ok(mods::update_check(&s.modrinth, t, &CancellationToken::new()).await?)
}

fn idle(s: &AppState, folder: &str) -> R<()> {
    if s.busy(&format!("mod:{folder}")) || s.busy(&format!("instance:{folder}")) {
        return Err(err("busy"));
    }
    s.games.free(folder)
}

#[tauri::command]
pub fn mod_set_enabled(s: State<AppState>, folder: String, file: String, enabled: bool) -> R<()> {
    inst::load(&s.layout(), &folder)?;
    idle(&s, &folder)?;
    mods::set_enabled(&s.layout(), &folder, &file, enabled).map_err(|e| match e {
        Error::Io(_) => err("disk"),
        e => e.into(),
    })
}

/// Manda el mod a la papelera del sistema.
#[tauri::command]
pub async fn mod_remove(s: State<'_, AppState>, folder: String, file: String) -> R<()> {
    let l = s.layout();
    inst::load(&l, &folder)?;
    idle(&s, &folder)?;
    tauri::async_runtime::spawn_blocking(move || mods::remove_with(&l, &folder, &file, |p| trash::delete(p).map_err(|e| Error::Trash(e.to_string()))))
        .await
        .map_err(|_| err("internal"))?
        .map_err(Into::into)
}

/// Abre la carpeta `mods/` de la instancia (la crea si no existe).
#[tauri::command]
pub fn mods_open_dir(app: AppHandle, s: State<AppState>, folder: String) -> R<()> {
    use tauri_plugin_opener::OpenerExt;
    let l = s.layout();
    inst::load(&l, &folder)?;
    let dir = mods::index::mods_dir(&l, &folder);
    std::fs::create_dir_all(&dir).map_err(|_| err("disk"))?;
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(|_| err("open"))
}
