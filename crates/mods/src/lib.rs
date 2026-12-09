//! Mods de Modrinth (L4): buscar, ver las versiones de un mod, instalar con sus dependencias
//! obligatorias, reconocer los mods de una instancia por su huella, actualizar, activar, desactivar y
//! quitar. Las reglas (qué versión, qué dependencias) están en `launcher_core::modrinth`.

mod api;
pub mod index;
pub mod install;

pub use api::{url_part, Hit, Modrinth, Project, SearchPage, Sort};
pub use index::{list, ModRow};
pub use install::{install, plan, remove_with, set_enabled, update_check, InstallPlan, PlanItem, Update};

/// La instancia sobre la que se trabaja: dónde está, su versión de Minecraft y las etiquetas de su loader.
#[derive(Clone, Copy)]
pub struct Target<'a> {
    pub layout: &'a launcher_core::layout::Layout,
    pub folder: &'a str,
    pub mc: &'a str,
    pub tags: &'a [&'a str],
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
