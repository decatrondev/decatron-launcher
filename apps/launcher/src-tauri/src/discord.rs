//! Presencia en Discord: se habla con el Discord abierto en el equipo (sin bot ni internet).
//! Si Discord no está abierto, se reintenta cada tanto; no es un error.

use serde::Serialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::watch;

const OP_HANDSHAKE: u32 = 0;
const OP_FRAME: u32 = 1;
const OP_CLOSE: u32 = 2;
const RETRY: Duration = Duration::from_secs(20);

pub trait Io: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Io for T {}

/// 4 bytes de operación + 4 de largo (little-endian) + JSON.
pub async fn write_frame(io: &mut (impl AsyncWrite + Unpin), op: u32, payload: &Value) -> std::io::Result<()> {
    let body = serde_json::to_vec(payload)?;
    let mut buf = Vec::with_capacity(8 + body.len());
    buf.extend_from_slice(&op.to_le_bytes());
    buf.extend_from_slice(&(body.len() as u32).to_le_bytes());
    buf.extend_from_slice(&body);
    io.write_all(&buf).await?;
    io.flush().await
}

pub async fn read_frame(io: &mut (impl AsyncRead + Unpin)) -> std::io::Result<(u32, Value)> {
    let mut head = [0u8; 8];
    io.read_exact(&mut head).await?;
    let op = u32::from_le_bytes(head[0..4].try_into().unwrap());
    let len = u32::from_le_bytes(head[4..8].try_into().unwrap()) as usize;
    if len > 64 * 1024 {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "mensaje demasiado grande"));
    }
    let mut body = vec![0u8; len];
    io.read_exact(&mut body).await?;
    let v = serde_json::from_slice(&body).unwrap_or(Value::Null);
    Ok((op, v))
}

/// Dónde puede estar el Discord local. En Linux también las versiones Flatpak y Snap.
pub fn candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    #[cfg(windows)]
    for i in 0..10 {
        out.push(PathBuf::from(format!(r"\\.\pipe\discord-ipc-{i}")));
    }
    #[cfg(unix)]
    {
        let base = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
            .iter()
            .find_map(std::env::var_os)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        for sub in ["", "app/com.discordapp.Discord", "snap.discord", ".flatpak/dev.vencord.Vesktop/xdg-run"] {
            for i in 0..10 {
                out.push(base.join(sub).join(format!("discord-ipc-{i}")));
            }
        }
    }
    out
}

async fn open(path: &PathBuf) -> std::io::Result<Box<dyn Io>> {
    #[cfg(windows)]
    {
        let c = tokio::net::windows::named_pipe::ClientOptions::new().open(path)?;
        Ok(Box::new(c))
    }
    #[cfg(unix)]
    {
        let c = tokio::net::UnixStream::connect(path).await?;
        Ok(Box::new(c))
    }
}

/// Abre la conexión y hace el saludo. Devuelve la conexión lista para mandar actividad.
pub async fn connect(app_id: &str, paths: &[PathBuf]) -> std::io::Result<Box<dyn Io>> {
    for p in paths {
        let Ok(mut io) = open(p).await else { continue };
        write_frame(&mut io, OP_HANDSHAKE, &json!({ "v": 1, "client_id": app_id })).await?;
        let (op, v) = tokio::time::timeout(Duration::from_secs(5), read_frame(&mut io)).await??;
        if op == OP_FRAME && v["evt"] == "READY" {
            return Ok(io);
        }
    }
    Err(std::io::Error::new(std::io::ErrorKind::NotFound, "Discord no está abierto"))
}

/// Textos de la actividad, ya traducidos por la interfaz.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityText {
    pub details: String,
    #[serde(default)]
    pub state: Option<String>,
    /// Desde cuándo (segundos desde 1970). Sin esto, desde que se abrió el launcher.
    #[serde(default)]
    pub start: Option<u64>,
    pub button_label: String,
}

pub fn activity_payload(a: &ActivityText, start: u64, button_url: &str, image_text: &str, nonce: u64) -> Value {
    let mut activity = json!({
        "details": a.details,
        "timestamps": { "start": a.start.unwrap_or(start) },
        "assets": { "large_image": "logo", "large_text": image_text },
        "buttons": [{ "label": a.button_label, "url": button_url }],
    });
    if let Some(s) = a.state.as_ref().filter(|s| !s.is_empty()) {
        activity["state"] = json!(s);
    }
    json!({
        "cmd": "SET_ACTIVITY",
        "args": { "pid": std::process::id(), "activity": activity },
        "nonce": nonce.to_string(),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Apagada en Ajustes.
    Off,
    /// Falta el número de la app de Discord en esta versión.
    Unconfigured,
    /// Esperando a que Discord esté abierto.
    Waiting,
    Connected,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Desired {
    enabled: bool,
    activity: Option<ActivityText>,
}

#[derive(Clone)]
pub struct Presence {
    tx: watch::Sender<Desired>,
    status: Arc<Mutex<Status>>,
}

impl Presence {
    pub fn start(app_id: String, button_url: String, image_text: String, enabled: bool, on_status: impl Fn(Status) + Send + Sync + 'static) -> Presence {
        let configured = !app_id.trim().is_empty();
        let (tx, mut rx) = watch::channel(Desired { enabled, activity: None });
        let status = Arc::new(Mutex::new(if !enabled { Status::Off } else if configured { Status::Waiting } else { Status::Unconfigured }));
        let st = status.clone();
        let set = move |s: Status| {
            let mut cur = st.lock().unwrap();
            if *cur != s {
                *cur = s;
                on_status(s);
            }
        };
        let start = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        tauri::async_runtime::spawn(async move {
            let mut conn: Option<Box<dyn Io>> = None;
            let mut nonce = 0u64;
            loop {
                let want = rx.borrow_and_update().clone();
                if !want.enabled || !configured {
                    if let Some(mut c) = conn.take() {
                        let _ = write_frame(&mut c, OP_CLOSE, &json!({})).await;
                    }
                    set(if !want.enabled { Status::Off } else { Status::Unconfigured });
                    if rx.changed().await.is_err() {
                        return;
                    }
                    continue;
                }
                let Some(activity) = want.activity else {
                    set(Status::Waiting);
                    if rx.changed().await.is_err() {
                        return;
                    }
                    continue;
                };
                if conn.is_none() {
                    match connect(&app_id, &candidates()).await {
                        Ok(c) => conn = Some(c),
                        Err(_) => {
                            set(Status::Waiting);
                            tokio::select! {
                                r = rx.changed() => if r.is_err() { return },
                                _ = tokio::time::sleep(RETRY) => {}
                            }
                            continue;
                        }
                    }
                }
                let c = conn.as_mut().unwrap();
                nonce += 1;
                let payload = activity_payload(&activity, start, &button_url, &image_text, nonce);
                let sent = async {
                    write_frame(c, OP_FRAME, &payload).await?;
                    tokio::time::timeout(Duration::from_secs(5), read_frame(c)).await?
                }
                .await;
                if sent.is_err() {
                    conn = None;
                    continue;
                }
                set(Status::Connected);
                // Esperar un cambio o que Discord se cierre (la lectura termina con error).
                let c = conn.as_mut().unwrap();
                tokio::select! {
                    r = rx.changed() => if r.is_err() { return },
                    _ = read_frame(c) => { conn = None; }
                }
            }
        });
        Presence { tx, status }
    }

    pub fn set_enabled(&self, on: bool) {
        self.tx.send_modify(|d| d.enabled = on);
    }

    pub fn set_activity(&self, a: ActivityText) {
        self.tx.send_if_modified(|d| {
            let changed = d.activity.as_ref() != Some(&a);
            d.activity = Some(a);
            changed
        });
    }

    pub fn status(&self) -> Status {
        *self.status.lock().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn frames_roundtrip() {
        let (mut a, mut b) = tokio::io::duplex(1024);
        write_frame(&mut a, OP_FRAME, &json!({"cmd": "X"})).await.unwrap();
        let (op, v) = read_frame(&mut b).await.unwrap();
        assert_eq!(op, OP_FRAME);
        assert_eq!(v["cmd"], "X");
    }

    #[test]
    fn payload_has_button_and_optional_state() {
        let a = ActivityText { details: "En el launcher".into(), state: None, start: None, button_label: "Descargar".into() };
        let p = activity_payload(&a, 100, "https://ejemplo", "Nombre", 7);
        assert_eq!(p["cmd"], "SET_ACTIVITY");
        assert_eq!(p["nonce"], "7");
        let act = &p["args"]["activity"];
        assert_eq!(act["details"], "En el launcher");
        assert!(act.get("state").is_none());
        assert_eq!(act["buttons"][0]["url"], "https://ejemplo");
        assert_eq!(act["timestamps"]["start"], 100);
        let c = ActivityText { start: Some(500), ..a.clone() };
        assert_eq!(activity_payload(&c, 100, "u", "n", 1)["args"]["activity"]["timestamps"]["start"], 500);
        let b = ActivityText { state: Some("1.21.4 · Fabric".into()), ..a };
        assert_eq!(activity_payload(&b, 1, "u", "n", 1)["args"]["activity"]["state"], "1.21.4 · Fabric");
    }

    /// Un Discord falso en un socket local: saludo, READY y recepción de la actividad.
    #[cfg(unix)]
    #[tokio::test]
    async fn talks_to_a_fake_discord() {
        let dir = tempfile::tempdir().unwrap();
        let sock = dir.path().join("discord-ipc-0");
        let listener = tokio::net::UnixListener::bind(&sock).unwrap();
        let server = tokio::spawn(async move {
            let (mut s, _) = listener.accept().await.unwrap();
            let (op, hello) = read_frame(&mut s).await.unwrap();
            assert_eq!(op, OP_HANDSHAKE);
            assert_eq!(hello["client_id"], "123");
            write_frame(&mut s, OP_FRAME, &json!({"cmd": "DISPATCH", "evt": "READY"})).await.unwrap();
            let (_, act) = read_frame(&mut s).await.unwrap();
            write_frame(&mut s, OP_FRAME, &json!({"cmd": "SET_ACTIVITY", "nonce": "1"})).await.unwrap();
            act
        });
        let missing = dir.path().join("discord-ipc-9");
        let mut c = connect("123", &[missing, sock]).await.unwrap();
        let a = ActivityText { details: "Hola".into(), state: None, start: None, button_label: "B".into() };
        write_frame(&mut c, OP_FRAME, &activity_payload(&a, 1, "https://x", "n", 1)).await.unwrap();
        read_frame(&mut c).await.unwrap();
        let got = server.await.unwrap();
        assert_eq!(got["args"]["activity"]["details"], "Hola");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn no_discord_is_not_found() {
        let dir = tempfile::tempdir().unwrap();
        let err = connect("1", &[dir.path().join("discord-ipc-0")]).await.err().unwrap();
        assert_eq!(err.kind(), std::io::ErrorKind::NotFound);
    }
}
