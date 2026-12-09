//! Errores con un código corto: la interfaz traduce el código, nunca muestra el mensaje interno.

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("red: {0}")]
    Network(String),
    #[error("la huella no coincide: {0}")]
    Hash(String),
    #[error("disco: {0}")]
    Io(#[from] std::io::Error),
    #[error("cancelado")]
    Cancelled,
    #[error("no existe la versión {0}")]
    UnknownVersion(String),
    #[error("Mojang no publica este Java para este equipo")]
    NoJavaForPlatform,
    #[error("datos inválidos: {0}")]
    BadData(String),
    #[error("falta espacio: hacen falta {needed} bytes y hay {free}")]
    NoSpace { needed: u64, free: u64 },
    #[error("el loader no tiene esa versión para esta versión de Minecraft")]
    LoaderUnavailable,
    #[error("hace falta Java para terminar de instalar el loader")]
    JavaNeeded,
    #[error("falló un paso del instalador del loader: {0}")]
    Processor(String),
    #[error("el mod no tiene versión para esta instancia")]
    ModUnavailable,
    #[error("no se pudo mandar a la papelera: {0}")]
    Trash(String),
    /// Al importar (L6): el código corto ya dice qué pasó (formato, loader, CurseForge…).
    #[error("no se puede importar: {0}")]
    Import(&'static str),
}

impl Error {
    pub fn code(&self) -> &'static str {
        match self {
            Error::Network(_) => "network",
            Error::Hash(_) => "hash",
            Error::Io(_) => "disk",
            Error::Cancelled => "cancelled",
            Error::UnknownVersion(_) => "unknown_version",
            Error::NoJavaForPlatform => "no_java_for_platform",
            Error::BadData(_) => "bad_data",
            Error::NoSpace { .. } => "no_space",
            Error::LoaderUnavailable => "loader_unavailable",
            Error::JavaNeeded => "java_needed",
            Error::Processor(_) => "processor_failed",
            Error::ModUnavailable => "mod_unavailable",
            Error::Trash(_) => "trash_failed",
            Error::Import(code) => code,
        }
    }
}

impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        Error::Network(e.to_string())
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::BadData(e.to_string())
    }
}
