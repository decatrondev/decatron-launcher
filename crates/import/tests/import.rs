//! Importar contra archivos armados en la prueba y un servidor de archivos falso local (sin red real):
//! `.mrpack` con opcionales, archivos de servidor, servidores no permitidos, rutas inseguras y ajustes
//! en capas; huella mala; instancias de Prism en zip y en carpeta (sin tocar la original); CurseForge
//! y archivos desconocidos.

use axum::extract::{Path as AxPath, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use launcher_core::import::{Blocked, Need};
use launcher_core::instance::Memory;
use launcher_core::layout::Layout;
use launcher_core::loader::LoaderKind;
use launcher_import::{inspect, run, Run, Source};
use launcher_instances as inst;
use launcher_meta::download::hex;
use launcher_meta::{Error, Silent};
use serde_json::json;
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

type Files = Arc<HashMap<String, Vec<u8>>>;

async fn file_h(State(f): State<Files>, AxPath(name): AxPath<String>) -> Response {
    match f.get(&name) {
        Some(b) => b.clone().into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn server(files: HashMap<String, Vec<u8>>) -> String {
    let app = Router::new().route("/data/{name}", get(file_h)).with_state(Arc::new(files));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

fn sha1(b: &[u8]) -> String {
    hex(&Sha1::digest(b))
}

fn zip_of(path: &Path, entries: &[(&str, &[u8])]) {
    let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, data) in entries {
        z.start_file(*name, opts).unwrap();
        z.write_all(data).unwrap();
    }
    z.finish().unwrap();
}

fn pack_file(path: &str, data: &[u8], url: &str, client: &str) -> serde_json::Value {
    json!({
        "path": path,
        "hashes": { "sha1": sha1(data), "sha512": "0".repeat(128) },
        "env": { "client": client, "server": "required" },
        "downloads": [url],
        "fileSize": data.len()
    })
}

fn layout() -> (tempfile::TempDir, Layout) {
    let d = tempfile::tempdir().unwrap();
    let l = Layout::new(d.path().join("data"));
    (d, l)
}

#[tokio::test]
async fn mrpack_downloads_chosen_files_and_layers_overrides() {
    let (d, l) = layout();
    let (a, b, c, s) = (b"mod a".to_vec(), b"mod b".to_vec(), b"mod c".to_vec(), b"server".to_vec());
    let base = server(HashMap::from([("a.jar".into(), a.clone()), ("b.jar".into(), b.clone()), ("c.jar".into(), c.clone()), ("s.jar".into(), s.clone())])).await;
    let index = json!({
        "formatVersion": 1, "game": "minecraft", "versionId": "2.1.0", "name": "Serie de prueba",
        "dependencies": { "minecraft": "1.21.4", "fabric-loader": "0.16.10" },
        "files": [
            pack_file("mods/a.jar", &a, "https://cdn.modrinth.com/data/a.jar", "required"),
            pack_file("mods/b.jar", &b, "https://cdn.modrinth.com/data/b.jar", "optional"),
            pack_file("shaderpacks/c.zip", &c, "https://github.com/data/c.jar", "optional"),
            pack_file("mods/server.jar", &s, "https://cdn.modrinth.com/data/s.jar", "unsupported"),
            pack_file("mods/evil.jar", &s, "https://evil.example/data/s.jar", "required"),
        ]
    });
    let mrpack = d.path().join("serie.mrpack");
    zip_of(
        &mrpack,
        &[
            ("modrinth.index.json", index.to_string().as_bytes()),
            ("overrides/config/x.txt", b"base"),
            ("overrides/options.txt", b"opciones"),
            ("client-overrides/config/x.txt", b"cliente"),
            ("server-overrides/server.properties", b"no"),
            ("overrides/../fuera.txt", b"no"),
        ],
    );

    let src = inspect(&mrpack).unwrap();
    let Source::Mrpack { plan, .. } = &src.source else { panic!("no es mrpack") };
    assert_eq!(plan.name, "Serie de prueba");
    assert_eq!(plan.loader, Some((LoaderKind::Fabric, "0.16.10".into())));
    assert_eq!(plan.files.iter().map(|f| (f.path.as_str(), f.need)).collect::<Vec<_>>(), [
        ("mods/a.jar", Need::Required),
        ("mods/b.jar", Need::Optional),
        ("shaderpacks/c.zip", Need::Optional)
    ]);
    assert_eq!(plan.blocked, [("mods/evil.jar".to_string(), Blocked::Host)]);
    assert_eq!((src.copy_files, src.skipped), (3, 1));

    let staged = inst::stage(&l, &plan.name).unwrap();
    let game = staged.game_dir(&l);
    let optional = vec!["shaderpacks/c.zip".to_string()];
    let client = reqwest::Client::new();
    run(&src, &game, Run { client: &client, optional: &optional, file_base: Some(&base) }, Arc::new(Silent), &CancellationToken::new()).await.unwrap();
    let i = inst::commit(&l, &staged, &plan.minecraft, None, Default::default(), None, 1).unwrap();
    let g = l.instance_game_dir(&i.folder);
    assert_eq!(std::fs::read(g.join("mods/a.jar")).unwrap(), a);
    assert_eq!(std::fs::read(g.join("shaderpacks/c.zip")).unwrap(), c);
    assert!(!g.join("mods/b.jar").exists(), "opcional sin elegir");
    assert!(!g.join("mods/server.jar").exists() && !g.join("mods/evil.jar").exists());
    assert_eq!(std::fs::read_to_string(g.join("config/x.txt")).unwrap(), "cliente");
    assert_eq!(std::fs::read_to_string(g.join("options.txt")).unwrap(), "opciones");
    assert!(!g.join("server.properties").exists());
    assert!(!l.instances_dir().join("fuera.txt").exists() && !g.parent().unwrap().join("fuera.txt").exists());
}

#[tokio::test]
async fn bad_hash_fails_and_leaves_no_instance() {
    let (d, l) = layout();
    let base = server(HashMap::from([("a.jar".into(), b"otro contenido".to_vec())])).await;
    let index = json!({
        "formatVersion": 1, "game": "minecraft", "versionId": "1", "name": "Roto",
        "dependencies": { "minecraft": "1.21.4" },
        "files": [ pack_file("mods/a.jar", b"lo esperado", "https://cdn.modrinth.com/data/a.jar", "required") ]
    });
    let mrpack = d.path().join("roto.mrpack");
    zip_of(&mrpack, &[("modrinth.index.json", index.to_string().as_bytes())]);
    let src = inspect(&mrpack).unwrap();
    let staged = inst::stage(&l, "Roto").unwrap();
    let client = reqwest::Client::new();
    let r = run(&src, &staged.game_dir(&l), Run { client: &client, optional: &[], file_base: Some(&base) }, Arc::new(Silent), &CancellationToken::new()).await;
    assert!(matches!(r, Err(Error::Hash(_))), "{r:?}");
    inst::abort(&l, &staged);
    assert!(inst::list(&l).is_empty());
    assert!(!staged.dir(&l).exists());
}

const CFG: &str = "[General]\nConfigVersion=1.3\nInstanceType=OneSix\nname=Serie vieja\nOverrideMemory=true\nMaxMemAlloc=5120\n";
const PACK: &str = r#"{"formatVersion":1,"components":[{"uid":"net.minecraft","version":"1.20.1"},{"uid":"net.minecraftforge","version":"47.2.0"}]}"#;

#[tokio::test]
async fn prism_zip_copies_the_game_folder() {
    let (d, l) = layout();
    let z = d.path().join("prism.zip");
    zip_of(
        &z,
        &[
            ("Serie/instance.cfg", CFG.as_bytes()),
            ("Serie/mmc-pack.json", PACK.as_bytes()),
            ("Serie/.minecraft/mods/m.jar", b"mod"),
            ("Serie/.minecraft/saves/Mundo/level.dat", b"mundo"),
            ("Serie/.minecraft/../../fuera.txt", b"no"),
            ("Serie/notas.txt", b"fuera de la carpeta del juego"),
        ],
    );
    let src = inspect(&z).unwrap();
    let Source::Mmc { plan, .. } = &src.source else { panic!("no es MultiMC/Prism") };
    assert_eq!((plan.name.as_str(), plan.minecraft.as_str()), ("Serie vieja", "1.20.1"));
    assert_eq!(plan.loader, Some((LoaderKind::Forge, "47.2.0".into())));
    assert_eq!(plan.options.memory, Memory::Fixed { mb: 5120 });
    assert_eq!((src.copy_files, src.skipped), (2, 1));

    let staged = inst::stage(&l, &plan.name).unwrap();
    let client = reqwest::Client::new();
    run(&src, &staged.game_dir(&l), Run { client: &client, optional: &[], file_base: None }, Arc::new(Silent), &CancellationToken::new()).await.unwrap();
    let i = inst::commit(&l, &staged, &plan.minecraft, None, plan.options.clone(), None, 1).unwrap();
    let g = l.instance_game_dir(&i.folder);
    assert_eq!(std::fs::read(g.join("saves/Mundo/level.dat")).unwrap(), b"mundo");
    assert_eq!(std::fs::read(g.join("mods/m.jar")).unwrap(), b"mod");
    assert!(!g.join("notas.txt").exists());
    assert!(!d.path().join("fuera.txt").exists() && !l.root().join("fuera.txt").exists());
}

#[tokio::test]
async fn prism_folder_is_copied_and_left_untouched() {
    let (d, l) = layout();
    let src_dir = d.path().join("prism/instances/Serie");
    std::fs::create_dir_all(src_dir.join("minecraft/config")).unwrap();
    std::fs::create_dir_all(src_dir.join(".minecraft")).unwrap();
    std::fs::write(src_dir.join("instance.cfg"), "name=\nOverrideJavaLocation=true\nJavaPath=/opt/java/bin/java\n").unwrap();
    std::fs::write(src_dir.join("mmc-pack.json"), PACK).unwrap();
    std::fs::write(src_dir.join("minecraft/config/a.toml"), "a=1").unwrap();
    std::fs::write(src_dir.join(".minecraft/no.txt"), "no").unwrap();

    let src = inspect(&src_dir).unwrap();
    let Source::Mmc { plan, .. } = &src.source else { panic!("no es MultiMC/Prism") };
    // Sin nombre en el archivo: el de la carpeta. La ruta de Java de otro programa no se trae.
    assert_eq!(plan.name, "Serie");
    assert_eq!(plan.dropped, ["java_path"]);
    let staged = inst::stage(&l, &plan.name).unwrap();
    let client = reqwest::Client::new();
    run(&src, &staged.game_dir(&l), Run { client: &client, optional: &[], file_base: None }, Arc::new(Silent), &CancellationToken::new()).await.unwrap();
    let i = inst::commit(&l, &staged, &plan.minecraft, None, plan.options.clone(), None, 1).unwrap();
    let g = l.instance_game_dir(&i.folder);
    assert_eq!(std::fs::read_to_string(g.join("config/a.toml")).unwrap(), "a=1");
    assert!(!g.join("no.txt").exists(), "si existen las dos, Prism usa «minecraft»");
    assert!(src_dir.join("minecraft/config/a.toml").is_file() && src_dir.join("instance.cfg").is_file(), "la original queda igual");
}

#[test]
fn curseforge_unknown_and_old_multimc_are_explained() {
    let d = tempfile::tempdir().unwrap();
    let code = |entries: &[(&str, &[u8])]| {
        let p = d.path().join("x.zip");
        zip_of(&p, entries);
        inspect(&p).unwrap_err().code()
    };
    assert_eq!(code(&[("manifest.json", b"{}"), ("overrides/a", b"x")]), "curseforge_needs_key");
    assert_eq!(code(&[("hola.txt", b"x")]), "import_unknown");
    assert_eq!(code(&[("Vieja/instance.cfg", b"InstanceType=Legacy\n")]), "mmc_format");
    let not_zip = d.path().join("nada.mrpack");
    std::fs::write(&not_zip, "no es un zip").unwrap();
    assert_eq!(inspect(&not_zip).unwrap_err().code(), "import_unknown");
}
