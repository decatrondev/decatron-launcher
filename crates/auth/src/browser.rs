//! Entrar por el navegador del sistema: la persona entra en la página de Microsoft y el navegador
//! vuelve a una dirección local (`http://localhost:<puerto libre>`) que solo escucha este equipo.
//! Con PKCE, el código que trae el navegador no sirve sin un dato que nunca sale del launcher.

use crate::{microsoft_error, parse, send, Auth, Error, MicrosoftTokens, CLIENT_ID, SCOPE};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use url::Url;

/// Cuánto se espera a que la persona termine en el navegador.
const LIMIT: Duration = Duration::from_secs(10 * 60);

/// Textos de la página que ve al volver (los traduce la interfaz).
pub struct Page {
    pub done_title: String,
    pub failed_title: String,
    pub body: String,
}

/// Lo que escucha en este equipo el regreso del navegador (sirve para Microsoft y para Decatron).
pub(crate) struct Local {
    listeners: Vec<TcpListener>,
    pub(crate) port: u16,
    /// Lo que tiene que traer el regreso para saber que es el que se pidió.
    pub(crate) state: String,
    pub(crate) verifier: String,
    page: Page,
}

pub struct Waiting {
    /// Dirección que hay que abrir en el navegador.
    pub url: String,
    local: Local,
    redirect: String,
}

fn random() -> String {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).expect("azar del sistema");
    URL_SAFE_NO_PAD.encode(b)
}

impl Local {
    pub(crate) async fn open(page: Page) -> Result<Local, Error> {
        let main = TcpListener::bind(("127.0.0.1", 0)).await?;
        let port = main.local_addr()?.port();
        let mut listeners = vec![main];
        // En algunos equipos «localhost» es primero la dirección IPv6.
        if let Ok(l) = TcpListener::bind(("::1", port)).await {
            listeners.push(l);
        }
        Ok(Local { listeners, port, state: random(), verifier: random(), page })
    }

    pub(crate) fn challenge(&self) -> String {
        URL_SAFE_NO_PAD.encode(Sha256::digest(&self.verifier))
    }

    /// Espera el regreso del navegador. Cada conexión se atiende aparte: los navegadores abren algunas
    /// que no usan.
    pub(crate) async fn code(&self) -> Result<String, Error> {
        let (tx, mut rx) = mpsc::channel(1);
        let state = Arc::new(self.state.clone());
        let pages = Arc::new((html(&self.page.done_title, &self.page.body), html(&self.page.failed_title, &self.page.body)));
        let mut jobs = tokio::task::JoinSet::new();
        loop {
            let conn = tokio::select! {
                r = accept(&self.listeners) => r,
                Some(answer) = rx.recv() => return answer,
            };
            let Ok(conn) = conn else {
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            };
            let (tx, state, pages) = (tx.clone(), state.clone(), pages.clone());
            jobs.spawn(async move {
                let _ = tokio::time::timeout(Duration::from_secs(10), attend(conn, &state, &pages, tx)).await;
            });
        }
    }
}

/// Espera a que termine `work`, a que la persona cancele o a que se acabe el tiempo.
pub(crate) async fn within_limit<T>(cancel: &CancellationToken, work: impl std::future::Future<Output = Result<T, Error>>) -> Result<T, Error> {
    tokio::select! {
        _ = cancel.cancelled() => Err(Error::Cancelled),
        r = tokio::time::timeout(LIMIT, work) => r.unwrap_or(Err(Error::CodeExpired)),
    }
}

impl Waiting {
    pub async fn start(auth: &Auth, page: Page) -> Result<Waiting, Error> {
        let local = Local::open(page).await?;
        let redirect = format!("http://localhost:{}", local.port);
        let mut url = Url::parse(&format!("{}/authorize", auth.at.microsoft)).map_err(|_| Error::BadData("microsoft"))?;
        url.query_pairs_mut().extend_pairs([
            ("client_id", CLIENT_ID),
            ("response_type", "code"),
            ("response_mode", "query"),
            ("redirect_uri", &redirect),
            ("scope", SCOPE),
            ("state", &local.state),
            ("code_challenge", &local.challenge()),
            ("code_challenge_method", "S256"),
            // Siempre pregunta con qué cuenta: si no, entra sola la última que usó el navegador.
            ("prompt", "select_account"),
        ]);
        Ok(Waiting { url: url.into(), local, redirect })
    }

    pub async fn wait(self, auth: &Auth, cancel: &CancellationToken) -> Result<MicrosoftTokens, Error> {
        let work = async {
            let code = self.local.code().await?;
            let form = [
                ("grant_type", "authorization_code"),
                ("client_id", CLIENT_ID),
                ("code", &code),
                ("redirect_uri", &self.redirect),
                ("code_verifier", &self.local.verifier),
            ];
            let (status, v) = send(auth.client.post(format!("{}/token", auth.at.microsoft)).form(&form)).await?;
            if !status.is_success() {
                return Err(microsoft_error(status, &v));
            }
            parse(v, "microsoft")
        };
        within_limit(cancel, work).await
    }
}

async fn accept(l: &[TcpListener]) -> std::io::Result<TcpStream> {
    match l {
        [a, b] => tokio::select! { r = a.accept() => r, r = b.accept() => r },
        _ => l[0].accept().await,
    }
    .map(|(c, _)| c)
}

async fn attend(mut c: TcpStream, state: &str, pages: &(String, String), tx: mpsc::Sender<Result<String, Error>>) {
    let mut buf = Vec::new();
    while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
        if buf.len() > 32 * 1024 || !matches!(c.read_buf(&mut buf).await, Ok(n) if n > 0) {
            return;
        }
    }
    let head = String::from_utf8_lossy(&buf);
    let answer = head.lines().next().and_then(|l| l.strip_prefix("GET ")).and_then(|l| l.split(' ').next()).and_then(|p| read_return(p, state));
    let (status, page) = match &answer {
        None => ("404 Not Found", ""),
        Some(Ok(_)) => ("200 OK", pages.0.as_str()),
        Some(Err(_)) => ("200 OK", pages.1.as_str()),
    };
    let reply = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
    let _ = c.write_all(reply.as_bytes()).await;
    let _ = c.shutdown().await;
    if let Some(a) = answer {
        let _ = tx.send(a).await;
    }
}

/// `None` si no es el regreso que se pidió (otra página o un `state` que no es el nuestro).
fn read_return(path: &str, state: &str) -> Option<Result<String, Error>> {
    let url = Url::parse("http://localhost").ok()?.join(path).ok()?;
    let q: HashMap<_, _> = url.query_pairs().collect();
    if url.path() != "/" || q.get("state").map(|s| s.as_ref()) != Some(state) {
        return None;
    }
    if let Some(e) = q.get("error") {
        return Some(Err(match e.as_ref() {
            "access_denied" => Error::Declined,
            _ => Error::BadData("browser"),
        }));
    }
    q.get("code").map(|c| Ok(c.to_string()))
}

fn html(title: &str, body: &str) -> String {
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let (t, b) = (esc(title), esc(body));
    format!(
        "<!doctype html><meta charset=utf-8><meta name=viewport content=\"width=device-width\"><title>{t}</title>\
         <style>:root{{color-scheme:light dark}}body{{font:1.125rem/1.6 system-ui,sans-serif;max-width:32rem;margin:20vh auto;padding:0 1.5rem;text-align:center}}</style>\
         <h1>{t}</h1><p>{b}</p>"
    )
}
