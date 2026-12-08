//! Índice de recursos (sonidos, idiomas, texturas por defecto).

use serde::Deserialize;
use std::collections::BTreeMap;

pub const RESOURCES_BASE: &str = "https://resources.download.minecraft.net";

#[derive(Clone, Debug, Deserialize)]
pub struct AssetIndex {
    pub objects: BTreeMap<String, AssetObject>,
    /// Versiones 1.6 a 1.7.2: los recursos van además con su nombre real en `assets/virtual/legacy`.
    #[serde(rename = "virtual", default)]
    pub is_virtual: bool,
    /// Versiones anteriores a 1.6: van con su nombre real en la carpeta `resources` del juego.
    #[serde(default)]
    pub map_to_resources: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssetMode {
    Normal,
    Virtual,
    MapToResources,
}

impl AssetIndex {
    pub fn mode(&self) -> AssetMode {
        if self.map_to_resources {
            AssetMode::MapToResources
        } else if self.is_virtual {
            AssetMode::Virtual
        } else {
            AssetMode::Normal
        }
    }
}

/// «ab/abcdef…»: ruta del objeto dentro de `assets/objects` y en el servidor de recursos.
pub fn object_path(hash: &str) -> Option<String> {
    let ok = hash.len() >= 2 && hash.chars().all(|c| c.is_ascii_hexdigit());
    ok.then(|| format!("{}/{hash}", &hash[..2]))
}

/// Un nombre de recurso es seguro si no sale de su carpeta (sin «..», sin rutas absolutas).
pub fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('/')
        && !name.contains('\\')
        && !name.contains(':')
        && name.split('/').all(|s| !s.is_empty() && s != "." && s != "..")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn object_paths_and_names() {
        assert_eq!(object_path("0d000710b71c").unwrap(), "0d/0d000710b71c");
        assert_eq!(object_path("zz"), None);
        assert_eq!(object_path("a"), None);
        assert!(safe_name("icons/icon_16x16.png"));
        assert!(!safe_name("../salir.txt"));
        assert!(!safe_name("/etc/passwd"));
        assert!(!safe_name("a//b"));
        assert!(!safe_name("C:/x"));
    }

    #[test]
    fn modes() {
        let idx: AssetIndex = serde_json::from_str(r#"{"virtual":true,"objects":{}}"#).unwrap();
        assert_eq!(idx.mode(), AssetMode::Virtual);
        let idx: AssetIndex = serde_json::from_str(r#"{"map_to_resources":true,"objects":{}}"#).unwrap();
        assert_eq!(idx.mode(), AssetMode::MapToResources);
        let idx: AssetIndex = serde_json::from_str(r#"{"objects":{}}"#).unwrap();
        assert_eq!(idx.mode(), AssetMode::Normal);
    }
}
