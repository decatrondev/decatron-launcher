//! Todo lo que baja el launcher, siempre desde los servidores oficiales de Mojang y comprobando
//! la huella (SHA-1) de cada archivo. Las reglas (qué bajar y dónde) están en `launcher-core`.

pub mod download;
pub mod error;
pub mod install;
pub mod java;
pub mod mojang;

pub use download::{Options, Progress};
pub use error::Error;

use launcher_core::layout::Layout;
use launcher_core::platform::Platform;

/// Direcciones de Mojang. En las pruebas apuntan a un servidor falso local.
#[derive(Clone, Debug)]
pub struct Endpoints {
    pub manifest: String,
    pub java_index: String,
    pub resources: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Endpoints {
            manifest: "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json".into(),
            java_index: "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json".into(),
            resources: launcher_core::assets::RESOURCES_BASE.into(),
        }
    }
}

/// Lo que necesita cada operación: con qué bajar, de dónde y a qué carpeta.
#[derive(Clone)]
pub struct Ctx {
    pub client: reqwest::Client,
    pub endpoints: Endpoints,
    pub layout: Layout,
    pub platform: Platform,
    pub options: Options,
}

/// Etapas de una instalación, para mostrar en pantalla.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Metadata,
    Files,
    /// Pasos del instalador de Forge o NeoForge (pueden tardar unos minutos).
    Processing,
    Finishing,
}

pub trait Reporter: Send + Sync {
    fn phase(&self, phase: Phase);
    fn progress(&self, p: Progress);
}

/// Para pruebas o cuando no hace falta mostrar avance.
pub struct Silent;
impl Reporter for Silent {
    fn phase(&self, _: Phase) {}
    fn progress(&self, _: Progress) {}
}

/// Cliente HTTP con un nombre propio (sin datos de la persona) y tiempos de espera.
pub fn http_client(product: &str, version: &str) -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(format!("{product}/{version}"))
        .connect_timeout(std::time::Duration::from_secs(15))
        .read_timeout(std::time::Duration::from_secs(60))
        .build()
        .expect("cliente HTTP")
}
