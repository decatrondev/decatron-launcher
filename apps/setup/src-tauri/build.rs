//! Marca, identificador y carga útil (la app que se instala) entran al compilar:
//! - el nombre sale de `brand.json` y el identificador, de la configuración de la app;
//! - la app a instalar es el archivo de `LAUNCHER_PAYLOAD` (al publicar es obligatorio; en desarrollo,
//!   sin él, se incrusta un marcador).

use std::io::Write;
use std::path::PathBuf;

use sha2::{Digest, Sha256};

const BRAND: &str = "../../../brand.json";
const APP_CONF: &str = "../../launcher/src-tauri/tauri.conf.json";

fn json(path: &str) -> serde_json::Value {
    println!("cargo:rerun-if-changed={path}");
    serde_json::from_slice(&std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"))).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn main() {
    println!("cargo:rerun-if-env-changed=LAUNCHER_PAYLOAD");
    println!("cargo:rerun-if-changed=../dist");
    let brand = json(BRAND);
    let text = |k: &str| brand[k].as_str().unwrap_or_else(|| panic!("brand.json: falta {k}")).to_string();
    let (name, slug, org) = (text("name"), text("slug"), text("org"));
    let id = json(APP_CONF)["identifier"].as_str().expect("identifier").to_string();

    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let release = std::env::var("PROFILE").is_ok_and(|p| p == "release");
    let raw = match std::env::var("LAUNCHER_PAYLOAD") {
        Ok(p) if !p.is_empty() => {
            println!("cargo:rerun-if-changed={p}");
            std::fs::read(&p).unwrap_or_else(|e| panic!("LAUNCHER_PAYLOAD ({p}): {e}"))
        }
        _ if release => panic!("\n\nEl instalador necesita LAUNCHER_PAYLOAD=<ruta completa de la app compilada>.\n\n"),
        _ => b"carga de desarrollo (sin app)".to_vec(),
    };
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    enc.write_all(&raw).unwrap();
    std::fs::write(out.join("payload.gz"), enc.finish().unwrap()).unwrap();
    println!("cargo:rustc-env=SETUP_PAYLOAD_SHA256={}", hex::encode(Sha256::digest(&raw)));
    println!("cargo:rustc-env=SETUP_PAYLOAD_SIZE={}", raw.len());
    println!("cargo:rustc-env=SETUP_BRAND_NAME={name}");
    println!("cargo:rustc-env=SETUP_BRAND_SLUG={slug}");
    println!("cargo:rustc-env=SETUP_BRAND_ORG={org}");
    println!("cargo:rustc-env=SETUP_BRAND_WEBSITE=https://{}", text("domain"));
    println!("cargo:rustc-env=SETUP_APP_IDENTIFIER={id}");

    let config = serde_json::json!({
        "productName": format!("{name} Setup"),
        "identifier": format!("{id}.setup"),
        "bundle": { "publisher": org, "copyright": format!("© {org}") }
    });
    std::env::set_var("TAURI_CONFIG", config.to_string());
    println!("cargo:rustc-env=TAURI_CONFIG={config}");
    tauri_build::build();
}
