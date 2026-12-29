//! Reglas puras del launcher. Nada de aquí toca la red ni el disco: recibe datos y devuelve datos,
//! para poder probarlo con los archivos reales de Mojang sin descargar nada.

pub mod args;
pub mod assets;
pub mod forge;
pub mod gamelog;
pub mod import;
pub mod instance;
pub mod java;
pub mod layout;
pub mod library;
pub mod loader;
pub mod modrinth;
pub mod model;
pub mod packs;
pub mod packup;
pub mod plan;
pub mod platform;
pub mod rules;
pub mod series;
