//! Descargas contra un servidor falso local (sin tocar Mojang): instalar, no repetir, reparar,
//! rechazar huellas malas, reintentar, cancelar, trabajar sin conexión e instalar Java.

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Router;
use launcher_core::layout::Layout;
use launcher_core::platform::Platform;
use launcher_meta::download::hex;
use launcher_meta::{install, java, mojang, Ctx, Endpoints, Options, Silent};
use serde_json::json;
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use std::io::Write;
use std::sync::{Arc, Mutex};
use tokio_util::sync::CancellationToken;

#[derive(Default)]
struct Files {
    body: HashMap<String, Vec<u8>>,
    /// Rutas que responden mal las primeras N veces.
    flaky: HashMap<String, usize>,
    /// Rutas que siempre responden otro contenido.
    corrupt: Vec<String>,
    hits: HashMap<String, usize>,
}

type Shared = Arc<Mutex<Files>>;

async fn serve(State(s): State<Shared>, req: Request) -> impl IntoResponse {
    let path = req.uri().path().to_string();
    let mut f = s.lock().unwrap();
    *f.hits.entry(path.clone()).or_default() += 1;
    if f.corrupt.contains(&path) {
        return (StatusCode::OK, b"contenido equivocado".to_vec());
    }
    if let Some(n) = f.flaky.get_mut(&path) {
        if *n > 0 {
            *n -= 1;
            return (StatusCode::INTERNAL_SERVER_ERROR, Vec::new());
        }
    }
    match f.body.get(&path) {
        Some(b) => (StatusCode::OK, b.clone()),
        None => (StatusCode::NOT_FOUND, Vec::new()),
    }
}

fn sha(b: &[u8]) -> String {
    hex(&Sha1::digest(b))
}

fn natives_zip() -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        z.start_file("META-INF/MANIFEST.MF", o).unwrap();
        z.write_all(b"firma").unwrap();
        z.start_file("liblwjgl.so", o).unwrap();
        z.write_all(b"nativa").unwrap();
        z.finish().unwrap();
    }
    buf.into_inner()
}

struct Fake {
    base: String,
    files: Shared,
}

impl Fake {
    fn hits(&self, path: &str) -> usize {
        *self.files.lock().unwrap().hits.get(path).unwrap_or(&0)
    }
}

async fn start() -> Fake {
    let files: Shared = Arc::default();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let app = Router::new().fallback(serve).with_state(files.clone());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let client = b"juego".to_vec();
    let lib = b"biblioteca".to_vec();
    let natives = natives_zip();
    let log = b"<Configuration/>".to_vec();
    let (a1, a2) = (b"sonido".to_vec(), b"idioma".to_vec());
    let idx = serde_json::to_vec(&json!({"virtual": true, "objects": {
        "sounds/a.ogg": {"hash": sha(&a1), "size": a1.len()},
        "lang/es.json": {"hash": sha(&a2), "size": a2.len()},
        "lang/copia.json": {"hash": sha(&a2), "size": a2.len()}
    }}))
    .unwrap();
    let version = serde_json::to_vec(&json!({
        "id": "9.9", "type": "release", "mainClass": "net.minecraft.client.main.Main",
        "minecraftArguments": "--username ${auth_player_name}",
        "assets": "9", "releaseTime": "2026-01-01T00:00:00+00:00",
        "assetIndex": {"id": "9", "sha1": sha(&idx), "size": idx.len(), "totalSize": 12, "url": format!("{base}/idx.json")},
        "downloads": {"client": {"sha1": sha(&client), "size": client.len(), "url": format!("{base}/files/client.jar")}},
        "javaVersion": {"component": "java-runtime-delta", "majorVersion": 21},
        "logging": {"client": {"argument": "-Dlog4j.configurationFile=${path}", "type": "log4j2-xml",
            "file": {"id": "client-9.xml", "sha1": sha(&log), "size": log.len(), "url": format!("{base}/files/log.xml")}}},
        "libraries": [
            {"name": "org.ejemplo:lib:1", "downloads": {"artifact": {"path": "org/ejemplo/lib/1/lib-1.jar", "sha1": sha(&lib), "size": lib.len(), "url": format!("{base}/files/lib.jar")}}},
            {"name": "org.lwjgl.lwjgl:lwjgl-platform:2.9.4", "natives": {"linux": "natives-linux", "windows": "natives-windows", "osx": "natives-osx"},
             "extract": {"exclude": ["META-INF/"]},
             "downloads": {"classifiers": {
                "natives-linux": {"path": "n/natives-linux.jar", "sha1": sha(&natives), "size": natives.len(), "url": format!("{base}/files/natives.jar")},
                "natives-windows": {"path": "n/natives-windows.jar", "sha1": sha(&natives), "size": natives.len(), "url": format!("{base}/files/natives.jar")},
                "natives-osx": {"path": "n/natives-osx.jar", "sha1": sha(&natives), "size": natives.len(), "url": format!("{base}/files/natives.jar")}}}},
            {"name": "org.solo:mac:1", "rules": [{"action": "allow", "os": {"name": "osx"}}],
             "downloads": {"artifact": {"path": "org/solo/mac.jar", "sha1": "00", "size": 1, "url": format!("{base}/files/no-existe.jar")}}}
        ]
    }))
    .unwrap();
    let manifest = serde_json::to_vec(&json!({
        "latest": {"release": "9.9", "snapshot": "9.9"},
        "versions": [{"id": "9.9", "type": "release", "url": format!("{base}/v/9.9.json"), "time": "x",
                      "releaseTime": "2026-01-01T00:00:00+00:00", "sha1": sha(&version), "complianceLevel": 1}]
    }))
    .unwrap();

    // Java: un ejecutable, un archivo y un enlace, para el equipo donde corre la prueba.
    let (jbin, jlib) = (b"#!/bin/sh\necho java".to_vec(), b"modulos".to_vec());
    let bin_name = if cfg!(windows) { "bin/javaw.exe" } else { "bin/java" };
    let jman = serde_json::to_vec(&json!({"files": {
        "bin": {"type": "directory"},
        bin_name: {"type": "file", "executable": true, "downloads": {"raw": {"sha1": sha(&jbin), "size": jbin.len(), "url": format!("{base}/java/bin")}}},
        "lib/modules": {"type": "file", "downloads": {"raw": {"sha1": sha(&jlib), "size": jlib.len(), "url": format!("{base}/java/lib")}}},
        "legal/LICENSE": {"type": "link", "target": "../lib/modules"}
    }}))
    .unwrap();
    let key = Platform::current("").java_platform().unwrap_or("linux");
    let jall = serde_json::to_vec(&json!({ key: {"java-runtime-delta": [{
        "availability": {"group": 1, "progress": 100},
        "manifest": {"sha1": sha(&jman), "size": jman.len(), "url": format!("{base}/java/manifest.json")},
        "version": {"name": "21.0.13", "released": "2026-11-30T00:00:00+00:00"}}]}}))
    .unwrap();

    let a1p = format!("/res/{}/{}", &sha(&a1)[..2], sha(&a1));
    let a2p = format!("/res/{}/{}", &sha(&a2)[..2], sha(&a2));
    {
        let mut f = files.lock().unwrap();
        for (k, v) in [
            ("/manifest.json".to_string(), manifest),
            ("/v/9.9.json".into(), version),
            ("/idx.json".into(), idx),
            ("/files/client.jar".into(), client),
            ("/files/lib.jar".into(), lib),
            ("/files/natives.jar".into(), natives),
            ("/files/log.xml".into(), log),
            (a1p, a1),
            (a2p, a2),
            ("/java-all.json".into(), jall),
            ("/java/manifest.json".into(), jman),
            ("/java/bin".into(), jbin),
            ("/java/lib".into(), jlib),
        ] {
            f.body.insert(k, v);
        }
    }
    Fake { base, files }
}

fn ctx(base: &str, root: &std::path::Path) -> Ctx {
    Ctx {
        client: reqwest::Client::new(),
        endpoints: Endpoints {
            manifest: format!("{base}/manifest.json"),
            java_index: format!("{base}/java-all.json"),
            resources: format!("{base}/res"),
        },
        layout: Layout::new(root),
        platform: Platform::current(""),
        options: Options { concurrency: 4, retries: 2 },
    }
}

#[tokio::test]
async fn installs_then_skips_what_is_already_there() {
    let fake = start().await;
    let dir = tempfile::tempdir().unwrap();
    let c = ctx(&fake.base, dir.path());
    let l = &c.layout;

    let v = install::install_version(&c, "9.9", &Silent, &CancellationToken::new()).await.unwrap();
    assert_eq!(v.id, "9.9");
    assert!(install::is_installed(l, "9.9"));
    assert_eq!(install::installed_versions(l), vec!["9.9".to_string()]);
    assert_eq!(std::fs::read(l.version_jar("9.9")).unwrap(), b"juego");
    assert!(l.library("org/ejemplo/lib/1/lib-1.jar").is_file());
    assert!(!l.library("org/solo/mac.jar").exists(), "una biblioteca solo de macOS no se baja");
    assert!(l.log_config("client-9.xml").is_file());
    // Nativas descomprimidas, sin META-INF.
    assert_eq!(std::fs::read(l.natives_dir("9.9").join("liblwjgl.so")).unwrap(), b"nativa");
    assert!(!l.natives_dir("9.9").join("META-INF").exists());
    // Índice «virtual»: los recursos también con su nombre real; el objeto repetido se bajó una vez.
    assert_eq!(std::fs::read(l.virtual_legacy().join("lang/copia.json")).unwrap(), b"idioma");
    assert_eq!(fake.hits(&format!("/res/{}", {
        let h = sha(b"idioma");
        format!("{}/{h}", &h[..2])
    })), 1);
    // No quedan archivos a medio bajar.
    let parts = walk(dir.path()).into_iter().filter(|p| p.ends_with(".part")).count();
    assert_eq!(parts, 0);

    // Segunda vez: todo está bien, no se baja nada de nuevo.
    install::install_version(&c, "9.9", &Silent, &CancellationToken::new()).await.unwrap();
    assert_eq!(fake.hits("/files/client.jar"), 1);
    assert_eq!(fake.hits("/files/lib.jar"), 1);
}

#[tokio::test]
async fn repair_replaces_a_damaged_file() {
    let fake = start().await;
    let dir = tempfile::tempdir().unwrap();
    let c = ctx(&fake.base, dir.path());
    install::install_version(&c, "9.9", &Silent, &CancellationToken::new()).await.unwrap();
    std::fs::write(c.layout.version_jar("9.9"), b"jueg0").unwrap(); // mismo tamaño, otra huella
    install::install_version(&c, "9.9", &Silent, &CancellationToken::new()).await.unwrap();
    assert_eq!(std::fs::read(c.layout.version_jar("9.9")).unwrap(), b"juego");
    assert_eq!(fake.hits("/files/client.jar"), 2);
}

#[tokio::test]
async fn wrong_fingerprint_is_rejected_and_not_marked_installed() {
    let fake = start().await;
    fake.files.lock().unwrap().corrupt.push("/files/lib.jar".into());
    let dir = tempfile::tempdir().unwrap();
    let c = ctx(&fake.base, dir.path());
    let err = install::install_version(&c, "9.9", &Silent, &CancellationToken::new()).await.unwrap_err();
    assert_eq!(err.code(), "hash");
    assert!(!install::is_installed(&c.layout, "9.9"));
    assert!(!c.layout.library("org/ejemplo/lib/1/lib-1.jar").exists());
    assert_eq!(fake.hits("/files/lib.jar"), 3, "1 intento + 2 reintentos");
    assert!(walk(dir.path()).iter().all(|p| !p.ends_with(".part")));
}

#[tokio::test]
async fn retries_when_the_server_fails_once() {
    let fake = start().await;
    fake.files.lock().unwrap().flaky.insert("/files/client.jar".into(), 1);
    let dir = tempfile::tempdir().unwrap();
    let c = ctx(&fake.base, dir.path());
    install::install_version(&c, "9.9", &Silent, &CancellationToken::new()).await.unwrap();
    assert_eq!(fake.hits("/files/client.jar"), 2);
}

#[tokio::test]
async fn cancel_and_unknown_version() {
    let fake = start().await;
    let dir = tempfile::tempdir().unwrap();
    let c = ctx(&fake.base, dir.path());
    let token = CancellationToken::new();
    token.cancel();
    let err = install::install_version(&c, "9.9", &Silent, &token).await.unwrap_err();
    assert_eq!(err.code(), "cancelled");
    assert!(!install::is_installed(&c.layout, "9.9"));

    let err = install::install_version(&c, "1.0.no", &Silent, &CancellationToken::new()).await.unwrap_err();
    assert_eq!(err.code(), "unknown_version");
    let err = install::install_version(&c, "../fuera", &Silent, &CancellationToken::new()).await.unwrap_err();
    assert_eq!(err.code(), "unknown_version");
}

#[tokio::test]
async fn shows_the_saved_list_without_connection() {
    let fake = start().await;
    let dir = tempfile::tempdir().unwrap();
    let online = mojang::manifest(&ctx(&fake.base, dir.path())).await.unwrap();
    assert!(!online.from_cache);

    // Un puerto donde no escucha nadie: sin conexión.
    let closed = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://{}", l.local_addr().unwrap())
    };
    let offline = mojang::manifest(&ctx(&closed, dir.path())).await.unwrap();
    assert!(offline.from_cache);
    assert_eq!(offline.manifest.latest.release, "9.9");

    let empty = tempfile::tempdir().unwrap();
    let err = mojang::manifest(&ctx(&closed, empty.path())).await.err().unwrap();
    assert_eq!(err.code(), "network");
}

#[tokio::test]
async fn installs_java_with_links_and_executable() {
    let fake = start().await;
    let dir = tempfile::tempdir().unwrap();
    let c = ctx(&fake.base, dir.path());
    let offer = java::offer(&c, "java-runtime-delta").await.unwrap();
    assert_eq!(offer.version_name, "21.0.13");
    assert_eq!(offer.download_size, (b"#!/bin/sh\necho java".len() + b"modulos".len()) as u64);

    assert_eq!(java::installed(&c.layout, &c.platform, "java-runtime-delta"), None);
    let bin = java::install_java(&c, "java-runtime-delta", &Silent, &CancellationToken::new()).await.unwrap();
    assert!(bin.is_file());
    assert_eq!(java::installed(&c.layout, &c.platform, "java-runtime-delta").as_deref(), Some("21.0.13"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&bin).unwrap().permissions().mode() & 0o111, 0o111);
        let link = c.layout.runtime_dir("java-runtime-delta").join("legal/LICENSE");
        assert_eq!(std::fs::read(link).unwrap(), b"modulos");
    }
    let err = java::offer(&c, "java-runtime-zeta").await.unwrap_err();
    assert_eq!(err.code(), "no_java_for_platform");
}

#[tokio::test]
async fn remove_keeps_shared_files() {
    let fake = start().await;
    let dir = tempfile::tempdir().unwrap();
    let c = ctx(&fake.base, dir.path());
    install::install_version(&c, "9.9", &Silent, &CancellationToken::new()).await.unwrap();
    install::remove_version(&c.layout, "9.9").await.unwrap();
    assert!(!install::is_installed(&c.layout, "9.9"));
    assert!(install::installed_versions(&c.layout).is_empty());
    assert!(c.layout.library("org/ejemplo/lib/1/lib-1.jar").is_file(), "las bibliotecas se comparten");
    install::remove_version(&c.layout, "9.9").await.unwrap(); // quitar dos veces no falla
}

fn walk(dir: &std::path::Path) -> Vec<String> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(walk(&p));
        } else {
            out.push(p.to_string_lossy().into_owned());
        }
    }
    out
}
