//! El instalador oficial de Forge y NeoForge: qué trae (`install_profile.json`) y qué pasos hay que
//! ejecutar para dejar el juego listo («procesadores»). Aquí solo se lee y se planea; ejecutar y bajar
//! está en `launcher-loaders`.
//!
//! Hay dos formatos:
//! - **Viejo** (Forge 1.7.10 a 1.12.2 de antes de 2018): `install` + `versionInfo`. El archivo de versión
//!   va dentro del perfil y Forge viene como un `.jar` dentro del instalador. No hay procesadores.
//! - **Nuevo** (`spec` 0 o 1): el archivo de versión es `version.json` dentro del instalador, más una lista
//!   de bibliotecas para los procesadores, datos (`data`) y los procesadores en sí.

use crate::assets::safe_name;
use crate::layout::Layout;
use crate::library::maven_path;
use crate::loader::PartialVersion;
use crate::model::Library;
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

#[derive(Clone, Debug, Deserialize)]
pub struct InstallProfile {
    #[serde(default)]
    pub spec: u32,
    #[serde(default)]
    pub minecraft: Option<String>,
    /// Formato nuevo: dónde está el archivo de versión dentro del instalador («/version.json»).
    #[serde(default)]
    pub json: Option<String>,
    #[serde(default)]
    pub data: BTreeMap<String, Sided>,
    #[serde(default)]
    pub processors: Vec<Processor>,
    /// Bibliotecas que necesitan los procesadores (no van al juego).
    #[serde(default)]
    pub libraries: Vec<Library>,
    /// Formato viejo.
    #[serde(default)]
    pub install: Option<LegacyInstall>,
    #[serde(rename = "versionInfo", default)]
    pub version_info: Option<PartialVersion>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Sided {
    pub client: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Processor {
    /// Sin lado: corre siempre. Con lado: solo si incluye «client».
    #[serde(default)]
    pub sides: Option<Vec<String>>,
    pub jar: String,
    #[serde(default)]
    pub classpath: Vec<String>,
    #[serde(default)]
    pub args: Vec<String>,
    /// Archivo que debe dejar → huella esperada.
    #[serde(default)]
    pub outputs: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct LegacyInstall {
    pub minecraft: String,
    /// Coordenadas de Maven de la biblioteca de Forge («net.minecraftforge:forge:1.7.10-…»).
    pub path: String,
    /// Nombre del `.jar` de Forge dentro del instalador.
    #[serde(rename = "filePath")]
    pub file_path: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ForgeError {
    /// El instalador trae algo que no se sabe leer (o una ruta que sale de las carpetas del launcher).
    Unsupported(String),
}

impl InstallProfile {
    /// Versión de Minecraft para la que es el instalador.
    pub fn minecraft(&self) -> Option<&str> {
        self.install.as_ref().map(|i| i.minecraft.as_str()).or(self.minecraft.as_deref())
    }

    pub fn is_legacy(&self) -> bool {
        self.install.is_some() && self.version_info.is_some()
    }

    /// Ruta del archivo de versión dentro del instalador (formato nuevo), sin la «/» del comienzo.
    pub fn version_entry(&self) -> Option<String> {
        let j = self.json.as_deref()?.trim_start_matches('/');
        safe_name(j).then(|| j.to_string())
    }
}

/// Un procesador listo para ejecutar: `java -cp <jar + classpath> <clase principal del jar> <args>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedProcessor {
    pub jar: PathBuf,
    pub classpath: Vec<PathBuf>,
    pub args: Vec<String>,
    /// Archivos que deja, con su huella. Si ya están todos bien, el paso se salta.
    pub outputs: Vec<(PathBuf, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessorPlan {
    pub steps: Vec<PlannedProcessor>,
    /// Archivos que hay que sacar del instalador antes de empezar: (ruta dentro del instalador, destino).
    pub extract: Vec<(String, PathBuf)>,
}

/// Dónde y para qué versión se instala.
pub struct ProcessorEnv<'a> {
    pub layout: &'a Layout,
    pub minecraft: &'a str,
    pub installer: PathBuf,
    /// Carpeta temporal para lo que se saca del instalador (por ejemplo los parches `client.lzma`).
    pub work_dir: PathBuf,
}

/// Ruta de una biblioteca a partir de sus coordenadas, sin salir de la carpeta `libraries/`.
pub fn library_path(layout: &Layout, coords: &str) -> Result<PathBuf, ForgeError> {
    let rel = maven_path(coords).filter(|p| safe_name(p)).ok_or_else(|| ForgeError::Unsupported(format!("biblioteca «{coords}»")))?;
    Ok(layout.library(&rel))
}

fn path_str(p: &std::path::Path) -> String {
    p.to_string_lossy().into_owned()
}

/// Variables y archivos que hay que sacar del instalador.
type Vars = (HashMap<String, String>, Vec<(String, PathBuf)>);

/// Valores de `data` y los fijos que entiende el instalador oficial.
/// - `[coords]` → ruta de esa biblioteca
/// - `'texto'` → el texto tal cual
/// - `/ruta` → archivo dentro del instalador (se saca a la carpeta temporal)
fn variables(p: &InstallProfile, env: &ProcessorEnv) -> Result<Vars, ForgeError> {
    let l = env.layout;
    let mut vars = HashMap::new();
    let mut extract = Vec::new();
    vars.insert("SIDE".to_string(), "client".to_string());
    vars.insert("MINECRAFT_JAR".into(), path_str(&l.version_jar(env.minecraft)));
    vars.insert("MINECRAFT_VERSION".into(), env.minecraft.to_string());
    vars.insert("ROOT".into(), path_str(l.root()));
    vars.insert("INSTALLER".into(), path_str(&env.installer));
    vars.insert("LIBRARY_DIR".into(), path_str(&l.libraries_dir()));
    for (key, v) in &p.data {
        let value = &v.client;
        let resolved = if let Some(coords) = value.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            path_str(&library_path(l, coords)?)
        } else if let Some(lit) = value.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
            lit.to_string()
        } else if let Some(entry) = value.strip_prefix('/') {
            if !safe_name(entry) {
                return Err(ForgeError::Unsupported(format!("dato «{key}»")));
            }
            let dest = entry.split('/').fold(env.work_dir.clone(), |d, s| d.join(s));
            extract.push((entry.to_string(), dest.clone()));
            path_str(&dest)
        } else {
            value.clone()
        };
        vars.insert(key.clone(), resolved);
    }
    Ok((vars, extract))
}

/// Cambia cada `{CLAVE}` por su valor. `\` deja pasar el carácter siguiente tal cual.
/// Una clave desconocida es un error (igual que en el instalador oficial).
pub fn substitute(s: &str, vars: &HashMap<String, String>) -> Result<String, ForgeError> {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(n) = chars.next() {
                    out.push(n);
                }
            }
            '{' => {
                let key: String = chars.by_ref().take_while(|&c| c != '}').collect();
                let v = vars.get(&key).ok_or_else(|| ForgeError::Unsupported(format!("clave «{key}»")))?;
                out.push_str(v);
            }
            c => out.push(c),
        }
    }
    Ok(out)
}

fn arg(a: &str, l: &Layout, vars: &HashMap<String, String>) -> Result<String, ForgeError> {
    match a.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        Some(coords) => Ok(path_str(&library_path(l, coords)?)),
        None => substitute(a, vars),
    }
}

/// Los pasos que hay que ejecutar en este equipo (solo los del lado del cliente), ya con rutas reales.
pub fn plan(p: &InstallProfile, env: &ProcessorEnv) -> Result<ProcessorPlan, ForgeError> {
    let l = env.layout;
    let (vars, extract) = variables(p, env)?;
    let mut steps = Vec::new();
    for proc in &p.processors {
        if proc.sides.as_ref().is_some_and(|s| !s.iter().any(|x| x == "client")) {
            continue;
        }
        let jar = library_path(l, &proc.jar)?;
        let classpath = proc.classpath.iter().map(|c| library_path(l, c)).collect::<Result<Vec<_>, _>>()?;
        let args = proc.args.iter().map(|a| arg(a, l, &vars)).collect::<Result<Vec<_>, _>>()?;
        let mut outputs = Vec::new();
        for (k, v) in &proc.outputs {
            let file = PathBuf::from(arg(k, l, &vars)?);
            let sha = arg(v, l, &vars)?.trim_matches('\'').to_ascii_lowercase();
            outputs.push((file, sha));
        }
        steps.push(PlannedProcessor { jar, classpath, args, outputs });
    }
    Ok(ProcessorPlan { steps, extract })
}

/// Bibliotecas que trae el propio instalador en su carpeta `maven/` (las que no tienen dirección de descarga).
pub fn bundled_entry(lib_path: &str) -> String {
    format!("maven/{lib_path}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn substitution() {
        let mut v = HashMap::new();
        v.insert("ROOT".to_string(), "/datos".to_string());
        assert_eq!(substitute("{ROOT}/libraries/", &v).unwrap(), "/datos/libraries/");
        assert_eq!(substitute(r"\{ROOT}", &v).unwrap(), "{ROOT}");
        assert!(substitute("{NADA}", &v).is_err());
    }

    #[test]
    fn paths_cannot_leave_the_libraries_folder() {
        let l = Layout::new("/datos");
        assert!(library_path(&l, "a.b:c:1").is_ok());
        assert!(library_path(&l, "..:..:..").is_err());
        assert!(library_path(&l, "solo:dos").is_err());
    }
}
