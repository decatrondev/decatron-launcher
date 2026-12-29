//! Mods, paquetes de recursos y shaders de Modrinth (L4 y L11): buscar, ver las versiones, instalar con sus dependencias
//! obligatorias, reconocer lo que hay en una instancia por su huella, actualizar, activar, desactivar y
//! quitar. Las reglas (qué versión, qué dependencias) están en `launcher_core::modrinth`.

pub mod active;
mod api;
pub mod index;
pub mod install;

pub use api::{url_part, Hit, Modrinth, Project, SearchPage, Sort};
pub use index::{list, ModRow};
pub use install::{install, plan, remove_with, set_enabled, shader_state, update_check, InstallPlan, PlanItem, ShaderNeed, ShaderState, Update, Wanted};
pub use launcher_core::modrinth::Content;

use launcher_core::loader::LoaderKind;

/// La instancia sobre la que se trabaja (dónde está, su versión de Minecraft y su loader) y con qué tipo
/// de contenido.
#[derive(Clone, Copy)]
pub struct Target<'a> {
    pub layout: &'a launcher_core::layout::Layout,
    pub folder: &'a str,
    pub mc: &'a str,
    pub loader: Option<LoaderKind>,
    pub kind: Content,
}

impl Target<'_> {
    pub fn tags(&self) -> Vec<&'static str> {
        self.kind.tags(self.loader, self.mc)
    }

    pub fn with(self, kind: Content) -> Self {
        Target { kind, ..self }
    }

    pub fn dir(&self) -> std::path::PathBuf {
        self.layout.instance_game_dir(self.folder).join(self.kind.dir())
    }
}

/// Dirección de la API. En las pruebas apunta a un servidor falso local.
pub const API: &str = "https://api.modrinth.com/v2";

/// `User-Agent` que pide Modrinth: único y con contacto (el del proyecto, nunca datos de la persona).
pub fn user_agent(repo: &str, version: &str, contact: &str) -> String {
    let path = repo.trim_end_matches('/').rsplit('/').take(2).collect::<Vec<_>>();
    let id = match path.as_slice() {
        [name, owner] => format!("{owner}/{name}"),
        _ => "decatron-launcher".to_string(),
    };
    format!("{id}/{version} ({contact})")
}

#[cfg(test)]
mod tests {
    #[test]
    fn user_agent_has_owner_project_version_and_contact() {
        assert_eq!(
            super::user_agent("https://github.com/decatrondev/decatron-launcher", "0.1.0", "support@decatron.net"),
            "decatrondev/decatron-launcher/0.1.0 (support@decatron.net)"
        );
    }
}
