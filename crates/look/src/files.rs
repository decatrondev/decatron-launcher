//! Lo que viaja dentro del launcher: el mod, las letras y los paisajes de las plantillas (`game-look/` en la raíz del repo).

use launcher_core::loader::LoaderKind;

/// El mod para esa versión de Minecraft y ese loader. Va a la par de `launcher_core::series::look_works`.
pub fn jar(minecraft: &str, loader: LoaderKind) -> Option<&'static [u8]> {
    match (minecraft, loader) {
        ("1.20.1", LoaderKind::Fabric) => Some(include_bytes!("../../../game-look/dist/decatron-look-fabric-1.20.1.jar")),
        ("1.20.1", LoaderKind::Forge) => Some(include_bytes!("../../../game-look/dist/decatron-look-forge-1.20.1.jar")),
        ("1.21.1", LoaderKind::Fabric) => Some(include_bytes!("../../../game-look/dist/decatron-look-fabric-1.21.1.jar")),
        ("1.21.1", LoaderKind::NeoForge) => Some(include_bytes!("../../../game-look/dist/decatron-look-neoforge-1.21.1.jar")),
        ("26.4.1", LoaderKind::Fabric) => Some(include_bytes!("../../../game-look/dist/decatron-look-fabric-26.4.1.jar")),
        ("26.4.1", LoaderKind::NeoForge) => Some(include_bytes!("../../../game-look/dist/decatron-look-neoforge-26.4.1.jar")),
        _ => None,
    }
}

pub const FONTS: &[(&str, &[u8])] = &[
    ("Anton-400.ttf", include_bytes!("../../../game-look/fonts/Anton-400.ttf")),
    ("Bangers-400.ttf", include_bytes!("../../../game-look/fonts/Bangers-400.ttf")),
    ("BebasNeue-400.ttf", include_bytes!("../../../game-look/fonts/BebasNeue-400.ttf")),
    ("Fredoka-400.ttf", include_bytes!("../../../game-look/fonts/Fredoka-400.ttf")),
    ("Fredoka-700.ttf", include_bytes!("../../../game-look/fonts/Fredoka-700.ttf")),
    ("Inter-400.ttf", include_bytes!("../../../game-look/fonts/Inter-400.ttf")),
    ("Inter-700.ttf", include_bytes!("../../../game-look/fonts/Inter-700.ttf")),
    ("Montserrat-400.ttf", include_bytes!("../../../game-look/fonts/Montserrat-400.ttf")),
    ("Montserrat-700.ttf", include_bytes!("../../../game-look/fonts/Montserrat-700.ttf")),
    ("Orbitron-400.ttf", include_bytes!("../../../game-look/fonts/Orbitron-400.ttf")),
    ("Orbitron-700.ttf", include_bytes!("../../../game-look/fonts/Orbitron-700.ttf")),
    ("Oswald-400.ttf", include_bytes!("../../../game-look/fonts/Oswald-400.ttf")),
    ("Oswald-700.ttf", include_bytes!("../../../game-look/fonts/Oswald-700.ttf")),
    ("PermanentMarker-400.ttf", include_bytes!("../../../game-look/fonts/PermanentMarker-400.ttf")),
    ("Poppins-400.ttf", include_bytes!("../../../game-look/fonts/Poppins-400.ttf")),
    ("Poppins-700.ttf", include_bytes!("../../../game-look/fonts/Poppins-700.ttf")),
    ("PressStart2P-400.ttf", include_bytes!("../../../game-look/fonts/PressStart2P-400.ttf")),
    ("RussoOne-400.ttf", include_bytes!("../../../game-look/fonts/RussoOne-400.ttf")),
];

pub const SCENES: &[(&str, &[u8])] = &[
    ("cine-bg0.png", include_bytes!("../../../game-look/templates/cine/bg0.png")),
    ("cine-bg1.png", include_bytes!("../../../game-look/templates/cine/bg1.png")),
    ("cine-bg2.png", include_bytes!("../../../game-look/templates/cine/bg2.png")),
    ("cine-bg3.png", include_bytes!("../../../game-look/templates/cine/bg3.png")),
    ("aventura-bg0.png", include_bytes!("../../../game-look/templates/aventura/bg0.png")),
    ("aventura-bg1.png", include_bytes!("../../../game-look/templates/aventura/bg1.png")),
    ("aventura-bg2.png", include_bytes!("../../../game-look/templates/aventura/bg2.png")),
    ("aventura-bg3.png", include_bytes!("../../../game-look/templates/aventura/bg3.png")),
    ("terror-bg0.png", include_bytes!("../../../game-look/templates/terror/bg0.png")),
    ("terror-bg1.png", include_bytes!("../../../game-look/templates/terror/bg1.png")),
    ("terror-bg2.png", include_bytes!("../../../game-look/templates/terror/bg2.png")),
    ("terror-bg3.png", include_bytes!("../../../game-look/templates/terror/bg3.png")),
];
