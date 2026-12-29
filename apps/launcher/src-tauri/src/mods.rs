//! Comandos de mods, paquetes de recursos y shaders (L4 y L11): buscar en Modrinth, ver versiones, planear e
//! instalar (con dependencias), listar los de una instancia, actualizar, activar, desactivar, ordenar y
//! quitar a la papelera. Lo que baja y toca el disco está en `launcher-mods`.

use crate::commands::{err, start_task, R};
use crate::state::AppState;
use launcher_core::layout::Layout;
use launcher_core::loader::LoaderKind;
use launcher_instances as inst;
use launcher_meta::Error;
use launcher_mods::{self as mods, Content, InstallPlan, ModRow, SearchPage, ShaderNeed, Sort, Target, Update, Wanted};
use serde::Serialize;
use tauri::{AppHandle, State};
use tokio_util::sync::CancellationToken;

/// La instancia y el tipo de contenido con el que se trabaja.
struct Spec {
    layout: Layout,
    folder: String,
    mc: String,
    loader: Option<LoaderKind>,
    kind: Content,
}

impl Spec {
    fn target(&self) -> Target<'_> {
        Target { layout: &self.layout, folder: &self.folder, mc: &self.mc, loader: self.loader, kind: self.kind }
    }
}

fn spec(layout: Layout, folder: String, kind: Content) -> R<Spec> {
    let i = inst::load(&layout, &folder)?;
    Ok(Spec { layout, folder, mc: i.config.version.clone(), loader: i.config.loader.as_ref().map(|x| x.kind), kind })
}

/// En la instancia de una serie los mods los pone el streamer; los paquetes de recursos y los shaders, la persona.
fn allowed(s: &AppState, folder: &str, kinds: impl IntoIterator<Item = Content>) -> R<()> {
    match kinds.into_iter().any(|k| k == Content::Mod) {
        true => crate::instances::not_managed(s, folder),
        false => Ok(()),
    }
}

/// Para instalar: los mods y los shaders necesitan un loader; los paquetes de recursos no.
fn ready(layout: Layout, folder: String, kind: Content) -> R<Spec> {
    let sp = spec(layout, folder, kind)?;
    if sp.loader.is_none() && kind != Content::ResourcePack {
        return Err(err("needs_loader"));
    }
    Ok(sp)
}

#[tauri::command]
pub async fn mods_search(s: State<'_, AppState>, folder: String, kind: Content, query: String, sort: Sort, offset: u64) -> R<SearchPage> {
    let sp = ready(s.layout(), folder, kind)?;
    let query: String = query.chars().take(100).collect();
    Ok(s.modrinth.search(kind, &query, &sp.mc, &sp.target().tags(), sort, offset, &CancellationToken::new()).await?)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionRow {
    id: String,
    version_number: String,
    version_type: String,
    date: String,
}

/// Versiones que sirven para la instancia, de la más nueva a la más vieja.
#[tauri::command]
pub async fn mod_versions(s: State<'_, AppState>, folder: String, kind: Content, project: String) -> R<Vec<VersionRow>> {
    let sp = ready(s.layout(), folder, kind)?;
    let mut list = s.modrinth.versions(&project, &sp.mc, &sp.target().tags(), &CancellationToken::new()).await?;
    list.sort_by(|a, b| b.date_published.cmp(&a.date_published));
    Ok(list
        .into_iter()
        .map(|v| VersionRow { id: v.id, version_number: v.version_number, version_type: v.version_type, date: v.date_published })
        .collect())
}

#[tauri::command]
pub async fn mod_plan(s: State<'_, AppState>, folder: String, kind: Content, project: String) -> R<InstallPlan> {
    let sp = ready(s.layout(), folder, kind)?;
    Ok(mods::plan(&s.modrinth, sp.target(), &project, &CancellationToken::new()).await?)
}

/// Instala (o actualiza) esas versiones en la instancia, como una tarea con avance en «Descargas».
#[tauri::command]
pub fn mod_install(app: AppHandle, s: State<AppState>, folder: String, items: Vec<Wanted>) -> R<u64> {
    allowed(&s, &folder, items.iter().map(|w| w.kind))?;
    // Si algo de lo pedido necesita loader, se exige.
    let kind = items.iter().map(|w| w.kind).find(|k| *k != Content::ResourcePack).unwrap_or(Content::ResourcePack);
    let sp = ready(s.layout(), folder.clone(), kind)?;
    if items.is_empty() || items.len() > 100 || s.busy(&format!("instance:{folder}")) || s.busy(&format!("import:{folder}")) {
        return Err(err("busy"));
    }
    s.games.free(&folder)?;
    let m = s.modrinth.clone();
    start_task(app, &s, "mod", folder, move |_ctx, emit, cancel| async move { mods::install(&m, sp.target(), &items, emit.as_ref(), &cancel).await })
}

/// Lo que hay de ese tipo en la instancia. Sin conexión sale igual (lo nuevo, «sin saber todavía»).
#[tauri::command]
pub async fn mods_list(s: State<'_, AppState>, folder: String, kind: Content) -> R<Vec<ModRow>> {
    let sp = spec(s.layout(), folder, kind)?;
    Ok(mods::list(Some(&s.modrinth), sp.target(), &CancellationToken::new()).await?)
}

#[tauri::command]
pub async fn mods_updates(s: State<'_, AppState>, folder: String, kind: Content) -> R<Vec<Update>> {
    let sp = ready(s.layout(), folder, kind)?;
    Ok(mods::update_check(&s.modrinth, sp.target(), &CancellationToken::new()).await?)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PacksInfo {
    /// ¿Se puede activar desde el launcher en esta instancia?
    can_enable: bool,
    /// En los shaders, el mod que hace falta y cómo está.
    shader_mod: Option<ShaderNeed>,
}

#[tauri::command]
pub async fn packs_info(s: State<'_, AppState>, folder: String, kind: Content) -> R<PacksInfo> {
    let sp = spec(s.layout(), folder, kind)?;
    let shader_mod = match kind {
        Content::Shader => mods::shader_state(Some(&s.modrinth), sp.target(), &CancellationToken::new()).await?,
        _ => None,
    };
    Ok(PacksInfo { can_enable: mods::active::possible(sp.target()), shader_mod })
}

fn idle(s: &AppState, folder: &str) -> R<()> {
    if ["mod", "instance", "import"].iter().any(|k| s.busy(&format!("{k}:{folder}"))) {
        return Err(err("busy"));
    }
    s.games.free(folder)
}

fn disk(e: Error) -> crate::commands::CmdError {
    match e {
        Error::Io(_) => err("disk"),
        e => e.into(),
    }
}

#[tauri::command]
pub fn mod_set_enabled(s: State<AppState>, folder: String, kind: Content, file: String, enabled: bool) -> R<()> {
    allowed(&s, &folder, [kind])?;
    let sp = spec(s.layout(), folder, kind)?;
    idle(&s, &sp.folder)?;
    mods::set_enabled(sp.target(), &file, enabled).map_err(disk)
}

/// Sube (manda más) o baja un paquete de recursos activo.
#[tauri::command]
pub fn pack_move(s: State<AppState>, folder: String, file: String, up: bool) -> R<()> {
    let sp = spec(s.layout(), folder, Content::ResourcePack)?;
    idle(&s, &sp.folder)?;
    mods::active::shift(sp.target(), &file, up).map_err(disk)
}

/// Lo manda a la papelera del sistema.
#[tauri::command]
pub async fn mod_remove(s: State<'_, AppState>, folder: String, kind: Content, file: String) -> R<()> {
    allowed(&s, &folder, [kind])?;
    let sp = spec(s.layout(), folder, kind)?;
    idle(&s, &sp.folder)?;
    tauri::async_runtime::spawn_blocking(move || mods::remove_with(sp.target(), &file, |p| launcher_instances::to_trash(p).map_err(Error::Trash)))
        .await
        .map_err(|_| err("internal"))?
        .map_err(Into::into)
}

/// Abre la carpeta de ese tipo en la instancia (la crea si no existe).
#[tauri::command]
pub fn mods_open_dir(app: AppHandle, s: State<AppState>, folder: String, kind: Content) -> R<()> {
    use tauri_plugin_opener::OpenerExt;
    let dir = spec(s.layout(), folder, kind)?.target().dir();
    std::fs::create_dir_all(&dir).map_err(|_| err("disk"))?;
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(|_| err("open"))
}
