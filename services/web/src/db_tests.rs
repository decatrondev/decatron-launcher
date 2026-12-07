//! Pruebas de punta a punta del panel contra la base de PRUEBAS (`launcher_web_test`), nunca prod.
//!
//! Se corren aparte: `cargo test -- --ignored` con `TEST_DATABASE_URL` en el `.env`.
//! Si falta la variable, fallan: una prueba omitida en silencio no cuenta como verde.
//! Todos los correos usan el dominio `prueba.invalid` y se borran al terminar.

use crate::{app, auth::Role, state::AppState, users};
use axum::{
    body::Body,
    http::{Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::PgPool;
use std::path::PathBuf;
use tower::ServiceExt;

const SECRET: &str = "clave-de-firma-solo-para-pruebas-0123456789";
const NEW_PASSWORD: &str = "una frase larga de prueba";

struct Ctx {
    app: Router,
    db: PgPool,
    docs: PathBuf,
    tag: String,
}

impl Ctx {
    async fn new() -> Self {
        let _ = dotenvy::dotenv();
        let url = std::env::var("TEST_DATABASE_URL")
            .expect("falta TEST_DATABASE_URL: estas pruebas no se omiten en silencio");
        assert!(
            url.contains("_test"),
            "TEST_DATABASE_URL debe apuntar a una base de pruebas (*_test), nunca a prod"
        );
        let db = crate::state::connect_to(&url).await.expect("conectar a la base de pruebas");

        let tag = uuid::Uuid::new_v4().simple().to_string();
        let docs = std::env::temp_dir().join(format!("launcher-docs-{tag}"));
        std::fs::create_dir_all(docs.join("plans/launcher")).unwrap();
        std::fs::create_dir_all(docs.join("negocio")).unwrap();
        std::fs::write(docs.join("REGLAS.md"), "# Reglas\n\nLa decisión se anota el mismo día.").unwrap();
        std::fs::write(docs.join("plans/launcher/PLAN.md"), "# Plan\n\nInstancias tipo MultiMC.").unwrap();
        std::fs::write(docs.join("negocio/_meta.json"), r#"{ "role": "SUPERADMIN" }"#).unwrap();
        std::fs::write(docs.join("negocio/PRECIOS.md"), "# Precios\n\nSecreto.").unwrap();

        let state = AppState::new(db.clone(), SECRET.into(), docs.clone()).unwrap();
        Self { app: app(state), db, docs, tag }
    }

    fn email(&self, who: &str) -> String {
        format!("{who}-{}@prueba.invalid", self.tag)
    }

    async fn call(&self, method: &str, path: &str, token: Option<&str>, body: Option<Value>) -> (StatusCode, Value) {
        self.call_from(method, path, token, body, "203.0.113.1").await
    }

    async fn call_from(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<Value>,
        ip: &str,
    ) -> (StatusCode, Value) {
        let mut req = Request::builder().method(method).uri(path).header("x-real-ip", ip);
        if let Some(t) = token {
            req = req.header("authorization", format!("Bearer {t}"));
        }
        let req = match body {
            Some(b) => req
                .header("content-type", "application/json")
                .body(Body::from(b.to_string())),
            None => req.body(Body::empty()),
        }
        .unwrap();
        let res = self.app.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (status, value)
    }

    async fn login(&self, email: &str, password: &str) -> (StatusCode, Value) {
        self.call("POST", "/api/auth/login", None, Some(json!({ "email": email, "password": password })))
            .await
    }

    /// Usuario listo para usar: creado con clave temporal y con la clave ya cambiada. Devuelve su token.
    async fn ready_user(&self, who: &str, role: Role) -> String {
        let email = self.email(who);
        let (_, temp) = users::insert_user(&self.db, &email, role).await.unwrap();
        let (_, s) = self.login(&email, &temp).await;
        let token = s["token"].as_str().unwrap().to_string();
        let (st, s) = self
            .call("POST", "/api/auth/password", Some(&token), Some(json!({ "current": temp, "new": NEW_PASSWORD })))
            .await;
        assert_eq!(st, StatusCode::OK);
        s["token"].as_str().unwrap().to_string()
    }

    async fn cleanup(self) {
        sqlx::query("DELETE FROM admin_users WHERE email LIKE $1")
            .bind(format!("%-{}@prueba.invalid", self.tag))
            .execute(&self.db)
            .await
            .unwrap();
        let _ = std::fs::remove_dir_all(&self.docs);
    }
}

fn files(tree: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for n in tree.as_array().unwrap() {
        if n["kind"] == "file" {
            out.push(n["path"].as_str().unwrap().to_string());
        } else {
            out.extend(files(&n["children"]));
        }
    }
    out
}

#[tokio::test]
#[ignore = "base de pruebas: cargo test -- --ignored"]
async fn primer_ingreso_obliga_a_cambiar_la_clave_y_corta_la_sesion_vieja() {
    let c = Ctx::new().await;
    let email = c.email("ana");
    let (_, temp) = users::insert_user(&c.db, &email, Role::Viewer).await.unwrap();

    let (st, s) = c.login(&format!("  {}  ", email.to_uppercase()), &temp).await;
    assert_eq!(st, StatusCode::OK, "el correo se normaliza");
    assert_eq!(s["user"]["mustChangePassword"], true);
    let temp_token = s["token"].as_str().unwrap().to_string();

    let (st, e) = c.call("GET", "/api/docs", Some(&temp_token), None).await;
    assert_eq!((st, e["error"].as_str()), (StatusCode::FORBIDDEN, Some("password_change_required")));

    let (st, e) = c
        .call("POST", "/api/auth/password", Some(&temp_token), Some(json!({ "current": temp, "new": "corta" })))
        .await;
    assert_eq!((st, e["error"].as_str()), (StatusCode::BAD_REQUEST, Some("password_too_short")));
    let (st, e) = c
        .call("POST", "/api/auth/password", Some(&temp_token), Some(json!({ "current": "mal", "new": NEW_PASSWORD })))
        .await;
    assert_eq!((st, e["error"].as_str()), (StatusCode::BAD_REQUEST, Some("wrong_password")));

    let (st, s) = c
        .call("POST", "/api/auth/password", Some(&temp_token), Some(json!({ "current": temp, "new": NEW_PASSWORD })))
        .await;
    assert_eq!(st, StatusCode::OK);
    let token = s["token"].as_str().unwrap().to_string();

    let (st, _) = c.call("GET", "/api/auth/me", Some(&temp_token), None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED, "el token de antes del cambio ya no vale");
    let (st, me) = c.call("GET", "/api/auth/me", Some(&token), None).await;
    assert_eq!((st, me["mustChangePassword"].as_bool()), (StatusCode::OK, Some(false)));

    let (st, _) = c.login(&email, &temp).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED, "la clave temporal ya no entra");
    let (st, _) = c.login(&email, NEW_PASSWORD).await;
    assert_eq!(st, StatusCode::OK);
    c.cleanup().await;
}

#[tokio::test]
#[ignore = "base de pruebas: cargo test -- --ignored"]
async fn los_documentos_se_filtran_por_rol() {
    let c = Ctx::new().await;
    let viewer = c.ready_user("lector", Role::Viewer).await;
    let boss = c.ready_user("jefe", Role::SuperAdmin).await;

    let (st, tree) = c.call("GET", "/api/docs", Some(&viewer), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(files(&tree), vec!["REGLAS.md", "plans/launcher/PLAN.md"]);
    let (_, tree) = c.call("GET", "/api/docs", Some(&boss), None).await;
    assert!(files(&tree).contains(&"negocio/PRECIOS.md".to_string()));

    let (st, d) = c.call("GET", "/api/docs/content?path=plans/launcher/PLAN.md", Some(&viewer), None).await;
    assert_eq!((st, d["title"].as_str()), (StatusCode::OK, Some("Plan")));
    let (st, _) = c.call("GET", "/api/docs/content?path=negocio/PRECIOS.md", Some(&viewer), None).await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    let (st, _) = c.call("GET", "/api/docs/content?path=negocio/PRECIOS.md", Some(&boss), None).await;
    assert_eq!(st, StatusCode::OK);
    let (st, _) = c.call("GET", "/api/docs/content?path=../../etc/passwd", Some(&boss), None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    let (st, hits) = c.call("GET", "/api/docs/search?q=DECISION", Some(&viewer), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(hits[0]["path"], "REGLAS.md", "busca sin mayúsculas ni tildes");
    let (_, hits) = c.call("GET", "/api/docs/search?q=secreto", Some(&viewer), None).await;
    assert_eq!(hits.as_array().unwrap().len(), 0, "no encuentra lo que el rol no ve");
    let (st, _) = c.call("GET", "/api/docs/search?q=a", Some(&viewer), None).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let (st, _) = c.call("GET", "/api/docs", None, None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    c.cleanup().await;
}

#[tokio::test]
#[ignore = "base de pruebas: cargo test -- --ignored"]
async fn solo_el_superadmin_gestiona_usuarios() {
    let c = Ctx::new().await;
    let admin = c.ready_user("admin", Role::Admin).await;
    let boss = c.ready_user("jefe", Role::SuperAdmin).await;

    let (st, _) = c.call("GET", "/api/users", Some(&admin), None).await;
    assert_eq!(st, StatusCode::FORBIDDEN, "un ADMIN no ve los usuarios");

    let new_email = c.email("nuevo");
    let (st, r) = c
        .call("POST", "/api/users", Some(&boss), Some(json!({ "email": new_email, "role": "VIEWER" })))
        .await;
    assert_eq!(st, StatusCode::OK);
    let id = r["user"]["id"].as_str().unwrap().to_string();
    let temp = r["temporaryPassword"].as_str().unwrap().to_string();
    assert_eq!(temp.len(), 16);

    let (st, e) = c
        .call("POST", "/api/users", Some(&boss), Some(json!({ "email": new_email, "role": "VIEWER" })))
        .await;
    assert_eq!((st, e["error"].as_str()), (StatusCode::CONFLICT, Some("email_taken")));
    let (st, e) = c
        .call("POST", "/api/users", Some(&boss), Some(json!({ "email": "no es correo", "role": "VIEWER" })))
        .await;
    assert_eq!((st, e["error"].as_str()), (StatusCode::BAD_REQUEST, Some("invalid_email")));

    // La persona entra; al darle una clave temporal nueva, su sesión se corta.
    let (_, s) = c.login(&new_email, &temp).await;
    let their_token = s["token"].as_str().unwrap().to_string();
    let (st, r) = c.call("POST", &format!("/api/users/{id}/reset"), Some(&boss), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_ne!(r["temporaryPassword"].as_str().unwrap(), temp);
    let (st, _) = c.call("GET", "/api/auth/me", Some(&their_token), None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    let (_, me) = c.call("GET", "/api/auth/me", Some(&boss), None).await;
    let my_id = me["id"].as_str().unwrap();
    let (st, e) = c.call("DELETE", &format!("/api/users/{my_id}"), Some(&boss), None).await;
    assert_eq!((st, e["error"].as_str()), (StatusCode::BAD_REQUEST, Some("cannot_delete_self")));
    let (st, e) = c.call("POST", &format!("/api/users/{my_id}/reset"), Some(&boss), None).await;
    assert_eq!((st, e["error"].as_str()), (StatusCode::BAD_REQUEST, Some("cannot_reset_self")));

    let (st, _) = c.call("DELETE", &format!("/api/users/{id}"), Some(&boss), None).await;
    assert_eq!(st, StatusCode::OK);
    let (st, _) = c.call("DELETE", &format!("/api/users/{id}"), Some(&boss), None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (_, list) = c.call("GET", "/api/users", Some(&boss), None).await;
    assert!(!list.as_array().unwrap().iter().any(|u| u["email"] == new_email.as_str()));
    c.cleanup().await;
}

#[tokio::test]
#[ignore = "base de pruebas: cargo test -- --ignored"]
async fn diez_fallos_bloquean_la_ip_aunque_luego_acierte() {
    let c = Ctx::new().await;
    let email = c.email("ana");
    let (_, temp) = users::insert_user(&c.db, &email, Role::Viewer).await.unwrap();
    let body = |p: &str| Some(json!({ "email": email, "password": p }));

    let (st, e) = c.call_from("POST", "/api/auth/login", None, body("x"), "198.51.100.7").await;
    assert_eq!((st, e["error"].as_str()), (StatusCode::UNAUTHORIZED, Some("unauthorized")));
    for _ in 1..crate::limiter::MAX_FAILURES {
        c.call_from("POST", "/api/auth/login", None, body("x"), "198.51.100.7").await;
    }
    let (st, e) = c.call_from("POST", "/api/auth/login", None, body(&temp), "198.51.100.7").await;
    assert_eq!((st, e["error"].as_str()), (StatusCode::TOO_MANY_REQUESTS, Some("too_many_attempts")));
    // El correo también quedó bloqueado, así que desde otra IP tampoco entra.
    let (st, _) = c.call_from("POST", "/api/auth/login", None, body(&temp), "198.51.100.8").await;
    assert_eq!(st, StatusCode::TOO_MANY_REQUESTS);

    let (st, e) = c.login(&c.email("nadie"), "x").await;
    assert_eq!((st, e["error"].as_str()), (StatusCode::UNAUTHORIZED, Some("unauthorized")), "un correo desconocido da el mismo error");
    c.cleanup().await;
}

#[tokio::test]
#[ignore = "base de pruebas: cargo test -- --ignored"]
async fn salud_y_marca_responden() {
    let c = Ctx::new().await;
    let (st, _) = c.call("GET", "/api/brand", None, None).await;
    assert_eq!(st, StatusCode::OK);
    let req = Request::builder().uri("/api/health").body(Body::empty()).unwrap();
    assert_eq!(c.app.clone().oneshot(req).await.unwrap().status(), StatusCode::OK);
    c.cleanup().await;
}
