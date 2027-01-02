//! Abrir el juego (L7): comprueba la cuenta, los archivos y Java, arma el comando, guarda el registro
//! (sin datos de la sesión) y avisa cuándo se cierra. Se pueden jugar varias instancias a la vez, pero
//! no la misma dos veces.

use crate::commands::{err, CmdError, R};
use crate::javaprobe::probe;
use crate::series::Door;
use crate::settings::JavaMode;
use crate::state::AppState;
use launcher_core::args::{self, LaunchCommand, LaunchInput};
use launcher_core::gamelog;
use launcher_core::instance::{effective_memory, split_args, suggested_jvm, user_jvm};
use launcher_core::java::{self as jrules, JavaFit};
use launcher_core::model::VersionJson;
use launcher_core::rules::Features;
use launcher_instances::{self as inst, Instance};
use launcher_look::Start;
use launcher_meta::{install, java};
use serde::Serialize;
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

/// Tope del registro guardado, para que un juego que escribe sin parar no llene el disco.
const LOG_MAX: u64 = 20 * 1024 * 1024;
/// Cuánto del final del registro se muestra en pantalla.
const LOG_VIEW: u64 = 256 * 1024;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    /// Carpeta de la instancia.
    id: String,
    /// «starting», «look» (agregando lo que pide el aspecto de la serie) o «running».
    state: &'static str,
    /// Segundos desde 1970.
    started_at: u64,
    #[serde(skip)]
    version: String,
    #[serde(skip)]
    profile: String,
    #[serde(skip)]
    stop: CancellationToken,
}

#[derive(Default)]
pub struct Games(Mutex<BTreeMap<String, Game>>);

impl Games {
    pub fn any(&self) -> bool {
        !self.0.lock().unwrap().is_empty()
    }

    /// Error si esa instancia se está jugando.
    pub fn free(&self, id: &str) -> R<()> {
        if self.0.lock().unwrap().contains_key(id) {
            return Err(err("playing"));
        }
        Ok(())
    }

    /// Error si alguna instancia abierta usa esa versión de Minecraft o ese loader.
    pub fn free_version(&self, id: &str) -> R<()> {
        if self.0.lock().unwrap().values().any(|g| g.version == id || g.profile == id) {
            return Err(err("playing"));
        }
        Ok(())
    }

    fn list(&self) -> Vec<Game> {
        self.0.lock().unwrap().values().cloned().collect()
    }
}

/// Cómo terminó una partida.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ended {
    id: String,
    /// closed · stopped · crashed
    how: &'static str,
    code: Option<i32>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[tauri::command]
pub fn games_list(s: State<AppState>) -> Vec<Game> {
    s.games.list()
}

fn set_state(app: &AppHandle, id: &str, state: &'static str, profile: Option<String>) {
    if let Some(g) = app.state::<AppState>().games.0.lock().unwrap().get_mut(id) {
        g.state = state;
        if let Some(p) = profile {
            g.profile = p;
        }
    }
    announce(app);
}

fn announce(app: &AppHandle) {
    let _ = app.emit("games", app.state::<AppState>().games.list());
}

/// Cómo se abrió.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    /// La instancia es de una serie, pero se abrió sin entrar a su servidor: por qué.
    without_server: Option<&'static str>,
    /// La última vez se cerró al abrir: esta vez va sin el aspecto de la serie.
    without_look: bool,
}

/// Abre el juego. Responde cuando ya está abierto; el cierre llega con el evento «game-ended».
/// La instancia de una serie entra directo a su servidor, si la persona puede.
#[tauri::command]
pub async fn play(app: AppHandle, s: State<'_, AppState>, id: String) -> R<Opened> {
    let i = inst::load(&s.layout(), &id)?;
    let stop = CancellationToken::new();
    let game = Game {
        id: id.clone(),
        state: "starting",
        started_at: now(),
        version: i.config.version.clone(),
        profile: i.config.profile_id(),
        stop: stop.clone(),
    };
    {
        let mut games = s.games.0.lock().unwrap();
        if games.contains_key(&id) {
            return Err(err("playing"));
        }
        let (v, p) = (&game.version, &game.profile);
        let keys = [format!("instance:{id}"), format!("mod:{id}"), format!("import:{id}"), format!("version:{v}"), format!("loader:{p}")];
        if keys.iter().any(|k| s.busy(k)) {
            return Err(err("busy"));
        }
        games.insert(id.clone(), game);
    }
    announce(&app);
    let opened = tokio::select! {
        _ = stop.cancelled() => Err(err("cancelled")),
        r = open(&app, &s, &i) => r,
    };
    let (opened, without_server, renew, look) = match opened {
        Ok(o) => o,
        Err(e) => {
            // Pudo recibir el pase antes de fallar.
            if let Some(link) = &i.config.series {
                crate::series::give_back(&s, &link.code).await;
            }
            s.games.0.lock().unwrap().remove(&id);
            announce(&app);
            return Err(e);
        }
    };
    if let Some(g) = s.games.0.lock().unwrap().get_mut(&id) {
        g.state = "running";
        g.started_at = now();
    }
    announce(&app);
    let minimize = s.settings.lock().unwrap().minimize_on_play;
    if minimize {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.minimize();
        }
    }
    let without_look = look == Start::Skipped;
    let look = i.config.series.as_ref().map(|x| (x.code.clone(), look));
    let since = Instant::now();
    let draft = crate::series::draft_of(&i);
    let loaded = opened.loaded.clone();
    tauri::async_runtime::spawn(async move {
        let s = app.state::<AppState>();
        let keep = async {
            let pass = async {
                if let Some((code, every)) = &renew {
                    crate::series::keep(&s, code, *every).await;
                }
            };
            let live = async {
                if let Some((code, Start::With(_))) = &look {
                    crate::series::keep_look(&s, code).await;
                }
            };
            let test = async {
                if let Some((code, pack)) = &draft {
                    loaded.notified().await;
                    // Un modpack pesado sigue preparándose un rato, y algunos choques aparecen recién al dibujar el menú.
                    tokio::time::sleep(AFTER_LOADING).await;
                    crate::series::tested(&s, code, *pack).await;
                }
            };
            tokio::join!(pass, live, test);
            std::future::pending::<()>().await
        };
        let (how, code) = tokio::select! {
            end = opened.wait(&stop) => end,
            _ = keep => unreachable!(),
        };
        if let Some((code, look)) = &look {
            launcher_look::ended(&s.layout(), code, look, how == "crashed" && since.elapsed() < launcher_look::EARLY);
        }
        // Antes de darlo por cerrado: si se vuelve a abrir enseguida, no se borra el pase nuevo.
        if let Some((code, _)) = &renew {
            crate::series::give_back(&s, code).await;
        }
        s.games.0.lock().unwrap().remove(&id);
        announce(&app);
        let _ = app.emit("game-ended", Ended { id, how, code });
        // Vuelve cuando se cierra el último juego, o si este falló.
        if (minimize && !s.games.any()) || how == "crashed" {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }
    });
    Ok(Opened { without_server, without_look })
}

/// El pase de la serie que hay que renovar mientras se juega: su código y cada cuánto.
type Renew = Option<(String, Duration)>;

async fn open(app: &AppHandle, s: &AppState, i: &Instance) -> R<(Running, Option<&'static str>, Renew, Start)> {
    let l = s.layout();
    // Una actualización del modpack que quedó a medias y no se pudo deshacer: se intenta otra vez.
    launcher_import::update::recover_one(&l, &i.folder)?;
    let (door, bare) = match &i.config.series {
        Some(link) => crate::series::door(s, i, &link.code).await?,
        None => (Door::NotSeries, false),
    };
    let mut with_fabric = None;
    if bare && install::is_installed(&l, &i.config.version) {
        set_state(app, &i.folder, "look", None);
        with_fabric = crate::series::add_fabric(s, i).await;
        set_state(app, &i.folder, "starting", with_fabric.as_ref().map(|i| i.config.profile_id()));
    }
    let i = with_fabric.as_ref().unwrap_or(i);
    let mc = &i.config.version;
    let loader = i.config.loader.as_ref();
    // Primero lo del equipo (no necesita internet) y después la cuenta.
    if !install::is_installed(&l, mc) || loader.is_some_and(|x| !launcher_loaders::is_installed(&l, mc, x)) {
        return Err(err("files_missing"));
    }
    let v = match loader {
        Some(x) => launcher_loaders::read_merged(&l, mc, x)?,
        None => install::read_version(&l, mc)?,
    };
    let (l2, v2, p2) = (l.clone(), v.clone(), s.platform.clone());
    let ready = tauri::async_runtime::spawn_blocking(move || install::files_ready(&l2, &v2, &p2)).await.unwrap_or(false);
    if !ready {
        return Err(err("files_missing"));
    }
    let java = find_java(s, i, &v).await?;
    let account = s.accounts.for_play().await?;
    if let Door::Open { player: Some(p), .. } = &door {
        // El streamer aceptó a otra cuenta: el servidor no dejaría entrar a esta.
        if !p.replace('-', "").eq_ignore_ascii_case(&account.uuid.replace('-', "")) {
            return Err(err("series_account"));
        }
    }

    let game_dir = l.instance_game_dir(&i.folder);
    let (l2, v2, dir) = (l.clone(), v.clone(), game_dir.clone());
    let asset_mode = tauri::async_runtime::spawn_blocking(move || install::prepare_game_dir(&l2, &v2, &dir)).await.map_err(|_| err("internal"))??;
    // Por si cambió la versión de Minecraft: que el juego no saque los paquetes de recursos de otro formato.
    // Es una ayuda: si falla, el juego se abre igual.
    let (l2, folder, mc2, kind) = (l.clone(), i.folder.clone(), mc.clone(), loader.map(|x| x.kind));
    let _ = tauri::async_runtime::spawn_blocking(move || {
        launcher_mods::active::sync(launcher_mods::Target { layout: &l2, folder: &folder, mc: &mc2, loader: kind, kind: launcher_mods::Content::ResourcePack })
    })
    .await;
    let o = &i.config.options;
    let memory = effective_memory(o.memory, s.settings.lock().unwrap().memory);
    let extra = split_args(&o.jvm_args).map_err(|e| err(e.code()))?;
    let look = match &i.config.series {
        // Sin Decatron no se insiste: sigue el aspecto guardado.
        Some(link) => crate::series::look_start(s, i, &link.code, !matches!(door, Door::Closed("series_unreachable" | "series_no_decatron")), &extra).await,
        None => Start::Without,
    };
    let mut features = Features::none();
    if o.resolution.is_some() {
        features = features.with("has_custom_resolution");
    }
    let name = crate::brand::slug();
    let mut cmd = args::build(&LaunchInput {
        layout: &l,
        version: &v,
        platform: &s.platform,
        features: &features,
        java,
        game_dir,
        asset_mode,
        account: &account,
        launcher_name: &name,
        launcher_version: env!("CARGO_PKG_VERSION"),
        resolution: o.resolution.map(|r| (r.width, r.height)),
        server: match &door {
            Door::Open { address, .. } => Some(address),
            _ => None,
        },
        user_jvm: user_jvm(memory, &extra, &suggested_jvm(&v, &s.platform)),
    });
    if let Start::With(more) = &look {
        args::add(&mut cmd, &v.main_class, &more.jvm, &more.game);
    }
    // Lo que no se escribe en el registro que guarda y muestra el launcher.
    let mut hidden = vec![account.access_token.clone()];
    if let Door::Open { address, .. } = &door {
        hidden.extend(launcher_core::series::server(address).map(|(host, _)| host.to_string()));
    }
    let running = Running::start(&cmd, &l.instance_log(&i.folder), hidden).map_err(|e| {
        // Sin el comando: lleva datos de la sesión.
        eprintln!("no se pudo abrir el juego: {e}");
        err("launch_failed")
    })?;
    Ok(match (door, &i.config.series) {
        (Door::Closed(why), _) => (running, Some(why), None, look),
        (Door::Open { renew, .. }, Some(link)) => (running, None, Some((link.code.clone(), renew)), look),
        _ => (running, None, None, look),
    })
}

/// El Java con el que se abre: el de la instancia, el de Ajustes o el de Mojang que pide la versión.
async fn find_java(s: &AppState, i: &Instance, v: &VersionJson) -> R<PathBuf> {
    let req = jrules::required(v);
    let chosen = match &i.config.options.java_path {
        Some(p) => Some(p.clone()),
        None => {
            let set = s.settings.lock().unwrap();
            match set.java_mode {
                JavaMode::Manual => Some(set.java_path.clone().ok_or(err("java_broken"))?),
                JavaMode::Auto => None,
            }
        }
    };
    if let Some(p) = chosen {
        let found = probe(&p).await.ok_or(err("java_broken"))?;
        return match jrules::fit(found.major, req.major) {
            JavaFit::Older => Err(err("java_old")),
            _ => Ok(p),
        };
    }
    let l = s.layout();
    java::installed(&l, &s.platform, &req.component).ok_or(err("java_missing"))?;
    Ok(jrules::game_binary(&l.runtime_dir(&req.component), &s.platform))
}

/// El juego abierto.
struct Running {
    child: tokio::process::Child,
    readers: Vec<tokio::task::JoinHandle<()>>,
    /// Avisa cuando el juego terminó de cargar.
    loaded: Arc<Notify>,
}

struct Log {
    file: std::fs::File,
    written: u64,
    hidden: Vec<String>,
}

impl Log {
    fn line(&mut self, text: &str) {
        if self.written > LOG_MAX {
            return;
        }
        // Las versiones viejas escriben la sesión en su registro, y todas la dirección a la que entran: nunca se guardan.
        let clean = self.hidden.iter().filter(|h| !h.is_empty()).fold(text.to_string(), |t, h| t.replace(h.as_str(), "***"));
        self.written += clean.len() as u64 + 1;
        let _ = writeln!(self.file, "{clean}");
        if self.written > LOG_MAX {
            let _ = writeln!(self.file, "[…]");
        }
    }
}

impl Running {
    fn start(cmd: &LaunchCommand, log: &Path, hidden: Vec<String>) -> std::io::Result<Running> {
        let log = Arc::new(Mutex::new(Log { file: std::fs::File::create(log)?, written: 0, hidden }));
        let mut c = tokio::process::Command::new(&cmd.program);
        c.args(&cmd.args).current_dir(&cmd.cwd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        {
            // Sin abrir una ventana de consola.
            c.creation_flags(0x0800_0000);
        }
        let mut child = c.spawn()?;
        let mut readers = Vec::new();
        let loaded = Arc::new(Notify::new());
        if let Some(o) = child.stdout.take() {
            readers.push(tokio::spawn(copy(o, log.clone(), loaded.clone())));
        }
        if let Some(e) = child.stderr.take() {
            readers.push(tokio::spawn(copy(e, log, loaded.clone())));
        }
        Ok(Running { child, readers, loaded })
    }

    async fn wait(mut self, stop: &CancellationToken) -> (&'static str, Option<i32>) {
        let status = tokio::select! {
            r = self.child.wait() => r,
            _ = stop.cancelled() => {
                let _ = self.child.kill().await;
                return ("stopped", None);
            }
        };
        // Que se termine de escribir el registro (si otro proceso dejó la salida abierta, no se espera más).
        for r in self.readers {
            let _ = tokio::time::timeout(Duration::from_secs(3), r).await;
        }
        match status {
            Ok(st) if st.success() => ("closed", Some(0)),
            Ok(st) => ("crashed", st.code()),
            Err(_) => ("crashed", None),
        }
    }
}

/// Lo que Minecraft escribe al terminar de cargar, justo antes del menú (lo segundo, en un equipo sin audio).
const LOADED: [&str; 2] = ["Sound engine started", "Error starting SoundSystem"];
/// Cuánto tiene que seguir abierto después para dar por bueno un borrador.
const AFTER_LOADING: Duration = Duration::from_secs(30);

async fn copy(from: impl AsyncRead + Unpin, log: Arc<Mutex<Log>>, loaded: Arc<Notify>) {
    let clock = |ms: i64| chrono::DateTime::from_timestamp_millis(ms).map(|t| t.with_timezone(&chrono::Local).format("%H:%M:%S").to_string()).unwrap_or_default();
    let mut from = BufReader::new(from);
    let mut reader = gamelog::Reader::default();
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match from.read_until(b'\n', &mut buf).await {
            Ok(n) if n > 0 => {}
            _ => break,
        }
        let line = String::from_utf8_lossy(&buf);
        if let Some(text) = reader.push(line.trim_end_matches(['\r', '\n']), clock) {
            if LOADED.iter().any(|m| text.contains(m)) {
                loaded.notify_one();
            }
            log.lock().unwrap().line(&text);
        }
    }
    if let Some(text) = reader.finish() {
        log.lock().unwrap().line(&text);
    }
}

/// Cierra el juego (o cancela si todavía se estaba abriendo).
#[tauri::command]
pub fn game_stop(s: State<AppState>, id: String) {
    if let Some(g) = s.games.0.lock().unwrap().get(&id) {
        g.stop.cancel();
    }
}

/// El final del registro de la última partida. Vacío si todavía no se jugó.
#[tauri::command]
pub fn game_log(s: State<AppState>, id: String) -> R<String> {
    let l = s.layout();
    inst::load(&l, &id)?;
    tail(&l.instance_log(&id)).map_err(|_| CmdError { code: "disk" })
}

fn tail(path: &Path) -> std::io::Result<String> {
    let mut f = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(String::new()),
        Err(e) => return Err(e),
    };
    let len = f.metadata()?.len();
    let from = len.saturating_sub(LOG_VIEW);
    f.seek(SeekFrom::Start(from))?;
    let mut b = Vec::new();
    f.take(LOG_VIEW).read_to_end(&mut b)?;
    let text = String::from_utf8_lossy(&b).into_owned();
    // Si se cortó por la mitad de una línea, se empieza en la siguiente.
    Ok(match (from, text.find('\n')) {
        (1.., Some(n)) => text[n + 1..].to_string(),
        _ => text,
    })
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn sh(dir: &Path, script: &str) -> LaunchCommand {
        LaunchCommand { program: "/bin/sh".into(), args: vec!["-c".into(), script.into()], cwd: dir.into() }
    }

    async fn run(script: &str, stop: &CancellationToken) -> ((&'static str, Option<i32>), String) {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("game.log");
        let r = Running::start(&sh(dir.path(), script), &log, vec!["SECRETO".into(), "play.ejemplo.net".into()]).unwrap();
        let end = r.wait(stop).await;
        (end, tail(&log).unwrap())
    }

    #[tokio::test]
    async fn cierre_normal_y_registro_sin_la_sesion() {
        let (end, log) = run("echo Hola; echo 'Session ID is token:SECRETO:x' >&2; echo 'Connecting to play.ejemplo.net, 25565'", &CancellationToken::new()).await;
        assert_eq!(end, ("closed", Some(0)));
        assert!(log.contains("Hola") && log.contains("token:***:x") && !log.contains("SECRETO") && log.contains("Connecting to ***, 25565"));
    }

    #[tokio::test]
    async fn cierre_con_error() {
        let (end, log) = run("echo mal; exit 3", &CancellationToken::new()).await;
        assert_eq!(end, ("crashed", Some(3)));
        assert_eq!(log, "mal\n");
    }

    #[tokio::test]
    async fn detener() {
        let stop = CancellationToken::new();
        let s2 = stop.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(200)).await;
            s2.cancel();
        });
        assert_eq!(run("exec sleep 30", &stop).await.0, ("stopped", None));
    }

    #[test]
    fn la_misma_instancia_no_se_abre_dos_veces() {
        let g = Games::default();
        let one = Game { id: "a".into(), state: "running", started_at: 0, version: "1.21.4".into(), profile: "fabric-x".into(), stop: Default::default() };
        g.0.lock().unwrap().insert("a".into(), one);
        assert_eq!(g.free("a").unwrap_err().code, "playing");
        assert!(g.free("b").is_ok());
        assert!(g.free_version("1.21.4").is_err() && g.free_version("fabric-x").is_err() && g.free_version("1.20.1").is_ok());
    }
}
