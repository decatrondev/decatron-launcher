//! Importar (L6): modpacks de Modrinth (`.mrpack`) e instancias de MultiMC y Prism Launcher.
//! Solo reglas: leer los archivos de cada formato, revisar rutas, servidores y loaders, y decidir qué se
//! instala. Sin red ni disco (eso está en `launcher-import`).
//!
//! Formatos leídos el 2026-12-08:
//! - `.mrpack`: artículo de soporte de Modrinth «Modrinth Modpack Format (.mrpack)» (7-10-2026).
//! - MultiMC/Prism: código de Prism Launcher (rama develop): `INIFile.cpp`, `PackProfile.cpp`,
//!   `MinecraftInstance.cpp`, `ModLoaderType.cpp` e `InstanceImportTask.cpp`.

use crate::assets::safe_name;
use crate::instance::{split_args, InstanceOptions, Memory, Resolution, MEMORY_MAX_MB, MEMORY_MIN_MB, RES_MAX, RES_MIN};
use crate::loader::{valid_loader_version, LoaderKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Servidores de los que se aceptan archivos de un `.mrpack`: los que permite Modrinth en los packs que
/// publica (su formato pide que cada launcher tenga una lista fija). Cualquier otro: se avisa y no se baja.
pub const PACK_HOSTS: &[&str] = &["cdn.modrinth.com", "github.com", "raw.githubusercontent.com", "gitlab.com"];

/// Tamaño máximo del índice del pack (`modrinth.index.json`). Los reales pesan unos pocos KB.
pub const INDEX_MAX_BYTES: u64 = 8 * 1024 * 1024;
/// Archivos que puede pedir un pack para bajar. Los más grandes conocidos tienen unos 500.
pub const PACK_FILES_MAX: usize = 5000;
/// Largo máximo de una ruta dentro de la instancia.
const PATH_MAX: usize = 400;

/// Nombres que Windows no deja usar, con o sin extensión.
const WINDOWS_RESERVED: &[&str] = &[
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2", "lpt3", "lpt4",
    "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Ruta relativa segura dentro de la carpeta del juego: con «/», sin «..», sin empezar en «/» ni en una
/// unidad («C:»), sin «\», y con nombres que Windows acepta (sin reservados ni punto o espacio al final).
pub fn safe_rel_path(p: &str) -> bool {
    p.len() <= PATH_MAX
        && safe_name(p)
        && !p.chars().any(|c| c.is_control() || matches!(c, '<' | '>' | '"' | '|' | '?' | '*'))
        && p.split('/').all(|s| {
            let stem = s.split('.').next().unwrap_or("").to_ascii_lowercase();
            !s.ends_with('.') && !s.ends_with(' ') && !WINDOWS_RESERVED.contains(&stem.as_str())
        })
}

/// `https://` a uno de esos servidores (sin usuario ni puerto en la dirección).
pub fn host_allowed(url: &str, hosts: &[&str]) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    hosts.contains(&host) && !url.contains(char::is_whitespace)
}

fn hex_of_len(s: &str, n: usize) -> bool {
    s.len() == n && s.chars().all(|c| c.is_ascii_hexdigit())
}

// ---------------------------------------------------------------------------------------------
// .mrpack
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MrpackIndex {
    pub format_version: u32,
    pub game: String,
    pub version_id: String,
    pub name: String,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub files: Vec<MrpackFile>,
    #[serde(default)]
    pub dependencies: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MrpackFile {
    pub path: String,
    #[serde(default)]
    pub hashes: BTreeMap<String, String>,
    #[serde(default)]
    pub env: Option<MrpackEnv>,
    #[serde(default)]
    pub downloads: Vec<String>,
    #[serde(default)]
    pub file_size: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct MrpackEnv {
    #[serde(default)]
    pub client: Option<String>,
    #[serde(default)]
    pub server: Option<String>,
}

/// Qué es un archivo del pack para el juego (el cliente).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Need {
    Required,
    /// El pack lo deja elegir (la persona decide; desmarcado al abrir).
    Optional,
    /// Solo para el servidor: no se instala.
    Unsupported,
}

impl MrpackFile {
    /// Sin `env`, el formato no da un valor: se toma como obligatorio (así lo hacen los launchers conocidos).
    pub fn client_need(&self) -> Need {
        match self.env.as_ref().and_then(|e| e.client.as_deref()) {
            Some("optional") => Need::Optional,
            Some("unsupported") => Need::Unsupported,
            _ => Need::Required,
        }
    }

    pub fn sha1(&self) -> Option<&str> {
        self.hashes.get("sha1").map(String::as_str)
    }
}

/// Por qué no se puede bajar un archivo del pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Blocked {
    /// Su ruta saldría de la carpeta de la instancia o no es válida en Windows.
    BadPath,
    /// No viene de los servidores permitidos.
    Host,
    /// Le faltan sus huellas (el formato exige sha1 y sha512).
    NoHash,
}

/// Un archivo que se va a bajar: la ruta, de dónde y su huella.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackFile {
    pub path: String,
    pub url: String,
    pub sha1: String,
    pub size: u64,
    pub need: Need,
}

/// Lo que dice el índice del pack, ya revisado.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackPlan {
    pub name: String,
    pub version_id: String,
    pub summary: Option<String>,
    pub minecraft: String,
    /// El loader y su versión tal como los escribe el pack (en Forge, sin la de Minecraft adelante).
    pub loader: Option<(LoaderKind, String)>,
    /// Obligatorios y opcionales que se pueden bajar (los de servidor ya se quitaron).
    pub files: Vec<PackFile>,
    /// Los que no se bajan, con el motivo.
    pub blocked: Vec<(String, Blocked)>,
    /// Lo que pide el pack y este launcher no conoce (otros programas o loaders nuevos).
    pub unknown: Vec<String>,
}

/// Por qué no se puede importar el pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackError {
    /// No es un pack de Minecraft, o es de un formato más nuevo que el que se conoce.
    Format,
    /// No dice qué versión de Minecraft usa.
    NoMinecraft,
    /// Pide más de un loader.
    TwoLoaders,
    /// La versión de Minecraft o del loader tiene caracteres que no pueden ir en un nombre de carpeta.
    BadVersion,
    /// Demasiados archivos.
    TooBig,
}

impl PackError {
    pub fn code(self) -> &'static str {
        match self {
            PackError::Format => "pack_format",
            PackError::NoMinecraft => "pack_no_minecraft",
            PackError::TwoLoaders => "pack_two_loaders",
            PackError::BadVersion => "pack_bad_version",
            PackError::TooBig => "pack_too_big",
        }
    }
}

fn dep_loader(key: &str) -> Option<LoaderKind> {
    match key {
        "fabric-loader" => Some(LoaderKind::Fabric),
        "quilt-loader" => Some(LoaderKind::Quilt),
        "forge" => Some(LoaderKind::Forge),
        "neoforge" => Some(LoaderKind::NeoForge),
        _ => None,
    }
}

/// Revisa el índice de un `.mrpack` y arma lo que se instala.
pub fn plan_mrpack(idx: &MrpackIndex) -> Result<PackPlan, PackError> {
    if idx.format_version != 1 || idx.game != "minecraft" {
        return Err(PackError::Format);
    }
    if idx.files.len() > PACK_FILES_MAX {
        return Err(PackError::TooBig);
    }
    let minecraft = idx.dependencies.get("minecraft").cloned().ok_or(PackError::NoMinecraft)?;
    if !crate::layout::valid_id(&minecraft) {
        return Err(PackError::BadVersion);
    }
    let mut loader = None;
    let mut unknown = vec![];
    for (k, v) in &idx.dependencies {
        if k == "minecraft" {
            continue;
        }
        match dep_loader(k) {
            Some(_) if loader.is_some() => return Err(PackError::TwoLoaders),
            Some(kind) if valid_loader_version(v) => loader = Some((kind, v.clone())),
            Some(_) => return Err(PackError::BadVersion),
            None => unknown.push(k.clone()),
        }
    }

    let mut files = vec![];
    let mut blocked = vec![];
    for f in &idx.files {
        let need = f.client_need();
        if need == Need::Unsupported {
            continue;
        }
        let sha1 = f.sha1().filter(|h| hex_of_len(h, 40));
        let sha512 = f.hashes.get("sha512").filter(|h| hex_of_len(h, 128));
        let url = f.downloads.iter().find(|u| host_allowed(u, PACK_HOSTS));
        let why = if !safe_rel_path(&f.path) {
            Some(Blocked::BadPath)
        } else if sha1.is_none() || sha512.is_none() {
            Some(Blocked::NoHash)
        } else if url.is_none() {
            Some(Blocked::Host)
        } else {
            None
        };
        match (why, sha1, url) {
            (None, Some(sha1), Some(url)) => files.push(PackFile { path: f.path.clone(), url: url.clone(), sha1: sha1.to_ascii_lowercase(), size: f.file_size, need }),
            (why, _, _) => blocked.push((f.path.clone(), why.unwrap_or(Blocked::BadPath))),
        }
    }
    // Dos archivos con la misma ruta (sin importar mayúsculas, por Windows): queda el primero.
    let mut seen = std::collections::HashSet::new();
    files.retain(|f| seen.insert(f.path.to_lowercase()));

    Ok(PackPlan {
        name: idx.name.chars().filter(|c| !c.is_control()).collect::<String>().trim().to_string(),
        version_id: idx.version_id.clone(),
        summary: idx.summary.clone(),
        minecraft,
        loader,
        files,
        blocked,
        unknown,
    })
}

/// Carpetas del pack que se copian a la del juego, en orden (la segunda pisa a la primera).
pub const OVERRIDE_DIRS: [&str; 2] = ["overrides/", "client-overrides/"];

/// Dónde va dentro de la carpeta del juego una entrada del zip del pack. `None`: no se copia (otra
/// carpeta, `server-overrides/` o una ruta insegura).
pub fn override_target(entry: &str) -> Option<(usize, &str)> {
    OVERRIDE_DIRS.iter().enumerate().find_map(|(layer, dir)| {
        let rest = entry.strip_prefix(dir)?;
        (!rest.is_empty() && safe_rel_path(rest.trim_end_matches('/'))).then_some((layer, rest))
    })
}

/// Archivos que entran: obligatorios y los opcionales elegidos.
pub fn chosen_files<'a>(plan: &'a PackPlan, optional: &[String]) -> Vec<&'a PackFile> {
    plan.files.iter().filter(|f| f.need == Need::Required || optional.iter().any(|o| o == &f.path)).collect()
}

/// La mejor versión de un modpack en Modrinth: estable antes que beta y alpha, después la más nueva.
pub fn pick_pack_version(versions: &[crate::modrinth::MrVersion]) -> Option<&crate::modrinth::MrVersion> {
    versions.iter().filter(|v| pack_file(v).is_some()).min_by_key(|v| {
        let rank = match v.version_type.as_str() {
            "release" => 0,
            "beta" => 1,
            _ => 2,
        };
        (rank, std::cmp::Reverse(v.date_published.clone()))
    })
}

/// El `.mrpack` de una versión de un modpack de Modrinth (de su servidor de archivos y con huella).
pub fn pack_file(v: &crate::modrinth::MrVersion) -> Option<&crate::modrinth::MrFile> {
    let ok = |f: &&crate::modrinth::MrFile| {
        f.filename.to_ascii_lowercase().ends_with(".mrpack")
            && !f.filename.contains(['/', '\\'])
            && host_allowed(&f.url, crate::modrinth::FILE_HOSTS)
            && hex_of_len(&f.hashes.sha1, 40)
    };
    v.files.iter().filter(ok).find(|f| f.primary).or_else(|| v.files.iter().find(ok))
}

// ---------------------------------------------------------------------------------------------
// MultiMC y Prism
// ---------------------------------------------------------------------------------------------

/// Lee `instance.cfg`. Hay dos formatos: el viejo de MultiMC (líneas `clave=valor` con escapes `\n`,
/// `\t`, `\#`, comentarios con `#`) y el de Prism (INI de Qt, con secciones y valores entre comillas).
/// Las secciones se ignoran: las claves de la instancia no se repiten entre secciones.
pub fn parse_instance_cfg(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(['#', ';']) || (line.starts_with('[') && line.ends_with(']')) {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        let key = k.trim();
        let key = key.rsplit_once('\\').map_or(key, |(_, k)| k); // «General\\name» en algunos archivos de Qt
        let v = v.trim();
        let value = if v.len() >= 2 && v.starts_with('"') && v.ends_with('"') { unescape(&v[1..v.len() - 1]) } else { unescape(strip_comment(v)) };
        out.insert(key.to_string(), value);
    }
    out
}

/// Un `#` sin `\` antes empieza un comentario (formato viejo de MultiMC).
fn strip_comment(v: &str) -> &str {
    let b = v.as_bytes();
    for i in 0..b.len() {
        if b[i] == b'#' && (i == 0 || b[i - 1] != b'\\') {
            return v[..i].trim_end();
        }
    }
    v
}

fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut esc = false;
    for c in s.chars() {
        if esc {
            out.push(match c {
                'n' => '\n',
                't' => '\t',
                c => c,
            });
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else {
            out.push(c);
        }
    }
    out
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MmcPack {
    pub format_version: u32,
    #[serde(default)]
    pub components: Vec<MmcComponent>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MmcComponent {
    pub uid: String,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub cached_version: Option<String>,
    #[serde(default)]
    pub disabled: bool,
}

/// Componentes que no cambian nada que haya que copiar (bibliotecas que el juego trae solo).
const MMC_KNOWN: &[&str] = &["net.minecraft", "org.lwjgl", "org.lwjgl3", "net.fabricmc.intermediary", "org.quiltmc.hashed"];

fn mmc_loader(uid: &str) -> Option<LoaderKind> {
    match uid {
        "net.fabricmc.fabric-loader" => Some(LoaderKind::Fabric),
        "org.quiltmc.quilt-loader" => Some(LoaderKind::Quilt),
        "net.minecraftforge" => Some(LoaderKind::Forge),
        "net.neoforged" => Some(LoaderKind::NeoForge),
        _ => None,
    }
}

/// Lo que se puede traer de una instancia de MultiMC o Prism.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MmcPlan {
    pub name: String,
    pub minecraft: String,
    /// El loader y su versión como los guarda MultiMC/Prism (en Forge, sin la de Minecraft adelante).
    pub loader: Option<(LoaderKind, String)>,
    pub options: InstanceOptions,
    /// Componentes que este launcher no puede reproducir (LiteLoader, jar mods, agentes propios…).
    pub unsupported: Vec<String>,
    /// Ajustes que tenía y no se traen (la ruta de Java de otro programa, argumentos inválidos).
    pub dropped: Vec<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MmcError {
    /// Instancia muy vieja de MultiMC (sin `mmc-pack.json`) o de un formato desconocido.
    Format,
    NoMinecraft,
    TwoLoaders,
    BadVersion,
}

impl MmcError {
    pub fn code(self) -> &'static str {
        match self {
            MmcError::Format => "mmc_format",
            MmcError::NoMinecraft => "pack_no_minecraft",
            MmcError::TwoLoaders => "pack_two_loaders",
            MmcError::BadVersion => "pack_bad_version",
        }
    }
}

fn truthy(cfg: &BTreeMap<String, String>, k: &str) -> bool {
    cfg.get(k).is_some_and(|v| v.eq_ignore_ascii_case("true"))
}

fn num(cfg: &BTreeMap<String, String>, k: &str) -> Option<u32> {
    cfg.get(k).and_then(|v| v.trim().parse().ok())
}

/// Junta `instance.cfg` y `mmc-pack.json`. `fallback_name`: el nombre de la carpeta, si el archivo no trae uno.
pub fn plan_mmc(cfg: &BTreeMap<String, String>, pack: &MmcPack, fallback_name: &str) -> Result<MmcPlan, MmcError> {
    if pack.format_version != 1 {
        return Err(MmcError::Format);
    }
    let mut minecraft = None;
    let mut loader = None;
    let mut unsupported = vec![];
    for c in pack.components.iter().filter(|c| !c.disabled) {
        let version = c.version.clone().or_else(|| c.cached_version.clone());
        if c.uid == "net.minecraft" {
            minecraft = version;
        } else if let Some(kind) = mmc_loader(&c.uid) {
            if loader.is_some() {
                return Err(MmcError::TwoLoaders);
            }
            let v = version.ok_or(MmcError::BadVersion)?;
            if !valid_loader_version(&v) {
                return Err(MmcError::BadVersion);
            }
            loader = Some((kind, v));
        } else if !MMC_KNOWN.contains(&c.uid.as_str()) {
            unsupported.push(c.uid.clone());
        }
    }
    let minecraft = minecraft.ok_or(MmcError::NoMinecraft)?;
    if !crate::layout::valid_id(&minecraft) {
        return Err(MmcError::BadVersion);
    }

    let mut dropped = vec![];
    let mut options = InstanceOptions::default();
    if truthy(cfg, "OverrideMemory") {
        match num(cfg, "MaxMemAlloc") {
            Some(mb) if (MEMORY_MIN_MB..=MEMORY_MAX_MB).contains(&mb) => options.memory = Memory::Fixed { mb },
            _ => dropped.push("memory"),
        }
    }
    if truthy(cfg, "OverrideJavaArgs") {
        let args = cfg.get("JvmArgs").cloned().unwrap_or_default();
        if split_args(&args).is_ok() {
            options.jvm_args = args.trim().to_string();
        } else {
            dropped.push("jvm_args");
        }
    }
    if truthy(cfg, "OverrideWindow") && !truthy(cfg, "LaunchMaximized") {
        if let (Some(width), Some(height)) = (num(cfg, "MinecraftWinWidth"), num(cfg, "MinecraftWinHeight")) {
            if (RES_MIN..=RES_MAX).contains(&width) && (RES_MIN..=RES_MAX).contains(&height) {
                options.resolution = Some(Resolution { width, height });
            }
        }
    }
    // La ruta de Java apunta a otro programa (o a otra PC): se usa el Java automático.
    if truthy(cfg, "OverrideJavaLocation") && cfg.get("JavaPath").is_some_and(|p| !p.trim().is_empty()) {
        dropped.push("java_path");
    }

    let name = cfg.get("name").map(|n| n.chars().filter(|c| !c.is_control()).collect::<String>()).unwrap_or_default();
    let name = if name.trim().is_empty() { fallback_name.to_string() } else { name.trim().to_string() };
    Ok(MmcPlan { name, minecraft, loader, options, unsupported, dropped })
}

/// Carpeta del juego dentro de la instancia, como la elige Prism: `.minecraft` solo si existe y
/// `minecraft` no; si no, `minecraft`.
pub fn mmc_game_dir(has_dot_minecraft: bool, has_minecraft: bool) -> &'static str {
    if has_dot_minecraft && !has_minecraft {
        ".minecraft"
    } else {
        "minecraft"
    }
}

/// ¿La versión del loader que guardó otro programa es esta de nuestra lista? En Forge la nuestra lleva la
/// de Minecraft adelante («1.20.1-47.2.0»); la de Prism o del pack, no («47.2.0»).
pub fn loader_matches(list_id: &str, list_name: &str, wanted: &str) -> bool {
    list_id == wanted || list_name == wanted
}

/// Qué tipo de archivo es, por los nombres de sus entradas (zip) o de su carpeta.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Mrpack,
    /// MultiMC o Prism (mismo formato).
    Mmc,
    /// Zip de CurseForge: necesita su API para bajar los mods (espera la llave).
    CurseForge,
    Unknown,
}

/// Mira las rutas de un zip. `modrinth.index.json` cuenta solo en la raíz; `instance.cfg` en cualquier
/// nivel (se usa el menos profundo); `manifest.json` de CurseForge solo en la raíz.
pub fn detect<'a>(entries: impl IntoIterator<Item = &'a str>) -> (Kind, String) {
    let mut cfg_root: Option<String> = None;
    let mut mrpack = false;
    let mut curse = false;
    for e in entries {
        match e {
            "modrinth.index.json" => mrpack = true,
            "manifest.json" => curse = true,
            _ => {}
        }
        if let Some(root) = e.strip_suffix("instance.cfg").filter(|r| r.is_empty() || r.ends_with('/')) {
            if cfg_root.as_ref().is_none_or(|c| root.matches('/').count() < c.matches('/').count()) {
                cfg_root = Some(root.to_string());
            }
        }
    }
    if mrpack {
        (Kind::Mrpack, String::new())
    } else if let Some(r) = cfg_root {
        (Kind::Mmc, r)
    } else if curse {
        (Kind::CurseForge, String::new())
    } else {
        (Kind::Unknown, String::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, url: &str, client: Option<&str>) -> MrpackFile {
        MrpackFile {
            path: path.into(),
            hashes: [("sha1".to_string(), "a".repeat(40)), ("sha512".to_string(), "b".repeat(128))].into(),
            env: client.map(|c| MrpackEnv { client: Some(c.into()), server: Some("required".into()) }),
            downloads: vec![url.into()],
            file_size: 7,
        }
    }

    fn index(deps: &[(&str, &str)], files: Vec<MrpackFile>) -> MrpackIndex {
        MrpackIndex {
            format_version: 1,
            game: "minecraft".into(),
            version_id: "1.0".into(),
            name: "Mi pack".into(),
            summary: None,
            files,
            dependencies: deps.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        }
    }

    #[test]
    fn rel_paths_cannot_escape_or_break_windows() {
        for ok in ["mods/a.jar", "config/x/y.toml", "resourcepacks/Pack 1.zip"] {
            assert!(safe_rel_path(ok), "{ok}");
        }
        for bad in [
            "../a.jar", "mods/../../a", "/etc/passwd", "\\a", "C:/a", "C:\\a", "mods\\a.jar", "", "mods//a", "./a", "mods/con.txt", "mods/a.",
            "mods/a ", "mods/a?.jar", "mods/a:b",
        ] {
            assert!(!safe_rel_path(bad), "{bad}");
        }
    }

    #[test]
    fn only_listed_https_hosts() {
        assert!(host_allowed("https://cdn.modrinth.com/data/x.jar", PACK_HOSTS));
        assert!(host_allowed("https://github.com/a/b/releases/download/v1/x.jar", PACK_HOSTS));
        for bad in [
            "http://cdn.modrinth.com/x.jar",
            "https://cdn.modrinth.com.evil.net/x.jar",
            "https://evil.net/cdn.modrinth.com/x.jar",
            "https://user@cdn.modrinth.com/x.jar",
            "https://cdn.modrinth.com:8443/x.jar",
            "https://cdn.modrinth.com/a b.jar",
        ] {
            assert!(!host_allowed(bad, PACK_HOSTS), "{bad}");
        }
    }

    #[test]
    fn plan_reads_loader_and_sorts_files() {
        let idx = index(
            &[("minecraft", "1.20.1"), ("forge", "47.2.0")],
            vec![
                file("mods/a.jar", "https://cdn.modrinth.com/a.jar", None),
                file("mods/b.jar", "https://cdn.modrinth.com/b.jar", Some("optional")),
                file("mods/server.jar", "https://cdn.modrinth.com/s.jar", Some("unsupported")),
                file("mods/evil.jar", "https://evil.net/e.jar", None),
                file("../escape.jar", "https://cdn.modrinth.com/e.jar", None),
            ],
        );
        let p = plan_mrpack(&idx).unwrap();
        assert_eq!(p.minecraft, "1.20.1");
        assert_eq!(p.loader, Some((LoaderKind::Forge, "47.2.0".into())));
        assert_eq!(p.files.iter().map(|f| (f.path.as_str(), f.need)).collect::<Vec<_>>(), [("mods/a.jar", Need::Required), ("mods/b.jar", Need::Optional)]);
        assert_eq!(p.blocked, [("mods/evil.jar".to_string(), Blocked::Host), ("../escape.jar".to_string(), Blocked::BadPath)]);
        assert_eq!(chosen_files(&p, &[]).len(), 1);
        assert_eq!(chosen_files(&p, &["mods/b.jar".into()]).len(), 2);
    }

    #[test]
    fn plan_rejects_bad_packs() {
        assert_eq!(plan_mrpack(&index(&[("fabric-loader", "0.16.0")], vec![])), Err(PackError::NoMinecraft));
        assert_eq!(plan_mrpack(&index(&[("minecraft", "1.21"), ("fabric-loader", "1"), ("forge", "2")], vec![])), Err(PackError::TwoLoaders));
        assert_eq!(plan_mrpack(&index(&[("minecraft", "../x")], vec![])), Err(PackError::BadVersion));
        let mut i = index(&[("minecraft", "1.21")], vec![]);
        i.format_version = 2;
        assert_eq!(plan_mrpack(&i), Err(PackError::Format));
        // Un programa que no se conoce se avisa, no se rechaza.
        let p = plan_mrpack(&index(&[("minecraft", "1.21"), ("otro", "1")], vec![])).unwrap();
        assert_eq!(p.unknown, ["otro"]);
    }

    #[test]
    fn missing_sha512_blocks_the_file() {
        let mut f = file("mods/a.jar", "https://cdn.modrinth.com/a.jar", None);
        f.hashes.remove("sha512");
        let p = plan_mrpack(&index(&[("minecraft", "1.21")], vec![f])).unwrap();
        assert_eq!(p.blocked, [("mods/a.jar".to_string(), Blocked::NoHash)]);
    }

    #[test]
    fn overrides_layer_and_skip_server() {
        assert_eq!(override_target("overrides/config/a.toml"), Some((0, "config/a.toml")));
        assert_eq!(override_target("client-overrides/options.txt"), Some((1, "options.txt")));
        assert_eq!(override_target("server-overrides/server.properties"), None);
        assert_eq!(override_target("overrides/../x"), None);
        assert_eq!(override_target("overrides/"), None);
        assert_eq!(override_target("modrinth.index.json"), None);
    }

    #[test]
    fn detects_kind_by_entries() {
        assert_eq!(detect(["modrinth.index.json", "overrides/a"]).0, Kind::Mrpack);
        assert_eq!(detect(["Pack/instance.cfg", "Pack/mmc-pack.json", "Pack/.minecraft/mods/a.jar", "Pack/.minecraft/x/instance.cfg"]), (Kind::Mmc, "Pack/".into()));
        assert_eq!(detect(["instance.cfg"]), (Kind::Mmc, String::new()));
        assert_eq!(detect(["manifest.json", "overrides/mods/a.jar"]).0, Kind::CurseForge);
        assert_eq!(detect(["overrides/manifest.json"]).0, Kind::Unknown);
        assert_eq!(detect(["myinstance.cfg"]).0, Kind::Unknown);
    }

    #[test]
    fn reads_both_cfg_formats() {
        let old = "InstanceType=OneSix\nname=Mi \\#1 serie # comentario\nJvmArgs=-Dx=1\\t\nOverrideMemory=true\nMaxMemAlloc=4096\n";
        let c = parse_instance_cfg(old);
        assert_eq!(c["name"], "Mi #1 serie");
        assert_eq!(c["JvmArgs"], "-Dx=1\t");
        let prism = "[General]\nConfigVersion=1.3\nname=\"Serie, temporada 2\"\nOverrideJavaArgs=true\nJvmArgs=\"-XX:+UseG1GC -Da=\\\"b c\\\"\"\n";
        let c = parse_instance_cfg(prism);
        assert_eq!(c["name"], "Serie, temporada 2");
        assert_eq!(c["JvmArgs"], "-XX:+UseG1GC -Da=\"b c\"");
    }

    #[test]
    fn mmc_plan_maps_components_and_settings() {
        let cfg = parse_instance_cfg(
            "name=Serie\nOverrideMemory=true\nMaxMemAlloc=6144\nOverrideJavaLocation=true\nJavaPath=C:/Prism/java/bin/javaw.exe\nOverrideWindow=true\nMinecraftWinWidth=1280\nMinecraftWinHeight=720\n",
        );
        let pack: MmcPack = serde_json::from_str(
            r#"{"formatVersion":1,"components":[
                {"uid":"org.lwjgl3","version":"3.3.1","dependencyOnly":true},
                {"uid":"net.minecraft","version":"1.20.1","important":true},
                {"uid":"net.minecraftforge","version":"47.2.0"},
                {"uid":"net.fabricmc.fabric-loader","version":"0.15.0","disabled":true},
                {"uid":"custom.jarmod.1234","cachedVersion":"1"}]}"#,
        )
        .unwrap();
        let p = plan_mmc(&cfg, &pack, "carpeta").unwrap();
        assert_eq!(p.name, "Serie");
        assert_eq!(p.minecraft, "1.20.1");
        assert_eq!(p.loader, Some((LoaderKind::Forge, "47.2.0".into())));
        assert_eq!(p.options.memory, Memory::Fixed { mb: 6144 });
        assert_eq!(p.options.resolution, Some(Resolution { width: 1280, height: 720 }));
        assert_eq!(p.unsupported, ["custom.jarmod.1234"]);
        assert_eq!(p.dropped, ["java_path"]);
    }

    #[test]
    fn mmc_plan_errors_and_fallback_name() {
        let pack: MmcPack = serde_json::from_str(r#"{"formatVersion":1,"components":[{"uid":"net.minecraft","cachedVersion":"1.12.2"}]}"#).unwrap();
        let p = plan_mmc(&BTreeMap::new(), &pack, "Mi carpeta").unwrap();
        assert_eq!((p.name.as_str(), p.minecraft.as_str(), p.loader), ("Mi carpeta", "1.12.2", None));
        let none: MmcPack = serde_json::from_str(r#"{"formatVersion":1,"components":[]}"#).unwrap();
        assert_eq!(plan_mmc(&BTreeMap::new(), &none, "x"), Err(MmcError::NoMinecraft));
        let two: MmcPack = serde_json::from_str(
            r#"{"formatVersion":1,"components":[{"uid":"net.minecraft","version":"1.20.1"},{"uid":"net.minecraftforge","version":"1"},{"uid":"net.neoforged","version":"2"}]}"#,
        )
        .unwrap();
        assert_eq!(plan_mmc(&BTreeMap::new(), &two, "x"), Err(MmcError::TwoLoaders));
    }

    #[test]
    fn game_dir_like_prism() {
        assert_eq!(mmc_game_dir(true, false), ".minecraft");
        assert_eq!(mmc_game_dir(true, true), "minecraft");
        assert_eq!(mmc_game_dir(false, false), "minecraft");
    }
}
