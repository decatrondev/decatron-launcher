//! Comandos de importar (L6): mirar un archivo o carpeta antes de importarlo, buscar modpacks en
//! Modrinth, bajar el `.mrpack` de uno y armar la instancia como una tarea con avance en «Descargas».
//! Lo que lee, baja y copia está en `launcher-import`.

use crate::commands::{err, start_task, R};
use crate::state::AppState;
use launcher_core::import::{Blocked, Need};
use launcher_core::instance::{InstanceOptions, Memory, PackOrigin, Resolution, SeriesLink};
use launcher_core::loader::{LoaderKind, LoaderRef};
use launcher_import::{self as imp, Inspected, Source};
use launcher_instances as inst;
use launcher_loaders::Endpoints;
use launcher_mods::{SearchPage, Sort};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, State};
use tokio_util::sync::CancellationToken;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoaderPreview {
    kind: LoaderKind,
    /// La que se guarda en la instancia (en Forge, con la de Minecraft adelante).
    version: String,
    /// La que se muestra.
    name: String,
}

impl LoaderPreview {
    pub fn new(l: LoaderRef, mc: &str) -> Self {
        LoaderPreview { kind: l.kind, name: l.display_version(mc), version: l.version }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionalFile {
    pub path: String,
    pub size: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockedFile {
    pub path: String,
    pub reason: Blocked,
}

/// Lo que se muestra antes de importar.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    path: String,
    /// «mrpack» o «mmc».
    kind: &'static str,
    name: String,
    pack_version: Option<String>,
    summary: Option<String>,
    minecraft: String,
    loader: Option<LoaderPreview>,
    /// El loader que pide no se encontró (código de error traducible). No se puede importar así.
    loader_error: Option<&'static str>,
    /// El loader que pide, como lo escribe (para el aviso si no se encontró).
    loader_wanted: Option<String>,
    /// Archivos que se bajan siempre y cuánto pesan.
    files: usize,
    download_size: u64,
    optional: Vec<OptionalFile>,
    blocked: Vec<BlockedFile>,
    unknown: Vec<String>,
    unsupported: Vec<String>,
    dropped: Vec<&'static str>,
    copy_files: u64,
    copy_bytes: u64,
    skipped: u64,
    memory: Memory,
    jvm_args: String,
    resolution: Option<Resolution>,
    /// Modpack de Explorar o reconocido por su huella: sus ids de Modrinth.
    project_id: Option<String>,
    version_id: Option<String>,
}

pub async fn inspect_path(path: PathBuf) -> R<Inspected> {
    tauri::async_runtime::spawn_blocking(move || imp::inspect(&path)).await.map_err(|_| err("internal"))?.map_err(Into::into)
}

async fn resolve(s: &AppState, src: &Inspected) -> Result<Option<LoaderRef>, launcher_meta::Error> {
    match src.loader_raw() {
        None => Ok(None),
        Some(raw) => imp::resolve_loader(&s.ctx(), &Endpoints::default(), src.minecraft(), raw).await.map(Some),
    }
}

async fn preview_of(s: &AppState, path: &Path, src: Inspected) -> Preview {
    let loader = resolve(s, &src).await;
    let mc = src.minecraft().to_string();
    let (kind, version, summary, files, optional, blocked, unknown, unsupported, dropped, options) = match &src.source {
        Source::Mrpack { plan, .. } => {
            let req: Vec<_> = plan.files.iter().filter(|f| f.need == Need::Required).collect();
            (
                "mrpack",
                Some(plan.version_id.clone()),
                plan.summary.clone(),
                (req.len(), req.iter().map(|f| f.size).sum()),
                plan.files.iter().filter(|f| f.need == Need::Optional).map(|f| OptionalFile { path: f.path.clone(), size: f.size }).collect(),
                plan.blocked.iter().map(|(p, r)| BlockedFile { path: p.clone(), reason: *r }).collect(),
                plan.unknown.clone(),
                vec![],
                vec![],
                InstanceOptions::default(),
            )
        }
        Source::Mmc { plan, .. } => ("mmc", None, None, (0, 0), vec![], vec![], vec![], plan.unsupported.clone(), plan.dropped.clone(), plan.options.clone()),
    };
    Preview {
        path: path.to_string_lossy().into_owned(),
        kind,
        name: src.name().to_string(),
        pack_version: version,
        summary,
        loader_wanted: src.loader_raw().map(|(_, v)| v.clone()),
        loader: loader.as_ref().ok().cloned().flatten().map(|l| LoaderPreview::new(l, &mc)),
        loader_error: loader.as_ref().err().map(|e| e.code()),
        minecraft: mc,
        files: files.0,
        download_size: files.1,
        optional,
        blocked,
        unknown,
        unsupported,
        dropped,
        copy_files: src.copy_files,
        copy_bytes: src.copy_bytes,
        skipped: src.skipped,
        memory: options.memory,
        jvm_args: options.jvm_args,
        resolution: options.resolution,
        project_id: None,
        version_id: None,
    }
}

/// Mira un `.mrpack`, un zip de MultiMC/Prism o una carpeta de instancia, sin importar nada todavía.
#[tauri::command]
pub async fn import_inspect(s: State<'_, AppState>, path: String) -> R<Preview> {
    let path = PathBuf::from(path);
    let src = inspect_path(path.clone()).await?;
    let is_pack = matches!(src.source, Source::Mrpack { .. });
    // Si Modrinth reconoce el archivo, la instancia se podrá actualizar (L12). Si no, se importa igual.
    let cancel = CancellationToken::new();
    let known = async { if is_pack { imp::recognize(&s.modrinth, &path, &cancel).await } else { None } };
    let (mut p, known) = tokio::join!(preview_of(&s, &path, src), known);
    if let Some(v) = known {
        (p.project_id, p.version_id) = (Some(v.project_id), Some(v.id));
    }
    Ok(p)
}

/// Modpacks de Modrinth.
#[tauri::command]
pub async fn modpacks_search(s: State<'_, AppState>, query: String, sort: Sort, offset: u64) -> R<SearchPage> {
    let query: String = query.chars().take(100).collect();
    Ok(s.modrinth.search_packs(&query, sort, offset, &CancellationToken::new()).await?)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackVersionRow {
    id: String,
    version_number: String,
    version_type: String,
    date: String,
    game_versions: Vec<String>,
    loaders: Vec<String>,
}

impl From<launcher_core::modrinth::MrVersion> for PackVersionRow {
    fn from(v: launcher_core::modrinth::MrVersion) -> Self {
        PackVersionRow { id: v.id, version_number: v.version_number, version_type: v.version_type, date: v.date_published, game_versions: v.game_versions, loaders: v.loaders }
    }
}

/// Versiones de un modpack que traen su `.mrpack`, de la más nueva a la más vieja.
#[tauri::command]
pub async fn modpack_versions(s: State<'_, AppState>, project: String) -> R<Vec<PackVersionRow>> {
    let mut list = s.modrinth.all_versions(&project, &CancellationToken::new()).await?;
    list.retain(|v| launcher_core::import::pack_file(v).is_some());
    list.sort_by(|a, b| b.date_published.cmp(&a.date_published));
    Ok(list.into_iter().map(Into::into).collect())
}

/// Baja el `.mrpack` de esa versión (o de la mejor) y lo muestra como un archivo elegido a mano.
#[tauri::command]
pub async fn modpack_fetch(s: State<'_, AppState>, project: String, version_id: Option<String>) -> R<Preview> {
    let l = s.layout();
    let (path, v) = imp::fetch_pack(&s.modrinth, &l, &project, version_id.as_deref(), &CancellationToken::new()).await?;
    let src = inspect_path(path.clone()).await?;
    let mut p = preview_of(&s, &path, src).await;
    p.project_id = Some(v.project_id);
    p.version_id = Some(v.id);
    Ok(p)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Started {
    pub task: u64,
    pub folder: String,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Un id de Modrinth que llega de la pantalla: solo se guarda si tiene forma de id.
fn modrinth_id(v: Option<String>) -> Option<String> {
    v.filter(|s| launcher_mods::url_part(s).is_ok())
}

/// Importa: vuelve a leer el archivo (no se confía en lo que muestra la pantalla), reserva la carpeta y
/// arma la instancia en una tarea. Instalar Minecraft y el loader lo pide después la interfaz (pasa por
/// la ventana de Java, como al crear).
#[tauri::command]
pub async fn import_start(
    app: AppHandle,
    s: State<'_, AppState>,
    path: String,
    name: String,
    optional: Vec<String>,
    project_id: Option<String>,
    version_id: Option<String>,
) -> R<Started> {
    if optional.len() > launcher_core::import::PACK_FILES_MAX {
        return Err(err("bad_data"));
    }
    let path = PathBuf::from(path);
    let src = inspect_path(path.clone()).await?;
    start(app, &s, New { path, src, name, optional, project_id, version_id, series: None, own: false }).await
}

/// `PackOrigin::source` de un modpack que subió un streamer.
pub const OWN: &str = "decatron";

/// Una instancia que se va a armar desde un archivo.
pub struct New {
    pub path: PathBuf,
    pub src: Inspected,
    pub name: String,
    pub optional: Vec<String>,
    pub project_id: Option<String>,
    pub version_id: Option<String>,
    /// La serie a la que queda unida.
    pub series: Option<SeriesLink>,
    /// Modpack propio de una serie: su archivo se guarda con la instancia, porque Modrinth no lo tiene.
    pub own: bool,
}

pub async fn start(app: AppHandle, s: &AppState, new: New) -> R<Started> {
    let New { path, src, name, optional, project_id, version_id, series, own } = new;
    let loader = resolve(s, &src).await?;
    let l = s.layout();
    let staged = inst::stage(&l, &name)?;
    let folder = staged.folder.clone();
    let (mc, options, origin) = match &src.source {
        Source::Mrpack { plan, .. } => (
            plan.minecraft.clone(),
            InstanceOptions::default(),
            PackOrigin { source: if own { OWN } else { "modrinth" }.into(), name: plan.name.clone(), version: Some(plan.version_id.clone()), project_id: modrinth_id(project_id), version_id: modrinth_id(version_id) },
        ),
        Source::Mmc { plan, .. } => (plan.minecraft.clone(), plan.options.clone(), PackOrigin { source: "mmc".into(), name: plan.name.clone(), version: None, project_id: None, version_id: None }),
    };
    let keep = origin.version_id.clone().filter(|_| own);
    let client = s.modrinth.client.clone();
    let downloaded = path.starts_with(imp::imports_dir(&l));
    let lt = l.clone();
    let started = start_task(app, s, "import", folder.clone(), move |_ctx, emit, cancel| async move {
        let game = staged.game_dir(&lt);
        let opts = imp::Run { client: &client, optional: &optional, file_base: None };
        let done = imp::run(&src, &game, opts, emit.clone() as Arc<dyn launcher_meta::Reporter>, &cancel).await.and_then(|()| match &keep {
            Some(id) => std::fs::copy(&path, imp::kept_pack(&staged.dir(&lt), id)).map(|_| ()).map_err(Into::into),
            None => Ok(()),
        });
        let result = match done {
            Ok(()) => inst::commit(&lt, &staged, &mc, loader, options, Some(origin), now()).and_then(|i| crate::series::link(&lt, &i.folder, series)).map_err(|e| match e {
                inst::Error::Io(io) => launcher_meta::Error::Io(io),
                e => launcher_meta::Error::BadData(e.to_string()),
            }),
            Err(e) => Err(e),
        };
        if result.is_err() {
            inst::abort(&lt, &staged);
        }
        if downloaded {
            let _ = std::fs::remove_file(&path);
        }
        result
    });
    match started {
        Ok(task) => Ok(Started { task, folder }),
        Err(e) => {
            inst::abort(&l, &inst::Staged { folder, name: String::new() });
            Err(e)
        }
    }
}
