//! Lo que la interfaz le pide al programa. Los errores salen como códigos cortos que la interfaz traduce.

use crate::discord::{ActivityText, Status};
use crate::javaprobe::{probe, Probe};
use crate::settings::JavaMode;
use crate::state::{AppState, Task};
use launcher_core::instance::{validate_memory, Memory};
use launcher_core::java::{self as jrules, JavaFit};
use launcher_core::layout::valid_id;
use launcher_core::model::VersionJson;
use launcher_core::platform::{Arch, Os};
use launcher_meta::{install, java, mojang, Error, Phase, Progress, Reporter};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio_util::sync::CancellationToken;

/// Error que ve la interfaz: solo un código (el detalle se escribe en la salida de error, no se muestra).
#[derive(Debug, Serialize)]
pub struct CmdError {
    pub code: &'static str,
}

impl From<launcher_instances::Error> for CmdError {
    fn from(e: launcher_instances::Error) -> Self {
        eprintln!("error: {e}");
        CmdError { code: e.code() }
    }
}

impl From<Error> for CmdError {
    fn from(e: Error) -> Self {
        eprintln!("error: {e}");
        CmdError { code: e.code() }
    }
}

pub(crate) fn err(code: &'static str) -> CmdError {
    CmdError { code }
}

pub(crate) type R<T> = Result<T, CmdError>;

// ---------- Ajustes ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    data_dir: String,
    default_data_dir: String,
    custom_data_dir: bool,
    java_mode: JavaMode,
    java_path: Option<String>,
    /// Mojang publica Java para este equipo (si no, solo se puede elegir uno a mano).
    java_auto_available: bool,
    discord: bool,
    discord_status: Status,
    memory: Memory,
    minimize_on_play: bool,
    series_notices: bool,
    muted_series: Vec<String>,
    tasks_running: bool,
}

fn view(s: &AppState) -> SettingsView {
    let set = s.settings.lock().unwrap().clone();
    SettingsView {
        data_dir: s.data_dir().to_string_lossy().into_owned(),
        default_data_dir: s.default_data_dir.to_string_lossy().into_owned(),
        custom_data_dir: set.data_dir.is_some(),
        java_mode: set.java_mode,
        java_path: set.java_path.map(|p| p.to_string_lossy().into_owned()),
        java_auto_available: s.platform.java_platform().is_some(),
        discord: set.discord,
        discord_status: s.presence.status(),
        memory: set.memory,
        minimize_on_play: set.minimize_on_play,
        series_notices: set.series_notices,
        muted_series: set.muted_series,
        tasks_running: s.any_task(),
    }
}

pub(crate) fn save(s: &AppState) -> R<()> {
    let set = s.settings.lock().unwrap().clone();
    set.save(&s.settings_path).map_err(|e| {
        eprintln!("no se pudieron guardar los ajustes: {e}");
        err("disk")
    })
}

#[tauri::command]
pub fn settings_get(s: State<AppState>) -> SettingsView {
    view(&s)
}

/// Cambia la carpeta de datos. `None` vuelve a la de siempre. Lo ya bajado queda en la carpeta anterior.
#[tauri::command]
pub fn settings_set_data_dir(s: State<AppState>, path: Option<String>) -> R<SettingsView> {
    if s.any_task() {
        return Err(err("busy"));
    }
    if s.games.any() {
        return Err(err("playing"));
    }
    let path = path.map(PathBuf::from);
    if let Some(p) = &path {
        if !p.is_absolute() {
            return Err(err("bad_path"));
        }
        std::fs::create_dir_all(p).map_err(|_| err("disk"))?;
    }
    s.settings.lock().unwrap().data_dir = path;
    save(&s)?;
    Ok(view(&s))
}

#[tauri::command]
pub async fn settings_set_java(s: State<'_, AppState>, mode: JavaMode, path: Option<String>) -> R<SettingsView> {
    let path = path.map(PathBuf::from);
    if mode == JavaMode::Manual {
        let p = path.as_ref().ok_or(err("not_java"))?;
        probe(p).await.ok_or(err("not_java"))?;
    }
    {
        let mut set = s.settings.lock().unwrap();
        set.java_mode = mode;
        if path.is_some() {
            set.java_path = path;
        }
    }
    save(&s)?;
    Ok(view(&s))
}

#[tauri::command]
pub fn settings_set_discord(s: State<AppState>, on: bool) -> R<SettingsView> {
    s.settings.lock().unwrap().discord = on;
    save(&s)?;
    s.presence.set_enabled(on);
    Ok(view(&s))
}

#[tauri::command]
pub fn settings_set_minimize(s: State<AppState>, on: bool) -> R<SettingsView> {
    s.settings.lock().unwrap().minimize_on_play = on;
    save(&s)?;
    Ok(view(&s))
}

#[tauri::command]
pub fn settings_set_series_notices(s: State<AppState>, on: bool) -> R<SettingsView> {
    s.settings.lock().unwrap().series_notices = on;
    save(&s)?;
    Ok(view(&s))
}

/// Deja de avisar de los eventos de una serie, o vuelve a hacerlo.
#[tauri::command]
pub fn series_mute(s: State<AppState>, code: String, muted: bool) -> R<SettingsView> {
    let code = launcher_auth::series::read_code(&code).ok_or(err("bad_code"))?;
    {
        let mut set = s.settings.lock().unwrap();
        set.muted_series.retain(|c| *c != code);
        if muted {
            set.muted_series.push(code);
        }
    }
    save(&s)?;
    Ok(view(&s))
}

/// Memoria por defecto para las instancias con memoria «Automática».
#[tauri::command]
pub fn settings_set_memory(s: State<AppState>, memory: Memory) -> R<SettingsView> {
    validate_memory(memory).map_err(|e| err(e.code()))?;
    s.settings.lock().unwrap().memory = memory;
    save(&s)?;
    Ok(view(&s))
}

#[tauri::command]
pub async fn java_probe(path: String) -> R<Probe> {
    probe(&PathBuf::from(path)).await.ok_or(err("not_java"))
}

#[tauri::command]
pub fn open_data_dir(app: AppHandle, s: State<AppState>) -> R<()> {
    use tauri_plugin_opener::OpenerExt;
    let dir = s.data_dir();
    std::fs::create_dir_all(&dir).map_err(|_| err("disk"))?;
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(|_| err("open"))
}

// ---------- Discord ----------

#[tauri::command]
pub fn discord_set_activity(s: State<AppState>, activity: ActivityText) {
    s.presence.set_activity(activity);
}

// ---------- Versiones ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionRow {
    id: String,
    kind: &'static str,
    release_time: String,
    installed: bool,
    /// Cuántas instancias usan esta versión (se avisa antes de quitarla).
    used_by: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionList {
    /// «online», «cached» (sin conexión, copia guardada) u «offline» (sin conexión ni copia: solo las instaladas).
    source: &'static str,
    latest_release: Option<String>,
    latest_snapshot: Option<String>,
    versions: Vec<VersionRow>,
}

#[tauri::command]
pub async fn versions_list(s: State<'_, AppState>) -> R<VersionList> {
    let ctx = s.ctx();
    let installed = install::installed_versions(&ctx.layout);
    let mut used: std::collections::HashMap<String, usize> = Default::default();
    for i in launcher_instances::list(&ctx.layout) {
        *used.entry(i.config.version).or_default() += 1;
    }
    let used_by = |id: &str| used.get(id).copied().unwrap_or(0);
    match mojang::manifest(&ctx).await {
        Ok(r) => Ok(VersionList {
            source: if r.from_cache { "cached" } else { "online" },
            latest_release: Some(r.manifest.latest.release),
            latest_snapshot: Some(r.manifest.latest.snapshot),
            versions: r
                .manifest
                .versions
                .into_iter()
                .filter(|v| valid_id(&v.id))
                .map(|v| VersionRow {
                    installed: installed.contains(&v.id),
                    used_by: used_by(&v.id),
                    id: v.id,
                    kind: v.kind.as_str(),
                    release_time: v.release_time,
                })
                .collect(),
        }),
        Err(Error::Network(e)) => {
            eprintln!("sin conexión: {e}");
            let mut versions: Vec<VersionRow> = installed
                .iter()
                .filter_map(|id| install::read_version(&ctx.layout, id).ok())
                .map(|v| VersionRow { used_by: used_by(&v.id), id: v.id, kind: v.kind.as_str(), release_time: v.release_time, installed: true })
                .collect();
            versions.sort_by(|a, b| b.release_time.cmp(&a.release_time));
            Ok(VersionList { source: "offline", latest_release: None, latest_snapshot: None, versions })
        }
        Err(e) => Err(e.into()),
    }
}

/// Lee el archivo de una versión: el guardado si está, si no lo baja (sin marcarla como instalada).
async fn version_json(s: &AppState, id: &str) -> R<VersionJson> {
    let ctx = s.ctx();
    if let Ok(v) = install::read_version(&ctx.layout, id) {
        return Ok(v);
    }
    let m = mojang::manifest(&ctx).await?.manifest;
    let e = m.versions.iter().find(|v| v.id == id).ok_or(err("unknown_version"))?;
    let bytes = launcher_meta::download::fetch_small(
        &ctx.client,
        &e.url,
        Some(&e.sha1),
        None,
        &ctx.layout.version_json(id),
        &ctx.options,
        &CancellationToken::new(),
    )
    .await?;
    serde_json::from_slice(&bytes).map_err(|_| err("bad_data"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaNeed {
    component: String,
    major: u32,
    /// ready · missing · unavailable · manual_ok · manual_newer · manual_older · manual_broken
    state: &'static str,
    offer_size: Option<u64>,
    offer_version: Option<String>,
    manual_major: Option<u32>,
}

/// Qué Java pide una versión y si ya está listo.
#[tauri::command]
pub async fn version_java(s: State<'_, AppState>, id: String) -> R<JavaNeed> {
    if !valid_id(&id) {
        return Err(err("unknown_version"));
    }
    let v = version_json(&s, &id).await?;
    let req = jrules::required(&v);
    let mut need = JavaNeed { component: req.component.clone(), major: req.major, state: "ready", offer_size: None, offer_version: None, manual_major: None };
    let (mode, path) = {
        let set = s.settings.lock().unwrap();
        (set.java_mode.clone(), set.java_path.clone())
    };
    if mode == JavaMode::Manual {
        let found = match path {
            Some(p) => probe(&p).await,
            None => None,
        };
        need.state = match found {
            None => "manual_broken",
            Some(p) => {
                need.manual_major = Some(p.major);
                match jrules::fit(p.major, req.major) {
                    JavaFit::Exact => "manual_ok",
                    JavaFit::Newer => "manual_newer",
                    JavaFit::Older => "manual_older",
                }
            }
        };
        return Ok(need);
    }
    let ctx = s.ctx();
    if java::installed(&ctx.layout, &ctx.platform, &req.component).is_some() {
        return Ok(need);
    }
    match java::offer(&ctx, &req.component).await {
        Ok(o) => {
            need.state = "missing";
            need.offer_size = Some(o.download_size);
            need.offer_version = Some(o.version_name);
        }
        Err(Error::NoJavaForPlatform) => need.state = "unavailable",
        Err(e) => {
            eprintln!("no se pudo consultar Java: {e}");
            need.state = "missing";
        }
    }
    Ok(need)
}

#[tauri::command]
pub async fn version_remove(s: State<'_, AppState>, id: String) -> R<()> {
    if s.busy(&format!("version:{id}")) {
        return Err(err("busy"));
    }
    s.games.free_version(&id)?;
    install::remove_version(&s.layout(), &id).await.map_err(Into::into)
}

// ---------- Tareas (descargas) ----------

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskEvent {
    id: u64,
    /// «version», «java», «loader» o «mod» (el destino de «mod» es la carpeta de la instancia).
    kind: &'static str,
    target: String,
    /// running · done · failed · cancelled
    state: &'static str,
    phase: &'static str,
    done_files: usize,
    total_files: usize,
    done_bytes: u64,
    total_bytes: u64,
    error: Option<&'static str>,
}

pub(crate) struct Emit {
    app: AppHandle,
    base: Mutex<TaskEvent>,
    last: Mutex<Instant>,
}

impl Emit {
    fn send(&self) {
        let ev = self.base.lock().unwrap().clone();
        let _ = self.app.emit("task", ev);
    }
}

impl Reporter for Emit {
    fn phase(&self, p: Phase) {
        self.base.lock().unwrap().phase = match p {
            Phase::Metadata => "metadata",
            Phase::Files => "files",
            Phase::Processing => "processing",
            Phase::Finishing => "finishing",
        };
        self.send();
    }
    fn progress(&self, p: Progress) {
        {
            let mut b = self.base.lock().unwrap();
            b.done_files = p.done_files;
            b.total_files = p.total_files;
            b.done_bytes = p.done_bytes;
            b.total_bytes = p.total_bytes;
        }
        // Como mucho unas 8 veces por segundo, para no saturar la interfaz.
        let mut last = self.last.lock().unwrap();
        if last.elapsed() >= Duration::from_millis(120) || p.done_files == p.total_files {
            *last = Instant::now();
            drop(last);
            self.send();
        }
    }
}

pub(crate) fn start_task<F, Fut>(app: AppHandle, s: &AppState, kind: &'static str, target: String, work: F) -> R<u64>
where
    F: FnOnce(launcher_meta::Ctx, std::sync::Arc<Emit>, CancellationToken) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = Result<(), Error>> + Send + 'static,
{
    let key = format!("{kind}:{target}");
    let id = s.next_task.fetch_add(1, Ordering::Relaxed) + 1;
    let cancel = CancellationToken::new();
    {
        let mut tasks = s.tasks.lock().unwrap();
        if tasks.values().any(|t| t.key == key) {
            return Err(err("busy"));
        }
        tasks.insert(id, Task { key, cancel: cancel.clone() });
    }
    let emit = std::sync::Arc::new(Emit {
        app: app.clone(),
        base: Mutex::new(TaskEvent {
            id,
            kind,
            target,
            state: "running",
            phase: "metadata",
            done_files: 0,
            total_files: 0,
            done_bytes: 0,
            total_bytes: 0,
            error: None,
        }),
        last: Mutex::new(Instant::now() - Duration::from_secs(1)),
    });
    emit.send();
    let ctx = s.ctx();
    tauri::async_runtime::spawn(async move {
        let result = work(ctx, emit.clone(), cancel).await;
        {
            let mut b = emit.base.lock().unwrap();
            match result {
                Ok(()) => b.state = "done",
                Err(Error::Cancelled) => b.state = "cancelled",
                Err(e) => {
                    eprintln!("tarea {id} falló: {e}");
                    b.state = "failed";
                    b.error = Some(e.code());
                }
            }
        }
        app.state::<AppState>().tasks.lock().unwrap().remove(&id);
        emit.send();
    });
    Ok(id)
}

/// Instala o repara una versión (revisa la huella de cada archivo y baja lo que falte).
#[tauri::command]
pub fn version_install(app: AppHandle, s: State<AppState>, id: String) -> R<u64> {
    if !valid_id(&id) {
        return Err(err("unknown_version"));
    }
    s.games.free_version(&id)?;
    let target = id.clone();
    start_task(app, &s, "version", target, move |ctx, emit, cancel| async move {
        install::install_version(&ctx, &id, emit.as_ref(), &cancel).await.map(|_| ())
    })
}

#[tauri::command]
pub fn java_install(app: AppHandle, s: State<AppState>, component: String) -> R<u64> {
    if !valid_id(&component) {
        return Err(err("no_java_for_platform"));
    }
    let target = component.clone();
    start_task(app, &s, "java", target, move |ctx, emit, cancel| async move {
        let bin = java::install_java(&ctx, &component, emit.as_ref(), &cancel).await?;
        // Comprobar que el Java instalado abre de verdad.
        match probe(&bin).await {
            Some(_) => Ok(()),
            None => Err(Error::BadData("el Java instalado no responde".into())),
        }
    })
}

#[tauri::command]
pub fn task_cancel(s: State<AppState>, id: u64) {
    if let Some(t) = s.tasks.lock().unwrap().get(&id) {
        t.cancel.cancel();
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformInfo {
    os: &'static str,
    arch: &'static str,
}

#[tauri::command]
pub fn platform_info(s: State<AppState>) -> PlatformInfo {
    PlatformInfo {
        os: match s.platform.os {
            Os::Windows => "windows",
            Os::Linux => "linux",
            Os::Macos => "macos",
        },
        arch: match s.platform.arch {
            Arch::X64 => "x64",
            Arch::X86 => "x86",
            Arch::Arm64 => "arm64",
            Arch::Other => "other",
        },
    }
}
