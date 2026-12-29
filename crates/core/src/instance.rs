//! Reglas de las instancias: nombre, carpeta, memoria, argumentos de Java y resolución.
//! Sin disco: la parte que lee y escribe está en `launcher-instances`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// Largo máximo del nombre que ve la persona (en caracteres).
pub const NAME_MAX: usize = 48;
/// Memoria que se puede elegir a mano, en MB.
pub const MEMORY_MIN_MB: u32 = 512;
pub const MEMORY_MAX_MB: u32 = 256 * 1024;
/// Tamaño de ventana que se puede elegir.
pub const RES_MIN: u32 = 320;
pub const RES_MAX: u32 = 16384;
/// Largo máximo de los argumentos extra de Java.
pub const ARGS_MAX: usize = 2000;

/// Memoria del juego: la automática o una cantidad fija.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "lowercase")]
pub enum Memory {
    /// En Ajustes: la que sugiere Mojang para cada versión. En una instancia: la de Ajustes.
    #[default]
    Auto,
    Fixed { mb: u32 },
}

/// Lo que se guarda de cada instancia (`instance.json`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceConfig {
    /// Para saber qué formato tiene el archivo si cambia más adelante.
    #[serde(default = "format_v1")]
    pub format: u32,
    pub name: String,
    pub version: String,
    /// Fabric, Quilt, Forge o NeoForge con su versión. Sin loader: Vanilla.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loader: Option<crate::loader::LoaderRef>,
    /// Segundos desde 1970, para ordenar.
    #[serde(default)]
    pub created: u64,
    #[serde(default)]
    pub options: InstanceOptions,
    /// De qué modpack o programa se importó (L6). Sirve para mostrarlo y, más adelante, para actualizar el pack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pack: Option<PackOrigin>,
    /// La serie de Decatron para la que se preparó: ella decide la versión y los mods.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series: Option<SeriesLink>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeriesLink {
    pub code: String,
    pub name: String,
}

/// Origen de una instancia importada.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackOrigin {
    /// «modrinth» (un `.mrpack`) o «mmc» (MultiMC o Prism).
    pub source: String,
    /// Nombre del pack o de la instancia original.
    pub name: String,
    /// Versión del pack (la que escribe su autor).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Ids de Modrinth, si se instaló desde Explorar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version_id: Option<String>,
}

fn format_v1() -> u32 {
    1
}

impl InstanceConfig {
    /// Carpeta de `versions/` con la que se abre el juego: la del loader o, sin loader, la de Mojang.
    pub fn profile_id(&self) -> String {
        match &self.loader {
            Some(l) => l.profile_id(&self.version),
            None => self.version.clone(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct InstanceOptions {
    pub memory: Memory,
    /// `None`: el Java de Ajustes (automático o el elegido ahí).
    pub java_path: Option<PathBuf>,
    /// Argumentos extra de Java, tal cual los escribió la persona.
    pub jvm_args: String,
    /// `None`: el tamaño de ventana por defecto del juego.
    pub resolution: Option<Resolution>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resolution {
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionsError {
    Memory,
    Resolution,
    /// Comillas sin cerrar o demasiado largo.
    Args,
}

impl OptionsError {
    pub fn code(self) -> &'static str {
        match self {
            OptionsError::Memory => "bad_memory",
            OptionsError::Resolution => "bad_resolution",
            OptionsError::Args => "bad_args",
        }
    }
}

impl InstanceOptions {
    pub fn validate(&self) -> Result<(), OptionsError> {
        validate_memory(self.memory)?;
        if let Some(r) = self.resolution {
            if !(RES_MIN..=RES_MAX).contains(&r.width) || !(RES_MIN..=RES_MAX).contains(&r.height) {
                return Err(OptionsError::Resolution);
            }
        }
        split_args(&self.jvm_args)?;
        Ok(())
    }
}

pub fn validate_memory(m: Memory) -> Result<(), OptionsError> {
    match m {
        Memory::Fixed { mb } if !(MEMORY_MIN_MB..=MEMORY_MAX_MB).contains(&mb) => Err(OptionsError::Memory),
        _ => Ok(()),
    }
}

/// Limpia el nombre: sin espacios al borde ni caracteres de control. `None` si queda vacío o es muy largo.
pub fn clean_name(name: &str) -> Option<String> {
    let n: String = name.chars().filter(|c| !c.is_control()).collect();
    let n = n.trim();
    if n.is_empty() || n.chars().count() > NAME_MAX {
        return None;
    }
    Some(n.to_string())
}

/// Nombres que Windows no deja usar como carpeta, con o sin extensión.
const WINDOWS_RESERVED: &[&str] = &[
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2", "lpt3", "lpt4",
    "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Nombre de carpeta a partir del nombre de la instancia: letras y números sin tildes, «-» y «_»,
/// válido en Windows y Linux, que no choque con las carpetas que ya hay (sin importar mayúsculas).
/// La carpeta no cambia al renombrar la instancia.
pub fn folder_name(name: &str, taken: &BTreeSet<String>) -> String {
    let mut base = String::new();
    for c in name.chars() {
        let c = fold_accent(c);
        if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
            base.push(c.to_ascii_lowercase());
        } else if !base.ends_with('-') && !base.is_empty() {
            base.push('-');
        }
    }
    let mut base: String = base.trim_matches('-').chars().take(32).collect();
    base = base.trim_end_matches('-').to_string();
    if base.is_empty() || WINDOWS_RESERVED.contains(&base.as_str()) {
        base = format!("instancia-{base}").trim_end_matches('-').to_string();
    }
    let taken: BTreeSet<String> = taken.iter().map(|t| t.to_lowercase()).collect();
    if !taken.contains(&base) {
        return base;
    }
    (2..).map(|n| format!("{base}-{n}")).find(|c| !taken.contains(c)).expect("siempre hay un número libre")
}

fn fold_accent(c: char) -> char {
    match c {
        'á' | 'à' | 'ä' | 'â' | 'Á' | 'À' | 'Ä' | 'Â' => 'a',
        'é' | 'è' | 'ë' | 'ê' | 'É' | 'È' | 'Ë' | 'Ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' | 'Í' | 'Ì' | 'Ï' | 'Î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' | 'Ó' | 'Ò' | 'Ö' | 'Ô' => 'o',
        'ú' | 'ù' | 'ü' | 'û' | 'Ú' | 'Ù' | 'Ü' | 'Û' => 'u',
        'ñ' | 'Ñ' => 'n',
        'ç' | 'Ç' => 'c',
        other => other,
    }
}

/// ¿Es un nombre de carpeta de instancia que pudo crear el launcher? Evita salir de la carpeta de instancias.
pub fn valid_folder(f: &str) -> bool {
    !f.is_empty()
        && f.len() <= 40
        && !f.starts_with('-')
        && f.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// Separa los argumentos extra como lo haría una consola: por espacios, respetando comillas.
pub fn split_args(s: &str) -> Result<Vec<String>, OptionsError> {
    if s.len() > ARGS_MAX {
        return Err(OptionsError::Args);
    }
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut started = false;
    for c in s.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => cur.push(c),
            (None, '"' | '\'') => {
                quote = Some(c);
                started = true;
            }
            (None, c) if c.is_whitespace() => {
                if started {
                    out.push(std::mem::take(&mut cur));
                    started = false;
                }
            }
            (None, c) => {
                cur.push(c);
                started = true;
            }
        }
    }
    if quote.is_some() {
        return Err(OptionsError::Args);
    }
    if started {
        out.push(cur);
    }
    Ok(out)
}

/// La memoria que vale para una instancia: la suya o, si es automática, la de Ajustes.
pub fn effective_memory(instance: Memory, global: Memory) -> Memory {
    match instance {
        Memory::Auto => global,
        fixed => fixed,
    }
}

/// Argumentos de Java de la persona para el arranque (`LaunchInput::user_jvm`).
/// - Memoria automática y sin extras: `None` (se usa lo que sugiere Mojang, o -Xmx2G).
/// - Memoria fija: lo que sugiere Mojang sin sus -Xms/-Xmx, más -Xmx elegido.
/// - Los extras van al final (si repiten una opción, Java usa la última).
///
/// `suggested` es lo que sugiere la versión para este equipo (ya con sus reglas aplicadas).
pub fn user_jvm(memory: Memory, extra: &[String], suggested: &[String]) -> Option<Vec<String>> {
    let mut base: Vec<String> = match memory {
        Memory::Auto if extra.is_empty() => return None,
        Memory::Auto if suggested.is_empty() => crate::args::DEFAULT_JVM.iter().map(|s| s.to_string()).collect(),
        Memory::Auto => suggested.to_vec(),
        Memory::Fixed { mb } => {
            let mut v: Vec<String> = suggested.iter().filter(|a| !a.starts_with("-Xmx") && !a.starts_with("-Xms")).cloned().collect();
            v.push(format!("-Xmx{mb}M"));
            v
        }
    };
    base.extend(extra.iter().cloned());
    Some(base)
}

/// Lo que sugiere una versión para este equipo (`default-user-jvm`, con sus reglas aplicadas).
pub fn suggested_jvm(v: &crate::model::VersionJson, p: &crate::platform::Platform) -> Vec<String> {
    v.arguments.as_ref().map(|a| crate::args::expand(&a.default_user_jvm, p, &crate::rules::Features::none())).unwrap_or_default()
}

/// Memoria máxima (en MB) que sugiere Mojang para una versión, para mostrarla en pantalla.
/// Sin sugerencia: 2048 (el -Xmx2G de siempre).
pub fn suggested_max_mb(suggested: &[String]) -> u32 {
    suggested.iter().rev().find_map(|a| a.strip_prefix("-Xmx").and_then(parse_size_mb)).unwrap_or(2048)
}

/// «4G» → 4096, «512M» → 512, «1048576k» → 1024.
fn parse_size_mb(s: &str) -> Option<u32> {
    let (num, unit) = s.split_at(s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len()));
    let n: u64 = num.parse().ok()?;
    let mb = match unit.to_ascii_lowercase().as_str() {
        "g" => n * 1024,
        "m" => n,
        "k" => n / 1024,
        "" => n / (1024 * 1024),
        _ => return None,
    };
    u32::try_from(mb).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(items: &[&str]) -> BTreeSet<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn names() {
        assert_eq!(clean_name("  Mi serie \n"), Some("Mi serie".into()));
        assert_eq!(clean_name("   "), None);
        assert_eq!(clean_name(&"x".repeat(NAME_MAX)), Some("x".repeat(NAME_MAX)));
        assert_eq!(clean_name(&"x".repeat(NAME_MAX + 1)), None);
        assert_eq!(clean_name("ñandú 🐦"), Some("ñandú 🐦".into()));
    }

    #[test]
    fn folders() {
        let none = BTreeSet::new();
        assert_eq!(folder_name("Mi Serie de Invierno", &none), "mi-serie-de-invierno");
        assert_eq!(folder_name("Ñandú & Cía.", &none), "nandu-cia");
        assert_eq!(folder_name("🐦🐦", &none), "instancia");
        assert_eq!(folder_name("CON", &none), "instancia-con");
        assert_eq!(folder_name("../../etc", &none), "etc");
        assert_eq!(folder_name("Serie", &set(&["serie", "serie-2"])), "serie-3");
        assert_eq!(folder_name("Serie", &set(&["SERIE"])), "serie-2");
        let long = folder_name(&"a".repeat(100), &none);
        assert_eq!(long.len(), 32);
        for f in ["mi-serie-de-invierno", "nandu-cia", "instancia", "serie-3", &long] {
            assert!(valid_folder(f), "{f}");
        }
        for bad in ["", "..", "a/b", "A", "-x", "a b", "a\\b"] {
            assert!(!valid_folder(bad), "{bad}");
        }
    }

    #[test]
    fn args() {
        assert_eq!(split_args("").unwrap(), Vec::<String>::new());
        assert_eq!(split_args("  -Da=1   -XX:+UseG1GC ").unwrap(), vec!["-Da=1", "-XX:+UseG1GC"]);
        assert_eq!(split_args(r#"-Dnombre="con espacio" '-Dx=a b'"#).unwrap(), vec!["-Dnombre=con espacio", "-Dx=a b"]);
        assert_eq!(split_args(r#"-Dvacio="""#).unwrap(), vec!["-Dvacio="]);
        assert_eq!(split_args(r#""""#).unwrap(), vec![""]);
        assert_eq!(split_args(r#"-Da="sin cerrar"#), Err(OptionsError::Args));
        assert_eq!(split_args(&"x".repeat(ARGS_MAX + 1)), Err(OptionsError::Args));
    }

    #[test]
    fn options_validation() {
        let mut o = InstanceOptions::default();
        assert!(o.validate().is_ok());
        o.memory = Memory::Fixed { mb: 256 };
        assert_eq!(o.validate(), Err(OptionsError::Memory));
        o.memory = Memory::Fixed { mb: 4096 };
        o.resolution = Some(Resolution { width: 100, height: 720 });
        assert_eq!(o.validate(), Err(OptionsError::Resolution));
        o.resolution = Some(Resolution { width: 1280, height: 720 });
        o.jvm_args = "\"".into();
        assert_eq!(o.validate(), Err(OptionsError::Args));
    }

    #[test]
    fn jvm_arguments() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let suggested = s(&["-Xms2G", "-Xmx4G", "-XX:+UseZGC"]);
        // Automática sin extras: lo decide la versión.
        assert_eq!(user_jvm(Memory::Auto, &[], &suggested), None);
        // Automática con extras: sugerencia + extras.
        assert_eq!(user_jvm(Memory::Auto, &s(&["-Da=1"]), &suggested), Some(s(&["-Xms2G", "-Xmx4G", "-XX:+UseZGC", "-Da=1"])));
        // Automática con extras en una versión sin sugerencia: -Xmx2G + extras.
        assert_eq!(user_jvm(Memory::Auto, &s(&["-Da=1"]), &[]), Some(s(&["-Xmx2G", "-Da=1"])));
        // Fija: se cambia la memoria y se conservan las demás opciones.
        assert_eq!(user_jvm(Memory::Fixed { mb: 6144 }, &[], &suggested), Some(s(&["-XX:+UseZGC", "-Xmx6144M"])));
        assert_eq!(user_jvm(Memory::Fixed { mb: 1024 }, &[], &[]), Some(s(&["-Xmx1024M"])));
    }

    #[test]
    fn memory() {
        assert_eq!(effective_memory(Memory::Auto, Memory::Fixed { mb: 3000 }), Memory::Fixed { mb: 3000 });
        assert_eq!(effective_memory(Memory::Fixed { mb: 1000 }, Memory::Fixed { mb: 3000 }), Memory::Fixed { mb: 1000 });
        assert_eq!(suggested_max_mb(&["-Xms2G".into(), "-Xmx4G".into()]), 4096);
        assert_eq!(suggested_max_mb(&["-Xmx512m".into()]), 512);
        assert_eq!(suggested_max_mb(&[]), 2048);
    }

    #[test]
    fn config_reads_older_files() {
        let c: InstanceConfig = serde_json::from_str(r#"{"name":"A","version":"1.21.4"}"#).unwrap();
        assert_eq!(c.format, 1);
        assert_eq!(c.options, InstanceOptions::default());
        assert_eq!(c.loader, None);
        assert_eq!(c.profile_id(), "1.21.4");
        let c: InstanceConfig =
            serde_json::from_str(r#"{"name":"A","version":"1.21.4","loader":{"kind":"fabric","version":"0.16.10"}}"#).unwrap();
        assert_eq!(c.profile_id(), "fabric-loader-0.16.10-1.21.4");
        let c: InstanceConfig =
            serde_json::from_str(r#"{"name":"A","version":"1.21.4","options":{"memory":{"mode":"fixed","mb":4096}}}"#).unwrap();
        assert_eq!(c.options.memory, Memory::Fixed { mb: 4096 });
    }
}
