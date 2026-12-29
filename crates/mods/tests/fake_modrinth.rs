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
use launcher_core::loader::LoaderKind;
use launcher_mods::{active, install, list, plan, remove_with, set_enabled, update_check, Content, InstallPlan, Modrinth, ShaderState, Target, Wanted};
use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

const MC: &str = "1.21.4";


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
            let newest = d.versions.iter().filter(|v| v.project_id == cur.project_id && fits(v, MC, &b["loaders"].as_array().unwrap().iter().map(|l| l.as_str().unwrap()).collect::<Vec<_>>())).max_by_key(|v| v.date_published.clone());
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

/// Un paquete (`.zip`) con su `pack.mcmeta`. «piedra 1.0» es de otro formato que el juego de la prueba.
fn pack(id: &str, project: &str, number: &str, date: &str, loader: &str, deps: Value, files: &mut HashMap<String, Vec<u8>>) -> MrVersion {
    let name = format!("{project} {number}.zip");
    let format = if id == "R1" { 15 } else { 46 };
    let bytes = zipped(&[("pack.mcmeta", &json!({ "pack": { "pack_format": format, "description": id } }).to_string())]);
    let (hash, size) = (sha(&bytes), bytes.len());
    files.insert(name.clone(), bytes);
    serde_json::from_value(json!({
        "id": id, "project_id": project, "name": number, "version_number": number, "version_type": "release",
        "loaders": [loader], "game_versions": [MC], "date_published": date, "dependencies": deps,
        "files": [{ "url": format!("https://cdn.modrinth.com/data/{project}/versions/{id}/{name}"), "filename": name,
                    "primary": true, "size": size, "hashes": { "sha1": hash } }]
    }))
    .unwrap()
}

fn zipped(files: &[(&str, &str)]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    for (name, text) in files {
        z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut z, text.as_bytes()).unwrap();
    }
    z.finish().unwrap().into_inner()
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
    let mut versions = versions;
    versions.push(version("I1", "YL57xq9U", "1.8", "2026-01-01", json!([req("sodium")]), &mut files, false));
    for (id, project, number, date, loader, deps) in [
        ("R1", "piedra", "1.0", "2026-01-01", "minecraft", json!([])),
        ("R2", "piedra", "1.1", "2026-02-01", "minecraft", json!([])),
        ("M1", "caras", "2.0", "2026-01-01", "minecraft", json!([req("api")])),
        ("H9", "sombras", "5.0", "2026-01-01", "iris", json!([])),
        ("H8", "nubes", "3.0", "2026-01-01", "iris", json!([])),
    ] {
        versions.push(pack(id, project, number, date, loader, deps, &mut files));
    }
    let projects = ["sodium", "api", "extra", "rival", "broken", "gone", "YL57xq9U", "piedra", "caras", "sombras", "nubes"]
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
    Target { layout: l, folder: "prueba", mc: MC, loader: Some(LoaderKind::Fabric), kind: Content::Mod }
}

fn mods(ids: &[&str]) -> Vec<Wanted> {
    ids.iter().map(|i| Wanted { version_id: i.to_string(), kind: Content::Mod }).collect()
}

/// Todo lo del plan; el mod de shaders, solo si se acepta.
fn all(p: &InstallPlan, shader_mod: bool) -> Vec<Wanted> {
    p.items.iter().filter(|i| shader_mod || !i.shader_mod).map(|i| Wanted { version_id: i.version_id.clone(), kind: i.kind }).collect()
}

fn mods_dir(l: &Layout) -> std::path::PathBuf {
    target(l).dir()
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
    install(&m, target(&l), &mods(&["B1"]), &Silent, &c).await.unwrap();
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

    install(&m, target(&l), &mods(&["S1", "A1"]), &Silent, &c).await.unwrap();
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
    set_enabled(target(&l), "sodium-1.0.jar", false).unwrap();
    assert!(mods_dir(&l).join("sodium-1.0.jar.disabled").is_file());
    let ups = update_check(&m, target(&l), &c).await.unwrap();
    assert_eq!(ups.len(), 1);
    assert_eq!((ups[0].file.as_str(), ups[0].version_id.as_str()), ("sodium-1.0.jar", "S2"));
    install(&m, target(&l), &mods(&["S2"]), &Silent, &c).await.unwrap();
    assert!(!mods_dir(&l).join("sodium-1.0.jar.disabled").exists(), "la versión vieja se borra");
    assert!(mods_dir(&l).join("sodium-1.1.jar.disabled").is_file(), "la nueva queda apagada como estaba");
    assert!(update_check(&m, target(&l), &c).await.unwrap().is_empty());

    // Encender y quitar.
    set_enabled(target(&l), "sodium-1.1.jar", true).unwrap();
    assert!(mods_dir(&l).join("sodium-1.1.jar").is_file());
    remove_with(target(&l), "propio.jar", |p| std::fs::remove_file(p).map_err(Into::into)).unwrap();
    let rows = list(Some(&m), target(&l), &c).await.unwrap();
    assert_eq!(rows.iter().map(|r| r.file.as_str()).collect::<Vec<_>>(), vec!["api-0.9.jar", "sodium-1.1.jar"]);
    assert!(set_enabled(target(&l), "../fuera.jar", true).is_err());
}

#[tokio::test]
async fn bad_hash_is_rejected() {
    let m = server().await;
    let dir = tempfile::tempdir().unwrap();
    let l = Layout::new(dir.path());
    let r = install(&m, target(&l), &mods(&["H1"]), &Silent, &CancellationToken::new()).await;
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

fn game(l: &Layout, file: &str) -> std::path::PathBuf {
    l.instance_game_dir("prueba").join(file)
}

fn options(l: &Layout) -> String {
    std::fs::read_to_string(game(l, "options.txt")).unwrap()
}

/// El `.jar` del juego, con lo único que se lee de él.
fn fake_game(l: &Layout) {
    let jar = l.version_jar(MC);
    std::fs::create_dir_all(jar.parent().unwrap()).unwrap();
    std::fs::write(jar, zipped(&[("version.json", r#"{"world_version":4189,"pack_version":{"resource":46,"data":61}}"#)])).unwrap();
}

#[tokio::test]
async fn resource_packs_stay_active_ordered_and_updated() {
    let m = server().await;
    let dir = tempfile::tempdir().unwrap();
    let l = Layout::new(dir.path());
    fake_game(&l);
    let c = CancellationToken::new();
    let t = target(&l).with(Content::ResourcePack);
    let rp = |id: &str| Wanted { version_id: id.into(), kind: Content::ResourcePack };

    // Nuevo: queda activo, y como es de otro formato el juego tiene que saberlo.
    install(&m, t, &[rp("R1")], &Silent, &c).await.unwrap();
    assert_eq!(options(&l), "version:4189\nresourcePacks:[\"vanilla\",\"fabric\",\"file/piedra 1.0.zip\"]\nincompatibleResourcePacks:[\"file/piedra 1.0.zip\"]\n");

    // Otro que necesita un mod: cada cosa va a su carpeta, y el nuevo queda encima.
    let p = plan(&m, t, "caras", &c).await.unwrap();
    assert_eq!(p.items.iter().map(|i| (i.version_id.as_str(), i.kind)).collect::<Vec<_>>(), vec![("M1", Content::ResourcePack), ("A1", Content::Mod)]);
    install(&m, t, &all(&p, true), &Silent, &c).await.unwrap();
    assert!(mods_dir(&l).join("api-0.9.jar").is_file());
    std::fs::create_dir_all(t.dir().join("suelto")).unwrap();
    std::fs::write(t.dir().join("suelto/pack.mcmeta"), "{}").unwrap();
    std::fs::write(t.dir().join("nota.txt"), "x").unwrap();
    let show = |rows: Vec<launcher_mods::ModRow>| rows.into_iter().map(|r| (r.file, r.enabled, r.source)).collect::<Vec<_>>();
    let rows = show(list(Some(&m), t, &c).await.unwrap());
    assert_eq!(rows, vec![("caras 2.0.zip".into(), true, "modrinth"), ("piedra 1.0.zip".into(), true, "modrinth"), ("suelto".into(), false, "manual")]);

    // Subir, y actualizar sin perder el lugar; la versión nueva ya es del formato del juego.
    active::shift(t, "piedra 1.0.zip", true).unwrap();
    let ups = update_check(&m, t, &c).await.unwrap();
    assert_eq!(ups.iter().map(|u| u.version_id.as_str()).collect::<Vec<_>>(), vec!["R2"]);
    install(&m, t, &[rp("R2")], &Silent, &c).await.unwrap();
    assert!(!t.dir().join("piedra 1.0.zip").exists());
    assert_eq!(active::read(t), vec!["piedra 1.1.zip", "caras 2.0.zip"]);

    // Desactivado sigue desactivado al reinstalar, y quitar lo saca de los ajustes.
    set_enabled(t, "piedra 1.1.zip", false).unwrap();
    install(&m, t, &[rp("R2")], &Silent, &c).await.unwrap();
    assert_eq!(active::read(t), vec!["caras 2.0.zip"]);
    remove_with(t, "caras 2.0.zip", |p| std::fs::remove_file(p).map_err(Into::into)).unwrap();
    assert!(!options(&l).contains("caras"));
    assert!(set_enabled(t, "../options.txt", true).is_err());
    assert!(set_enabled(t, "no-existe.zip", true).is_err());
}

#[tokio::test]
async fn shaders_offer_their_mod_and_only_one_is_active() {
    let m = server().await;
    let dir = tempfile::tempdir().unwrap();
    let l = Layout::new(dir.path());
    let c = CancellationToken::new();
    let t = target(&l).with(Content::Shader);

    let p = plan(&m, t, "sombras", &c).await.unwrap();
    let got: Vec<(&str, bool)> = p.items.iter().map(|i| (i.version_id.as_str(), i.shader_mod)).collect();
    assert_eq!(got, vec![("H9", false), ("I1", true), ("S2", true), ("A1", true)], "Iris y lo que necesita, aparte");
    assert_eq!(p.shader_mod.unwrap().state, ShaderState::Missing);

    // Sin aceptar el mod: solo el shader.
    let p = plan(&m, t, "sombras", &c).await.unwrap();
    install(&m, t, &all(&p, false), &Silent, &c).await.unwrap();
    assert!(!mods_dir(&l).exists());
    assert_eq!(std::fs::read_to_string(game(&l, "config/iris.properties")).unwrap(), "shaderPack=sombras 5.0.zip\nenableShaders=true\n");

    // Con el siguiente se acepta: el shader nuevo reemplaza al anterior, que se queda guardado.
    let p = plan(&m, t, "nubes", &c).await.unwrap();
    install(&m, t, &all(&p, true), &Silent, &c).await.unwrap();
    let rows = list(Some(&m), t, &c).await.unwrap();
    assert_eq!(rows.iter().map(|r| (r.file.as_str(), r.enabled)).collect::<Vec<_>>(), vec![("nubes 3.0.zip", true), ("sombras 5.0.zip", false)]);
    let p = plan(&m, t, "nubes", &c).await.unwrap();
    assert_eq!((p.items.len(), p.shader_mod.unwrap().state), (1, ShaderState::Ready));

    set_enabled(target(&l), "YL57xq9U-1.8.jar", false).unwrap();
    assert_eq!(plan(&m, t, "nubes", &c).await.unwrap().shader_mod.unwrap().state, ShaderState::Off);
    set_enabled(t, "nubes 3.0.zip", false).unwrap();
    assert!(active::read(t).is_empty());

    // En Forge hace falta Oculus, que aquí no tiene versión.
    let forge = Target { loader: Some(LoaderKind::Forge), ..t };
    assert_eq!(launcher_mods::shader_state(Some(&m), forge, &c).await.unwrap().unwrap().state, ShaderState::Unavailable);
}
