//! Las series contra un bot falso local, y la prueba de la cuenta de Minecraft contra un Mojang falso.

use axum::extract::Path;
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use launcher_auth::decatron::Decatron;
use launcher_auth::series::{due, read_code};
use launcher_auth::{Auth, Endpoints};
use serde_json::{json, Value};

/// La hora a la que se mira el reloj en las pruebas.
const NOON: &str = "2027-01-10T12:00:00Z";
const NUMBER: &str = "0123456789abcdef0123456789abcdef01234567";
type R = (StatusCode, Json<Value>);

fn no(status: u16, code: &str) -> R {
    (StatusCode::from_u16(status).unwrap(), Json(json!({"success": false, "error": code})))
}

fn gate(h: &HeaderMap) -> Option<R> {
    match h["authorization"].to_str().unwrap() {
        "Bearer acc" => None,
        "Bearer viejo" => Some(no(403, "insufficient_scope")),
        _ => Some(no(401, "")),
    }
}

fn host() -> Value {
    json!({"login": "canal", "displayName": "Canal", "platform": "twitch"})
}

fn card(code: &str, image: &str, me: Value) -> Value {
    json!({"code": code, "name": "Islas", "imageUrl": image, "status": "open", "maxPlayers": 20, "accepted": 3, "mcVersion": "26.1.2",
        "loader": "vanilla", "packTitle": null, "startsAt": "2026-12-30T20:00:00Z", "endsAt": null, "host": host(), "me": me})
}

fn detail(status: Value, can_play: bool) -> Value {
    json!({"success": true,
        "series": {"code": "abcdefghij", "name": "Islas", "description": "", "imageUrl": "https://otro.example/x.webp", "bannerUrl": "/api/public/series/assets/1/b.webp",
            "logoUrl": "/api/public/series/assets/1/l.webp", "backgroundUrl": "https://otro.example/f.webp", "accent": "#22c55e",
            "links": [{"kind": "twitch", "url": "https://www.twitch.tv/canal"}, {"kind": "web", "url": "file:///etc/passwd"}, {"kind": "web", "url": "http://sitio.net/"}],
            "events": [{"eventId": 7, "date": "2027-01-09", "title": "Episodio", "note": "", "startsAt": "2027-01-10T01:00:00Z", "endsAt": "2027-01-10T02:30:00Z", "weekly": true, "canceled": false, "moved": true},
                {"eventId": 8, "date": "2027-01-16", "title": "Otro", "startsAt": "2027-01-17T01:00:00Z", "canceled": true}],
            "news": [{"id": 4, "title": "Hoy", "body": "", "imageUrl": "/api/public/series/assets/1/n.webp", "pinned": true, "createdAt": "2026-12-31T20:00:00Z"},
                {"id": 3, "title": "Ayer", "body": "Texto", "imageUrl": "https://otro.example/n.webp", "pinned": false, "createdAt": "2026-12-30T20:00:00Z"}],
            "noticeMinutes": 30, "sponsors": [{"name": "Uno", "url": "https://uno.net/", "logo": "/api/public/series/assets/1/s.webp"}, {"name": "Dos", "url": "file:///etc/passwd", "logo": "https://otro.example/s.webp"}], "status": "open", "maxPlayers": 20,
            "accepted": 3, "mcVersion": "26.1.2", "loader": "vanilla", "packProjectId": null, "packVersionId": null, "packTitle": null, "packVersionName": null,
            "startsAt": null, "endsAt": null, "rules": "No romper", "question": "", "host": host(),
            "requirement": {"mode": "everyone", "minSubTier": 1, "minFollowDays": 0, "approval": "manual"}},
        "me": {"isOwner": false, "blocked": false, "status": status, "mcName": null, "mcUuid": null, "requestedAt": null, "canPlay": can_play, "hasAddress": true}})
}

/// `events`: la clave y en cuántos minutos empieza.
fn noticed(code: &str, minutes: u32, events: &[(&str, i64)]) -> Value {
    let at = |m: i64| (chrono::DateTime::parse_from_rfc3339(NOON).unwrap() + chrono::Duration::minutes(m)).to_rfc3339();
    json!({"code": code, "name": "Islas", "minutes": minutes, "events": events.iter().map(|(k, m)| json!({"key": k, "title": "Episodio", "startsAt": at(*m), "text": {"es": "Empieza en {minutes} min", "en": "Starts"}})).collect::<Vec<_>>()})
}

async fn list(h: HeaderMap) -> R {
    gate(&h).unwrap_or_else(|| {
        (StatusCode::OK, Json(json!({"success": true, "mine": [card("abcdefghij", "/api/public/series/assets/1/a.webp", json!("accepted"))],
            "open": [card("klmnopqrst", "/api/public/series/assets/../../x", Value::Null)]})))
    })
}

async fn one(h: HeaderMap, Path(code): Path<String>) -> R {
    gate(&h).unwrap_or_else(|| match code.as_str() {
        "abcdefghij" => (StatusCode::OK, Json(detail(json!("accepted"), true))),
        "modpack123" => {
            let mut v = detail(json!("accepted"), true);
            let pack = |id: u64, number: u32| json!({"id": id, "number": number, "name": "El mío", "mcVersion": "1.21.1", "loader": "neoforge", "loaderVersion": "21.1.1", "size": 7, "sha1": "ab", "blocking": 0});
            v["series"]["code"] = json!("modpack123");
            (v["series"]["packProjectId"], v["series"]["packVersionId"]) = (json!("own:7"), json!("own:7"));
            (v["series"]["ownPack"], v["series"]["ownDraft"]) = (pack(7, 2), pack(9, 3));
            (StatusCode::OK, Json(v))
        }
        "raro123456" => no(400, "algo_que_no_se_conoce"),
        _ => no(404, "not_found"),
    })
}

async fn play(h: HeaderMap, Path(code): Path<String>) -> R {
    gate(&h).unwrap_or_else(|| match code.as_str() {
        "abcdefghij" => (StatusCode::OK, Json(json!({"success": true, "serverAddress": "play.ejemplo.net", "renewSeconds": 180}))),
        "sindireccion" => no(400, "no_address"),
        _ => no(400, "cannot_play"),
    })
}

async fn join(h: HeaderMap, Path(_): Path<String>, Json(b): Json<Value>) -> R {
    gate(&h).unwrap_or_else(|| match b["acceptRules"] == json!(true) {
        true => {
            assert_eq!((&b["mcName"], &b["answer"]), (&json!("Ana_MC"), &json!("hola")));
            (StatusCode::OK, Json(detail(json!("pending"), false)))
        }
        false => no(400, "rules_required"),
    })
}

async fn mojang(Json(b): Json<Value>) -> R {
    assert_eq!((&b["selectedProfile"], &b["serverId"]), (&json!("abc"), &json!(NUMBER)));
    match b["accessToken"].as_str().unwrap() {
        "bueno" => (StatusCode::NO_CONTENT, Json(Value::Null)),
        "menor" => no(403, "InsufficientPrivilegesException"),
        "vetado" => no(403, "UserBannedException"),
        "roto" => no(500, ""),
        _ => no(403, "ForbiddenOperationException"),
    }
}

async fn start() -> String {
    let app = Router::new()
        .route("/api/launcher/series", get(list))
        .route("/api/launcher/series/minecraft-proof", post(|| async { Json(json!({"success": true, "serverId": NUMBER})) }))
        .route("/api/launcher/series/event-notices", get(|h: HeaderMap| async move { gate(&h).unwrap_or_else(|| (StatusCode::OK, Json(json!({"success": true, "series": [
            noticed("abcdefghij", 30, &[("a", 25), ("b", 31), ("c", -1)]), noticed("klmnopqrst", 60, &[("d", 10)]), noticed("../../mala", 60, &[("e", 10)])]})))) }))
        .route("/api/launcher/series/{code}", get(one))
        .route("/api/launcher/series/{code}/game-look", get(|h: HeaderMap, Path(code): Path<String>| async move { gate(&h).unwrap_or_else(|| (StatusCode::OK, Json(match code.as_str() {
            "abcdefghij" => json!({"success": true, "name": "Islas", "accent": "rojo", "logoUrl": "/api/public/series/assets/1/l.webp", "images": "/api/public/series/assets/1/", "design": {"v": 1}, "live": {"news": []}}),
            "sinaspecto" => json!({"success": true, "name": "Islas", "images": "/api/public/series/assets/1/"}),
            _ => json!({"success": true, "name": "Islas", "images": "https://otro.example/", "design": {"v": 1}}),
        }))) }))
        .route("/api/launcher/series/{code}/game-look/live", get(|h: HeaderMap, Path(code): Path<String>| async move { gate(&h).unwrap_or_else(|| (StatusCode::OK, Json(match code.as_str() {
            "abcdefghij" => json!({"success": true, "live": {"rules": [{"text": {"es": "Uno"}}]}}),
            _ => json!({"success": true}),
        }))) }))
        .route("/api/launcher/series/{code}/pack/{id}/file", get(|h: HeaderMap, Path((_, id)): Path<(String, u64)>| async move { match gate(&h) {
            Some(no) => no.into_response(),
            None if id == 7 => "modpack".into_response(),
            None => no(404, "not_found").into_response(),
        } }))
        .route("/api/launcher/series/{code}/pack/{id}/tested", post(|h: HeaderMap, Path((_, id)): Path<(String, u64)>| async move {
            gate(&h).unwrap_or_else(|| if id == 7 { (StatusCode::OK, Json(json!({"success": true}))) } else { no(404, "not_found") })
        }))
        .route("/api/launcher/series/{code}/join", post(join))
        .route("/api/launcher/series/{code}/play", post(play))
        .route("/api/launcher/series/{code}/stop", post(|h: HeaderMap| async move { gate(&h).unwrap_or_else(|| (StatusCode::OK, Json(json!({"success": true})))) }))
        .route("/api/launcher/series/{code}/leave", post(|| async { Json(json!({"success": true})) }))
        .route("/session/minecraft/join", post(mojang));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let site = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    site
}

#[test]
fn el_codigo_se_lee_solo_o_dentro_de_un_enlace() {
    for good in ["abcdefghij", "  ABCDEFGHIJ ", "https://ejemplo.net/serie/abcdefghij", "ejemplo.net/serie/abcdefghij/?a=b#c"] {
        assert_eq!(read_code(good).as_deref(), Some("abcdefghij"), "{good}");
    }
    for bad in ["", "abc", "abcdefghij klm", "../../se.creto", "abcdefghijklmnopqrst", "https://ejemplo.net/"] {
        assert_eq!(read_code(bad), None, "{bad}");
    }
}

#[tokio::test]
async fn lista_detalle_pedir_y_salir() {
    let site = start().await;
    let d = Decatron::new("prueba", &site, "https://x/");
    let l = d.series("acc").await.unwrap();
    assert_eq!(l.mine[0].me.as_deref(), Some("accepted"));
    assert_eq!(l.mine[0].image_url, Some(format!("{site}/api/public/series/assets/1/a.webp")));
    // Una imagen de otro sitio no se carga.
    assert_eq!(l.open[0].image_url, None);
    let one = d.series_get("acc", "https://ejemplo.net/abcdefghij").await.unwrap();
    assert_eq!(one.series.banner_url, Some(format!("{site}/api/public/series/assets/1/b.webp")));
    assert_eq!(one.series.logo_url, Some(format!("{site}/api/public/series/assets/1/l.webp")));
    assert_eq!(one.series.background_url, None, "solo imágenes de Decatron");
    assert_eq!(one.series.accent.as_deref(), Some("#22c55e"));
    let links: Vec<_> = one.series.links.iter().map(|l| l.url.as_str()).collect();
    assert_eq!(links, ["https://www.twitch.tv/canal"], "solo páginas https");
    let events: Vec<_> = one.series.events.iter().map(|e| (e.event_id, e.ends_at.is_some(), e.weekly, e.moved, e.canceled)).collect();
    assert_eq!(events, [(7, true, true, true, false), (8, false, false, false, true)]);
    let news: Vec<_> = one.series.news.iter().map(|n| (n.id, n.image_url.clone())).collect();
    assert_eq!(news, [(4, Some(format!("{site}/api/public/series/assets/1/n.webp"))), (3, None)]);
    let sponsors: Vec<_> = one.series.sponsors.iter().map(|s| (s.name.as_str(), s.url.as_str(), s.logo.is_some())).collect();
    assert_eq!(sponsors, [("Uno", "https://uno.net/", true), ("Dos", "", false)]);
    assert_eq!((one.series.image_url, one.me.can_play, one.me.has_address), (None, true, true));
    let g = d.series_game_look("acc", "abcdefghij").await.unwrap();
    assert_eq!((g.images, g.accent, g.design, g.live), (format!("{site}/api/public/series/assets/1/"), None, Some(json!({"v": 1})), Some(json!({"news": []}))));
    assert_eq!(d.series_game_look("acc", "sinaspecto").await.unwrap().design, None);
    assert_eq!(d.series_game_look("acc", "otrolugar1").await.unwrap_err().code(), "bad_data", "solo imágenes de Decatron");
    assert_eq!(d.series_game_live("acc", "abcdefghij").await.unwrap(), json!({"rules": [{"text": {"es": "Uno"}}]}));
    assert_eq!(d.series_game_live("acc", "otraserie1").await.unwrap_err().code(), "bad_data");
    // La dirección llega solo al jugar.
    let p = d.series_play("acc", "abcdefghij").await.unwrap();
    assert_eq!((p.server_address.as_str(), p.renew_seconds), ("play.ejemplo.net", 180));
    d.series_stop("acc", "abcdefghij").await.unwrap();
    for (code, why) in [("sindireccion", "no_address"), ("otraserie1", "cannot_play")] {
        assert!(matches!(d.series_play("acc", code).await, Err(launcher_auth::Error::Refused(w)) if w == why));
    }
    assert_eq!(d.series_proof("acc").await.unwrap(), NUMBER);
    let pending = d.series_join("acc", "abcdefghij", "Ana_MC", "hola", true).await.unwrap();
    assert_eq!((pending.me.status.as_deref(), pending.me.can_play), (Some("pending"), false));
    d.series_leave("acc", "abcdefghij").await.unwrap();
}

#[tokio::test]
async fn cada_rechazo_con_su_motivo() {
    let site = start().await;
    let d = Decatron::new("prueba", &site, "https://x/");
    assert_eq!(d.series("viejo").await.unwrap_err().code(), "new_permission");
    assert_eq!(d.series("vencido").await.unwrap_err().code(), "sign_in_again");
    assert_eq!(d.series_get("acc", "noexiste99").await.unwrap_err().code(), "not_found");
    assert_eq!(d.series_get("acc", "raro123456").await.unwrap_err().code(), "service");
    assert_eq!(d.series_get("acc", "../x").await.unwrap_err().code(), "bad_code");
    assert_eq!(d.series_join("acc", "abcdefghij", "Ana_MC", "hola", false).await.unwrap_err().code(), "rules_required");

    let a = Auth::new("prueba", Endpoints { sessions: site, ..Default::default() });
    a.prove("bueno", "abc", NUMBER).await.unwrap();
    for (token, code) in [("menor", "mc_no_multiplayer"), ("vetado", "mc_banned"), ("otro", "proof_failed"), ("roto", "service")] {
        assert_eq!(a.prove(token, "abc", NUMBER).await.unwrap_err().code(), code);
    }
}

#[tokio::test]
async fn modpack_propio() {
    let site = start().await;
    let d = Decatron::new("prueba", &site, "https://x/");
    assert_eq!(d.series_get("acc", "abcdefghij").await.unwrap().series.own_pack, None);
    let s = d.series_get("acc", "modpack123").await.unwrap().series;
    assert_eq!((s.pack_project_id.as_deref(), s.pack_version_id.as_deref()), (Some("series-modpack123"), Some("7")));
    let (mut pack, draft) = (s.own_pack.unwrap(), s.own_draft.unwrap());
    assert_eq!((draft.id, draft.number, draft.note.as_str(), draft.tested_at), (9, 3, "", None));

    let dir = tempfile::tempdir().unwrap();
    let to = dir.path().join("x.mrpack");
    d.series_pack("acc", "modpack123", &pack, &to).await.unwrap();
    assert_eq!(std::fs::read(&to).unwrap(), b"modpack");
    pack.size = 3;
    assert_eq!(d.series_pack("acc", "modpack123", &pack, &to).await.unwrap_err().code(), "bad_data", "pesa más de lo anunciado");
    pack.id = 8;
    assert_eq!(d.series_pack("acc", "modpack123", &pack, &to).await.unwrap_err().code(), "not_found");
    assert_eq!(d.series_pack("vencido", "modpack123", &pack, &to).await.unwrap_err().code(), "sign_in_again");
    d.series_tested("acc", "modpack123", 7).await.unwrap();
    assert_eq!(d.series_tested("acc", "modpack123", 8).await.unwrap_err().code(), "not_found");
}

#[tokio::test]
async fn avisa_de_cada_evento_una_vez_y_a_su_tiempo() {
    let d = Decatron::new("prueba", &start().await, "https://x/");
    assert_eq!(d.series_get("acc", "abcdefghij").await.unwrap().series.notice_minutes, Some(30));
    let all = d.series_notices("acc").await.unwrap();
    assert_eq!(all.iter().map(|s| s.code.as_str()).collect::<Vec<_>>(), ["abcdefghij", "klmnopqrst"], "un código raro no llega a la interfaz");
    let (now, mut told) = (chrono::DateTime::parse_from_rfc3339(NOON).unwrap().to_utc(), std::collections::HashSet::new());
    let ids = |told: &_, later: i64, muted: &[String]| due(&all, now + chrono::Duration::minutes(later), told, muted).into_iter().map(|r| r.id).collect::<Vec<_>>();
    // Ni el que ya empezó ni el que falta más de lo que eligió el streamer; primero el más cercano.
    assert_eq!(ids(&told, 0, &[]), ["klmnopqrst/d", "abcdefghij/a"]);
    assert_eq!(ids(&told, 0, &["klmnopqrst".into()]), ["abcdefghij/a"]);
    told.insert("abcdefghij/a".to_string());
    assert_eq!(ids(&told, 1, &[]), ["klmnopqrst/d", "abcdefghij/b"]);
    assert_eq!(ids(&told, 10, &[]), ["abcdefghij/b"], "al empezar ya no se avisa");
    assert_eq!(serde_json::to_value(&due(&all, now, &told, &[])[0]).unwrap(), json!({"id": "klmnopqrst/d", "code": "klmnopqrst", "series": "Islas",
        "title": "Episodio", "startsAt": "2027-01-10T12:10:00Z", "text": {"es": "Empieza en {minutes} min", "en": "Starts"}}));
}
