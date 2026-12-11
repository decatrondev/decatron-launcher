//! Comandos de los loaders (L3): sus versiones, instalar (con Minecraft), quitar y los instalados.
//! Lo que baja e instala está en `launcher-loaders`.

use crate::commands::{err, start_task, R};
use crate::javaprobe::probe;
use crate::settings::JavaMode;
use crate::state::AppState;
use launcher_core::java as jrules;
use launcher_core::layout::valid_id;
use launcher_core::loader::{LoaderKind, LoaderRef, LoaderVersion};
use launcher_loaders::{self as loaders, Endpoints};
use launcher_meta::{install, java};
use serde::Serialize;
use std::path::PathBuf;
use std::time::Duration;
use tauri::{AppHandle, Manager, State};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoaderVersions {
    /// «online» o «cached» (sin conexión: la última lista guardada).
    source: &'static str,
    versions: Vec<LoaderVersion>,
}

/// Versiones de un loader para una versión de Minecraft. Lista vacía: ese loader no tiene esa versión.
#[tauri::command]
pub async fn loader_versions(s: State<'_, AppState>, kind: LoaderKind, mc: String) -> R<LoaderVersions> {
    let r = loaders::versions(&s.ctx(), &Endpoints::default(), kind, &mc).await?;
    Ok(LoaderVersions { source: if r.from_cache { "cached" } else { "online" }, versions: r.versions })
}

/// El Java con el que se ejecutan los pasos del instalador de Forge y NeoForge: el de Ajustes si se
/// eligió a mano; si no, el de Mojang que pide esa versión. Si se está instalando un Java, se espera.
async fn java_for(app: &AppHandle, mc: &str) -> Option<PathBuf> {
    let s = app.state::<AppState>();
    while s.tasks.lock().unwrap().values().any(|t| t.key.starts_with("java:")) {
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    let (mode, path) = {
        let set = s.settings.lock().unwrap();
        (set.java_mode.clone(), set.java_path.clone())
    };
    if mode == JavaMode::Manual {
        let mut p = path?;
        // En Windows `javaw.exe` no escribe nada: para ver qué pasó en cada paso se usa `java.exe`.
        if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("javaw.exe")) {
            p.set_file_name("java.exe");
        }
        return probe(&p).await.map(|_| p);
    }
    let l = s.layout();
    let v = install::read_version(&l, mc).ok()?;
    let component = jrules::required(&v).component;
    java::installed(&l, &s.platform, &component)?;
    Some(jrules::check_binary(&l.runtime_dir(&component), &s.platform))
}

/// Instala (o repara) Minecraft y el loader en una sola tarea.
#[tauri::command]
pub fn loader_install(app: AppHandle, s: State<AppState>, mc: String, loader: LoaderRef) -> R<u64> {
    let id = loader.profile_id(&mc);
    if !valid_id(&mc) || !loader.is_valid() || !valid_id(&id) {
        return Err(err("loader_unavailable"));
    }
    // Minecraft también se revisa: si alguien lo está jugando, se espera.
    s.games.free_version(&mc)?;
    let handle = app.clone();
    start_task(app, &s, "loader", id, move |ctx, emit, cancel| async move {
        let java_mc = mc.clone();
        let java = || async move { java_for(&handle, &java_mc).await };
        loaders::install(&ctx, &Endpoints::default(), &mc, &loader, java, emit.as_ref(), &cancel).await.map(|_| ())
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoaderRow {
    id: String,
    kind: LoaderKind,
    version: String,
    /// Versión que se muestra (en Forge, sin la de Minecraft).
    name: String,
    minecraft: String,
    used_by: usize,
}

#[tauri::command]
pub fn loaders_installed(s: State<AppState>) -> Vec<LoaderRow> {
    let l = s.layout();
    loaders::installed(&l)
        .into_iter()
        .map(|i| {
            let r = LoaderRef { kind: i.kind, version: i.version.clone() };
            LoaderRow {
                used_by: launcher_instances::using_profile(&l, &i.id),
                name: r.display_version(&i.minecraft),
                id: i.id,
                kind: i.kind,
                version: i.version,
                minecraft: i.minecraft,
            }
        })
        .collect()
}

#[tauri::command]
pub async fn loader_remove(s: State<'_, AppState>, id: String) -> R<()> {
    if s.busy(&format!("loader:{id}")) {
        return Err(err("busy"));
    }
    s.games.free_version(&id)?;
    loaders::remove(&s.layout(), &id).await.map_err(Into::into)
}
