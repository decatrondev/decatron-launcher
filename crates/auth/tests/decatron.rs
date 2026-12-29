//! La cuenta de Decatron contra un bot falso local: entrar, renovar, salir y cada rechazo.

use axum::extract::{Form, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine;
use launcher_auth::browser::Page;
use launcher_auth::decatron::{Decatron, CLIENT_ID};
use serde_json::{json, Value};
use sha2::Digest;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio_util::sync::CancellationToken;

const BACK: &str = "https://launcher.example/auth/decatron";

#[derive(Default)]
struct Bot {
    challenge: Mutex<String>,
    revoked: Mutex<Vec<String>>,
    picture: Mutex<Value>,
}
type S = State<Arc<Bot>>;
type R = (StatusCode, Json<Value>);

async fn token(State(b): S, Form(q): Form<HashMap<String, String>>) -> R {
    assert_eq!(q["client_id"], CLIENT_ID);
    assert!(!q.contains_key("client_secret"));
    let good = match q["grant_type"].as_str() {
        "refresh_token" => q["refresh_token"] == "ref",
        _ => {
            let made = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sha2::Sha256::digest(&q["code_verifier"]));
            assert_eq!(q["redirect_uri"], BACK);
            q["code"] == "el-codigo" && made == *b.challenge.lock().unwrap()
        }
    };
    match good {
        true => (StatusCode::OK, Json(json!({"access_token":"acc","refresh_token":"ref2","expires_in":3600}))),
        false => (StatusCode::BAD_REQUEST, Json(json!({"error":"invalid_grant"}))),
    }
}

async fn userinfo(State(b): S, h: HeaderMap) -> R {
    if h["authorization"] != "Bearer acc" {
        return (StatusCode::UNAUTHORIZED, Json(Value::Null));
    }
    (StatusCode::OK, Json(json!({"sub":"7","login":"ana","display_name":"Ana","picture": *b.picture.lock().unwrap()})))
}

async fn revoke(State(b): S, Form(q): Form<HashMap<String, String>>) -> StatusCode {
    b.revoked.lock().unwrap().push(q["token"].clone());
    StatusCode::OK
}

async fn bot() -> (Decatron, Arc<Bot>) {
    let b = Arc::new(Bot::default());
    let app = Router::new()
        .route("/api/oauth/token", post(token))
        .route("/api/oauth/userinfo", get(userinfo))
        .route("/api/oauth/revoke", post(revoke))
        .with_state(b.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let site = format!("http://{}/", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    (Decatron::new("prueba", &site, BACK), b)
}

fn page() -> Page {
    Page { done_title: "Listo".into(), failed_title: "No".into(), body: "Vuelve".into() }
}

async fn visit(port: u16, path: String) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut c = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    c.write_all(format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n").as_bytes()).await.unwrap();
    let mut out = String::new();
    let _ = c.read_to_string(&mut out).await;
    out
}

fn query(url: &str) -> HashMap<String, String> {
    url::Url::parse(url).unwrap().query_pairs().into_owned().collect()
}

/// El puerto sale de `state`, como hace la página de la web.
fn port(state: &str) -> u16 {
    state.split_once('.').unwrap().0.parse().unwrap()
}

#[tokio::test]
async fn entra_y_ve_su_nombre() {
    let (d, b) = bot().await;
    *b.picture.lock().unwrap() = json!("https://static-cdn.jtvnw.net/a.png");
    let w = d.start(page()).await.unwrap();
    let q = query(&w.url);
    assert_eq!((q["scope"].as_str(), q["redirect_uri"].as_str(), q["code_challenge_method"].as_str()), ("read:profile action:series", BACK, "S256"));
    *b.challenge.lock().unwrap() = q["code_challenge"].clone();
    let state = q["state"].clone();
    let web = tokio::spawn(async move {
        let p = port(&state);
        assert!(visit(p, format!("/?code=ajeno&state={p}.otro")).await.starts_with("HTTP/1.1 404"));
        visit(p, format!("/?code=el-codigo&state={state}")).await
    });
    let t = d.wait(w, &CancellationToken::new()).await.ok().unwrap();
    let u = d.user(&t.access_token).await.unwrap();
    assert_eq!((u.id.as_str(), u.name.as_str(), u.avatar.as_deref()), ("7", "Ana", Some("https://static-cdn.jtvnw.net/a.png")));
    assert!(web.await.unwrap().contains("Listo"));
}

#[tokio::test]
async fn el_avatar_solo_se_acepta_de_sitios_conocidos() {
    let (d, b) = bot().await;
    for bad in [json!("https://otro.example/a.png"), json!("http://static-cdn.jtvnw.net/a.png"), json!("https://static-cdn.jtvnw.net.otro.example/a"), Value::Null] {
        *b.picture.lock().unwrap() = bad;
        assert_eq!(d.user("acc").await.unwrap().avatar, None);
    }
}

#[tokio::test]
async fn rechazar_cancelar_y_sesion_vencida() {
    let (d, _) = bot().await;
    let w = d.start(page()).await.unwrap();
    let state = query(&w.url)["state"].clone();
    tokio::spawn(async move { visit(port(&state), format!("/?error=access_denied&state={state}")).await });
    assert_eq!(d.wait(w, &CancellationToken::new()).await.err().unwrap().code(), "declined");

    let c = CancellationToken::new();
    c.cancel();
    let w = d.start(page()).await.unwrap();
    assert_eq!(d.wait(w, &c).await.err().unwrap().code(), "cancelled");

    assert_eq!(d.refresh("ref").await.ok().unwrap().refresh_token, "ref2");
    assert_eq!(d.refresh("vieja").await.err().unwrap().code(), "sign_in_again");
    assert_eq!(d.user("vencido").await.err().unwrap().code(), "sign_in_again");
}

#[tokio::test]
async fn salir_avisa_al_bot() {
    let (d, b) = bot().await;
    d.revoke("ref").await.unwrap();
    assert_eq!(*b.revoked.lock().unwrap(), ["ref"]);
}
