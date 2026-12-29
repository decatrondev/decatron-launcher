//! Paquetes de recursos y shaders: qué está activo según los archivos del juego, y cómo cambiarlo
//! tocando solo esa línea (sin red ni disco). Leído en el código de Minecraft 1.7.10, 1.12.2, 1.13.2,
//! 1.16.5 y 26.3, y en el de Iris y Oculus, el 2026-12-29:
//! - `options.txt`: `resourcePacks:["vanilla","file/a.zip"]`; el último manda sobre los anteriores. Antes de
//!   1.13 va el nombre solo. Un paquete de otro formato tiene que estar también en
//!   `incompatibleResourcePacks` o el juego lo saca de la lista; y si está ahí sin serlo, tampoco lo carga.
//! - `config/iris.properties` (Iris) u `config/oculus.properties` (Oculus): `shaderPack` y `enableShaders`.

use crate::assets::safe_name;
use crate::loader::LoaderKind;
use serde_json::Value;

pub const ACTIVE: &str = "resourcePacks";
pub const INCOMPATIBLE: &str = "incompatibleResourcePacks";

/// Cómo escribe esa versión de Minecraft el nombre de un paquete en `options.txt`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// De 1.7 a 1.12: «a.zip».
    Plain,
    /// Desde 1.13: «file/a.zip».
    File,
}

/// `None`: versión anterior a 1.7 (usaba otro sistema); ahí se activa desde el juego.
pub fn style(mc: &str) -> Option<Style> {
    let num = |s: &str| s.chars().take_while(char::is_ascii_digit).collect::<String>().parse::<u32>().ok();
    if let Some(rest) = mc.strip_prefix("1.") {
        return match num(rest)? {
            0..=6 => None,
            7..=12 => Some(Style::Plain),
            _ => Some(Style::File),
        };
    }
    // «26.3» o una de prueba («25w14a»); las muy viejas empiezan con letra («b1.7.3»).
    let major = num(mc)?;
    let snapshot = mc.get(2..3) == Some("w");
    (major >= if snapshot { 18 } else { 25 }).then_some(Style::File)
}

fn entry(file: &str, style: Style) -> String {
    match style {
        Style::Plain => file.to_string(),
        Style::File => format!("file/{file}"),
    }
}

/// El archivo al que se refiere una entrada (el juego acepta las dos formas).
fn file_of(entry: &str) -> &str {
    entry.strip_prefix("file/").unwrap_or(entry)
}

/// Un paquete en su carpeta: nombre simple, sin rutas.
pub fn safe_pack_name(name: &str) -> bool {
    safe_name(name) && !name.contains('/') && !name.starts_with('.')
}

// ---- options.txt ----

fn lines(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    text.split_inclusive(|b| *b == b'\n')
}

fn value<'a>(line: &'a [u8], key: &str) -> Option<&'a [u8]> {
    line.strip_prefix(key.as_bytes())?.strip_prefix(b":")
}

/// La lista guardada con esa clave. `None` si no está o no se entiende.
pub fn read_list(options: &[u8], key: &str) -> Option<Vec<String>> {
    let v = lines(options).find_map(|l| value(l, key))?;
    serde_json::from_str(String::from_utf8_lossy(v).trim()).ok()
}

/// Letras fuera de ASCII como `\uXXXX`: hay versiones que leen el archivo con el idioma del sistema.
fn ascii(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_ascii() {
            out.push(c);
        } else {
            for u in c.encode_utf16(&mut [0; 2]) {
                out.push_str(&format!("\\u{u:04x}"));
            }
        }
    }
    out
}

/// Cambia la línea `head…` por `line`, o la agrega al final. El resto queda byte por byte igual.
fn put_line(text: &[u8], is_it: impl Fn(&[u8]) -> bool, line: &str) -> Vec<u8> {
    let eol: &[u8] = if text.windows(2).any(|w| w == b"\r\n") { b"\r\n" } else { b"\n" };
    let mut out = Vec::with_capacity(text.len() + line.len() + 2);
    let mut done = false;
    for l in lines(text) {
        if is_it(l) {
            if !done {
                out.extend_from_slice(line.as_bytes());
                out.extend_from_slice(eol);
                done = true;
            }
        } else {
            out.extend_from_slice(l);
        }
    }
    if !done {
        if !out.is_empty() && !out.ends_with(b"\n") {
            out.extend_from_slice(eol);
        }
        out.extend_from_slice(line.as_bytes());
        out.extend_from_slice(eol);
    }
    out
}

pub fn write_list(options: &[u8], key: &str, list: &[String]) -> Vec<u8> {
    let json = ascii(&serde_json::to_string(list).unwrap_or_else(|_| "[]".into()));
    put_line(options, |l| value(l, key).is_some(), &format!("{key}:{json}"))
}

/// Los archivos activos, el que manda primero (como se ven en el juego). Lo propio del juego y de los
/// loaders («vanilla», «fabric»…) no viene: `is_ours` dice qué archivos hay en la carpeta.
pub fn active(options: &[u8], is_ours: impl Fn(&str) -> bool) -> Vec<String> {
    let list = read_list(options, ACTIVE).unwrap_or_default();
    list.iter().rev().map(|e| file_of(e)).filter(|f| is_ours(f)).map(str::to_string).collect()
}

/// Lo que el juego pone solo, para cuando todavía no escribió su lista: lo nuestro va encima.
fn base(loader: Option<LoaderKind>, style: Style) -> Vec<String> {
    let own: &[&str] = match (style, loader) {
        (Style::Plain, _) => &[],
        (_, None) => &["vanilla"],
        (_, Some(LoaderKind::Fabric | LoaderKind::Quilt)) => &["vanilla", "fabric"],
        (_, Some(LoaderKind::Forge | LoaderKind::NeoForge)) => &["vanilla", "mod_resources"],
    };
    own.iter().map(|s| s.to_string()).collect()
}

/// Activa (encima de los demás) o desactiva un paquete.
pub fn set_active(options: &[u8], file: &str, on: bool, loader: Option<LoaderKind>, style: Style) -> Vec<u8> {
    let mut list = read_list(options, ACTIVE).unwrap_or_else(|| base(loader, style));
    let had = list.iter().any(|e| file_of(e) == file);
    if had == on {
        return options.to_vec();
    }
    if on {
        list.push(entry(file, style));
    } else {
        list.retain(|e| file_of(e) != file);
    }
    write_list(options, ACTIVE, &list)
}

/// El paquete cambió de archivo (una actualización): sigue activo y en el mismo lugar.
pub fn rename(options: &[u8], old: &str, new: &str, style: Style) -> Vec<u8> {
    let Some(mut list) = read_list(options, ACTIVE) else { return options.to_vec() };
    if !list.iter().any(|e| file_of(e) == old) {
        return options.to_vec();
    }
    list.retain(|e| file_of(e) != new || file_of(e) == old);
    for e in list.iter_mut().filter(|e| file_of(e) == old) {
        *e = entry(new, style);
    }
    write_list(options, ACTIVE, &list)
}

/// Sube (manda más) o baja un paquete activo, cambiándolo con el vecino que también es de la carpeta.
pub fn shift(options: &[u8], file: &str, up: bool, is_ours: impl Fn(&str) -> bool) -> Vec<u8> {
    let Some(mut list) = read_list(options, ACTIVE) else { return options.to_vec() };
    let ours: Vec<usize> = (0..list.len()).filter(|&i| is_ours(file_of(&list[i]))).collect();
    let Some(at) = ours.iter().position(|&i| file_of(&list[i]) == file) else { return options.to_vec() };
    let other = if up { at.checked_add(1) } else { at.checked_sub(1) };
    match other.and_then(|o| ours.get(o)) {
        Some(&o) => {
            list.swap(ours[at], o);
            write_list(options, ACTIVE, &list)
        }
        None => options.to_vec(),
    }
}

/// Pone al día `incompatibleResourcePacks`: `compatible` dice, por archivo, si es del formato del juego
/// (`None` = no es nuestro o no se sabe: no se toca).
pub fn mark_incompatible(options: &[u8], compatible: impl Fn(&str) -> Option<bool>) -> Vec<u8> {
    let list = read_list(options, ACTIVE).unwrap_or_default();
    let before = read_list(options, INCOMPATIBLE).unwrap_or_default();
    let mut after = before.clone();
    for e in &list {
        match compatible(file_of(e)) {
            Some(true) => after.retain(|x| x != e),
            Some(false) if !after.contains(e) => after.push(e.clone()),
            _ => {}
        }
    }
    if after == before {
        options.to_vec()
    } else {
        write_list(options, INCOMPATIBLE, &after)
    }
}

// ---- Formato de los paquetes ----

/// Formato de paquete: número mayor y menor (el menor existe desde el 65).
pub type Format = (u32, u32);

/// Formato de recursos y versión de datos del juego, del `version.json` que trae su `.jar` (desde 1.14).
pub fn game_format(version_json: &Value) -> Option<Format> {
    let n = |v: &Value| v.as_u64().and_then(|n| u32::try_from(n).ok());
    let p = &version_json["pack_version"];
    n(p).or_else(|| n(&p["resource"])).map(|m| (m, 0)).or_else(|| Some((n(&p["resource_major"])?, n(&p["resource_minor"]).unwrap_or(0))))
}

/// Formato de las versiones cuyo `.jar` no lo dice (hasta 1.13).
pub fn old_game_format(mc: &str) -> Option<Format> {
    let minor: u32 = mc.strip_prefix("1.")?.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()?;
    match minor {
        7 | 8 => Some((1, 0)),
        9 | 10 => Some((2, 0)),
        11 | 12 => Some((3, 0)),
        13 => Some((4, 0)),
        _ => None,
    }
}

/// ¿El juego toma este paquete (su `pack.mcmeta`) como de su formato? `None` si no lo dice.
pub fn is_compatible(mcmeta: &Value, game: Format) -> Option<bool> {
    let n = |v: &Value| v.as_u64().and_then(|n| u32::try_from(n).ok());
    // «N» o «[N, menor]»; sin menor, el máximo abarca todos los menores.
    let fmt = |v: &Value, open: u32| n(v).map(|m| (m, open)).or_else(|| Some((n(v.get(0)?)?, v.get(1).and_then(n).unwrap_or(open))));
    let p = &mcmeta["pack"];
    if game.0 >= 65 {
        if let (Some(min), Some(max)) = (fmt(&p["min_format"], 0), fmt(&p["max_format"], u32::MAX)) {
            return Some(min <= game && game <= max);
        }
    }
    let single = n(&p["pack_format"]);
    let s = &p["supported_formats"];
    let range = n(s)
        .map(|m| (m, m))
        .or_else(|| Some((n(s.get(0)?)?, n(s.get(1)?)?)))
        .or_else(|| Some((n(s.get("min_inclusive")?)?, n(s.get("max_inclusive")?)?)))
        // El rango cuenta desde 1.20.2 (formato 18) y tiene que incluir a `pack_format`.
        .filter(|(a, b)| game.0 >= 18 && single.is_none_or(|f| (*a..=*b).contains(&f)));
    match (range, single) {
        (Some((a, b)), _) => Some((a..=b).contains(&game.0)),
        (None, Some(f)) => Some(f == game.0),
        _ => None,
    }
}

// ---- Shaders ----

/// El mod que hace falta para los shaders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShaderMod {
    /// Id del proyecto en Modrinth.
    pub project: &'static str,
    pub name: &'static str,
    /// Su archivo de ajustes, dentro de `config/`.
    pub config: &'static str,
}

/// Iris, u Oculus en Forge (y en NeoForge para 1.20.1, donde Iris no existe). Sin loader no hay.
pub fn shader_mod(loader: Option<LoaderKind>, mc: &str) -> Option<ShaderMod> {
    const IRIS: ShaderMod = ShaderMod { project: "YL57xq9U", name: "Iris", config: "iris.properties" };
    const OCULUS: ShaderMod = ShaderMod { project: "GchcoXML", name: "Oculus", config: "oculus.properties" };
    match loader? {
        LoaderKind::Forge => Some(OCULUS),
        LoaderKind::NeoForge if mc == "1.20.1" => Some(OCULUS),
        _ => Some(IRIS),
    }
}

/// Parte una línea de un `.properties` de Java en clave y valor (sin sacar los escapes).
fn property<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let rest = line.trim_start().strip_prefix(key)?;
    if !rest.starts_with(['=', ':', ' ', '\t']) {
        return None;
    }
    let rest = rest.trim_start();
    Some(rest.strip_prefix(['=', ':']).unwrap_or(rest).trim_start().trim_end_matches(['\r', '\n']))
}

fn unescape(s: &str) -> String {
    let mut units: Vec<u16> = vec![];
    let mut it = s.chars();
    let mut push = |c: char| units.extend(c.encode_utf16(&mut [0; 2]).iter());
    let mut hexes: Vec<(usize, u16)> = vec![];
    let mut count = 0usize;
    while let Some(c) = it.next() {
        if c != '\\' {
            push(c);
            count += c.len_utf16();
            continue;
        }
        match it.next() {
            Some('u') => {
                let h: String = it.by_ref().take(4).collect();
                hexes.push((count, u16::from_str_radix(&h, 16).unwrap_or(0xFFFD)));
                push('?');
                count += 1;
            }
            Some(o) => {
                let o = match o {
                    't' => '\t',
                    'n' => '\n',
                    'r' => '\r',
                    'f' => '\u{c}',
                    o => o,
                };
                push(o);
                count += o.len_utf16();
            }
            None => {}
        }
    }
    for (i, u) in hexes {
        units[i] = u;
    }
    String::from_utf16_lossy(&units)
}

fn escape(s: &str) -> String {
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if "\\=:#!".contains(c) || (i == 0 && c == ' ') {
            out.push('\\');
        }
        out.push(c);
    }
    ascii(&out)
}

fn read_property(text: &[u8], key: &str) -> Option<String> {
    // Java lo lee como ISO-8859-1: cada byte es una letra.
    let text: String = text.iter().map(|b| *b as char).collect();
    text.lines().filter_map(|l| property(l, key)).next_back().map(unescape)
}

fn put_property(text: &[u8], key: &str, v: &str) -> Vec<u8> {
    let is_it = |l: &[u8]| property(&l.iter().map(|b| *b as char).collect::<String>(), key).is_some();
    put_line(text, is_it, &format!("{key}={}", escape(v)))
}

/// El shader activo, si hay.
pub fn active_shader(config: &[u8]) -> Option<String> {
    if read_property(config, "enableShaders").as_deref() == Some("false") {
        return None;
    }
    read_property(config, "shaderPack").filter(|s| !s.is_empty())
}

/// Pone un shader (reemplaza al que hubiera) o, con `None`, los apaga.
pub fn set_shader(config: &[u8], file: Option<&str>) -> Vec<u8> {
    match file {
        Some(f) => put_property(&put_property(config, "shaderPack", f), "enableShaders", "true"),
        None => put_property(config, "enableShaders", "false"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn s(v: &[u8]) -> String {
        String::from_utf8(v.to_vec()).unwrap()
    }

    #[test]
    fn style_by_version() {
        for (mc, want) in [
            ("1.6.4", None),
            ("1.7.10", Some(Style::Plain)),
            ("1.12.2", Some(Style::Plain)),
            ("1.13", Some(Style::File)),
            ("1.21.11", Some(Style::File)),
            ("1.14 Pre-Release 1", Some(Style::File)),
            ("26.3", Some(Style::File)),
            ("26.4-rc-2", Some(Style::File)),
            ("24w14a", Some(Style::File)),
            ("13w24a", None),
            ("b1.7.3", None),
        ] {
            assert_eq!(style(mc), want, "{mc}");
        }
    }

    #[test]
    fn only_the_pack_line_changes() {
        let o = b"version:4189\r\nfov:0.5\r\nresourcePacks:[\"vanilla\",\"file/a.zip\"]\r\nlang:es_mx\r\n";
        let n = set_active(o, "B \u{a7}l+.zip", true, None, Style::File);
        assert_eq!(s(&n), "version:4189\r\nfov:0.5\r\nresourcePacks:[\"vanilla\",\"file/a.zip\",\"file/B \\u00a7l+.zip\"]\r\nlang:es_mx\r\n");
        let mine = |f: &str| f != "vanilla";
        assert_eq!(active(&n, mine), vec!["B \u{a7}l+.zip", "a.zip"], "el último de la lista manda");
        assert_eq!(set_active(&n, "B \u{a7}l+.zip", false, None, Style::File), o);
        assert_eq!(set_active(o, "a.zip", true, None, Style::File), o, "ya estaba");
    }

    #[test]
    fn first_time_and_old_versions() {
        let n = set_active(b"", "a.zip", true, Some(LoaderKind::Fabric), Style::File);
        assert_eq!(s(&n), "resourcePacks:[\"vanilla\",\"fabric\",\"file/a.zip\"]\n");
        assert_eq!(s(&set_active(b"fov:0.5", "a.zip", true, None, Style::Plain)), "fov:0.5\nresourcePacks:[\"a.zip\"]\n");
        // «incompatibleResourcePacks» no se confunde con la otra clave.
        let n = set_active(b"incompatibleResourcePacks:[]\n", "a.zip", true, None, Style::Plain);
        assert_eq!(s(&n), "incompatibleResourcePacks:[]\nresourcePacks:[\"a.zip\"]\n");
    }

    #[test]
    fn rename_and_order() {
        let mine = |f: &str| f.ends_with(".zip");
        let o = b"resourcePacks:[\"vanilla\",\"file/a.zip\",\"fabric\",\"file/b.zip\"]\n";
        assert_eq!(active(&rename(o, "a.zip", "a2.zip", Style::File), mine), vec!["b.zip", "a2.zip"]);
        assert_eq!(rename(o, "z.zip", "y.zip", Style::File), o);
        let up = shift(o, "a.zip", true, mine);
        assert_eq!(s(&up), "resourcePacks:[\"vanilla\",\"file/b.zip\",\"fabric\",\"file/a.zip\"]\n");
        assert_eq!(shift(&up, "a.zip", true, mine), up, "ya es el primero");
        assert_eq!(shift(&up, "a.zip", false, mine), o);
        assert_eq!(shift(o, "a.zip", false, mine), o);
    }

    #[test]
    fn incompatible_list_follows_the_format() {
        let o = b"resourcePacks:[\"vanilla\",\"file/viejo.zip\",\"file/bien.zip\"]\nincompatibleResourcePacks:[\"file/bien.zip\",\"file/otro.zip\"]\n";
        let c = |f: &str| match f {
            "viejo.zip" => Some(false),
            "bien.zip" => Some(true),
            _ => None,
        };
        let n = mark_incompatible(o, c);
        assert_eq!(read_list(&n, INCOMPATIBLE).unwrap(), vec!["file/otro.zip", "file/viejo.zip"]);
        assert_eq!(mark_incompatible(&n, c), n);
        assert_eq!(mark_incompatible(b"resourcePacks:[]\n", c), b"resourcePacks:[]\n", "sin cambios no se agrega la línea");
    }

    #[test]
    fn formats() {
        assert_eq!(game_format(&json!({"pack_version": 6})), Some((6, 0)));
        assert_eq!(game_format(&json!({"pack_version": {"resource": 46, "data": 61}})), Some((46, 0)));
        assert_eq!(game_format(&json!({"pack_version": {"resource_major": 97, "resource_minor": 1}})), Some((97, 1)));
        assert_eq!(old_game_format("1.12.2"), Some((3, 0)));
        assert_eq!(old_game_format("26.3"), None);
        let p = |v: Value| json!({ "pack": v });
        for (meta, game, want) in [
            (p(json!({"pack_format": 6})), (6, 0), Some(true)),
            (p(json!({"pack_format": 5})), (6, 0), Some(false)),
            (p(json!({"pack_format": 15, "supported_formats": [15, 46]})), (46, 0), Some(true)),
            (p(json!({"pack_format": 15, "supported_formats": {"min_inclusive": 15, "max_inclusive": 40}})), (46, 0), Some(false)),
            // Antes de 1.20.2 el rango no existía: solo cuenta `pack_format`.
            (p(json!({"pack_format": 18, "supported_formats": [15, 46]})), (15, 0), Some(false)),
            (p(json!({"pack_format": 99, "supported_formats": [15, 46]})), (46, 0), Some(false)),
            (p(json!({"min_format": 88, "max_format": 97})), (97, 1), Some(true)),
            (p(json!({"min_format": [97, 2], "max_format": [98, 0]})), (97, 1), Some(false)),
            (p(json!({"pack_format": 46, "min_format": 46, "max_format": 97})), (46, 0), Some(true)),
            (json!({}), (6, 0), None),
        ] {
            assert_eq!(is_compatible(&meta, game), want, "{meta} en {game:?}");
        }
    }

    #[test]
    fn shaders() {
        let o = "#This file stores configuration options for Iris\n#Mon\nenableShaders=true\ncolorSpace=SRGB\nshaderPack=BSL_v8.zip\n";
        assert_eq!(active_shader(o.as_bytes()).as_deref(), Some("BSL_v8.zip"));
        let n = set_shader(o.as_bytes(), Some("Mi shader: v1 \u{f1}.zip"));
        assert_eq!(s(&n), "#This file stores configuration options for Iris\n#Mon\nenableShaders=true\ncolorSpace=SRGB\nshaderPack=Mi shader\\: v1 \\u00f1.zip\n");
        assert_eq!(active_shader(&n).as_deref(), Some("Mi shader: v1 \u{f1}.zip"));
        let off = set_shader(&n, None);
        assert_eq!(active_shader(&off), None);
        assert_eq!(active_shader(&set_shader(b"", Some("a.zip"))).as_deref(), Some("a.zip"));
        assert_eq!(active_shader(b"shaderPack=\nenableShaders=true\n"), None);
        assert_eq!(active_shader(b""), None);
    }

    #[test]
    fn which_shader_mod() {
        let name = |l, mc| shader_mod(l, mc).map(|m| m.name);
        assert_eq!(name(Some(LoaderKind::Fabric), "1.21.4"), Some("Iris"));
        assert_eq!(name(Some(LoaderKind::NeoForge), "1.21.4"), Some("Iris"));
        assert_eq!(name(Some(LoaderKind::NeoForge), "1.20.1"), Some("Oculus"));
        assert_eq!(name(Some(LoaderKind::Forge), "1.16.5"), Some("Oculus"));
        assert_eq!(name(None, "1.21.4"), None);
    }
}
