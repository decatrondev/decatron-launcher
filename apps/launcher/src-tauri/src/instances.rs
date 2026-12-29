//! Comandos de las instancias (L2, con loader desde L3). Lo que toca el disco está en `launcher-instances`; aquí se suma la
//! instancia elegida, la memoria automática que se muestra y la comprobación del Java propio.

use crate::commands::{err, save, R};
use crate::javaprobe::probe;
use crate::state::AppState;
use launcher_core::instance::{effective_memory, suggested_jvm, suggested_max_mb, InstanceOptions, Memory, Resolution};
use launcher_core::loader::{LoaderKind, LoaderRef};
use launcher_instances::{self as inst, Instance};
use launcher_meta::install;
use serde::Serialize;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, State};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceView {
    id: String,
    name: String,
    version: String,
    version_installed: bool,
    /// Sin loader: Vanilla.
    loader: Option<LoaderView>,
    /// El loader está instalado para esta versión (siempre `true` sin loader).
    loader_installed: bool,
    /// Carpeta de `versions/` con la que se abre (la del loader o la de Mojang). Las descargas en curso
    /// de un loader llevan este nombre.
    profile_id: String,
    created: u64,
    selected: bool,
    memory: Memory,
    /// Memoria que tendría con «Automática» (la de Ajustes o la que sugiere la versión). `None` si aún
    /// no se sabe (la versión no está bajada).
    auto_memory_mb: Option<u32>,
    java_path: Option<String>,
    jvm_args: String,
    resolution: Option<Resolution>,
    game_dir: String,
    /// La carpeta del juego queda vacía hasta jugar por primera vez (se explica en pantalla).
    game_dir_empty: bool,
    /// De qué modpack o programa se importó (L6).
    pack: Option<launcher_core::instance::PackOrigin>,
    /// La serie para la que se preparó.
    series: Option<launcher_core::instance::SeriesLink>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoaderView {
    kind: LoaderKind,
    version: String,
    /// Versión que se muestra (en Forge, sin la de Minecraft).
    name: String,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn to_view(s: &AppState, i: Instance) -> InstanceView {
    let l = s.layout();
    let (global, selected) = {
        let set = s.settings.lock().unwrap();
        (set.memory, set.selected_instance.clone())
    };
    let auto_memory_mb = match effective_memory(Memory::Auto, global) {
        Memory::Fixed { mb } => Some(mb),
        Memory::Auto => install::read_version(&l, &i.config.version).ok().map(|v| suggested_max_mb(&suggested_jvm(&v, &s.platform))),
    };
    let c = i.config;
    InstanceView {
        version_installed: install::is_installed(&l, &c.version),
        loader_installed: c.loader.as_ref().is_none_or(|lr| launcher_loaders::is_installed(&l, &c.version, lr)),
        loader: c.loader.as_ref().map(|lr| LoaderView { kind: lr.kind, version: lr.version.clone(), name: lr.display_version(&c.version) }),
        profile_id: c.profile_id(),
        game_dir_empty: inst::game_dir_empty(&l, &i.folder),
        game_dir: l.instance_game_dir(&i.folder).to_string_lossy().into_owned(),
        selected: selected.as_deref() == Some(i.folder.as_str()),
        id: i.folder,
        name: c.name,
        version: c.version,
        created: c.created,
        memory: c.options.memory,
        auto_memory_mb,
        java_path: c.options.java_path.map(|p| p.to_string_lossy().into_owned()),
        jvm_args: c.options.jvm_args,
        resolution: c.options.resolution,
        pack: c.pack,
        series: c.series,
    }
}

/// Una instancia de una serie está como la dejó el streamer: la versión, el loader y los mods no se tocan.
pub(crate) fn not_managed(s: &AppState, id: &str) -> R<()> {
    match inst::load(&s.layout(), id)?.config.series {
        Some(_) => Err(err("series_managed")),
        None => Ok(()),
    }
}

fn select(s: &AppState, id: Option<String>) -> R<()> {
    s.settings.lock().unwrap().selected_instance = id;
    save(s)
}

/// Mientras se copia una instancia no se puede borrar, renombrar ni copiar otra vez.
fn guard(s: &AppState, id: &str) -> R<()> {
    // También mientras se instalan mods en ella (L4) o se actualiza su modpack (L12).
    if s.busy(&format!("instance:{id}")) || s.busy(&format!("mod:{id}")) || s.busy(&format!("import:{id}")) {
        return Err(err("busy"));
    }
    s.games.free(id)
}

#[tauri::command]
pub fn instances_list(s: State<AppState>) -> Vec<InstanceView> {
    inst::list(&s.layout()).into_iter().map(|i| to_view(&s, i)).collect()
}

/// Crea la instancia. Si no hay ninguna elegida, queda elegida. Instalar la versión lo pide la interfaz
/// (pasa por la ventana de Java, como en Versiones).
#[tauri::command]
pub fn instance_create(s: State<AppState>, name: String, version: String, loader: Option<LoaderRef>) -> R<InstanceView> {
    let i = inst::create(&s.layout(), &name, &version, loader, now())?;
    let current = s.settings.lock().unwrap().selected_instance.clone();
    if current.is_none_or(|c| inst::load(&s.layout(), &c).is_err()) {
        select(&s, Some(i.folder.clone()))?;
    }
    Ok(to_view(&s, i))
}

#[tauri::command]
pub fn instance_select(s: State<AppState>, id: Option<String>) -> R<()> {
    if let Some(id) = &id {
        inst::load(&s.layout(), id)?;
    }
    select(&s, id)
}

/// Cambia o quita el loader (`None`: Vanilla). Instalar el nuevo lo pide la interfaz (pasa por la ventana de Java).
#[tauri::command]
pub fn instance_set_loader(s: State<AppState>, id: String, loader: Option<LoaderRef>) -> R<InstanceView> {
    guard(&s, &id)?;
    not_managed(&s, &id)?;
    let i = inst::set_loader(&s.layout(), &id, loader)?;
    Ok(to_view(&s, i))
}

#[tauri::command]
pub fn instance_rename(s: State<AppState>, id: String, name: String) -> R<InstanceView> {
    guard(&s, &id)?;
    let i = inst::rename(&s.layout(), &id, &name)?;
    Ok(to_view(&s, i))
}

/// Guarda los ajustes propios. Un Java propio se comprueba antes (que abra y diga su versión).
#[tauri::command]
pub async fn instance_set_options(s: State<'_, AppState>, id: String, options: InstanceOptions) -> R<InstanceView> {
    guard(&s, &id)?;
    if let Some(p) = &options.java_path {
        probe(p).await.ok_or(err("not_java"))?;
    }
    let i = inst::set_options(&s.layout(), &id, options)?;
    Ok(to_view(&s, i))
}

/// Copia la instancia entera. Puede tardar (mundos grandes): se hace fuera del hilo de la interfaz.
#[tauri::command]
pub async fn instance_duplicate(s: State<'_, AppState>, id: String, name: String) -> R<InstanceView> {
    let key = format!("instance:{id}");
    // Mientras se actualiza su modpack, los archivos están a medio cambiar.
    if s.busy(&format!("import:{id}")) {
        return Err(err("busy"));
    }
    {
        let mut tasks = s.tasks.lock().unwrap();
        if tasks.values().any(|t| t.key == key) {
            return Err(err("busy"));
        }
        let n = s.next_task.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        tasks.insert(n, crate::state::Task { key: key.clone(), cancel: Default::default() });
    }
    let l = s.layout();
    let result = tauri::async_runtime::spawn_blocking(move || inst::duplicate(&l, &id, &name, now())).await;
    s.tasks.lock().unwrap().retain(|_, t| t.key != key);
    let i = result.map_err(|_| err("internal"))??;
    Ok(to_view(&s, i))
}

/// A la papelera del sistema. Si era la elegida, no queda ninguna elegida.
#[tauri::command]
pub async fn instance_delete(s: State<'_, AppState>, id: String) -> R<()> {
    guard(&s, &id)?;
    let l = s.layout();
    let folder = id.clone();
    tauri::async_runtime::spawn_blocking(move || inst::delete(&l, &folder)).await.map_err(|_| err("internal"))??;
    let was_selected = s.settings.lock().unwrap().selected_instance.as_deref() == Some(id.as_str());
    if was_selected {
        select(&s, None)?;
    }
    Ok(())
}

/// Abre la carpeta del juego de la instancia (mundos, capturas, ajustes del juego).
#[tauri::command]
pub fn instance_open_dir(app: AppHandle, s: State<AppState>, id: String) -> R<()> {
    use tauri_plugin_opener::OpenerExt;
    let l = s.layout();
    inst::load(&l, &id)?;
    let dir: PathBuf = l.instance_game_dir(&id);
    std::fs::create_dir_all(&dir).map_err(|_| err("disk"))?;
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(|_| err("open"))
}
