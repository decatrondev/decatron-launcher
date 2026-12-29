//! El recorrido completo contra servicios falsos locales, y cada rechazo con su código.

use axum::extract::{Form, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use launcher_auth::{browser, Auth, Endpoints, Error, Profile, CLIENT_ID};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

const ID: &str = "0123456789abcdef0123456789abcdef";

#[derive(Default)]
struct Fake {
    polls: AtomicU32,
    /// Cuántas veces responde «todavía no».
    pending: u32,
    token_error: Option<&'static str>,
    code_error: Option<Value>,
    xerr: Option<u64>,
    mojang_403: bool,
    owned: Vec<&'static str>,
    profile: bool,
}
type S = State<Arc<Fake>>;
type R = (StatusCode, Json<Value>);

fn ok(v: Value) -> R {
    (StatusCode::OK, Json(v))
}
fn bad(code: u16, v: Value) -> R {
    (StatusCode::from_u16(code).unwrap(), Json(v))
}

async fn devicecode(State(f): S, Form(q): Form<HashMap<String, String>>) -> R {
    assert_eq!(q["client_id"], CLIENT_ID);
    assert_eq!(q["scope"], "XboxLive.signin offline_access");
    match &f.code_error {
        Some(e) => bad(401, e.clone()),
        None => ok(json!({"device_code":"dev","user_code":"ABCD","verification_uri":"https://x/link","expires_in":900,"interval":0})),
    }
}

async fn token(State(f): S, Form(q): Form<HashMap<String, String>>) -> R {
    if q["grant_type"] == "refresh_token" {
        return match q["refresh_token"].as_str() {
            "ref" => ok(json!({"access_token":"ms2","refresh_token":"ref2"})),
            _ => bad(400, json!({"error":"invalid_grant"})),
        };
    }
    if q["grant_type"] == "authorization_code" {
        assert_eq!(q["code"], "el-codigo");
        assert!(q["code_verifier"].len() >= 43 && q["redirect_uri"].starts_with("http://localhost:"));
        return ok(json!({"access_token":"ms","refresh_token":"ref"}));
    }
    assert_eq!(q["device_code"], "dev");
    if f.polls.fetch_add(1, Ordering::SeqCst) < f.pending {
        return bad(400, json!({"error":"authorization_pending"}));
    }
    match f.token_error {
        Some(e) => bad(400, json!({ "error": e })),
        None => ok(json!({"access_token":"ms","refresh_token":"ref"})),
    }
}

async fn xbox(Json(b): Json<Value>) -> R {
    assert_eq!(b["Properties"]["RpsTicket"], "d=ms");
    ok(json!({"Token":"xbl","DisplayClaims":{"xui":[{"uhs":"hash"}]}}))
}

async fn xsts(State(f): S, Json(b): Json<Value>) -> R {
    assert_eq!(b["Properties"]["UserTokens"][0], "xbl");
    assert_eq!(b["RelyingParty"], "rp://api.minecraftservices.com/");
    match f.xerr {
        Some(x) => bad(401, json!({ "XErr": x })),
        None => ok(json!({"Token":"xsts","DisplayClaims":{"xui":[{"uhs":"hash"}]}})),
    }
}

async fn login(State(f): S, Json(b): Json<Value>) -> R {
    assert_eq!(b["identityToken"], "XBL3.0 x=hash;xsts");
    if f.mojang_403 {
        return bad(403, json!({"errorMessage":"Invalid app registration"}));
    }
    ok(json!({"access_token":"mc","expires_in":86400}))
}

fn check_bearer(h: &HeaderMap) {
    assert_eq!(h["authorization"], "Bearer mc");
}

async fn license(State(f): S, h: HeaderMap) -> R {
    check_bearer(&h);
    ok(json!({"items": f.owned.iter().map(|n| json!({"name":n})).collect::<Vec<_>>()}))
}

async fn profile(State(f): S, h: HeaderMap) -> R {
    check_bearer(&h);
    match f.profile {
        true => ok(json!({"id":ID,"name":"Ana","skins":[{"state":"ACTIVE","url":"http://textures.minecraft.net/texture/ab12"}]})),
        false => bad(404, json!({"error":"NOT_FOUND"})),
    }
}

async fn start(f: Fake) -> Auth {
    let app = Router::new()
        .route("/devicecode", post(devicecode))
        .route("/token", post(token))
        .route("/user/authenticate", post(xbox))
        .route("/xsts/authorize", post(xsts))
        .route("/authentication/login_with_xbox", post(login))
        .route("/entitlements/license", get(license))
        .route("/minecraft/profile", get(profile))
        .with_state(Arc::new(f));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    Auth::new("prueba", Endpoints { microsoft: base.clone(), xbox: base.clone(), xsts: base.clone(), minecraft: base.clone(), sessions: base })
}

async fn all(a: &Auth) -> Result<Profile, Error> {
    let code = a.device_code().await?;
    let ms = a.wait_device(&code, &CancellationToken::new()).await?;
    a.session(ms).await.map(|s| s.profile)
}

fn good() -> Fake {
    Fake { owned: vec!["product_minecraft", "game_minecraft"], profile: true, ..Fake::default() }
}

async fn code_of(f: Fake) -> &'static str {
    all(&start(f).await).await.unwrap_err().code()
}

#[tokio::test]
async fn entra_esperando_a_la_persona() {
    let a = start(Fake { pending: 2, ..good() }).await;
    assert_eq!(all(&a).await.unwrap(), Profile { id: ID.into(), name: "Ana".into(), skin: Some("https://textures.minecraft.net/texture/ab12".into()) });
}

#[tokio::test]
async fn cada_rechazo_tiene_su_codigo() {
    assert_eq!(code_of(Fake { token_error: Some("authorization_declined"), ..good() }).await, "declined");
    assert_eq!(code_of(Fake { token_error: Some("expired_token"), ..good() }).await, "code_expired");
    let azure = json!({"error":"invalid_client","error_description":"AADSTS70002: x"});
    assert_eq!(code_of(Fake { code_error: Some(azure), ..good() }).await, "app_rejected_microsoft");
    assert_eq!(code_of(Fake { xerr: Some(2148916233), ..good() }).await, "xbox_no_account");
    assert_eq!(code_of(Fake { xerr: Some(2148916238), ..good() }).await, "xbox_child");
    assert_eq!(code_of(Fake { mojang_403: true, ..good() }).await, "app_rejected_mojang");
    assert_eq!(code_of(Fake { owned: vec!["game_minecraft_bedrock"], ..good() }).await, "no_game");
    assert_eq!(code_of(Fake { profile: false, ..good() }).await, "no_profile");
}

#[tokio::test]
async fn renovar_y_sesion_caducada() {
    let a = start(good()).await;
    assert_eq!(a.refresh("ref").await.ok().unwrap().refresh_token, "ref2");
    assert_eq!(a.refresh("vieja").await.err().unwrap().code(), "sign_in_again");
}

#[tokio::test]
async fn cancelar_deja_de_esperar() {
    let a = start(Fake { pending: u32::MAX, ..good() }).await;
    let code = a.device_code().await.ok().unwrap();
    let c = CancellationToken::new();
    c.cancel();
    assert_eq!(a.wait_device(&code, &c).await.err().unwrap().code(), "cancelled");
}

/// Pide una dirección al puerto local, como haría el navegador al volver de Microsoft.
async fn visit(port: u16, path: &str) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut c = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    c.write_all(format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n").as_bytes()).await.unwrap();
    let mut out = String::new();
    let _ = c.read_to_string(&mut out).await;
    out
}

#[tokio::test]
async fn entra_por_el_navegador() {
    let a = start(good()).await;
    let page = browser::Page { done_title: "Listo <b>".into(), failed_title: "No".into(), body: "Vuelve".into() };
    let w = browser::Waiting::start(&a, page).await.unwrap();
    let q: HashMap<String, String> = url::Url::parse(&w.url).unwrap().query_pairs().into_owned().collect();
    assert_eq!((q["prompt"].as_str(), q["code_challenge_method"].as_str()), ("select_account", "S256"));
    let port = url::Url::parse(&q["redirect_uri"]).unwrap().port().unwrap();
    let state = q["state"].clone();
    let web = tokio::spawn(async move {
        // Una conexión que el navegador abre y no usa no debe trabar a las demás.
        let _quieta = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        assert!(visit(port, "/favicon.ico").await.starts_with("HTTP/1.1 404"));
        // Un regreso que no pedimos se rechaza y se sigue esperando.
        assert!(visit(port, "/?code=ajeno&state=otro").await.starts_with("HTTP/1.1 404"));
        visit(port, &format!("/?code=el-codigo&state={state}")).await
    });
    let ms = w.wait(&a, &CancellationToken::new()).await.ok().unwrap();
    assert_eq!(a.session(ms).await.ok().unwrap().profile.name, "Ana");
    assert!(web.await.unwrap().contains("Listo &lt;b&gt;"));
}

#[tokio::test]
async fn rechazar_en_el_navegador() {
    let a = start(good()).await;
    let page = browser::Page { done_title: "Listo".into(), failed_title: "No".into(), body: "Vuelve".into() };
    let w = browser::Waiting::start(&a, page).await.unwrap();
    let q: HashMap<String, String> = url::Url::parse(&w.url).unwrap().query_pairs().into_owned().collect();
    let port = url::Url::parse(&q["redirect_uri"]).unwrap().port().unwrap();
    let state = q["state"].clone();
    tokio::spawn(async move { visit(port, &format!("/?error=access_denied&state={state}")).await });
    assert_eq!(w.wait(&a, &CancellationToken::new()).await.err().unwrap().code(), "declined");
}
