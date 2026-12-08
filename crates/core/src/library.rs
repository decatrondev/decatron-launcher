//! Qué bibliotecas pide una versión en este equipo y dónde van.

use crate::model::Library;
use crate::platform::Platform;
use crate::rules::{allowed, Features};

/// Ruta de Maven: «grupo:nombre:versión[:clasificador][@ext]» → «grupo/nombre/versión/nombre-versión[-clasificador].ext».
pub fn maven_path(name: &str) -> Option<String> {
    let (coords, ext) = match name.split_once('@') {
        Some((c, e)) => (c, e),
        None => (name, "jar"),
    };
    let parts: Vec<&str> = coords.split(':').collect();
    let (group, artifact, version, classifier) = match parts.as_slice() {
        [g, a, v] => (*g, *a, *v, None),
        [g, a, v, c] => (*g, *a, *v, Some(*c)),
        _ => return None,
    };
    if [group, artifact, version].iter().any(|s| s.is_empty()) {
        return None;
    }
    let file = match classifier {
        Some(c) => format!("{artifact}-{version}-{c}.{ext}"),
        None => format!("{artifact}-{version}.{ext}"),
    };
    Some(format!("{}/{artifact}/{version}/{file}", group.replace('.', "/")))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LibRole {
    /// Va en el classpath.
    Classpath,
    /// Nativa del formato antiguo: se descomprime en la carpeta de nativas, sin lo que empiece por `exclude`.
    Native { exclude: Vec<String> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibFile {
    /// Relativa a la carpeta `libraries/`, siempre con «/».
    pub path: String,
    /// Vacía si el archivo no se puede bajar (debe estar ya en disco).
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub role: LibRole,
}

/// Repositorio de Mojang: el de las bibliotecas que no dicen de dónde bajarlas.
pub const DEFAULT_REPO: &str = "https://libraries.minecraft.net/";

/// Bibliotecas que aplican a este equipo, sin repetir rutas, en el orden del archivo.
pub fn resolve(libs: &[Library], p: &Platform, f: &Features) -> Vec<LibFile> {
    let mut out: Vec<LibFile> = Vec::new();
    let push = |file: LibFile, out: &mut Vec<LibFile>| {
        if !out.iter().any(|x| x.path == file.path) {
            out.push(file);
        }
    };
    for lib in libs {
        if !allowed(lib.rules.as_deref().unwrap_or(&[]), p, f) {
            continue;
        }
        let downloads = lib.downloads.clone().unwrap_or_default();

        // Formato antiguo de nativas: un clasificador por sistema.
        if let Some(natives) = &lib.natives {
            if let Some(classifier) = natives.get(p.mojang_os()) {
                let classifier = classifier.replace("${arch}", p.arch_bits());
                let exclude = lib.extract.as_ref().map(|e| e.exclude.clone()).unwrap_or_default();
                let found = downloads.classifiers.as_ref().and_then(|c| c.get(&classifier));
                let path = found
                    .and_then(|a| a.path.clone())
                    .or_else(|| maven_path(&format!("{}:{classifier}", lib.name)));
                if let Some(path) = path {
                    let (url, sha1, size) = match found {
                        Some(a) => (a.url.clone(), a.sha1.clone(), a.size),
                        None => (repo_url(lib, &path), None, None),
                    };
                    push(LibFile { path, url, sha1, size, role: LibRole::Native { exclude } }, &mut out);
                }
            }
        }

        match &downloads.artifact {
            Some(a) => {
                if let Some(path) = a.path.clone().or_else(|| maven_path(&lib.name)) {
                    push(LibFile { path, url: a.url.clone(), sha1: a.sha1.clone(), size: a.size, role: LibRole::Classpath }, &mut out);
                }
            }
            // Sin `downloads` (archivos muy antiguos o de terceros): se arma desde el repositorio.
            None if lib.downloads.is_none() && lib.natives.is_none() => {
                if let Some(path) = maven_path(&lib.name) {
                    let url = repo_url(lib, &path);
                    push(LibFile { path, url, sha1: lib.sha1.clone(), size: lib.size, role: LibRole::Classpath }, &mut out);
                }
            }
            None => {}
        }
    }
    out
}

/// Dirección de una biblioteca sin `downloads`: su repositorio (o el de Mojang) + la ruta de Maven.
pub fn repo_url(lib: &Library, path: &str) -> String {
    let base = lib.url.as_deref().filter(|u| !u.is_empty()).unwrap_or(DEFAULT_REPO);
    format!("{}/{}", base.trim_end_matches('/'), path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maven_paths() {
        assert_eq!(maven_path("org.lwjgl:lwjgl:3.3.1").unwrap(), "org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1.jar");
        assert_eq!(
            maven_path("org.lwjgl:lwjgl:3.3.1:natives-linux").unwrap(),
            "org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1-natives-linux.jar"
        );
        assert_eq!(maven_path("a.b:c:1@zip").unwrap(), "a/b/c/1/c-1.zip");
        assert_eq!(maven_path("solo:dos"), None);
        assert_eq!(maven_path("a::1"), None);
    }
}
