//! Dónde va cada cosa dentro de la carpeta de datos. El orden es el mismo que usa Minecraft.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Layout {
    root: PathBuf,
}

/// Un id de versión o de paquete de Java es seguro como nombre de carpeta.
/// Mojang usa letras, números, «.», «-», «_», «+» y espacios («1.14 Pre-Release 1»).
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id != "."
        && id != ".."
        && !id.starts_with(' ')
        && !id.ends_with(['.', ' '])
        && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+' | ' '))
}

impl Layout {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Layout { root: root.into() }
    }
    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn versions_dir(&self) -> PathBuf {
        self.root.join("versions")
    }
    pub fn manifest_cache(&self) -> PathBuf {
        self.versions_dir().join("version_manifest_v2.json")
    }
    pub fn version_dir(&self, id: &str) -> PathBuf {
        self.versions_dir().join(id)
    }
    pub fn version_json(&self, id: &str) -> PathBuf {
        self.version_dir(id).join(format!("{id}.json"))
    }
    pub fn version_jar(&self, id: &str) -> PathBuf {
        self.version_dir(id).join(format!("{id}.jar"))
    }
    pub fn natives_dir(&self, id: &str) -> PathBuf {
        self.version_dir(id).join("natives")
    }
    /// Se escribe al terminar bien una instalación: sin él, la versión no cuenta como instalada.
    pub fn installed_marker(&self, id: &str) -> PathBuf {
        self.version_dir(id).join(".installed")
    }
    pub fn libraries_dir(&self) -> PathBuf {
        self.root.join("libraries")
    }
    pub fn library(&self, rel: &str) -> PathBuf {
        rel.split('/').fold(self.libraries_dir(), |p, s| p.join(s))
    }
    pub fn assets_dir(&self) -> PathBuf {
        self.root.join("assets")
    }
    pub fn asset_index(&self, id: &str) -> PathBuf {
        self.assets_dir().join("indexes").join(format!("{id}.json"))
    }
    pub fn asset_object(&self, rel: &str) -> PathBuf {
        rel.split('/').fold(self.assets_dir().join("objects"), |p, s| p.join(s))
    }
    pub fn log_config(&self, file_id: &str) -> PathBuf {
        self.assets_dir().join("log_configs").join(file_id)
    }
    pub fn virtual_legacy(&self) -> PathBuf {
        self.assets_dir().join("virtual").join("legacy")
    }
    pub fn runtimes_dir(&self) -> PathBuf {
        self.root.join("runtime")
    }
    pub fn runtime_dir(&self, component: &str) -> PathBuf {
        self.runtimes_dir().join(component)
    }
    pub fn instances_dir(&self) -> PathBuf {
        self.root.join("instances")
    }
    pub fn instance_dir(&self, folder: &str) -> PathBuf {
        self.instances_dir().join(folder)
    }
    pub fn instance_config(&self, folder: &str) -> PathBuf {
        self.instance_dir(folder).join("instance.json")
    }
    /// Carpeta del juego de la instancia: mundos, ajustes, capturas y (desde L4) mods.
    pub fn instance_game_dir(&self, folder: &str) -> PathBuf {
        self.instance_dir(folder).join("minecraft")
    }
    /// Lo que escribió el juego la última vez que se abrió.
    pub fn instance_log(&self, folder: &str) -> PathBuf {
        self.instance_dir(folder).join("game.log")
    }
    /// Aspecto de las series dentro de Minecraft: una carpeta por serie, con su código, y el mod que lo dibuja.
    pub fn looks_dir(&self) -> PathBuf {
        self.root.join("looks")
    }
    /// Se escribe al terminar bien una instalación de Java; guarda el nombre de la versión instalada.
    pub fn runtime_marker(&self, component: &str) -> PathBuf {
        self.runtimes_dir().join(format!("{component}.installed"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids() {
        for ok in ["1.21.4", "26.3", "26.4-rc-2", "b1.7.3", "1.14 Pre-Release 1", "java-runtime-delta", "3D Shareware v1.34"] {
            assert!(valid_id(ok), "{ok}");
        }
        for bad in ["", ".", "..", "../x", "a/b", "a\\b", "c:", " x", "x.", "x "] {
            assert!(!valid_id(bad), "{bad}");
        }
    }

    #[test]
    fn paths() {
        let l = Layout::new("/datos");
        assert_eq!(l.version_jar("26.3"), PathBuf::from("/datos/versions/26.3/26.3.jar"));
        assert_eq!(l.library("org/lwjgl/x.jar"), PathBuf::from("/datos/libraries/org/lwjgl/x.jar"));
        assert_eq!(l.asset_object("0d/0d00"), PathBuf::from("/datos/assets/objects/0d/0d00"));
    }
}
