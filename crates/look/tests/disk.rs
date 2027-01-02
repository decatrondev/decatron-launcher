//! El aspecto de una serie, de un Decatron falso a la carpeta que lee el mod.

use axum::{extract::Path, http::StatusCode, routing::get, Router};
use launcher_auth::series::GameLook;
use launcher_core::layout::Layout;
use launcher_core::loader::{LoaderKind, LoaderRef};
use launcher_core::platform::Os;
use launcher_look::{clean, ended, has_live, save, save_live, start, Start};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

const CODE: &str = "abcdefghij";
const A: &str = "game-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.png";
const B: &str = "game-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.png";
const SONG: &str = "game-cccccccccccccccccccccccccccccccc.ogg";
const FAKE: &str = "game-dddddddddddddddddddddddddddddddd.ogg";
const GONE: &str = "game-00000000000000000000000000000000.png";

fn picture(format: image::ImageFormat, side: u32) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgba8(side, side / 2).write_to(&mut out, format).unwrap();
    out.into_inner()
}

async fn site() -> (String, Arc<AtomicUsize>) {
    let hits = Arc::new(AtomicUsize::new(0));
    let h = hits.clone();
    let app = Router::new().route("/i/{f}", get(move |Path(f): Path<String>| {
        h.fetch_add(1, Ordering::SeqCst);
        async move {
            match f.as_str() {
                "logo.webp" => (StatusCode::OK, picture(image::ImageFormat::WebP, 800)),
                SONG => (StatusCode::OK, b"OggS musica".to_vec()),
                GONE => (StatusCode::NOT_FOUND, vec![]),
                _ => (StatusCode::OK, picture(image::ImageFormat::Png, 8)),
            }
        }
    }));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = format!("http://{}/i/", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    (at, hits)
}

fn look(at: &str, design: Option<Value>) -> GameLook {
    GameLook { name: "Islas \\ de\nAna".into(), accent: Some("#22c55e".into()), logo_url: Some(format!("{at}logo.webp")), images: at.into(), design, live: None }
}

fn design(srcs: &[&str]) -> Value {
    let parts: Vec<_> = srcs.iter().map(|s| json!({"type": "image", "src": s})).collect();
    json!({"v": 1, "background": {"layers": [{"src": "cine-bg0.png"}]}, "screens": {"menu": {"parts": parts, "x": {"font": "Press Start 2P"}}}})
}

#[tokio::test]
async fn la_cancion_se_guarda_y_si_falla_no_estorba() {
    let (at, hits) = site().await;
    let dir = tempfile::tempdir().unwrap();
    let (l, c) = (Layout::new(dir.path()), reqwest::Client::new());
    let f = l.looks_dir().join(CODE);
    let with = |song: &str| {
        let mut d = design(&[A]);
        d["music"] = json!({"src": song, "volume": 60, "screens": ["menu"]});
        look(&at, Some(d))
    };
    save(&c, &l, CODE, &with(SONG)).await.unwrap();
    assert!(f.join(SONG).is_file());
    let n = hits.load(Ordering::SeqCst);
    // El silencio que eligió la persona sobrevive, y la canción no se vuelve a bajar.
    std::fs::write(f.join("muted"), "").unwrap();
    save(&c, &l, CODE, &with(SONG)).await.unwrap();
    assert!(f.join("muted").is_file());
    assert_eq!(hits.load(Ordering::SeqCst), n);
    // Lo que llega no es una canción: el diseño queda y la canción anterior se borra.
    save(&c, &l, CODE, &with(FAKE)).await.unwrap();
    assert!(!f.join(FAKE).exists() && !f.join(SONG).exists() && f.join(A).is_file());
    assert!(std::fs::read_to_string(f.join("design.json")).unwrap().contains(FAKE));
}

#[tokio::test]
async fn guarda_cambia_y_borra() {
    let (at, hits) = site().await;
    let dir = tempfile::tempdir().unwrap();
    let (l, c) = (Layout::new(dir.path()), reqwest::Client::new());
    let f = l.looks_dir().join(CODE);
    save(&c, &l, CODE, &look(&at, Some(design(&[A, "logo.png", "../../fuera.png"])))).await.unwrap();
    for file in ["design.json", "look.properties", "logo.png", "cine-bg0.png", A, "fonts/Inter-400.ttf", "fonts/Inter-700.ttf", "fonts/PressStart2P-400.ttf"] {
        assert!(f.join(file).is_file(), "{file}");
    }
    assert!(!f.join("fonts/Anton-400.ttf").exists() && !dir.path().join("fuera.png").exists());
    assert_eq!(std::fs::read_to_string(f.join("look.properties")).unwrap(), "name=Islas \\\\ deAna\naccent=#22c55e\n");
    let logo = image::load_from_memory_with_format(&std::fs::read(f.join("logo.png")).unwrap(), image::ImageFormat::Png).unwrap();
    assert_eq!((logo.width(), logo.height()), (512, 256));
    assert_eq!(hits.load(Ordering::SeqCst), 2);

    // Otra vez lo mismo: no baja nada.
    save(&c, &l, CODE, &look(&at, Some(design(&[A, "logo.png"])))).await.unwrap();
    assert_eq!(hits.load(Ordering::SeqCst), 2);

    // Si falta una imagen sigue el diseño de antes, completo.
    let before = std::fs::read(f.join("design.json")).unwrap();
    assert!(save(&c, &l, CODE, &look(&at, Some(design(&[B, GONE])))).await.is_err());
    assert_eq!(std::fs::read(f.join("design.json")).unwrap(), before);
    assert!(f.join(A).is_file());

    // Un diseño nuevo borra lo que ya no usa.
    save(&c, &l, CODE, &look(&at, Some(design(&[B])))).await.unwrap();
    assert!(f.join(B).is_file() && !f.join(A).exists() && !f.join("logo.png").exists());

    // Apagado: no queda nada. Y otra vez no falla.
    save(&c, &l, CODE, &look(&at, None)).await.unwrap();
    assert!(!f.exists());
    save(&c, &l, CODE, &look(&at, None)).await.unwrap();
}

#[tokio::test]
async fn los_datos_en_vivo() {
    let (at, _) = site().await;
    let dir = tempfile::tempdir().unwrap();
    let (l, c) = (Layout::new(dir.path()), reqwest::Client::new());
    let f = l.looks_dir().join(CODE).join("live.json");
    let read = || serde_json::from_slice::<Value>(&std::fs::read(&f).unwrap()).unwrap();
    assert!(save_live(&l, CODE, &json!({})).is_err() && !has_live(&l, CODE), "sin aspecto guardado");
    save(&c, &l, CODE, &look(&at, Some(design(&[])))).await.unwrap();
    assert!(!f.exists() && !has_live(&l, CODE));

    save(&c, &l, CODE, &look(&at, Some(json!({"v": 1, "screens": {"menu": {"parts": [{"type": "panel", "bind": "event"}]}}})))).await.unwrap();
    assert!(has_live(&l, CODE), "con solo el próximo evento también se renuevan");
    let mut new = look(&at, Some(json!({"v": 1, "screens": {"menu": {"parts": [{"type": "panel", "bind": "news"}]}}})));
    new.live = Some(json!({"news": [{"text": {"es": "Hoy"}}]}));
    save(&c, &l, CODE, &new).await.unwrap();
    assert!(has_live(&l, CODE));
    assert_eq!(read(), new.live.clone().unwrap());
    // Lo mismo otra vez: cambia la fecha, que es con la que el juego sabe si sigue al día.
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(600);
    std::fs::File::options().write(true).open(&f).unwrap().set_modified(old).unwrap();
    save_live(&l, CODE, &new.live.clone().unwrap()).unwrap();
    assert!(std::fs::metadata(&f).unwrap().modified().unwrap() > old + std::time::Duration::from_secs(300));
    // Lo que no sirve no reemplaza lo bueno.
    assert!(save_live(&l, CODE, &json!([1])).is_err() && save_live(&l, CODE, &json!({"news": "x".repeat(70_000)})).is_err());
    assert_eq!(read(), new.live.clone().unwrap());
    // Un Decatron que no los conoce: no quedan los de antes.
    new.live = None;
    save(&c, &l, CODE, &new).await.unwrap();
    assert!(!f.exists());
}

#[tokio::test]
async fn como_se_abre() {
    let (at, _) = site().await;
    let dir = tempfile::tempdir().unwrap();
    let (l, c) = (Layout::new(dir.path()), reqwest::Client::new());
    let fabric = |v: &str| LoaderRef { kind: LoaderKind::Fabric, version: v.into() };
    let open = |mc: &str, loader: Option<LoaderRef>, user: &[String]| start(&l, CODE, mc, loader.as_ref(), user, Os::Linux);
    let new = || Some(fabric("0.20.1"));
    assert_eq!(open("26.4.1", new(), &[]), Start::Without, "sin aspecto guardado");
    save(&c, &l, CODE, &look(&at, Some(design(&[])))).await.unwrap();
    let Start::With(a) = open("26.4.1", new(), &["-Dfabric.addMods=/mio.jar".into()]) else { panic!() };
    assert!(a.game.is_empty());
    assert_eq!(a.jvm[0], format!("-Ddecatron.look={}", l.looks_dir().join(CODE).display()));
    assert_eq!(a.jvm[1], format!("-Dfabric.addMods=/mio.jar:{}", l.looks_dir().join("look-fabric-26.4.1.jar").display()));
    assert!(l.looks_dir().join("look-fabric-26.4.1.jar").is_file());
    let neo = Some(LoaderRef { kind: LoaderKind::NeoForge, version: "1".into() });
    let Start::With(a) = open("26.4.1", neo.clone(), &[]) else { panic!() };
    assert_eq!(a.jvm[1], format!("-Dfml.modFolders=decatron_look%%{}", l.looks_dir().join("look-neoforge-26.4.1.jar").display()));
    for (mc, kind) in [("1.20.1", LoaderKind::Forge), ("1.21.1", LoaderKind::NeoForge)] {
        let Start::With(a) = open(mc, Some(LoaderRef { kind, version: "1".into() }), &[]) else { panic!() };
        let (name, root) = (format!("look-{}-{mc}", kind.as_str()), l.looks_dir().join("maven"));
        assert_eq!((a.jvm.len(), &a.game[..]), (1, &["--fml.mavenRoots", root.to_str().unwrap(), "--fml.mods", &format!("net.decatron:{name}:1")].map(String::from)[..]));
        assert!(root.join(format!("net/decatron/{name}/1/{name}-1.jar")).is_file());
    }
    for (mc, loader) in [("1.20.1", neo), ("26.3", new()), ("26.4.1", None), ("26.4.1", Some(fabric("0.14.9"))), ("26.4.1", Some(LoaderRef { kind: LoaderKind::Quilt, version: "1".into() }))] {
        assert_eq!(open(mc, loader, &[]), Start::Without);
    }

    // No llegó a abrir: la próxima va sin el aspecto; si tampoco así, vuelve.
    let with = open("26.4.1", new(), &[]);
    ended(&l, CODE, &with, false);
    assert!(matches!(open("26.4.1", new(), &[]), Start::With(_)));
    ended(&l, CODE, &with, true);
    assert_eq!(open("26.4.1", new(), &[]), Start::Skipped);
    ended(&l, CODE, &Start::Skipped, false);
    assert_eq!(open("26.4.1", new(), &[]), Start::Skipped, "sin el aspecto abre bien: sigue sin él");
    ended(&l, CODE, &Start::Skipped, true);
    assert!(matches!(open("26.4.1", new(), &[]), Start::With(_)));
    // Un diseño nuevo se vuelve a probar.
    ended(&l, CODE, &with, true);
    save(&c, &l, CODE, &look(&at, Some(design(&["cine-bg1.png"])))).await.unwrap();
    assert!(matches!(open("26.4.1", new(), &[]), Start::With(_)));

    clean(&l, &[CODE.into()]);
    assert!(l.looks_dir().join(CODE).is_dir());
    clean(&l, &[]);
    assert!(!l.looks_dir().join(CODE).exists() && l.looks_dir().join("look-fabric-26.4.1.jar").is_file());
}
