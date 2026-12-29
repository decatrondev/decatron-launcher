//! Paquetes de recursos y shaders activos: lee y cambia los ajustes del juego (`options.txt`) y del mod de
//! shaders. Las reglas están en `launcher_core::packs`. Quien llama se asegura de que el juego esté cerrado:
//! al salir, el juego vuelve a escribir esos archivos.

use crate::Target;
use launcher_core::modrinth::Content;
use launcher_core::packs::{self, Format};
use launcher_meta::Error;
use serde_json::Value;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Tope de lo que se lee de un `.zip` (`pack.mcmeta` y `version.json` pesan pocos KB).
const MAX_JSON: u64 = 1024 * 1024;

fn options_path(t: Target<'_>) -> PathBuf {
    t.layout.instance_game_dir(t.folder).join("options.txt")
}

fn shader_config(t: Target<'_>) -> Option<PathBuf> {
    let m = packs::shader_mod(t.loader, t.mc)?;
    Some(t.layout.instance_game_dir(t.folder).join("config").join(m.config))
}

/// Los archivos (dentro de la carpeta del juego) donde dice qué está activo.
pub fn files(t: Target<'_>) -> Vec<String> {
    let shader = packs::shader_mod(t.loader, t.mc).map(|m| format!("config/{}", m.config));
    std::iter::once("options.txt".to_string()).chain(shader).collect()
}

/// ¿Se puede activar desde el launcher? No en Minecraft anterior a 1.7 ni, en los shaders, sin loader.
pub fn possible(t: Target<'_>) -> bool {
    match t.kind {
        Content::Mod => true,
        Content::ResourcePack => packs::style(t.mc).is_some(),
        Content::Shader => packs::shader_mod(t.loader, t.mc).is_some(),
    }
}

/// Lee el archivo; si no existe, vacío. Otro fallo se avisa: escribir encima perdería los ajustes.
fn read_file(path: &Path) -> Result<Vec<u8>, Error> {
    match std::fs::read(path) {
        Ok(b) => Ok(b),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e.into()),
    }
}

fn save(path: &Path, before: &[u8], after: &[u8]) -> Result<(), Error> {
    if before == after {
        return Ok(());
    }
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    std::fs::write(&tmp, after)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Los archivos activos, el que manda primero.
pub fn read(t: Target<'_>) -> Vec<String> {
    match t.kind {
        Content::Mod => vec![],
        Content::ResourcePack => {
            let dir = t.dir();
            packs::active(&read_file(&options_path(t)).unwrap_or_default(), |f| packs::safe_pack_name(f) && dir.join(f).exists())
        }
        Content::Shader => {
            let text = shader_config(t).and_then(|p| read_file(&p).ok()).unwrap_or_default();
            packs::active_shader(&text).into_iter().collect()
        }
    }
}

fn edit_options(t: Target<'_>, change: impl FnOnce(&[u8]) -> Vec<u8>) -> Result<(), Error> {
    let path = options_path(t);
    let before = read_file(&path)?;
    let mut after = change(&before);
    if before.is_empty() && !after.is_empty() {
        // El juego todavía no se abrió: sin esta línea creería que los ajustes son de una versión muy vieja.
        if let Some(n) = version_json(t).and_then(|v| v["world_version"].as_u64()) {
            after = [format!("version:{n}\n").as_bytes(), &after].concat();
        }
    }
    save(&path, &before, &after)
}

pub fn set(t: Target<'_>, file: &str, on: bool) -> Result<(), Error> {
    match t.kind {
        Content::Mod => Ok(()),
        Content::ResourcePack => match packs::style(t.mc) {
            Some(style) => edit_options(t, |o| packs::set_active(o, file, on, t.loader, style)),
            None => Ok(()),
        },
        Content::Shader => {
            let Some(path) = shader_config(t) else { return Ok(()) };
            let before = read_file(&path)?;
            let now = packs::active_shader(&before);
            let after = match (on, now.as_deref() == Some(file)) {
                (true, false) => packs::set_shader(&before, Some(file)),
                (false, true) => packs::set_shader(&before, None),
                _ => return Ok(()),
            };
            save(&path, &before, &after)
        }
    }
}

/// Una actualización cambió el nombre del archivo: sigue activo (y en su lugar) si lo estaba.
pub fn rename(t: Target<'_>, old: &str, new: &str) -> Result<(), Error> {
    match (t.kind, packs::style(t.mc)) {
        (Content::ResourcePack, Some(style)) => edit_options(t, |o| packs::rename(o, old, new, style)),
        (Content::Shader, _) if read(t).iter().any(|f| f == old) => set(t, new, true),
        _ => Ok(()),
    }
}

/// Sube o baja un paquete de recursos activo.
pub fn shift(t: Target<'_>, file: &str, up: bool) -> Result<(), Error> {
    let dir = t.dir();
    edit_options(t, |o| packs::shift(o, file, up, |f| packs::safe_pack_name(f) && dir.join(f).exists()))
}

fn json_in_zip(zip: &Path, name: &str) -> Option<Value> {
    let mut z = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(zip).ok()?)).ok()?;
    let mut out = vec![];
    z.by_name(name).ok()?.take(MAX_JSON).read_to_end(&mut out).ok()?;
    parse(&out)
}

fn parse(b: &[u8]) -> Option<Value> {
    serde_json::from_slice(b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(b)).ok()
}

fn version_json(t: Target<'_>) -> Option<Value> {
    json_in_zip(&t.layout.version_jar(t.mc), "version.json")
}

fn game_format(t: Target<'_>) -> Option<Format> {
    packs::old_game_format(t.mc).or_else(|| packs::game_format(&version_json(t)?))
}

fn pack_meta(path: &Path) -> Option<Value> {
    if path.is_dir() {
        parse(&std::fs::read(path.join("pack.mcmeta")).ok()?)
    } else {
        json_in_zip(path, "pack.mcmeta")
    }
}

/// Le dice al juego qué paquetes activos son de otro formato (muchos funcionan igual, pero si no están en
/// esa lista los saca sin avisar). Se hace al activar y al abrir el juego, por si cambió la versión.
pub fn sync(t: Target<'_>) -> Result<(), Error> {
    let t = t.with(Content::ResourcePack);
    if packs::style(t.mc).is_none() || read(t).is_empty() {
        return Ok(());
    }
    let Some(game) = game_format(t) else { return Ok(()) };
    let dir = t.dir();
    edit_options(t, |o| packs::mark_incompatible(o, |f| packs::is_compatible(&pack_meta(&packs::safe_pack_name(f).then(|| dir.join(f))?)?, game)))
}
