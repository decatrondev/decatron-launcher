//! Actualizaciones del launcher (L8). El trabajo pesado (manifiesto firmado, descarga verificada,
//! reemplazo, vigilante y vuelta atrás) es de `launcher-updater`; aquí va la política:
//!
//! - revisa al abrir (sin demorar la ventana) y cada 6 h, y baja la versión nueva en segundo plano;
//! - **nunca se instala sola**: la persona elige «Actualizar ahora» o «Después», y no se puede mientras
//!   haya un juego abierto o descargas en curso;
//! - solo se actualiza una instalación hecha por el instalador propio (la que tiene `install.json`);
//! - la versión nueva se abre a prueba bajo un vigilante (copia de la anterior): si no dibuja su
//!   ventana, vuelve sola la anterior y la fallida queda en pausa 24 h.

use crate::commands::{err, R};
use crate::state::AppState;
use launcher_release::{Notes, CHANNELS};
use launcher_updater::{apply, trial, Config, Install, Offer, UpdateError, Updater};
use serde::Serialize;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};

const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
const RETRY_AFTER_ERROR: Duration = Duration::from_secs(30 * 60);
/// Cuánto tiene la versión nueva para dibujar su ventana antes de volver a la anterior.
const TRIAL_LIMIT: Duration = Duration::from_secs(120);
const WATCH_FLAG: &str = "--update-watch";
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// El canal de quien no eligió ninguno. Mientras no haya versiones públicas, el de pruebas.
pub const DEFAULT_CHANNEL: &str = "estable";

/// Esta instancia es una versión recién instalada, abierta a prueba por el vigilante.
fn is_trial() -> bool {
    std::env::args().any(|a| a == trial::TRIAL_FLAG)
}

/// Ya avisó al vigilante que arrancó bien.
static HEALTHY: AtomicBool = AtomicBool::new(false);

/// Carpeta de datos de la app, la misma que `app_data_dir` de Tauri (el vigilante corre sin Tauri).
fn data_dir() -> Option<PathBuf> {
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    #[cfg(windows)]
    let base = env("APPDATA")?;
    #[cfg(not(windows))]
    let base = env("XDG_DATA_HOME").or_else(|| env("HOME").map(|h| h.join(".local/share")))?;
    Some(base.join(crate::brand::identifier()))
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Registro de actualizaciones (`<datos>/logs/updates.log`): lo único que deja el vigilante, que no
/// tiene ventana. Se corta a 256 KB.
fn log(msg: &str) {
    let Some(dir) = data_dir().map(|d| d.join("logs")) else { return };
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("updates.log");
    if std::fs::metadata(&path).map(|m| m.len() > 256 * 1024).unwrap_or(false) {
        let _ = std::fs::rename(&path, dir.join("updates.old.log"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{} {VERSION} {msg}", now());
    }
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    /// Esta copia no se actualiza sola (no la puso el instalador).
    Disabled,
    Idle,
    /// Hay una versión nueva que instala el sistema (Flatpak): solo se avisa.
    Available,
    Checking,
    Downloading,
    Ready,
    Applying,
}

struct Inner {
    stage: Stage,
    offer: Option<Offer>,
    staged: Option<PathBuf>,
    percent: u8,
    error: Option<&'static str>,
    checked_at: Option<u64>,
    /// Versión que no abrió y está en pausa.
    paused: Option<String>,
}

pub struct UpdateService {
    app: AppHandle,
    install: Option<Install>,
    /// Rama del Flatpak (`stable`, `beta`) si esta copia es un Flatpak: la actualiza el sistema.
    flatpak: Option<String>,
    inner: Mutex<Inner>,
}

/// Lo que ve la interfaz.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct UpdateView {
    stage: Stage,
    channel: String,
    current: &'static str,
    version: Option<String>,
    notes: Option<Notes>,
    /// La versión instalada ya no sirve: hay que actualizar.
    forced: bool,
    percent: u8,
    error: Option<&'static str>,
    /// La instala y actualiza el sistema (Flatpak): el launcher solo avisa.
    system: bool,
    /// Segundos desde 1970.
    checked_at: Option<u64>,
    paused: Option<String>,
}

fn error_code(e: &UpdateError) -> &'static str {
    match e {
        UpdateError::Network => "network",
        // El servidor sí contestó: no es falta de internet.
        UpdateError::Http(404) | UpdateError::NotPublished => "no_releases",
        UpdateError::Http(_) => "server",
        UpdateError::Untrusted(_) => "untrusted",
        UpdateError::BadDownload(_) => "bad_download",
        UpdateError::Io(_) => "disk",
        _ => "check_failed",
    }
}

/// Solo desarrollo y pruebas: otro servidor de descargas.
fn base_url() -> String {
    #[cfg(debug_assertions)]
    if let Ok(u) = std::env::var("LAUNCHER_UPDATE_URL") {
        return u;
    }
    crate::brand::downloads().trim_end_matches('/').to_string()
}

/// Solo desarrollo y pruebas: acorta las esperas.
fn dev_ms(var: &str, default: Duration) -> Duration {
    #[cfg(debug_assertions)]
    if let Some(ms) = std::env::var(var).ok().and_then(|v| v.parse::<u64>().ok()) {
        return Duration::from_millis(ms);
    }
    let _ = var;
    default
}

/// El canal elegido o, si no es válido, el de siempre.
fn pick_channel(saved: Option<&str>) -> &str {
    saved.filter(|c| CHANNELS.contains(c)).unwrap_or(DEFAULT_CHANNEL)
}

impl UpdateService {
    pub fn new(app: AppHandle) -> Arc<Self> {
        let install = std::env::current_exe().ok().and_then(|e| apply::detect_install(&e));
        let flatpak = flatpak_branch();
        let stage = if install.is_some() || flatpak.is_some() { Stage::Idle } else { Stage::Disabled };
        let paused = install.as_ref().and_then(trial::skipped);
        let inner = Inner { stage, offer: None, staged: None, percent: 0, error: None, checked_at: None, paused };
        Arc::new(UpdateService { app, install, flatpak, inner: Mutex::new(inner) })
    }

    fn channel(&self) -> String {
        // En Flatpak el canal es la rama que se instaló.
        if let Some(b) = &self.flatpak {
            return if b == "stable" { "estable" } else { "pruebas" }.into();
        }
        pick_channel(self.app.state::<AppState>().settings.lock().unwrap().update_channel.as_deref()).to_string()
    }

    fn updater(&self) -> Updater {
        let platform = launcher_updater::platform_name();
        let cfg = Config {
            base_url: base_url(),
            channel: self.channel(),
            platform: platform.into(),
            installed: VERSION.into(),
            user_agent: format!("{}/{VERSION} ({platform})", crate::brand::slug()),
        };
        // La llave es parte del programa y una prueba la comprueba.
        Updater::new(cfg, launcher_release::public_key().expect("llave pública de publicación"))
    }

    pub fn view(&self) -> UpdateView {
        let channel = self.channel();
        let i = self.inner.lock().unwrap();
        let o = i.offer.as_ref();
        UpdateView {
            stage: i.stage,
            channel,
            current: VERSION,
            version: o.map(|o| o.version.clone()),
            notes: o.map(|o| o.notes.clone()),
            forced: o.is_some_and(|o| o.forced),
            percent: i.percent,
            error: i.error,
            system: self.flatpak.is_some(),
            checked_at: i.checked_at,
            paused: i.paused.clone(),
        }
    }

    /// Cambia el estado y avisa a la interfaz («update»).
    fn set(&self, f: impl FnOnce(&mut Inner)) {
        f(&mut self.inner.lock().unwrap());
        let _ = self.app.emit("update", self.view());
    }

    /// Revisa el canal y, si hay versión nueva, la baja. Devuelve cuánto esperar hasta la próxima.
    async fn check_now(self: &Arc<Self>) -> Duration {
        {
            let mut i = self.inner.lock().unwrap();
            if !matches!(i.stage, Stage::Idle | Stage::Ready | Stage::Available) {
                return CHECK_EVERY;
            }
            i.stage = Stage::Checking;
            i.error = None;
        }
        self.set(|_| {});
        let error = self.check().await.err();
        self.set(|i| {
            i.checked_at = Some(now());
            i.error = error;
            if error.is_some() {
                // Lo que ya estaba bajado sigue sirviendo.
                i.stage = if i.staged.is_some() {
                    Stage::Ready
                } else if i.offer.is_some() && self.flatpak.is_some() {
                    Stage::Available
                } else {
                    Stage::Idle
                };
            }
        });
        if error.is_some() {
            RETRY_AFTER_ERROR
        } else {
            CHECK_EVERY
        }
    }

    async fn check(self: &Arc<Self>) -> Result<(), &'static str> {
        if self.flatpak.is_some() {
            return self.check_system().await;
        }
        let install = self.install.clone().ok_or("check_failed")?;
        let updater = self.updater();
        let offer = updater.check().await.map_err(|e| {
            log(&format!("revisión fallida: {e}"));
            error_code(&e)
        })?;
        let paused = trial::skipped(&install);
        let Some(offer) = offer.filter(|o| Some(&o.version) != paused.as_ref()) else {
            self.set(|i| {
                i.stage = Stage::Idle;
                i.offer = None;
                i.staged = None;
                i.paused = paused;
            });
            return Ok(());
        };
        log(&format!("versión {} disponible", offer.version));
        self.set(|i| {
            i.stage = Stage::Downloading;
            i.percent = 0;
            i.offer = Some(offer.clone());
            i.staged = None;
            i.paused = None;
        });
        let me = self.clone();
        let mut last = 0u8;
        let mut on = move |got: u64, total: u64| {
            let p = (got * 100).checked_div(total).map_or(0, |v| v.min(100) as u8);
            if p != last {
                last = p;
                me.set(|i| i.percent = p);
            }
        };
        let path = updater.download(&offer, &install.staging(), &mut on).await.map_err(|e| {
            log(&format!("descarga fallida: {e}"));
            error_code(&e)
        })?;
        log(&format!("versión {} descargada y verificada", offer.version));
        self.set(|i| {
            i.stage = Stage::Ready;
            i.staged = Some(path);
        });
        Ok(())
    }

    /// Flatpak: solo se mira si hay una versión más nueva, para avisar.
    async fn check_system(self: &Arc<Self>) -> Result<(), &'static str> {
        let newest = self.updater().newest().await.map_err(|e| {
            log(&format!("revisión fallida: {e}"));
            error_code(&e)
        })?;
        let offer = newest.map(|m| Offer {
            forced: m.requires_update(VERSION),
            version: m.version,
            min_version: m.min_version,
            notes: m.notes,
            app: launcher_release::Artifact { url: String::new(), sha256: String::new(), size: 0 },
        });
        self.set(|i| {
            i.stage = if offer.is_some() { Stage::Available } else { Stage::Idle };
            i.offer = offer;
        });
        Ok(())
    }

    /// La interfaz ya se dibujó. Si esta versión está a prueba, se avisa al vigilante: queda puesta.
    fn window_ready(&self) {
        if !is_trial() || HEALTHY.load(Ordering::SeqCst) {
            return;
        }
        let Some(install) = self.install.as_ref() else { return };
        match trial::mark_healthy(install, VERSION) {
            Ok(()) => {
                HEALTHY.store(true, Ordering::SeqCst);
                log("la versión nueva dibujó su ventana");
            }
            Err(e) => log(&format!("no se pudo avisar al vigilante: {e}")),
        }
    }

    /// Instala la versión lista y reinicia.
    async fn apply_now(self: &Arc<Self>) -> R<()> {
        let s = self.app.state::<AppState>();
        if s.games.any() {
            return Err(err("playing"));
        }
        if s.any_task() {
            return Err(err("busy"));
        }
        let install = self.install.clone().ok_or(err("internal"))?;
        let (offer, staged) = {
            let mut i = self.inner.lock().unwrap();
            match (i.stage, i.offer.clone(), i.staged.clone()) {
                (Stage::Ready, Some(o), Some(p)) => {
                    i.stage = Stage::Applying;
                    i.error = None;
                    (o, p)
                }
                _ => return Err(err("busy")),
            }
        };
        self.set(|_| {});
        let (inst, art, version) = (install.clone(), offer.app.clone(), offer.version.clone());
        let done = tauri::async_runtime::spawn_blocking(move || {
            // Se vuelve a comprobar lo bajado justo antes de instalarlo.
            launcher_updater::verify_file(&staged, &art)?;
            apply::apply(&inst, &staged, &version)
        })
        .await
        .unwrap_or_else(|e| Err(UpdateError::Swap(e.to_string())));
        if let Err(e) = done {
            log(&format!("no se pudo instalar la versión {}: {e}", offer.version));
            // Se descarta lo bajado: la próxima revisión lo baja de nuevo.
            self.set(|i| {
                i.stage = Stage::Idle;
                i.staged = None;
                i.error = Some("apply_failed");
            });
            return Ok(());
        }
        log(&format!("versión {} instalada; reiniciando", offer.version));
        restart_into(&self.app, &install, &offer.version);
        Ok(())
    }

    pub async fn run(self: Arc<Self>) {
        if self.flatpak.is_some() {
            tokio::time::sleep(dev_ms("LAUNCHER_UPDATE_FIRST_MS", Duration::from_secs(5))).await;
            loop {
                let wait = self.check_now().await;
                tokio::time::sleep(wait).await;
            }
        }
        let Some(install) = self.install.clone() else { return };
        // Lo que dejó una actualización se limpia antes de revisar (después se borraría lo recién bajado)
        // y solo cuando la versión nueva ya demostró andar: el vigilante usa esos archivos.
        while is_trial() && !HEALTHY.load(Ordering::SeqCst) {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        tokio::time::sleep(dev_ms("LAUNCHER_UPDATE_FIRST_MS", Duration::from_secs(5))).await;
        if install.old().exists() || install.failed().exists() {
            apply::cleanup_after_update(&install);
        }
        loop {
            let wait = self.check_now().await;
            tokio::time::sleep(wait).await;
        }
    }
}

/// La rama si esta copia corre dentro de un Flatpak (lo dice `/.flatpak-info`).
fn flatpak_branch() -> Option<String> {
    let info = std::fs::read_to_string("/.flatpak-info").ok()?;
    Some(flatpak_branch_from(&info))
}

fn flatpak_branch_from(info: &str) -> String {
    let mut section = "";
    for line in info.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line;
        } else if let Some(v) = line.strip_prefix("branch=") {
            if section == "[Instance]" || section == "[Application]" {
                return v.trim().to_string();
            }
        }
    }
    String::new()
}

/// Abre un programa aparte de esta app (sigue vivo aunque esta se cierre).
fn spawn_detached(exe: &Path, args: &[&str], dir: &Path) -> std::io::Result<std::process::Child> {
    let mut cmd = std::process::Command::new(exe);
    cmd.args(args).current_dir(dir);
    cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0000_0008 | 0x0000_0200); // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP
    }
    cmd.spawn()
}

/// Deja al vigilante a cargo de abrir la versión nueva a prueba y cierra esta. Si no se puede
/// preparar el vigilante, abre la nueva directo: mejor actualizada sin red de seguridad que sin
/// abrir nada.
fn restart_into(app: &AppHandle, install: &Install, version: &str) {
    let pid = std::process::id().to_string();
    let exe = install.exe.to_string_lossy().to_string();
    let watched = trial::prepare_watch(install).map_err(|e| e.to_string()).and_then(|w| {
        spawn_detached(&w, &[WATCH_FLAG, "--install-exe", &exe, "--after-pid", &pid, "--version", version], &install.dir)
            .map_err(|e| e.to_string())
    });
    if let Err(e) = watched {
        log(&format!("no se pudo abrir el vigilante ({e}): se abre la versión nueva sin él"));
        if let Err(e) = spawn_detached(&install.exe, &["--after-pid", &pid], &install.dir) {
            log(&format!("no se pudo abrir la versión nueva: {e}"));
        }
    }
    app.exit(0);
}

/// `--update-watch`: este proceso es el vigilante (copia de la versión anterior). Abre la nueva a
/// prueba y, si no arranca, vuelve a la anterior y la abre. Nunca vuelve a `main` si fue llamado así.
pub fn run_watch_if_asked() {
    let args: Vec<String> = std::env::args().collect();
    if !args.iter().any(|a| a == WATCH_FLAG) {
        return;
    }
    let get = |k: &str| args.windows(2).find(|w| w[0] == k).map(|w| w[1].clone());
    match (get("--install-exe"), get("--version")) {
        (Some(exe), Some(version)) => watch(Path::new(&exe), &version, get("--after-pid").and_then(|p| p.parse().ok())),
        _ => log("vigilante sin --install-exe o --version"),
    }
    std::process::exit(0);
}

fn watch(exe: &Path, version: &str, after_pid: Option<u32>) {
    if let Some(pid) = after_pid {
        apply::wait_for_exit(pid, Duration::from_secs(20));
    }
    let Some(install) = apply::detect_install(exe) else {
        log(&format!("vigilante: {} no es una instalación propia", exe.display()));
        return;
    };
    let _ = std::fs::remove_file(trial::healthy_path(&install));
    let limit = dev_ms("LAUNCHER_UPDATE_TRIAL_MS", TRIAL_LIMIT);
    log(&format!("vigilante: abriendo la versión {version} a prueba"));
    let outcome = match spawn_detached(&install.exe, &[trial::TRIAL_FLAG], &install.dir) {
        Ok(mut child) => {
            let o = trial::supervise(&mut child, &install, version, limit);
            if o != trial::Outcome::Healthy {
                let _ = child.kill();
                let _ = child.wait();
            }
            o
        }
        Err(e) => {
            log(&format!("vigilante: no se pudo abrir la versión nueva: {e}"));
            trial::Outcome::Exited
        }
    };
    if outcome == trial::Outcome::Healthy {
        log(&format!("vigilante: la versión nueva {version} arrancó bien"));
        return;
    }
    log(&format!("vigilante: la versión {version} no arrancó ({outcome:?}); vuelta atrás"));
    match trial::rollback(&install, VERSION, version) {
        Ok(()) => log("vigilante: vuelta atrás hecha; abriendo la versión anterior"),
        Err(e) => log(&format!("vigilante: la vuelta atrás falló: {e}")),
    }
    if let Err(e) = spawn_detached(&install.exe, &[], &install.dir) {
        log(&format!("vigilante: no se pudo abrir la versión anterior: {e}"));
    }
}

/// Si esta instancia la lanzó el actualizador, espera a que la anterior termine.
pub fn wait_for_previous_instance() {
    let mut args = std::env::args();
    while let Some(a) = args.next() {
        if a == "--after-pid" {
            if let Some(pid) = args.next().and_then(|p| p.parse::<u32>().ok()) {
                apply::wait_for_exit(pid, Duration::from_secs(20));
            }
        }
    }
}

#[tauri::command]
pub fn update_status(u: State<Arc<UpdateService>>) -> UpdateView {
    u.view()
}

/// «Buscar actualizaciones».
#[tauri::command]
pub async fn update_check(u: State<'_, Arc<UpdateService>>) -> R<UpdateView> {
    u.check_now().await;
    Ok(u.view())
}

#[tauri::command]
pub async fn update_apply(u: State<'_, Arc<UpdateService>>) -> R<UpdateView> {
    u.apply_now().await?;
    Ok(u.view())
}

/// Cambia de canal: lo bajado del otro se descarta y se busca al momento. Elegir el que ya está no hace nada.
#[tauri::command]
pub fn update_set_channel(u: State<Arc<UpdateService>>, s: State<AppState>, channel: String) -> R<UpdateView> {
    // En Flatpak el canal es la rama instalada: se cambia desde el sistema.
    if !CHANNELS.contains(&channel.as_str()) || u.flatpak.is_some() {
        return Err(err("internal"));
    }
    if channel == pick_channel(s.settings.lock().unwrap().update_channel.as_deref()) {
        return Ok(u.view());
    }
    if matches!(u.view().stage, Stage::Checking | Stage::Downloading | Stage::Applying) {
        return Err(err("busy"));
    }
    s.settings.lock().unwrap().update_channel = Some(channel);
    crate::commands::save(&s)?;
    u.set(|i| {
        if i.stage == Stage::Ready {
            i.stage = Stage::Idle;
        }
        i.offer = None;
        i.staged = None;
        i.error = None;
        i.paused = None;
        i.checked_at = None;
    });
    let me = u.inner().clone();
    tauri::async_runtime::spawn(async move { me.check_now().await });
    Ok(u.view())
}

/// La interfaz ya se dibujó.
#[tauri::command]
pub fn app_ready(u: State<Arc<UpdateService>>) {
    u.window_ready();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rama_del_flatpak() {
        let info = "[Application]\nname=net.decatron.launcher\n\n[Instance]\nbranch=beta\narch=x86_64\n";
        assert_eq!(flatpak_branch_from(info), "beta");
        assert_eq!(flatpak_branch_from("[Instance]\nbranch=stable\n"), "stable");
        assert_eq!(flatpak_branch_from(""), "");
    }

    #[test]
    fn canal() {
        assert_eq!(pick_channel(None), DEFAULT_CHANNEL);
        assert_eq!(pick_channel(Some("estable")), "estable");
        assert_eq!(pick_channel(Some("otro")), DEFAULT_CHANNEL);
    }

    #[test]
    fn la_direccion_de_descargas_es_https() {
        assert!(crate::brand::downloads().starts_with("https://"));
    }

    #[test]
    fn el_vigilante_usa_la_misma_carpeta_de_datos() {
        assert_eq!(crate::brand::identifier(), "net.decatron.launcher");
    }
}
