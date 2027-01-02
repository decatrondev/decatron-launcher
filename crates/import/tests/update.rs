//! Actualizar un modpack contra un Modrinth falso local (sin red real): mundos y opciones intactos, mods de la
//! persona, quitados y apagados, ajustes que cambiaron los dos, copia completa, y vuelta atrás si falla la
//! descarga, el cambio o se cierra la app a la mitad.

use axum::extract::{Path as AxPath, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use launcher_core::instance::PackOrigin;
use launcher_core::layout::Layout;
use launcher_core::loader::{LoaderKind, LoaderRef};
use launcher_import::update::{apply, compare, own_files, prepare, recover, Apply};
use launcher_import::{inspect, recognize, run, Run};
use launcher_instances as inst;
use launcher_meta::download::hex;
use launcher_meta::{Phase, Progress, Reporter, Silent};
use launcher_mods::Modrinth;
use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};
use tokio_util::sync::CancellationToken;

fn sha1(b: &[u8]) -> String {
    hex(&Sha1::digest(b))
}

fn zipped(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    for (name, data) in entries {
        z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(data).unwrap();
    }
    z.finish().unwrap().into_inner()
}

struct Data {
    /// Dirección (sin servidor) → contenido.
    files: Mutex<HashMap<String, Vec<u8>>>,
    /// Huella → versión.
    hashes: HashMap<String, Value>,
    packs: Vec<Value>,
}
type Shared = Arc<Data>;

async fn file(State(d): State<Shared>, AxPath(path): AxPath<String>) -> Response {
    match d.files.lock().unwrap().get(&path) {
        Some(b) => b.clone().into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn by_hashes(State(d): State<Shared>, Json(b): Json<Value>) -> Json<Value> {
    let found = b["hashes"].as_array().unwrap().iter().filter_map(|h| Some((h.as_str()?.to_string(), d.hashes.get(h.as_str()?)?.clone()))).collect();
    Json(Value::Object(found))
}

const MC: &str = "1.21.4";
const MC2: &str = "26.3";

struct World {
    _dir: tempfile::TempDir,
    l: Layout,
    m: Modrinth,
    d: Shared,
    folder: String,
}

fn mod_url(project: &str, name: &str) -> String {
    format!("data/{project}/versions/v/{name}")
}

/// Un mod de Modrinth: (proyecto, archivo). Su contenido es su nombre.
fn listed(files: &[(&str, &str, &str)]) -> Vec<Value> {
    files
        .iter()
        .map(|(project, path, need)| {
            let name = path.rsplit('/').next().unwrap();
            json!({ "path": path, "hashes": { "sha1": sha1(name.as_bytes()), "sha512": "0".repeat(128) }, "env": { "client": need, "server": "required" },
                    "downloads": [format!("https://cdn.modrinth.com/{}", mod_url(project, name))], "fileSize": name.len() })
        })
        .collect()
}

fn mrpack(version: &str, mc: &str, files: &[(&str, &str, &str)], overrides: &[(&str, &str)]) -> Vec<u8> {
    let index = json!({ "formatVersion": 1, "game": "minecraft", "versionId": version, "name": "Serie",
        "dependencies": { "minecraft": mc, "fabric-loader": "0.16.10" }, "files": listed(files) })
    .to_string();
    let names: Vec<String> = overrides.iter().map(|(p, _)| format!("overrides/{p}")).collect();
    let mut all: Vec<(&str, &[u8])> = vec![("modrinth.index.json", index.as_bytes())];
    all.extend(names.iter().zip(overrides).map(|(n, (_, b))| (n.as_str(), b.as_bytes())));
    zipped(&all)
}

const OLD: &[(&str, &str, &str)] = &[
    ("Aa", "mods/a-1.jar", "required"),
    ("Bb", "mods/b-1.jar", "required"),
    ("Cc", "mods/c-1.jar", "required"),
    ("Dd", "mods/d-1.jar", "required"),
    ("Oo", "mods/o-1.jar", "optional"),
    ("Rr", "resourcepacks/r_1.zip", "required"),
];
const NEW: &[(&str, &str, &str)] = &[
    ("Aa", "mods/a-2.jar", "required"),
    ("Bb", "mods/b-2.jar", "required"),
    ("Cc", "mods/c-2.jar", "required"),
    ("Mm", "mods/m-2.jar", "required"),
    ("Nn", "mods/n-1.jar", "required"),
    ("Oo", "mods/o-2.jar", "optional"),
    ("Rr", "resourcepacks/r_2.zip", "required"),
];

/// La instancia instalada con la versión vieja y después usada: apagó b, quitó c, agregó m y otro propio.
async fn world() -> World {
    let packs = [
        ("P1", mrpack("1.0", MC, OLD, &[("config/igual.txt", "1"), ("config/autor.txt", "1"), ("config/ambos.txt", "1"), ("config/sale.txt", "1"), ("options.txt", "del pack")])),
        ("P2", mrpack("2.0", MC2, NEW, &[("config/igual.txt", "1"), ("config/autor.txt", "2"), ("config/ambos.txt", "2"), ("config/nuevo.txt", "1"), ("options.txt", "otro del pack")])),
    ];
    let mut files = HashMap::new();
    let mut hashes = HashMap::new();
    for (project, path, _) in OLD.iter().chain(NEW).chain(&[("Mm", "mods/m-1.jar", "required"), ("Xx", "mods/x-1.jar", "required")]) {
        let name = path.rsplit('/').next().unwrap();
        files.insert(mod_url(project, name), name.as_bytes().to_vec());
        hashes.insert(sha1(name.as_bytes()), json!({ "id": format!("v-{name}"), "project_id": project, "version_number": "1", "version_type": "release", "game_versions": [MC], "loaders": ["fabric"] }));
    }
    let mut versions = vec![];
    for (n, (id, bytes)) in packs.iter().enumerate() {
        let v = json!({ "id": id, "project_id": "Pack", "version_number": id, "version_type": "release", "game_versions": [MC], "date_published": format!("2026-0{}", n + 1),
            "files": [{ "url": format!("https://cdn.modrinth.com/data/Pack/{id}.mrpack"), "filename": format!("{id}.mrpack"), "primary": true, "size": bytes.len(), "hashes": { "sha1": sha1(bytes) } }] });
        files.insert(format!("data/Pack/{id}.mrpack"), bytes.clone());
        hashes.insert(sha1(bytes), v.clone());
        versions.push(v);
    }
    let d: Shared = Arc::new(Data { files: Mutex::new(files), hashes, packs: versions });
    let app = Router::new()
        .route("/project/{id}/version", get(|State(d): State<Shared>| async move { Json(d.packs.clone()) }))
        .route("/projects", get(|| async { Json(json!([{ "id": "Aa", "slug": "a", "title": "Mod A" }])) }))
        .route("/version_files", post(by_hashes))
        .route("/{*path}", get(file))
        .with_state(d.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let mut m = Modrinth::new("prueba", &base);
    m.file_base = Some(base.clone());

    let dir = tempfile::tempdir().unwrap();
    let l = Layout::new(dir.path().join("data"));
    let path = dir.path().join("viejo.mrpack");
    std::fs::write(&path, &packs[0].1).unwrap();
    let c = CancellationToken::new();
    let v = recognize(&m, &path, &c).await.expect("Modrinth lo reconoce por su huella");
    assert_eq!((v.project_id.as_str(), v.id.as_str()), ("Pack", "P1"));
    let src = inspect(&path).unwrap();
    let staged = inst::stage(&l, "Serie").unwrap();
    run(&src, &staged.game_dir(&l), Run { client: &m.client, optional: &["mods/o-1.jar".into()], file_base: Some(&base) }, Arc::new(Silent), &c).await.unwrap();
    let origin = PackOrigin { source: "modrinth".into(), name: "Serie".into(), version: Some("1.0".into()), project_id: Some(v.project_id), version_id: Some(v.id) };
    let i = inst::commit(&l, &staged, MC, Some(LoaderRef { kind: LoaderKind::Fabric, version: "0.16.9".into() }), Default::default(), Some(origin), 1).unwrap();

    let g = l.instance_game_dir(&i.folder);
    std::fs::rename(g.join("mods/b-1.jar"), g.join("mods/b-1.jar.disabled")).unwrap();
    std::fs::remove_file(g.join("mods/c-1.jar")).unwrap();
    std::fs::write(g.join("mods/m-1.jar"), "m-1.jar").unwrap();
    std::fs::write(g.join("mods/x-1.jar"), "x-1.jar").unwrap();
    std::fs::write(g.join("mods/casero.jar"), "hecho en casa").unwrap();
    std::fs::create_dir_all(g.join("saves/Mundo")).unwrap();
    std::fs::write(g.join("saves/Mundo/level.dat"), "mundo").unwrap();
    std::fs::write(g.join("options.txt"), "fov:1.0\nresourcePacks:[\"vanilla\",\"file/r_1.zip\"]\n").unwrap();
    std::fs::write(g.join("config/igual.txt"), "mio").unwrap();
    std::fs::write(g.join("config/ambos.txt"), "mio").unwrap();
    World { _dir: dir, l, m, d, folder: i.folder }
}

/// Todos los archivos de la instancia con su contenido (sin los índices de mods, que son una ayuda).
fn tree(dir: &Path) -> BTreeMap<String, String> {
    fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<String, String>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(base, &p, out);
            } else {
                out.insert(p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/"), String::from_utf8_lossy(&std::fs::read(&p).unwrap()).into_owned());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out.retain(|k, _| !["mods.json", "resourcepacks.json", "shaderpacks.json"].contains(&k.as_str()));
    out
}

fn no_leftovers(w: &World) {
    let names: Vec<String> = std::fs::read_dir(w.l.instances_dir()).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names, [w.folder.as_str()]);
}

fn opts(backup: Option<&str>) -> Apply<'_> {
    Apply { loader: Some(LoaderRef { kind: LoaderKind::Fabric, version: "0.16.10".into() }), backup, now: 2 }
}

#[tokio::test]
async fn updates_and_keeps_what_belongs_to_the_person() {
    let w = world().await;
    let c = CancellationToken::new();
    let i = inst::load(&w.l, &w.folder).unwrap();
    let before = tree(&w.l.instance_dir(&w.folder));
    let p = prepare(&w.m, &w.l, &i, "P2", &[], &c).await.unwrap();
    assert_eq!(before, tree(&w.l.instance_dir(&w.folder)), "mirar no cambia nada");
    let names = |v: &[launcher_core::packup::Line]| v.iter().map(|x| x.to.clone().or(x.from.clone()).unwrap()).collect::<Vec<_>>();
    let ch = &p.changes;
    assert_eq!(names(&ch.updated), ["a-2.jar", "b-2.jar", "m-2.jar", "o-2.jar", "r_2.zip"]);
    assert_eq!((names(&ch.added), names(&ch.removed), names(&ch.left_out)), (vec!["n-1.jar".to_string()], vec!["d-1.jar".to_string()], vec!["c-2.jar".to_string()]));
    assert_eq!(p.title(&ch.updated[0]), Some("Mod A"));
    assert_eq!(p.unfit, ["casero.jar", "x-1.jar"]);
    assert_eq!(ch.save, ["config/ambos.txt"]);

    apply(&w.m, &w.l, &p, opts(Some("Serie (antes)")), Arc::new(Silent), &c).await.unwrap();
    let t = tree(&w.l.instance_game_dir(&w.folder));
    let get = |k: &str| t.get(k).map(String::as_str);
    let mods: Vec<&str> = t.keys().filter_map(|k| k.strip_prefix("mods/")).collect();
    assert_eq!(mods, ["a-2.jar", "b-2.jar.disabled", "casero.jar", "m-2.jar", "n-1.jar", "o-2.jar", "x-1.jar"]);
    assert_eq!(get("saves/Mundo/level.dat"), Some("mundo"));
    // De las opciones solo cambia el nombre del paquete activo, que ahora es otro archivo.
    assert_eq!(get("options.txt"), Some("fov:1.0\nresourcePacks:[\"vanilla\",\"file/r_2.zip\"]\n"));
    assert_eq!((get("config/igual.txt"), get("config/autor.txt"), get("config/ambos.txt")), (Some("mio"), Some("2"), Some("2")));
    assert_eq!((get("config/nuevo.txt"), get("config/sale.txt")), (Some("1"), None));
    assert_eq!(get("launcher-backup/1.0/config/ambos.txt"), Some("mio"));

    let i = inst::load(&w.l, &w.folder).unwrap();
    assert_eq!((i.config.version.as_str(), i.config.loader.as_ref().unwrap().version.as_str()), (MC2, "0.16.10"));
    let o = i.config.pack.unwrap();
    assert_eq!((o.version.as_deref(), o.version_id.as_deref(), o.project_id.as_deref()), (Some("2.0"), Some("P2"), Some("Pack")));
    // La copia es la instancia de antes, entera.
    let copy = inst::list(&w.l).into_iter().find(|x| x.folder != w.folder).unwrap();
    assert_eq!((copy.config.name.as_str(), copy.config.version.as_str()), ("Serie (antes)", MC));
    let game = |t: &BTreeMap<String, String>| t.iter().filter(|(k, _)| k.starts_with("minecraft/")).map(|(k, v)| (k.clone(), v.clone())).collect::<Vec<_>>();
    assert_eq!(game(&tree(&w.l.instance_dir(&copy.folder))), game(&before));
    assert_eq!(std::fs::read_dir(w.l.instances_dir()).unwrap().count(), 2, "sin carpetas de trabajo");
}

/// Cancela al llegar a esa etapa.
struct CancelAt(Phase, CancellationToken);
impl Reporter for CancelAt {
    fn phase(&self, p: Phase) {
        if p == self.0 {
            self.1.cancel();
        }
    }
    fn progress(&self, _: Progress) {}
}

#[tokio::test]
async fn a_failed_download_or_a_cancel_changes_nothing() {
    let w = world().await;
    let c = CancellationToken::new();
    let i = inst::load(&w.l, &w.folder).unwrap();
    let before = tree(&w.l.instance_dir(&w.folder));
    let p = prepare(&w.m, &w.l, &i, "P2", &["mods/o-2.jar".into()], &c).await.unwrap();
    for at in [Phase::Files, Phase::Finishing] {
        let stop = CancellationToken::new();
        let e = apply(&w.m, &w.l, &p, opts(Some("Copia")), Arc::new(CancelAt(at, stop.clone())), &stop).await.unwrap_err();
        assert_eq!(e.code(), "cancelled");
        assert_eq!(before, tree(&w.l.instance_dir(&w.folder)));
        no_leftovers(&w);
    }
    // Llega otro contenido que el publicado.
    w.d.files.lock().unwrap().insert(mod_url("Nn", "n-1.jar"), b"alterar".to_vec());
    let e = apply(&w.m, &w.l, &p, opts(None), Arc::new(Silent), &c).await.unwrap_err();
    assert_eq!(e.code(), "hash");
    assert_eq!(before, tree(&w.l.instance_dir(&w.folder)));
    no_leftovers(&w);
}

#[tokio::test]
async fn a_failure_in_the_middle_of_the_change_is_undone() {
    let w = world().await;
    let c = CancellationToken::new();
    let i = inst::load(&w.l, &w.folder).unwrap();
    let p = prepare(&w.m, &w.l, &i, "P2", &[], &c).await.unwrap();
    // Entre el resumen y el cambio desaparece un archivo que había que mover: falla con otros ya movidos.
    let g = w.l.instance_game_dir(&w.folder);
    std::fs::remove_file(g.join("config/sale.txt")).unwrap();
    let before = tree(&w.l.instance_dir(&w.folder));
    assert_eq!(apply(&w.m, &w.l, &p, opts(Some("Copia")), Arc::new(Silent), &c).await.unwrap_err().code(), "disk");
    assert_eq!(before, tree(&w.l.instance_dir(&w.folder)));
    no_leftovers(&w);
}

/// Un loader que no se puede guardar falla después de mover todo: se deshace por completo.
#[tokio::test]
async fn a_failure_after_moving_everything_is_undone() {
    let w = world().await;
    let c = CancellationToken::new();
    let i = inst::load(&w.l, &w.folder).unwrap();
    let before = tree(&w.l.instance_dir(&w.folder));
    let p = prepare(&w.m, &w.l, &i, "P2", &[], &c).await.unwrap();
    let bad = Apply { loader: Some(LoaderRef { kind: LoaderKind::Fabric, version: "../x".into() }), backup: Some("Copia"), now: 2 };
    apply(&w.m, &w.l, &p, bad, Arc::new(Silent), &c).await.unwrap_err();
    assert_eq!(before, tree(&w.l.instance_dir(&w.folder)));
    no_leftovers(&w);
}

/// La app se cerró a la fuerza en cualquier punto del cambio: al abrirla, la instancia está como antes.
#[test]
fn a_forced_close_is_undone_when_opening() {
    // Cuántos de los cuatro pasos alcanzó a hacer.
    for done in 0..=4 {
        let dir = tempfile::tempdir().unwrap();
        let l = Layout::new(dir.path());
        let i = inst::create(&l, "Serie", MC, None, 1).unwrap();
        let (g, work) = (l.instance_game_dir(&i.folder), l.instances_dir().join(format!(".actualizando-{}", i.folder)));
        for d in [g.join("mods"), work.join("old/mods"), work.join("new/mods")] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(g.join("mods/a.jar"), "viejo").unwrap();
        std::fs::write(g.join("mods/B.jar"), "viejo b").unwrap();
        let before = tree(&l.instance_dir(&i.folder));
        std::fs::copy(l.instance_config(&i.folder), work.join("instance.json")).unwrap();
        std::fs::write(work.join("journal.json"), json!({ "moved": ["mods/a.jar", "mods/B.jar"], "created": ["mods/a.jar", "mods/c.jar"], "saved": "launcher-backup/1" }).to_string()).unwrap();
        let steps: [&dyn Fn(); 4] = [
            &|| {
                std::fs::create_dir_all(g.join("launcher-backup/1")).unwrap();
                std::fs::write(g.join("launcher-backup/1/x"), "x").unwrap();
            },
            &|| std::fs::rename(g.join("mods/a.jar"), work.join("old/mods/a.jar")).unwrap(),
            &|| std::fs::rename(g.join("mods/B.jar"), work.join("old/mods/B.jar")).unwrap(),
            &|| {
                std::fs::write(g.join("mods/a.jar"), "nuevo").unwrap();
                std::fs::write(g.join("mods/c.jar"), "nuevo c").unwrap();
                std::fs::write(l.instance_config(&i.folder), "{}").unwrap();
            },
        ];
        steps.iter().take(done).for_each(|s| s());
        recover(&l);
        assert_eq!(before, tree(&l.instance_dir(&i.folder)), "tras {done} pasos");
        assert!(!work.exists());
        assert!(!g.join("launcher-backup").exists());
    }
}

/// Un modpack que no está en Modrinth: se compara con el archivo guardado, y también se puede volver a la versión anterior.
#[tokio::test]
async fn a_pack_from_outside_modrinth_goes_forward_and_back() {
    let w = world().await;
    let c = CancellationToken::new();
    let extra = [("mods/propio.jar", "del streamer"), ("mods/1.21/otro.jar", "x"), ("shaderpacks/s.zip", "s"), ("config/a.zip", "ajuste"), ("config/autor.txt", "2")];
    let path = |id: &str| w._dir.path().join(format!("{id}.mrpack"));
    let write = |id: &str, b: Vec<u8>| std::fs::write(path(id), b).unwrap();
    let fill = || {
        write("1", mrpack("v1", MC, OLD, &[("config/autor.txt", "1")]));
        write("2", mrpack("v2", MC, NEW, &extra));
    };
    fill();
    let mut names: Vec<String> = own_files(&path("2")).unwrap().into_iter().map(|o| o.path).collect();
    names.sort();
    assert_eq!(names, ["mods/1.21/otro.jar", "mods/propio.jar", "shaderpacks/s.zip"]);

    let origin = PackOrigin { source: "decatron".into(), name: "Serie".into(), version: Some("v1".into()), project_id: Some("series-abcdefghij".into()), version_id: Some("1".into()) };
    inst::set_pack(&w.l, &w.folder, MC, Some(LoaderRef { kind: LoaderKind::Fabric, version: "0.16.9".into() }), origin).unwrap();
    let g = w.l.instance_game_dir(&w.folder);
    let step = async |from: &str, to: &str| {
        let i = inst::load(&w.l, &w.folder).unwrap();
        let p = compare(&w.m, &w.l, &i, (path(from), path(to)), to, &[], &c).await.unwrap();
        apply(&w.m, &w.l, &p, opts(None), Arc::new(Silent), &c).await.unwrap();
        p.clean();
        fill();
        let o = inst::load(&w.l, &w.folder).unwrap().config.pack.unwrap();
        assert_eq!((o.source.as_str(), o.project_id.as_deref(), o.version_id.as_deref()), ("decatron", Some("series-abcdefghij"), Some(to)));
    };
    step("1", "2").await;
    assert!(g.join("mods/propio.jar").is_file() && g.join("mods/a-2.jar").is_file() && !g.join("mods/a-1.jar").exists());
    step("2", "1").await;
    assert!(!g.join("mods/propio.jar").exists() && g.join("mods/a-1.jar").is_file() && !g.join("mods/a-2.jar").exists());
    assert_eq!(std::fs::read_to_string(g.join("saves/Mundo/level.dat")).unwrap(), "mundo");
    assert!(g.join("mods/casero.jar").is_file(), "lo de la persona se queda");
}
