//! Fabric contra un servidor falso local (sin tocar los servidores reales): baja sus bibliotecas con la
//! huella del archivo o la de su repositorio (`.sha1`), rechaza huellas malas y muestra la lista
//! guardada sin conexión.

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Router;
use launcher_core::layout::Layout;
use launcher_core::loader::{LoaderKind, LoaderRef};
use launcher_core::platform::Platform;
use launcher_loaders::{fabric, versions, Endpoints};
use launcher_meta::download::hex;
use launcher_meta::{Ctx, Error, Options, Silent};
use serde_json::json;
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio_util::sync::CancellationToken;

type Shared = Arc<Mutex<HashMap<String, Vec<u8>>>>;

async fn serve(State(s): State<Shared>, req: Request) -> impl IntoResponse {
    match s.lock().unwrap().get(req.uri().path()) {
        Some(b) => (StatusCode::OK, b.clone()),
        None => (StatusCode::NOT_FOUND, Vec::new()),
    }
}

async fn start(files: Shared) -> String {
    let app = Router::new().fallback(serve).with_state(files);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

fn sha(b: &[u8]) -> String {
    hex(&Sha1::digest(b))
}

fn ctx(root: &std::path::Path) -> Ctx {
    Ctx {
        client: launcher_meta::http_client("prueba", "0"),
        endpoints: Default::default(),
        layout: Layout::new(root),
        platform: Platform::current(""),
        options: Options { concurrency: 4, retries: 0 },
    }
}

/// Servidor con un Fabric falso para 1.21.4: una biblioteca con huella en el archivo y otra con `.sha1`.
async fn fabric_server(bad_sidecar: bool) -> (String, Shared) {
    let files: Shared = Default::default();
    let base = start(files.clone()).await;
    let asm = b"asm falso".to_vec();
    let loader = b"loader falso".to_vec();
    let profile = json!({
        "id": "fabric-loader-0.16.10-1.21.4", "inheritsFrom": "1.21.4", "type": "release",
        "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
        "arguments": {"game": [], "jvm": ["-DFabricMcEmu= net.minecraft.client.main.Main "]},
        "libraries": [
            {"name": "org.ow2.asm:asm:9.7.1", "url": format!("{base}/maven/"), "sha1": sha(&asm), "size": asm.len()},
            {"name": "net.fabricmc:fabric-loader:0.16.10", "url": format!("{base}/maven/")}
        ]
    });
    {
        let mut f = files.lock().unwrap();
        f.insert("/meta/versions/loader/1.21.4/0.16.10/profile/json".into(), serde_json::to_vec(&profile).unwrap());
        f.insert("/maven/org/ow2/asm/asm/9.7.1/asm-9.7.1.jar".into(), asm);
        let sidecar = if bad_sidecar { sha(b"otra cosa") } else { sha(&loader) };
        f.insert("/maven/net/fabricmc/fabric-loader/0.16.10/fabric-loader-0.16.10.jar.sha1".into(), sidecar.into_bytes());
        f.insert("/maven/net/fabricmc/fabric-loader/0.16.10/fabric-loader-0.16.10.jar".into(), loader);
        f.insert(
            "/meta/versions/loader/1.21.4".into(),
            serde_json::to_vec(&json!([{"loader": {"version": "0.16.10", "stable": true}}, {"loader": {"version": "0.17.0", "stable": false}}])).unwrap(),
        );
    }
    (base, files)
}

fn ep(base: &str) -> Endpoints {
    Endpoints { fabric: format!("{base}/meta"), ..Default::default() }
}

fn fabric_ref() -> LoaderRef {
    LoaderRef { kind: LoaderKind::Fabric, version: "0.16.10".into() }
}

#[tokio::test]
async fn fabric_libraries_are_downloaded_with_their_hash() {
    let dir = tempfile::tempdir().unwrap();
    let (base, _) = fabric_server(false).await;
    let c = ctx(dir.path());
    let child = fabric::install(&c, &ep(&base), "1.21.4", &fabric_ref(), "fabric-loader-0.16.10-1.21.4", &Silent, &CancellationToken::new())
        .await
        .unwrap();
    let l = Layout::new(dir.path());
    assert!(l.library("net/fabricmc/fabric-loader/0.16.10/fabric-loader-0.16.10.jar").is_file());
    assert!(l.library("org/ow2/asm/asm/9.7.1/asm-9.7.1.jar").is_file());
    // La huella del repositorio queda anotada: «Reparar» la vuelve a comprobar sin preguntarle.
    let loader = child.libraries.iter().find(|x| x.name.starts_with("net.fabricmc:fabric-loader")).unwrap();
    assert_eq!(loader.sha1.as_deref(), Some(sha(b"loader falso").as_str()));
}

#[tokio::test]
async fn a_bad_hash_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let (base, _) = fabric_server(true).await;
    let r = fabric::install(&ctx(dir.path()), &ep(&base), "1.21.4", &fabric_ref(), "x", &Silent, &CancellationToken::new()).await;
    assert!(matches!(r, Err(Error::Hash(_))), "{r:?}");
    assert!(!Layout::new(dir.path()).library("net/fabricmc/fabric-loader/0.16.10/fabric-loader-0.16.10.jar").exists());
}

#[tokio::test]
async fn unknown_loader_version_is_unavailable() {
    let dir = tempfile::tempdir().unwrap();
    let (base, _) = fabric_server(false).await;
    let other = LoaderRef { kind: LoaderKind::Fabric, version: "9.9.9".into() };
    let r = fabric::install(&ctx(dir.path()), &ep(&base), "1.21.4", &other, "x", &Silent, &CancellationToken::new()).await;
    assert!(matches!(r, Err(Error::LoaderUnavailable)), "{r:?}");
}

#[tokio::test]
async fn version_list_works_offline_with_the_saved_copy() {
    let dir = tempfile::tempdir().unwrap();
    let (base, _) = fabric_server(false).await;
    let c = ctx(dir.path());
    let online = versions(&c, &ep(&base), LoaderKind::Fabric, "1.21.4").await.unwrap();
    assert!(!online.from_cache);
    assert_eq!(online.versions[0].id, "0.17.0");
    assert!(online.versions[1].recommended, "la estable");
    // Sin conexión (puerto cerrado): la copia guardada.
    let off = Endpoints { fabric: "http://127.0.0.1:9/meta".into(), ..Default::default() };
    let cached = versions(&c, &off, LoaderKind::Fabric, "1.21.4").await.unwrap();
    assert!(cached.from_cache);
    assert_eq!(cached.versions, online.versions);
    // Una versión que el loader no tiene: lista vacía (no es un error).
    let none = versions(&c, &ep(&base), LoaderKind::Fabric, "1.2.5").await.unwrap();
    assert!(none.versions.is_empty());
}
