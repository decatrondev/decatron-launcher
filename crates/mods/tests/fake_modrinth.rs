//! Mods contra un Modrinth falso local (sin tocar el real): plan con dependencias, faltantes y choques;
//! instalar con huella verificada; reconocer los mods de la carpeta; actualizar sin perder si estaba
//! apagado; encender, apagar y quitar; y listar sin conexión.

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use launcher_core::layout::Layout;
use launcher_core::modrinth::{fits, MrVersion};
use launcher_meta::download::hex;
use launcher_meta::{Error, Silent};
use launcher_mods::{index, install, list, plan, remove_with, set_enabled, update_check, Modrinth, Target};
use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

const MC: &str = "1.21.4";
const TAGS: &[&str] = &["fabric"];

struct Data {
    projects: Vec<Value>,
    versions: Vec<MrVersion>,
    files: HashMap<String, Vec<u8>>,
}

type Shared = Arc<Data>;

fn sha(b: &[u8]) -> String {
    hex(&Sha1::digest(b))
}

fn ids(q: &HashMap<String, String>) -> Vec<String> {
    q.get("ids").and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default()
}

async fn project_versions(State(d): State<Shared>, Path(id): Path<String>, Query(q): Query<HashMap<String, String>>) -> Response {
    let loaders: Vec<String> = serde_json::from_str(&q["loaders"]).unwrap();
    let mcs: Vec<String> = serde_json::from_str(&q["game_versions"]).unwrap();
    let tags: Vec<&str> = loaders.iter().map(String::as_str).collect();
    let Some(p) = d.projects.iter().find(|p| p["id"] == id.as_str() || p["slug"] == id.as_str()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let list: Vec<&MrVersion> = d.versions.iter().filter(|v| v.project_id == p["id"].as_str().unwrap() && fits(v, &mcs[0], &tags)).collect();
    Json(json!(list)).into_response()
}

async fn versions_h(State(d): State<Shared>, Query(q): Query<HashMap<String, String>>) -> Json<Value> {
    let want = ids(&q);
    Json(json!(d.versions.iter().filter(|v| want.contains(&v.id)).collect::<Vec<_>>()))
}

async fn projects_h(State(d): State<Shared>, Query(q): Query<HashMap<String, String>>) -> Json<Value> {
    let want = ids(&q);
    Json(json!(d.projects.iter().filter(|p| want.iter().any(|w| p["id"] == w.as_str())).collect::<Vec<_>>()))
}

fn version_of_hash<'a>(d: &'a Data, h: &str) -> Option<&'a MrVersion> {
    d.versions.iter().find(|v| v.files.iter().any(|f| f.hashes.sha1 == h))
}

async fn by_hashes(State(d): State<Shared>, Json(b): Json<Value>) -> Json<Value> {
    let mut out = serde_json::Map::new();
    for h in b["hashes"].as_array().unwrap() {
        if let Some(v) = version_of_hash(&d, h.as_str().unwrap()) {
            out.insert(h.as_str().unwrap().into(), json!(v));
        }
    }
    Json(Value::Object(out))
}

async fn latest(State(d): State<Shared>, Json(b): Json<Value>) -> Json<Value> {
    let mut out = serde_json::Map::new();
    for h in b["hashes"].as_array().unwrap() {
        if let Some(cur) = version_of_hash(&d, h.as_str().unwrap()) {
            let newest = d.versions.iter().filter(|v| v.project_id == cur.project_id && fits(v, MC, TAGS)).max_by_key(|v| v.date_published.clone());
            if let Some(n) = newest {
                out.insert(h.as_str().unwrap().into(), json!(n));
            }
        }
    }
    Json(Value::Object(out))
}

async fn file(State(d): State<Shared>, Path(name): Path<String>) -> Response {
    match d.files.get(&name) {
        Some(b) => b.clone().into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Una versión con un archivo. `bad_hash`: la huella publicada no coincide con el archivo servido.
fn version(id: &str, project: &str, number: &str, date: &str, deps: Value, files: &mut HashMap<String, Vec<u8>>, bad_hash: bool) -> MrVersion {
    let name = format!("{project}-{number}.jar");
    let bytes = format!("contenido de {name}").into_bytes();
    let hash = if bad_hash { "0".repeat(40) } else { sha(&bytes) };
    let size = bytes.len();
    files.insert(name.clone(), bytes);
    serde_json::from_value(json!({
        "id": id, "project_id": project, "name": number, "version_number": number, "version_type": "release",
        "loaders": ["fabric"], "game_versions": [MC], "date_published": date, "dependencies": deps,
        "files": [{ "url": format!("https://cdn.modrinth.com/data/{project}/versions/{id}/{name}"), "filename": name,
                    "primary": true, "size": size, "hashes": { "sha1": hash } }]
    }))
    .unwrap()
}

async fn server() -> Modrinth {
    let mut files = HashMap::new();
    let req = |p: &str| json!({ "project_id": p, "dependency_type": "required" });
    let versions = vec![
        version("S1", "sodium", "1.0", "2026-01-01", json!([req("api")]), &mut files, false),
        version(
            "S2",
            "sodium",
            "1.1",
            "2026-02-01",
            json!([req("api"), req("gone"), { "project_id": "extra", "dependency_type": "optional" }]),
            &mut files,
            false,
        ),
        version("A1", "api", "0.9", "2026-01-15", json!([]), &mut files, false),
        version("X1", "extra", "1.0", "2026-01-01", json!([]), &mut files, false),
        version("B1", "rival", "2.0", "2026-01-01", json!([{ "project_id": "sodium", "dependency_type": "incompatible" }]), &mut files, false),
        version("H1", "broken", "1.0", "2026-01-01", json!([]), &mut files, true),
    ];
    let projects = ["sodium", "api", "extra", "rival", "broken", "gone"]
        .iter()
        .map(|p| json!({ "id": p, "slug": p, "title": format!("Mod {p}"), "description": "", "icon_url": null }))
        .collect();
    let data = Arc::new(Data { projects, versions, files });
    let app = Router::new()
        .route("/v2/project/{id}/version", get(project_versions))
        .route("/v2/versions", get(versions_h))
        .route("/v2/projects", get(projects_h))
        .route("/v2/version_files", post(by_hashes))
        .route("/v2/version_files/update", post(latest))
        .route("/files/data/{p}/versions/{v}/{name}", get(|s, Path((_, _, n)): Path<(String, String, String)>| file(s, Path(n))))
        .with_state(data);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let mut m = Modrinth::new("prueba/0", &format!("http://{addr}/v2"));
    m.file_base = Some(format!("http://{addr}/files"));
    m
}

fn target<'a>(l: &'a Layout) -> Target<'a> {
    Target { layout: l, folder: "prueba", mc: MC, tags: TAGS }
}

fn mods_dir(l: &Layout) -> std::path::PathBuf {
    index::mods_dir(l, "prueba")
}

#[tokio::test]
async fn plan_with_dependencies_missing_and_conflicts() {
    let m = server().await;
    let dir = tempfile::tempdir().unwrap();
    let l = Layout::new(dir.path());
    let c = CancellationToken::new();

    let p = plan(&m, target(&l), "sodium", &c).await.unwrap();
    let got: Vec<(&str, bool)> = p.items.iter().map(|i| (i.version_id.as_str(), i.dependency)).collect();
    assert_eq!(got, vec![("S2", false), ("A1", true)], "la opcional no entra");
    assert_eq!(p.missing, vec!["Mod gone"]);
    assert!(p.conflicts.is_empty());

    // Con «rival» instalado (dice no funcionar con sodium), el plan avisa del choque.
    install(&m, target(&l), &["B1".into()], &Silent, &c).await.unwrap();
    let p = plan(&m, target(&l), "sodium", &c).await.unwrap();
    assert_eq!(p.conflicts, vec!["Mod rival"]);

    // Un mod sin versión para esta instancia.
    assert!(matches!(plan(&m, target(&l), "gone", &c).await, Err(Error::ModUnavailable)));
}

#[tokio::test]
async fn install_list_update_toggle_and_remove() {
    let m = server().await;
    let dir = tempfile::tempdir().unwrap();
    let l = Layout::new(dir.path());
    let c = CancellationToken::new();

    install(&m, target(&l), &["S1".into(), "A1".into()], &Silent, &c).await.unwrap();
    assert!(mods_dir(&l).join("sodium-1.0.jar").is_file());
    // Un mod puesto a mano: se muestra por su nombre.
    std::fs::write(mods_dir(&l).join("propio.jar"), b"hecho a mano").unwrap();

    let rows = list(Some(&m), target(&l), &c).await.unwrap();
    let show: Vec<(&str, &str, Option<&str>)> = rows.iter().map(|r| (r.file.as_str(), r.source, r.title.as_deref())).collect();
    assert_eq!(
        show,
        vec![("api-0.9.jar", "modrinth", Some("Mod api")), ("propio.jar", "manual", None), ("sodium-1.0.jar", "modrinth", Some("Mod sodium"))]
    );
    assert!(rows.iter().all(|r| r.enabled));
    assert_eq!(rows[2].fits, Some(true));

    // Apagar y buscar actualizaciones: sodium 1.0 → 1.1, y sigue apagado.
    set_enabled(&l, "prueba", "sodium-1.0.jar", false).unwrap();
    assert!(mods_dir(&l).join("sodium-1.0.jar.disabled").is_file());
    let ups = update_check(&m, target(&l), &c).await.unwrap();
    assert_eq!(ups.len(), 1);
    assert_eq!((ups[0].file.as_str(), ups[0].version_id.as_str()), ("sodium-1.0.jar", "S2"));
    install(&m, target(&l), &["S2".into()], &Silent, &c).await.unwrap();
    assert!(!mods_dir(&l).join("sodium-1.0.jar.disabled").exists(), "la versión vieja se borra");
    assert!(mods_dir(&l).join("sodium-1.1.jar.disabled").is_file(), "la nueva queda apagada como estaba");
    assert!(update_check(&m, target(&l), &c).await.unwrap().is_empty());

    // Encender y quitar.
    set_enabled(&l, "prueba", "sodium-1.1.jar", true).unwrap();
    assert!(mods_dir(&l).join("sodium-1.1.jar").is_file());
    remove_with(&l, "prueba", "propio.jar", |p| std::fs::remove_file(p).map_err(Into::into)).unwrap();
    let rows = list(Some(&m), target(&l), &c).await.unwrap();
    assert_eq!(rows.iter().map(|r| r.file.as_str()).collect::<Vec<_>>(), vec!["api-0.9.jar", "sodium-1.1.jar"]);
    assert!(set_enabled(&l, "prueba", "../fuera.jar", true).is_err());
}

#[tokio::test]
async fn bad_hash_is_rejected() {
    let m = server().await;
    let dir = tempfile::tempdir().unwrap();
    let l = Layout::new(dir.path());
    let r = install(&m, target(&l), &["H1".into()], &Silent, &CancellationToken::new()).await;
    assert!(matches!(r, Err(Error::Hash(_))), "{r:?}");
    assert!(!mods_dir(&l).join("broken-1.0.jar").exists());
}

#[tokio::test]
async fn list_works_offline() {
    let dir = tempfile::tempdir().unwrap();
    let l = Layout::new(dir.path());
    std::fs::create_dir_all(mods_dir(&l)).unwrap();
    std::fs::write(mods_dir(&l).join("algo.jar"), b"x").unwrap();
    std::fs::write(mods_dir(&l).join("apagado.jar.disabled"), b"y").unwrap();
    std::fs::write(mods_dir(&l).join("nota.txt"), b"z").unwrap();
    // Un Modrinth que no responde: la lista sale igual, sin saber todavía de dónde es cada uno.
    let m = Modrinth::new("prueba/0", "http://127.0.0.1:9/v2");
    let rows = list(Some(&m), target(&l), &CancellationToken::new()).await.unwrap();
    let show: Vec<(&str, bool, &str)> = rows.iter().map(|r| (r.file.as_str(), r.enabled, r.source)).collect();
    assert_eq!(show, vec![("algo.jar", true, "unknown"), ("apagado.jar", false, "unknown")]);
}
