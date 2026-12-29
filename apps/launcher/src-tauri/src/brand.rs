//! El nombre del producto vive solo en brand.json (raíz del repo); se incrusta al compilar.

use serde::Deserialize;

const BRAND_JSON: &str = include_str!("../../../../brand.json");

#[derive(Deserialize)]
struct Brand {
    name: String,
    #[serde(default)]
    slug: String,
    #[serde(default)]
    domain: String,
    /// Número de la app de Discord para la presencia (no es secreto). Vacío: presencia sin configurar.
    #[serde(default, rename = "discordAppId")]
    discord_app_id: String,
    #[serde(default)]
    repo: String,
    /// De dónde se bajan las versiones nuevas del launcher.
    #[serde(default)]
    downloads: String,
    /// Sitio de Decatron (el bot), donde se entra con la cuenta de Decatron.
    #[serde(default, rename = "orgUrl")]
    org_url: String,
    /// Correo de contacto del proyecto (para el `User-Agent` que pide Modrinth).
    #[serde(default)]
    contact: String,
}

fn parse(json: &str) -> Option<String> {
    serde_json::from_str::<Brand>(json).ok().map(|b| b.name).filter(|n| !n.trim().is_empty())
}

fn brand() -> Option<Brand> {
    serde_json::from_str(BRAND_JSON).ok()
}

/// Dirección de la web (para el botón de la presencia en Discord).
pub fn website() -> String {
    brand().map(|b| format!("https://{}", b.domain)).unwrap_or_default()
}

/// Nombre corto, sin espacios, para identificar al programa ante los servidores (sin datos de la persona).
pub fn slug() -> String {
    brand().map(|b| b.slug).filter(|s| !s.is_empty()).unwrap_or_else(|| "launcher".into())
}

pub fn repo() -> String {
    brand().map(|b| b.repo).unwrap_or_default()
}

pub fn downloads() -> String {
    brand().map(|b| b.downloads).unwrap_or_default()
}

/// Identificador de la app (el de tauri.conf.json), para lo que corre sin Tauri.
pub fn identifier() -> String {
    let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).expect("tauri.conf.json");
    conf["identifier"].as_str().expect("identifier").into()
}

pub fn contact() -> String {
    brand().map(|b| b.contact).unwrap_or_default()
}

pub fn org_url() -> String {
    brand().map(|b| b.org_url).unwrap_or_default()
}

pub fn discord_app_id() -> String {
    brand().map(|b| b.discord_app_id).unwrap_or_default()
}

/// Nombre para el título de la ventana. Si brand.json estuviera roto, un nombre neutro.
pub fn name() -> String {
    parse(BRAND_JSON).unwrap_or_else(|| "Launcher".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brand_json_has_a_name() {
        assert!(parse(BRAND_JSON).is_some(), "brand.json debe tener un «name» no vacío");
    }

    #[test]
    fn broken_or_empty_names_fall_back() {
        assert_eq!(parse("{"), None);
        assert_eq!(parse(r#"{"name":"  "}"#), None);
        assert_eq!(parse(r#"{"name":"X","otro":1}"#).as_deref(), Some("X"));
    }
}
