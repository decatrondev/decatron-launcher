//! Ajustes que se guardan en el equipo (carpeta de datos, Java, memoria, Discord, instancia elegida). Idioma y tema los guarda la interfaz.

use launcher_core::instance::Memory;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JavaMode {
    /// El launcher baja y elige solo el Java que pide cada versión.
    #[default]
    Auto,
    /// Un Java elegido por la persona para todas las versiones.
    Manual,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// `None`: la carpeta por defecto del sistema.
    pub data_dir: Option<PathBuf>,
    pub java_mode: JavaMode,
    pub java_path: Option<PathBuf>,
    /// Presencia en Discord: encendida al instalar, se apaga aquí.
    pub discord: bool,
    /// Memoria por defecto: «Automática» es la que sugiere Mojang para cada versión.
    pub memory: Memory,
    /// Minimizar el launcher al abrir el juego (vuelve al cerrarlo).
    pub minimize_on_play: bool,
    /// Avisar antes de los eventos de las series donde juega la persona.
    pub series_notices: bool,
    /// Series de las que no quiere avisos, por su código.
    pub muted_series: Vec<String>,
    /// Canal de actualizaciones elegido (`None`: el de siempre).
    pub update_channel: Option<String>,
    /// Carpeta de la instancia elegida (la que se muestra en Inicio y se abre con JUGAR).
    pub selected_instance: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { data_dir: None, java_mode: JavaMode::Auto, java_path: None, discord: true, memory: Memory::Auto, minimize_on_play: true, series_notices: true, muted_series: vec![], update_channel: None, selected_instance: None }
    }
}

impl Settings {
    /// Un archivo dañado o de otra versión no impide abrir la app: se usan los valores por defecto.
    pub fn load(path: &Path) -> Settings {
        std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_broken_file() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        assert_eq!(Settings::load(&p), Settings::default());
        let s = Settings {
            data_dir: Some("/x".into()),
            java_mode: JavaMode::Manual,
            java_path: Some("/j".into()),
            discord: false,
            memory: Memory::Fixed { mb: 4096 },
            minimize_on_play: false,
            series_notices: false,
            muted_series: vec!["abcdefghij".into()],
            update_channel: Some("estable".into()),
            selected_instance: Some("mi-serie".into()),
        };
        s.save(&p).unwrap();
        assert_eq!(Settings::load(&p), s);
        std::fs::write(&p, b"{roto").unwrap();
        assert_eq!(Settings::load(&p), Settings::default());
        // Campos que faltan toman su valor por defecto (archivos de versiones anteriores).
        std::fs::write(&p, br#"{"javaMode":"manual"}"#).unwrap();
        assert!(Settings::load(&p).discord && Settings::load(&p).series_notices);
    }
}
