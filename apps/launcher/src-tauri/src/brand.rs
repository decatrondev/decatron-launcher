//! El nombre del producto vive solo en brand.json (raíz del repo); se incrusta al compilar.

use serde::Deserialize;

const BRAND_JSON: &str = include_str!("../../../../brand.json");

#[derive(Deserialize)]
struct Brand {
    name: String,
}

fn parse(json: &str) -> Option<String> {
    serde_json::from_str::<Brand>(json).ok().map(|b| b.name).filter(|n| !n.trim().is_empty())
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
