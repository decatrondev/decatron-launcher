//! Loaders (Fabric, Quilt, Forge y NeoForge): qué son, cómo se llama la carpeta de cada uno, qué
//! versiones de Minecraft acepta cada uno y cómo se junta su archivo con el de la versión de Mojang.
//! Sin red ni disco: lo que baja e instala está en `launcher-loaders`.

use crate::model::{Arguments, AssetIndexRef, JavaVersion, Library, Logging, VersionJson, VersionKind};
use crate::platform::compare_dotted;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LoaderKind {
    Fabric,
    Quilt,
    Forge,
    NeoForge,
}

impl LoaderKind {
    pub const ALL: [LoaderKind; 4] = [LoaderKind::Fabric, LoaderKind::Quilt, LoaderKind::Forge, LoaderKind::NeoForge];

    pub fn as_str(self) -> &'static str {
        match self {
            LoaderKind::Fabric => "fabric",
            LoaderKind::Quilt => "quilt",
            LoaderKind::Forge => "forge",
            LoaderKind::NeoForge => "neoforge",
        }
    }

    /// Forge y NeoForge se instalan con su instalador oficial y necesitan Java para terminar.
    pub fn needs_java_to_install(self) -> bool {
        matches!(self, LoaderKind::Forge | LoaderKind::NeoForge)
    }
}

/// El loader de una instancia: cuál y qué versión. Sin loader, la instancia es Vanilla.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LoaderRef {
    pub kind: LoaderKind,
    /// Tal como la publica el loader. En Forge, la versión completa de su repositorio («1.21.4-54.1.22»).
    pub version: String,
}

/// Largo máximo de la versión de un loader.
const LOADER_VERSION_MAX: usize = 48;

/// La versión de un loader es segura como parte de un nombre de carpeta y de una dirección.
pub fn valid_loader_version(v: &str) -> bool {
    !v.is_empty()
        && v.len() <= LOADER_VERSION_MAX
        && !v.starts_with(['.', '-'])
        && !v.contains("..")
        && v.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
}

impl LoaderRef {
    pub fn is_valid(&self) -> bool {
        valid_loader_version(&self.version)
    }

    /// Nombre de la carpeta dentro de `versions/` donde queda instalado este loader para una versión
    /// de Minecraft. Fabric y Quilt usan el mismo nombre que su launcher oficial.
    pub fn profile_id(&self, mc: &str) -> String {
        match self.kind {
            LoaderKind::Fabric => format!("fabric-loader-{}-{mc}", self.version),
            LoaderKind::Quilt => format!("quilt-loader-{}-{mc}", self.version),
            // La versión de Forge ya trae la de Minecraft adelante.
            LoaderKind::Forge => format!("forge-{}", self.version),
            LoaderKind::NeoForge => format!("neoforge-{}", self.version),
        }
    }

    /// Versión que se muestra en pantalla: en Forge, sin la de Minecraft («54.1.22»).
    pub fn display_version(&self, mc: &str) -> String {
        match self.kind {
            LoaderKind::Forge => forge_display(&self.version, mc),
            LoaderKind::NeoForge => self.version.strip_prefix(&format!("{mc}-")).unwrap_or(&self.version).to_string(),
            _ => self.version.clone(),
        }
    }
}

/// «1.21.4-54.1.22» → «54.1.22»; «1.7.10-10.13.4.1614-1.7.10» → «10.13.4.1614».
pub fn forge_display(full: &str, mc: &str) -> String {
    let v = full.strip_prefix(&format!("{mc}-")).unwrap_or(full);
    v.strip_suffix(&format!("-{mc}")).unwrap_or(v).to_string()
}

/// Partes numéricas de una versión de Minecraft oficial: «1.21.4» → [1, 21, 4], «26.3» → [26, 3].
/// `None` para previas, antiguas o nombres raros («24w14a», «1.21-pre1», «b1.7.3»).
pub(crate) fn release_parts(mc: &str) -> Option<Vec<u32>> {
    let parts: Option<Vec<u32>> = mc.split('.').map(|p| p.parse().ok()).collect();
    parts.filter(|p| (2..=3).contains(&p.len()))
}

/// Forge con instalador del formato que sabe instalar el launcher: desde Minecraft 1.7.10.
/// (Las versiones de antes usan otros formatos que no se probaron.)
pub fn forge_supported(mc: &str) -> bool {
    match release_parts(mc).as_deref() {
        Some([1, minor, rest @ ..]) => (*minor, rest.first().copied().unwrap_or(0)) >= (7, 10),
        Some([year, ..]) => *year >= 26,
        _ => false,
    }
}

/// De dónde salen las versiones de NeoForge para una versión de Minecraft: el nombre del paquete en
/// su repositorio y el comienzo de sus versiones. 1.20.1 es un caso aparte (se llamaba «forge»).
/// - 1.20.1 → («forge», «1.20.1-»)
/// - 1.21.4 → («neoforge», «21.4.»); 1.21 → («neoforge», «21.0.»)
/// - 26.3 → («neoforge», «26.3.0.»); 26.1.2 → («neoforge», «26.1.2.»)
pub fn neoforge_source(mc: &str) -> Option<(&'static str, String)> {
    if mc == "1.20.1" {
        return Some(("forge", "1.20.1-".into()));
    }
    match release_parts(mc).as_deref() {
        Some([1, minor, rest @ ..]) if *minor >= 20 => {
            let patch = rest.first().copied().unwrap_or(0);
            if *minor == 20 && patch < 2 {
                return None;
            }
            Some(("neoforge", format!("{minor}.{patch}.")))
        }
        Some([year, minor, rest @ ..]) if *year >= 26 => {
            Some(("neoforge", format!("{year}.{minor}.{}.", rest.first().copied().unwrap_or(0))))
        }
        _ => None,
    }
}

/// Compara versiones de loaders: primero los números («0.31.0» > «0.30.2»); con los mismos números,
/// la que no tiene sufijo («-beta.6», «-rc1») es más nueva.
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let split = |s: &str| -> (String, String) {
        match s.find(['-', '+']) {
            Some(i) => (s[..i].to_string(), s[i + 1..].to_string()),
            None => (s.to_string(), String::new()),
        }
    };
    let ((am, asf), (bm, bsf)) = (split(a), split(b));
    match compare_dotted(&am, &bm) {
        Ordering::Equal => match (asf.is_empty(), bsf.is_empty()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            // «beta.10» > «beta.9»: se comparan las partes con número por su número.
            (false, false) => compare_suffix(&asf, &bsf),
        },
        o => o,
    }
}

fn compare_suffix(a: &str, b: &str) -> Ordering {
    let (pa, pb): (Vec<&str>, Vec<&str>) = (a.split('.').collect(), b.split('.').collect());
    for i in 0..pa.len().max(pb.len()) {
        let (x, y) = (pa.get(i).copied().unwrap_or(""), pb.get(i).copied().unwrap_or(""));
        let o = match (x.parse::<u64>(), y.parse::<u64>()) {
            (Ok(m), Ok(n)) => m.cmp(&n),
            _ => x.cmp(y),
        };
        if o.is_ne() {
            return o;
        }
    }
    Ordering::Equal
}

/// ¿Es una versión de prueba? (Quilt y NeoForge lo marcan en el nombre.)
pub fn is_prerelease(v: &str) -> bool {
    let l = v.to_ascii_lowercase();
    ["beta", "alpha", "pre", "rc"].iter().any(|w| l.contains(w))
}

/// Una versión de un loader, para elegir en pantalla.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoaderVersion {
    /// La que se guarda en la instancia.
    pub id: String,
    /// La que se muestra.
    pub name: String,
    /// Estable (no es de prueba).
    pub stable: bool,
    /// La que se propone por defecto (como mucho una por lista).
    pub recommended: bool,
}

/// Ordena de la más nueva a la más vieja y marca la recomendada: la que indique el loader
/// (`preferred`) o, si no indica ninguna, la estable más nueva (o la más nueva si no hay estables).
pub fn finish_list(mut list: Vec<LoaderVersion>, preferred: Option<&str>) -> Vec<LoaderVersion> {
    list.sort_by(|a, b| compare_versions(&b.name, &a.name));
    list.dedup_by(|a, b| a.id == b.id);
    let pick = preferred
        .and_then(|p| list.iter().position(|v| v.id == p))
        .or_else(|| list.iter().position(|v| v.stable))
        .or(if list.is_empty() { None } else { Some(0) });
    for (i, v) in list.iter_mut().enumerate() {
        v.recommended = Some(i) == pick;
    }
    list
}

/// Versiones de Forge para una versión de Minecraft, a partir de la lista de su repositorio
/// (`maven-metadata.xml`). `recommended`/`latest` salen de su lista de promociones.
pub fn forge_versions(metadata_xml: &str, mc: &str, recommended: Option<&str>, latest: Option<&str>) -> Vec<LoaderVersion> {
    if !forge_supported(mc) {
        return Vec::new();
    }
    let prefix = format!("{mc}-");
    let list: Vec<LoaderVersion> = xml_versions(metadata_xml)
        .into_iter()
        .filter(|v| v.starts_with(&prefix) && valid_loader_version(v))
        .map(|v| {
            let name = forge_display(&v, mc);
            LoaderVersion { stable: !is_prerelease(&name), name, id: v, recommended: false }
        })
        .collect();
    // La lista de promociones dice solo el número («54.1.22»): se busca la versión completa.
    let want = recommended.or(latest);
    let preferred = want.and_then(|w| list.iter().find(|v| v.name == w).map(|v| v.id.clone()));
    finish_list(list, preferred.as_deref())
}

/// Lo que hay entre `<version>` y `</version>` (la lista de Maven es simple: no hace falta leer XML completo).
pub fn xml_versions(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<version>") {
        let after = &rest[start + "<version>".len()..];
        let Some(end) = after.find("</version>") else { break };
        out.push(after[..end].trim().to_string());
        rest = &after[end..];
    }
    out
}

/// Versiones de NeoForge para una versión de Minecraft, a partir de la lista de su repositorio.
pub fn neoforge_versions(all: &[String], mc: &str) -> Vec<LoaderVersion> {
    let Some((_, prefix)) = neoforge_source(mc) else { return Vec::new() };
    let list = all
        .iter()
        .filter(|v| v.starts_with(&prefix) && valid_loader_version(v))
        .map(|v| {
            let name = v.strip_prefix("1.20.1-").unwrap_or(v).to_string();
            LoaderVersion { id: v.clone(), stable: !is_prerelease(v), name, recommended: false }
        })
        .collect();
    finish_list(list, None)
}

/// Archivo de versión de un loader: se apoya en el de Mojang (`inheritsFrom`) y solo trae lo que cambia.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct PartialVersion {
    pub id: String,
    #[serde(rename = "inheritsFrom", default, skip_serializing_if = "Option::is_none")]
    pub inherits_from: Option<String>,
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<VersionKind>,
    #[serde(rename = "mainClass", default, skip_serializing_if = "Option::is_none")]
    pub main_class: Option<String>,
    #[serde(rename = "minecraftArguments", default, skip_serializing_if = "Option::is_none")]
    pub minecraft_arguments: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments: Option<Arguments>,
    #[serde(default)]
    pub libraries: Vec<Library>,
    #[serde(rename = "javaVersion", default, skip_serializing_if = "Option::is_none")]
    pub java_version: Option<JavaVersion>,
    /// Forge pone `{}` para que no se use la configuración de registros de Mojang (trae la suya).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logging: Option<Logging>,
    #[serde(rename = "assetIndex", default, skip_serializing_if = "Option::is_none")]
    pub asset_index: Option<AssetIndexRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assets: Option<String>,
}

/// «grupo:nombre[:versión][:clasificador][@ext]» sin la versión: dos bibliotecas con la misma clave
/// son la misma biblioteca en versiones distintas.
pub fn library_key(name: &str) -> String {
    let (coords, ext) = match name.split_once('@') {
        Some((c, e)) => (c, Some(e)),
        None => (name, None),
    };
    let parts: Vec<&str> = coords.split(':').collect();
    let mut key = match parts.as_slice() {
        [g, a, _v, c] => format!("{g}:{a}:{c}"),
        [g, a, ..] => format!("{g}:{a}"),
        _ => coords.to_string(),
    };
    if let Some(e) = ext {
        key.push('@');
        key.push_str(e);
    }
    key
}

/// Junta el archivo del loader con el de la versión de Mojang, como lo hace el launcher oficial:
/// - lo que trae el loader reemplaza (clase principal, argumentos de texto, registros, Java);
/// - los argumentos en lista se suman después de los de Mojang;
/// - las bibliotecas del loader van primero; si Mojang trae la misma en otra versión, queda la del
///   loader (dos versiones de una misma biblioteca chocan al abrir el juego);
/// - el `.jar` del juego es el de Mojang.
pub fn merge(parent: &VersionJson, child: &PartialVersion) -> VersionJson {
    let mut v = parent.clone();
    v.id = child.id.clone();
    v.jar = Some(parent.jar.clone().unwrap_or_else(|| parent.id.clone()));
    if let Some(k) = child.kind {
        v.kind = k;
    }
    if let Some(m) = &child.main_class {
        v.main_class = m.clone();
    }
    if child.minecraft_arguments.is_some() {
        v.minecraft_arguments = child.minecraft_arguments.clone();
    }
    if let Some(ca) = &child.arguments {
        let a = v.arguments.get_or_insert_with(Arguments::default);
        a.game.extend(ca.game.iter().cloned());
        a.jvm.extend(ca.jvm.iter().cloned());
    }
    if child.java_version.is_some() {
        v.java_version = child.java_version.clone();
    }
    if child.logging.is_some() {
        v.logging = child.logging.clone();
    }
    if let (Some(ai), Some(assets)) = (&child.asset_index, &child.assets) {
        v.asset_index = ai.clone();
        v.assets = assets.clone();
    }

    let child_keys: BTreeSet<String> = child.libraries.iter().map(|l| library_key(&l.name)).collect();
    let mut libs: Vec<Library> = child.libraries.clone();
    for p in &parent.libraries {
        if !child_keys.contains(&library_key(&p.name)) {
            libs.push(p.clone());
            continue;
        }
        // La misma biblioteca en la misma versión: si el loader no dice de dónde bajarla y Mojang sí,
        // se usa la de Mojang (trae huella). Formatos viejos de Forge repiten las de Mojang así.
        if let Some(c) = libs.iter_mut().find(|c| c.name == p.name && c.downloads.is_none() && c.sha1.is_none()) {
            if p.downloads.is_some() {
                *c = p.clone();
            }
        }
    }
    v.libraries = libs;
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_ids_are_valid_folder_names() {
        let r = |kind, v: &str| LoaderRef { kind, version: v.into() };
        assert_eq!(r(LoaderKind::Fabric, "0.16.10").profile_id("1.21.4"), "fabric-loader-0.16.10-1.21.4");
        assert_eq!(r(LoaderKind::Quilt, "0.29.2").profile_id("1.21.4"), "quilt-loader-0.29.2-1.21.4");
        assert_eq!(r(LoaderKind::Forge, "1.7.10-10.13.4.1614-1.7.10").profile_id("1.7.10"), "forge-1.7.10-10.13.4.1614-1.7.10");
        assert_eq!(r(LoaderKind::NeoForge, "26.3.0.119").profile_id("26.3"), "neoforge-26.3.0.119");
        for id in ["fabric-loader-0.16.10-1.21.4", "forge-1.7.10-10.13.4.1614-1.7.10", "neoforge-1.20.1-47.1.106"] {
            assert!(crate::layout::valid_id(id), "{id}");
        }
        assert_eq!(r(LoaderKind::Forge, "1.7.10-10.13.4.1614-1.7.10").display_version("1.7.10"), "10.13.4.1614");
        assert_eq!(r(LoaderKind::NeoForge, "1.20.1-47.1.106").display_version("1.20.1"), "47.1.106");
    }

    #[test]
    fn loader_versions_are_checked() {
        for ok in ["0.16.10", "0.31.0-beta.6", "1.21.4-54.1.22", "0.15.4+mixin.0.8.7", "26.3.0.19-beta"] {
            assert!(valid_loader_version(ok), "{ok}");
        }
        for bad in ["", "../x", "a/b", "a\\b", ".x", "-x", "a..b", "a b", &"1".repeat(49)] {
            assert!(!valid_loader_version(bad), "{bad}");
        }
    }

    #[test]
    fn which_minecraft_each_loader_accepts() {
        assert!(forge_supported("1.7.10") && forge_supported("1.12.2") && forge_supported("1.21.4") && forge_supported("26.3"));
        assert!(!forge_supported("1.7.2") && !forge_supported("1.6.4") && !forge_supported("24w14a") && !forge_supported("b1.7.3"));
        assert_eq!(neoforge_source("1.20.1"), Some(("forge", "1.20.1-".into())));
        assert_eq!(neoforge_source("1.20.2"), Some(("neoforge", "20.2.".into())));
        assert_eq!(neoforge_source("1.21"), Some(("neoforge", "21.0.".into())));
        assert_eq!(neoforge_source("1.21.4"), Some(("neoforge", "21.4.".into())));
        assert_eq!(neoforge_source("26.3"), Some(("neoforge", "26.3.0.".into())));
        assert_eq!(neoforge_source("26.1.2"), Some(("neoforge", "26.1.2.".into())));
        assert_eq!(neoforge_source("1.20"), None);
        assert_eq!(neoforge_source("1.19.4"), None);
        assert_eq!(neoforge_source("26.4-rc-2"), None);
    }

    #[test]
    fn version_order() {
        assert_eq!(compare_versions("0.31.0-beta.6", "0.30.2"), Ordering::Greater);
        assert_eq!(compare_versions("0.30.2", "0.30.2-beta.1"), Ordering::Greater);
        assert_eq!(compare_versions("0.20.0-beta.10", "0.20.0-beta.9"), Ordering::Greater);
        assert_eq!(compare_versions("21.4.161", "21.4.99"), Ordering::Greater);
        assert_eq!(compare_versions("10.13.4.1614", "10.13.4.1614"), Ordering::Equal);
    }

    #[test]
    fn forge_list_from_maven() {
        let xml = "<metadata><versioning><versions>\
            <version>1.21.4-54.1.22</version><version>1.21.4-54.1.3</version><version>1.21.4-54.0.0</version>\
            <version>1.21.40-1.0</version><version>1.7.10-10.13.4.1614-1.7.10</version>\
            </versions></versioning></metadata>";
        let l = forge_versions(xml, "1.21.4", Some("54.1.3"), Some("54.1.22"));
        assert_eq!(l.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(), ["54.1.22", "54.1.3", "54.0.0"]);
        assert!(l[1].recommended && !l[0].recommended);
        // Sin «recommended», la última que diga la lista de promociones.
        let l = forge_versions(xml, "1.21.4", None, Some("54.1.22"));
        assert!(l[0].recommended);
        let old = forge_versions(xml, "1.7.10", None, None);
        assert_eq!(old[0].id, "1.7.10-10.13.4.1614-1.7.10");
        assert_eq!(old[0].name, "10.13.4.1614");
        assert!(forge_versions(xml, "1.6.4", None, None).is_empty());
    }

    #[test]
    fn neoforge_list() {
        let all: Vec<String> = ["21.4.1-beta", "21.4.160", "21.4.161", "21.40.1", "26.3.0.118", "26.3.0.119-beta", "1.20.1-47.1.106", "47.1.82"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let l = neoforge_versions(&all, "1.21.4");
        assert_eq!(l.iter().map(|v| v.id.as_str()).collect::<Vec<_>>(), ["21.4.161", "21.4.160", "21.4.1-beta"]);
        assert!(l[0].recommended && l[0].stable && !l[2].stable);
        // Si la más nueva es de prueba, se recomienda la estable más nueva.
        let l = neoforge_versions(&all, "26.3");
        assert_eq!(l[0].id, "26.3.0.119-beta");
        assert!(l[1].recommended && l[1].id == "26.3.0.118");
        let l = neoforge_versions(&all, "1.20.1");
        assert_eq!((l.len(), l[0].name.as_str()), (1, "47.1.106"));
    }

    #[test]
    fn library_keys() {
        assert_eq!(library_key("org.ow2.asm:asm:9.7.1"), "org.ow2.asm:asm");
        assert_eq!(library_key("org.lwjgl:lwjgl:3.3.1:natives-linux"), "org.lwjgl:lwjgl:natives-linux");
        assert_eq!(library_key("net.minecraft:client:1.21.4:mappings@tsrg"), "net.minecraft:client:mappings@tsrg");
    }
}
