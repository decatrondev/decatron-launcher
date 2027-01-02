//! Aspecto de la serie dentro de Minecraft. El launcher guarda el diseño y sus imágenes en `looks/<código>/` y le pasa al
//! juego la carpeta y el mod que lo dibuja. Nada de esto toca la carpeta de la instancia, y si algo falla se juega sin él.

mod files;

use launcher_auth::series::GameLook;
use launcher_core::layout::Layout;
use launcher_core::loader::{LoaderKind, LoaderRef};
use launcher_core::platform::{compare_dotted, Os};
use serde_json::Value;
use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::Duration;

const DESIGN: &str = "design.json";
/// Lo que muestran las partes «en vivo». El mod lo relee y, por su fecha, sabe si sigue al día.
const LIVE: &str = "live.json";
const MAX_LIVE: usize = 64 * 1024;
const NAME: &str = "look.properties";
const LOGO: &str = "logo.png";
/// De qué imagen salió `logo.png`.
const LOGO_FROM: &str = "logo.from";
/// El juego se cerró con error con este diseño.
const FAILED: &str = "failed";
/// La persona silenció la música desde el menú del juego: lo escribe el mod.
const MUTED: &str = "muted";
const MAX_DESIGN: usize = 256 * 1024;
/// El bot no guarda imágenes más pesadas que esto.
const MAX_IMAGE: usize = 32 * 1024 * 1024;
const MAX_IMAGES: usize = 60;
const IMAGE_WAIT: Duration = Duration::from_secs(60);
const LOGO_SIDE: u32 = 512;
/// Fabric Loader más viejo con el que abre el mod.
const FABRIC_MIN: &str = "0.15.0";
/// Cerrarse con error antes de esto cuenta como no haber podido abrir.
pub const EARLY: Duration = Duration::from_secs(120);

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("el diseño no sirve")]
    BadDesign,
    #[error("no se pudo bajar una imagen")]
    Download,
    #[error(transparent)]
    Disk(#[from] std::io::Error),
}

/// Carpeta del aspecto de una serie. `None` si el código no sirve como nombre de carpeta.
fn folder(l: &Layout, code: &str) -> Option<PathBuf> {
    let good = (6..=16).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    good.then(|| l.looks_dir().join(code))
}

/// Una imagen que subió el streamer: `game-<32 hex>.png`. El nombre cambia con el contenido.
fn is_upload(src: &str) -> bool {
    is_file(src, ".png")
}

/// La canción de la serie, ya convertida por el bot.
fn is_song(src: &str) -> bool {
    is_file(src, ".ogg")
}

fn is_file(src: &str, end: &str) -> bool {
    src.strip_prefix("game-").and_then(|s| s.strip_suffix(end)).is_some_and(|h| h.len() == 32 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Lo que usa el diseño: imágenes y letras.
fn uses(v: &Value, images: &mut BTreeSet<String>, fonts: &mut BTreeSet<String>) {
    match v {
        Value::Object(o) => {
            for (k, v) in o {
                match (k.as_str(), v) {
                    ("src", Value::String(s)) => drop(images.insert(s.clone())),
                    ("font", Value::String(s)) => drop(fonts.insert(s.chars().filter(char::is_ascii_alphanumeric).collect())),
                    _ => uses(v, images, fonts),
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|v| uses(v, images, fonts)),
        _ => {}
    }
}

fn write_new(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if std::fs::metadata(path).is_ok_and(|m| m.len() == bytes.len() as u64) && std::fs::read(path).is_ok_and(|b| b == bytes) {
        return Ok(());
    }
    let tmp = path.with_extension("part");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

async fn fetch(client: &reqwest::Client, url: &str) -> Result<Vec<u8>, Error> {
    let get = async {
        let mut r = client.get(url).send().await.ok()?.error_for_status().ok()?;
        let mut all = Vec::new();
        while let Some(c) = r.chunk().await.ok()? {
            if all.len() + c.len() > MAX_IMAGE {
                return None;
            }
            all.extend_from_slice(&c);
        }
        Some(all)
    };
    tokio::time::timeout(IMAGE_WAIT, get).await.ok().flatten().ok_or(Error::Download)
}

/// El logo de la serie es webp y el mod lee PNG.
fn to_png(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut r = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    (limits.max_image_width, limits.max_image_height) = (Some(4096), Some(4096));
    r.limits(limits);
    let img = r.decode().ok()?;
    let img = if img.width().max(img.height()) > LOGO_SIDE { img.thumbnail(LOGO_SIDE, LOGO_SIDE) } else { img };
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

/// Texto de un valor de `.properties`.
fn plain(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect::<String>().trim().replace('\\', "\\\\")
}

/// Deja en el equipo lo que respondió Decatron: baja solo las imágenes que faltan y borra las que ya no se usan. El diseño se
/// cambia al final y de golpe: si algo falla a mitad, sigue el de antes. Sin diseño, borra lo guardado.
pub async fn save(client: &reqwest::Client, l: &Layout, code: &str, look: &GameLook) -> Result<(), Error> {
    let dir = folder(l, code).ok_or(Error::BadDesign)?;
    let Some(design) = &look.design else {
        return match std::fs::remove_dir_all(&dir) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        };
    };
    let text = serde_json::to_vec(design).map_err(|_| Error::BadDesign)?;
    let (mut images, mut fonts) = (BTreeSet::new(), BTreeSet::from(["Inter".to_string()]));
    uses(design, &mut images, &mut fonts);
    if !design.is_object() || text.len() > MAX_DESIGN || images.len() > MAX_IMAGES {
        return Err(Error::BadDesign);
    }
    let fonts_dir = dir.join("fonts");
    std::fs::create_dir_all(&fonts_dir)?;
    for (name, bytes) in files::FONTS.iter().filter(|(n, _)| n.split('-').next().is_some_and(|f| fonts.contains(f))) {
        write_new(&fonts_dir.join(name), bytes)?;
    }
    let mut keep: BTreeSet<&str> = BTreeSet::from([DESIGN, LIVE, NAME, FAILED, MUTED]);
    let mut wanted = Vec::new();
    for src in &images {
        if let Some((name, bytes)) = files::SCENES.iter().find(|(n, _)| n == src) {
            write_new(&dir.join(name), bytes)?;
        } else if is_upload(src) {
            if !dir.join(src).is_file() {
                wanted.push(src.clone());
            }
        } else if is_song(src) {
            // Sin la canción se juega igual: se vuelve a intentar la próxima vez.
            if !dir.join(src).is_file() {
                if let Some(ogg) = fetch(client, &format!("{}{src}", look.images)).await.ok().filter(|b| b.starts_with(b"OggS")) {
                    write_new(&dir.join(src), &ogg)?;
                }
            }
        } else {
            // El logo va aparte; lo demás el mod lo ignora.
            continue;
        }
        keep.insert(src);
    }
    // De a pocas a la vez, para no cargar la conexión.
    for some in wanted.chunks(4) {
        let mut set = tokio::task::JoinSet::new();
        for src in some {
            let (client, url, src) = (client.clone(), format!("{}{src}", look.images), src.clone());
            set.spawn(async move { fetch(&client, &url).await.map(|b| (src, b)) });
        }
        while let Some(r) = set.join_next().await {
            let (src, bytes) = r.map_err(|_| Error::Download)??;
            if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
                return Err(Error::Download);
            }
            write_new(&dir.join(src), &bytes)?;
        }
    }
    if let Some(url) = look.logo_url.as_ref().filter(|_| images.contains(LOGO)) {
        let same = dir.join(LOGO).is_file() && std::fs::read_to_string(dir.join(LOGO_FROM)).is_ok_and(|u| u == *url);
        if !same {
            // Sin logo se ve igual todo lo demás: no se pierde el aspecto por él.
            if let Some(png) = fetch(client, url).await.ok().and_then(|b| to_png(&b)) {
                write_new(&dir.join(LOGO), &png)?;
                write_new(&dir.join(LOGO_FROM), url.as_bytes())?;
            }
        }
        keep.extend([LOGO, LOGO_FROM]);
    }
    let accent = look.accent.as_ref().map(|a| format!("accent={a}\n")).unwrap_or_default();
    write_new(&dir.join(NAME), format!("name={}\n{accent}", plain(&look.name)).as_bytes())?;
    match &look.live {
        Some(v) => write_live(&dir, v)?,
        None => drop(std::fs::remove_file(dir.join(LIVE))),
    }
    write_new(&dir.join(DESIGN), &text)?;
    for e in std::fs::read_dir(&dir)?.flatten() {
        if e.path().is_file() && !e.file_name().to_str().is_some_and(|n| keep.contains(n)) {
            let _ = std::fs::remove_file(e.path());
        }
    }
    Ok(())
}

/// Siempre se escribe de nuevo, aunque sea lo mismo: su fecha dice hasta cuándo vale.
fn write_live(dir: &Path, live: &Value) -> Result<(), Error> {
    let text = serde_json::to_vec(live).map_err(|_| Error::BadDesign)?;
    if !live.is_object() || text.len() > MAX_LIVE {
        return Err(Error::BadDesign);
    }
    let tmp = dir.join("live.part");
    std::fs::write(&tmp, text)?;
    Ok(std::fs::rename(&tmp, dir.join(LIVE))?)
}

/// Renueva los datos en vivo del aspecto guardado, con el juego abierto.
pub fn save_live(l: &Layout, code: &str, live: &Value) -> Result<(), Error> {
    let dir = folder(l, code).filter(|d| d.join(DESIGN).is_file()).ok_or(Error::BadDesign)?;
    write_live(&dir, live)
}

/// Si el diseño guardado tiene alguna parte en vivo: sin ninguna no hay nada que renovar.
pub fn has_live(l: &Layout, code: &str) -> bool {
    let read = || serde_json::from_slice::<Value>(&std::fs::read(folder(l, code)?.join(DESIGN)).ok()?).ok();
    read().is_some_and(|d| binds(&d))
}

fn binds(v: &Value) -> bool {
    match v {
        Value::Object(o) => o.get("bind").and_then(Value::as_str).is_some_and(|b| matches!(b, "server" | "news" | "rules" | "links" | "event")) || o.values().any(binds),
        Value::Array(a) => a.iter().any(binds),
        _ => false,
    }
}

/// Borra los aspectos de series que ya no tienen instancia.
pub fn clean(l: &Layout, codes: &[String]) {
    for e in std::fs::read_dir(l.looks_dir()).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if folder(l, &name).is_some() && e.path().is_dir() && !codes.contains(&name) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// Cambia si cambia el diseño o el launcher.
fn mark(dir: &Path) -> Option<String> {
    let mut h = DefaultHasher::new();
    (env!("CARGO_PKG_VERSION"), std::fs::read(dir.join(DESIGN)).ok()?).hash(&mut h);
    Some(format!("{:016x}", h.finish()))
}

/// Lo que se suma al abrir: a los argumentos de Java y a los del juego, al final de cada uno.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct More {
    pub jvm: Vec<String>,
    pub game: Vec<String>,
}

/// Cómo se abre el juego de una serie.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Start {
    /// Con el aspecto.
    With(More),
    /// La última vez el juego se cerró al abrir: esta vez va sin el aspecto.
    Skipped,
    /// No hay aspecto, o no funciona con esta versión.
    Without,
}

/// `user`: los argumentos de Java de la persona.
pub fn start(l: &Layout, code: &str, minecraft: &str, loader: Option<&LoaderRef>, user: &[String], os: Os) -> Start {
    args(l, code, minecraft, loader, user, os).unwrap_or(Start::Without)
}

fn args(l: &Layout, code: &str, minecraft: &str, loader: Option<&LoaderRef>, user: &[String], os: Os) -> Option<Start> {
    let loader = loader?;
    let jar = files::jar(minecraft, loader.kind)?;
    if loader.kind == LoaderKind::Fabric && compare_dotted(&loader.version, FABRIC_MIN) == Ordering::Less {
        return None;
    }
    let dir = folder(l, code)?;
    let now = mark(&dir)?;
    if std::fs::read_to_string(dir.join(FAILED)).is_ok_and(|m| m == now) {
        return Some(Start::Skipped);
    }
    let (kind, looks) = (loader.kind.as_str(), l.looks_dir());
    let sep = if os == Os::Windows { ';' } else { ':' };
    // Si la persona ya agrega mods así, se suman: Java se queda solo con el último valor.
    let own = |key: &str| user.iter().rev().find_map(|a| a.strip_prefix(key)).filter(|o| !o.is_empty()).map(|o| format!("{o}{sep}")).unwrap_or_default();
    let mut more = More { jvm: vec![format!("-Ddecatron.look={}", dir.to_str()?)], game: Vec::new() };
    if loader.kind == LoaderKind::Fabric || loader.kind == LoaderKind::NeoForge && !minecraft.starts_with("1.") {
        let path = looks.join(format!("look-{kind}-{minecraft}.jar"));
        write_new(&path, jar).ok()?;
        let path = path.to_str()?;
        // Separan los archivos con ese signo; en Windows la unidad («C:») no lo usa.
        if path.contains(sep) {
            return None;
        }
        more.jvm.push(match loader.kind {
            LoaderKind::Fabric => format!("-Dfabric.addMods={}{path}", own("-Dfabric.addMods=")),
            _ => format!("-Dfml.modFolders={}decatron_look%%{path}", own("-Dfml.modFolders=")),
        });
    } else {
        // Forge, y NeoForge hasta la 1.21, buscan el mod en una carpeta ordenada como un repositorio de Maven.
        let (root, name) = (looks.join("maven"), format!("look-{kind}-{minecraft}"));
        let at = root.join("net").join("decatron").join(&name).join("1");
        std::fs::create_dir_all(&at).ok()?;
        write_new(&at.join(format!("{name}-1.jar")), jar).ok()?;
        let root = root.to_str()?;
        if root.contains(',') {
            return None;
        }
        more.game = ["--fml.mavenRoots", root, "--fml.mods", &format!("net.decatron:{name}:1")].map(String::from).into();
    }
    Some(Start::With(more))
}

/// Cómo terminó una partida que se abrió con `how`. Si no llegó a abrir con el aspecto, la próxima va sin él; si tampoco abrió
/// así, la culpa no era suya y vuelve.
pub fn ended(l: &Layout, code: &str, how: &Start, early_crash: bool) {
    let Some(dir) = folder(l, code) else { return };
    match how {
        Start::With(_) if early_crash => {
            if let Some(m) = mark(&dir) {
                let _ = std::fs::write(dir.join(FAILED), m);
            }
        }
        Start::Skipped if early_crash => drop(std::fs::remove_file(dir.join(FAILED))),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn las_versiones_con_mod_son_las_que_dice_core() {
        for mc in ["1.20.1", "1.21.1", "26.3", "26.4.1"] {
            for k in LoaderKind::ALL {
                let jar = files::jar(mc, k);
                assert_eq!(jar.is_some(), launcher_core::series::look_works(mc, k), "{mc} {k:?}");
                assert!(jar.is_none_or(|j| j.starts_with(b"PK")));
            }
        }
        assert!(files::FONTS.iter().all(|(_, b)| b.starts_with(&[0, 1, 0, 0])));
    }

    #[test]
    fn solo_nombres_seguros() {
        let l = Layout::new("/x");
        for bad in ["../..", "a", "ABCDEFGH", "abc/defg", "look-fabric-26.4.1.jar", ""] {
            assert_eq!(folder(&l, bad), None, "{bad}");
        }
        assert!(is_upload("game-0123456789abcdef0123456789abcdef.png"));
        assert!(is_song("game-0123456789abcdef0123456789abcdef.ogg") && !is_song("game-../../x.ogg"));
        for bad in ["game-../../x.png", "game-.png", "../game-0123456789abcdef0123456789abcdef.png", "logo.png"] {
            assert!(!is_upload(bad), "{bad}");
        }
        assert_eq!(plain(" a\\b\nc "), "a\\\\bc");
    }
}
