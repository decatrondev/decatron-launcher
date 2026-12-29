//! Contenido de Modrinth (mods, paquetes de recursos y shaders): lo que devuelve su API y las reglas para elegir qué instalar (sin red ni disco).
//! Leído de docs.modrinth.com el 2026-12-08 (API v2).

use crate::loader::LoaderKind;
use crate::packs::safe_pack_name;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::HashSet;

/// Lo que se instala en una instancia desde Modrinth.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Content {
    Mod,
    ResourcePack,
    Shader,
}

impl Content {
    pub const ALL: [Content; 3] = [Content::Mod, Content::ResourcePack, Content::Shader];

    fn project_type(self) -> &'static str {
        match self {
            Content::Mod => "mod",
            Content::ResourcePack => "resourcepack",
            Content::Shader => "shader",
        }
    }

    /// Carpeta dentro de la del juego.
    pub fn dir(self) -> &'static str {
        match self {
            Content::Mod => "mods",
            Content::ResourcePack => "resourcepacks",
            Content::Shader => "shaderpacks",
        }
    }

    fn extension(self) -> &'static str {
        match self {
            Content::Mod => ".jar",
            _ => ".zip",
        }
    }

    /// Etiquetas de Modrinth que sirven en una instancia. Los shaders son los de Iris (y Oculus, que usa
    /// los mismos): los que solo son para OptiFine no se ofrecen.
    pub fn tags(self, loader: Option<LoaderKind>, mc: &str) -> Vec<&'static str> {
        match self {
            Content::Mod => loader_tags(loader, mc),
            Content::ResourcePack => vec!["minecraft"],
            Content::Shader => vec!["iris"],
        }
    }
}

/// Únicos servidores de los que se aceptan archivos de mods.
pub const FILE_HOSTS: &[&str] = &["cdn.modrinth.com"];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Hashes {
    pub sha1: String,
    #[serde(default)]
    pub sha512: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct MrFile {
    pub url: String,
    pub filename: String,
    #[serde(default)]
    pub primary: bool,
    #[serde(default)]
    pub size: u64,
    pub hashes: Hashes,
    /// Archivos extra (fuentes, firmas, paquetes de recursos). `None` en el `.jar` del mod.
    #[serde(default)]
    pub file_type: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct MrDependency {
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub file_name: Option<String>,
    /// required, optional, incompatible o embedded.
    pub dependency_type: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct MrVersion {
    pub id: String,
    pub project_id: String,
    #[serde(default)]
    pub name: String,
    pub version_number: String,
    /// release, beta o alpha.
    pub version_type: String,
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub files: Vec<MrFile>,
    #[serde(default)]
    pub dependencies: Vec<MrDependency>,
    #[serde(default)]
    pub date_published: String,
}

/// Etiquetas de loader de Modrinth que sirven en una instancia. Quilt acepta mods de Fabric, y NeoForge
/// para 1.20.1 acepta los de Forge (era el mismo proyecto). La primera es la preferida.
pub fn loader_tags(loader: Option<LoaderKind>, mc: &str) -> Vec<&'static str> {
    match loader {
        None => vec![],
        Some(LoaderKind::Fabric) => vec!["fabric"],
        Some(LoaderKind::Quilt) => vec!["quilt", "fabric"],
        Some(LoaderKind::Forge) => vec!["forge"],
        Some(LoaderKind::NeoForge) if mc == "1.20.1" => vec!["neoforge", "forge"],
        Some(LoaderKind::NeoForge) => vec!["neoforge"],
    }
}

/// Filtro de búsqueda: solo ese tipo, de esas etiquetas (cualquiera) y de esa versión de Minecraft.
pub fn search_facets(kind: Content, mc: &str, tags: &[&str]) -> String {
    let loaders: Vec<String> = tags.iter().map(|t| format!("categories:{t}")).collect();
    serde_json::json!([[format!("project_type:{}", kind.project_type())], loaders, [format!("versions:{mc}")]]).to_string()
}

pub fn fits(v: &MrVersion, mc: &str, tags: &[&str]) -> bool {
    v.game_versions.iter().any(|g| g == mc) && v.loaders.iter().any(|l| tags.contains(&l.as_str()))
}

fn type_rank(t: &str) -> u8 {
    match t {
        "release" => 0,
        "beta" => 1,
        _ => 2,
    }
}

/// La versión que conviene instalar: estable antes que beta y beta antes que alpha; entre iguales, la del
/// loader preferido y después la más nueva.
pub fn pick_version<'a>(versions: &'a [MrVersion], kind: Content, mc: &str, tags: &[&str]) -> Option<&'a MrVersion> {
    versions
        .iter()
        .filter(|v| fits(v, mc, tags) && primary_file(v, kind).is_some())
        .min_by_key(|v| {
            let loader = v.loaders.iter().filter_map(|l| tags.iter().position(|t| t == l)).min().unwrap_or(usize::MAX);
            (type_rank(&v.version_type), loader, Reverse(v.date_published.clone()))
        })
}

/// El archivo a instalar: el marcado como principal o, si no hay, el primero. Tiene que ser un `.jar`
/// (mods) o un `.zip` (paquetes), con nombre sin rutas y venir de los servidores de Modrinth.
pub fn primary_file(v: &MrVersion, kind: Content) -> Option<&MrFile> {
    let jars: Vec<&MrFile> = v.files.iter().filter(|f| f.file_type.is_none() && valid_file(f, kind)).collect();
    jars.iter().find(|f| f.primary).or(jars.first()).copied()
}

pub fn valid_file(f: &MrFile, kind: Content) -> bool {
    safe_content_name(&f.filename, kind) && allowed_url(&f.url) && f.hashes.sha1.len() == 40 && f.hashes.sha1.chars().all(|c| c.is_ascii_hexdigit())
}

/// Nombre de archivo sin carpetas y con la extensión de ese tipo.
pub fn safe_content_name(name: &str, kind: Content) -> bool {
    name.to_ascii_lowercase().ends_with(kind.extension()) && safe_pack_name(name)
}

/// Nombre de archivo de mod: termina en `.jar`, sin carpetas.
pub fn safe_file_name(name: &str) -> bool {
    safe_content_name(name, Content::Mod)
}

/// Solo `https://` a los servidores de [`FILE_HOSTS`].
pub fn allowed_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    FILE_HOSTS.contains(&host)
}

/// Lo que pide una versión de otros proyectos.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Needed {
    /// Una versión exacta.
    Version(String),
    /// Un proyecto: se elige su mejor versión compatible.
    Project(String),
}

/// Dependencias obligatorias que todavía no están (ni instaladas ni ya planeadas).
pub fn required(v: &MrVersion, have_projects: &HashSet<String>) -> Vec<Needed> {
    v.dependencies
        .iter()
        .filter(|d| d.dependency_type == "required")
        .filter_map(|d| match (&d.project_id, &d.version_id) {
            (Some(p), _) if have_projects.contains(p) => None,
            (_, Some(id)) => Some(Needed::Version(id.clone())),
            (Some(p), None) => Some(Needed::Project(p.clone())),
            (None, None) => None,
        })
        .collect()
}

/// Proyectos con los que esta versión dice no funcionar.
pub fn incompatible(v: &MrVersion) -> Vec<String> {
    v.dependencies.iter().filter(|d| d.dependency_type == "incompatible").filter_map(|d| d.project_id.clone()).collect()
}

/// ¿Se ofrece `candidate` como actualización de `current`? Tiene que ser otra versión, más nueva, y si la
/// actual es estable, también estable (no se pasa a una de prueba sin pedirlo).
pub fn is_update(current: &MrVersion, candidate: &MrVersion) -> bool {
    candidate.id != current.id
        && candidate.date_published > current.date_published
        && (current.version_type != "release" || candidate.version_type == "release")
}

pub const DISABLED_SUFFIX: &str = ".disabled";

/// Nombre del archivo apagado («mod.jar» → «mod.jar.disabled») y al revés.
pub fn disabled_name(file: &str) -> String {
    format!("{file}{DISABLED_SUFFIX}")
}

/// `Some((nombre del .jar, encendido))` si el archivo es un mod (encendido o apagado).
pub fn mod_file(name: &str) -> Option<(String, bool)> {
    match name.strip_suffix(DISABLED_SUFFIX) {
        Some(base) if safe_file_name(base) => Some((base.to_string(), false)),
        Some(_) => None,
        None => safe_file_name(name).then(|| (name.to_string(), true)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, primary: bool) -> MrFile {
        MrFile {
            url: format!("https://cdn.modrinth.com/data/AAAA/versions/BBBB/{name}"),
            filename: name.into(),
            primary,
            size: 10,
            hashes: Hashes { sha1: "a".repeat(40), sha512: None },
            file_type: None,
        }
    }

    fn ver(id: &str, kind: &str, loaders: &[&str], mc: &[&str], date: &str) -> MrVersion {
        MrVersion {
            id: id.into(),
            project_id: "P".into(),
            name: id.into(),
            version_number: id.into(),
            version_type: kind.into(),
            loaders: loaders.iter().map(|s| s.to_string()).collect(),
            game_versions: mc.iter().map(|s| s.to_string()).collect(),
            files: vec![file(&format!("{id}.jar"), true)],
            dependencies: vec![],
            date_published: date.into(),
        }
    }

    #[test]
    fn tags_per_loader() {
        assert_eq!(loader_tags(Some(LoaderKind::Quilt), "1.21.4"), vec!["quilt", "fabric"]);
        assert_eq!(loader_tags(Some(LoaderKind::NeoForge), "1.20.1"), vec!["neoforge", "forge"]);
        assert_eq!(loader_tags(Some(LoaderKind::NeoForge), "1.21.4"), vec!["neoforge"]);
        assert!(loader_tags(None, "1.21.4").is_empty());
    }

    #[test]
    fn facets() {
        assert_eq!(
            search_facets(Content::Mod, "1.21.4", &["quilt", "fabric"]),
            r#"[["project_type:mod"],["categories:quilt","categories:fabric"],["versions:1.21.4"]]"#
        );
    }

    #[test]
    fn picks_newest_stable_then_beta() {
        let vs = vec![
            ver("beta-new", "beta", &["fabric"], &["1.21.4"], "2026-03-01"),
            ver("rel-old", "release", &["fabric"], &["1.21.4"], "2026-01-01"),
            ver("rel-new", "release", &["fabric"], &["1.21.4"], "2026-02-01"),
            ver("other-mc", "release", &["fabric"], &["1.20.1"], "2026-04-01"),
            ver("forge", "release", &["forge"], &["1.21.4"], "2026-05-01"),
        ];
        assert_eq!(pick_version(&vs, Content::Mod, "1.21.4", &["fabric"]).unwrap().id, "rel-new");
        assert_eq!(pick_version(&vs[..1], Content::Mod, "1.21.4", &["fabric"]).unwrap().id, "beta-new");
        assert!(pick_version(&vs, Content::Mod, "1.19", &["fabric"]).is_none());
    }

    #[test]
    fn quilt_prefers_its_own_build() {
        let vs = vec![
            ver("fabric", "release", &["fabric"], &["1.21.4"], "2026-02-01"),
            ver("quilt", "release", &["quilt"], &["1.21.4"], "2026-01-01"),
        ];
        assert_eq!(pick_version(&vs, Content::Mod, "1.21.4", &["quilt", "fabric"]).unwrap().id, "quilt");
    }

    #[test]
    fn files_must_be_safe() {
        let mut v = ver("a", "release", &["fabric"], &["1.21.4"], "x");
        v.files = vec![
            MrFile { file_type: Some("sources-jar".into()), ..file("a-sources.jar", false) },
            file("a.jar", false),
        ];
        assert_eq!(primary_file(&v, Content::Mod).unwrap().filename, "a.jar");
        v.files = vec![MrFile { url: "https://evil.example/a.jar".into(), ..file("a.jar", true) }];
        assert!(primary_file(&v, Content::Mod).is_none());
        v.files = vec![file("../a.jar", true)];
        assert!(primary_file(&v, Content::Mod).is_none());
        v.files = vec![file("a.zip", true)];
        assert!(primary_file(&v, Content::Mod).is_none());
        assert!(!allowed_url("http://cdn.modrinth.com/a.jar"));
        assert!(!allowed_url("https://cdn.modrinth.com.evil.example/a.jar"));
        assert!(allowed_url("https://cdn.modrinth.com/data/x/a.jar"));
    }

    #[test]
    fn dependencies() {
        let mut v = ver("a", "release", &["fabric"], &["1.21.4"], "x");
        v.dependencies = vec![
            MrDependency { version_id: None, project_id: Some("api".into()), file_name: None, dependency_type: "required".into() },
            MrDependency { version_id: Some("v9".into()), project_id: Some("lib".into()), file_name: None, dependency_type: "required".into() },
            MrDependency { version_id: None, project_id: Some("opt".into()), file_name: None, dependency_type: "optional".into() },
            MrDependency { version_id: None, project_id: Some("bad".into()), file_name: None, dependency_type: "incompatible".into() },
            MrDependency { version_id: None, project_id: Some("emb".into()), file_name: None, dependency_type: "embedded".into() },
        ];
        let have: HashSet<String> = ["lib".to_string()].into();
        assert_eq!(required(&v, &have), vec![Needed::Project("api".into())]);
        assert_eq!(required(&v, &HashSet::new()).len(), 2);
        assert_eq!(incompatible(&v), vec!["bad".to_string()]);
    }

    #[test]
    fn updates() {
        let cur = ver("a", "release", &["fabric"], &["1.21.4"], "2026-01-01");
        assert!(is_update(&cur, &ver("b", "release", &["fabric"], &["1.21.4"], "2026-02-01")));
        assert!(!is_update(&cur, &ver("b", "beta", &["fabric"], &["1.21.4"], "2026-02-01")));
        assert!(!is_update(&cur, &ver("b", "release", &["fabric"], &["1.21.4"], "2025-12-01")));
        assert!(!is_update(&cur, &cur.clone()));
        let beta = ver("a", "beta", &["fabric"], &["1.21.4"], "2026-01-01");
        assert!(is_update(&beta, &ver("b", "alpha", &["fabric"], &["1.21.4"], "2026-02-01")));
    }

    #[test]
    fn enabled_and_disabled_files() {
        assert_eq!(mod_file("sodium.jar"), Some(("sodium.jar".into(), true)));
        assert_eq!(mod_file("sodium.jar.disabled"), Some(("sodium.jar".into(), false)));
        assert_eq!(mod_file("readme.txt"), None);
        assert_eq!(mod_file(".hidden.jar"), None);
        assert_eq!(disabled_name("a.jar"), "a.jar.disabled");
    }
}
