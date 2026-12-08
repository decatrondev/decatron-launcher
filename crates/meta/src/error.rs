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
