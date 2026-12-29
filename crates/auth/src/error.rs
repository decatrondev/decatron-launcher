//! Errores con un código corto: la interfaz traduce el código, nunca muestra el mensaje interno.
//! Ningún mensaje lleva datos de la sesión.

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("red: {0}")]
    Network(String),
    #[error("cancelado")]
    Cancelled,
    #[error("se rechazó el permiso en la página de Microsoft")]
    Declined,
    #[error("el código venció")]
    CodeExpired,
    #[error("hay que entrar de nuevo")]
    SignInAgain,
    #[error("Microsoft no acepta la app: {0}")]
    AppRejectedByMicrosoft(String),
    #[error("Mojang no acepta la app: {0}")]
    AppRejectedByMojang(String),
    #[error("Xbox rechazó la cuenta ({0})")]
    Xbox(u64),
    #[error("la cuenta no tiene el juego")]
    NoGame,
    #[error("tiene el juego, pero todavía no un nombre de jugador")]
    NoProfile,
    #[error("demasiados intentos")]
    TooMany,
    #[error("el servicio no responde bien ({step}, {status})")]
    Service { step: &'static str, status: u16 },
    #[error("disco: {0}")]
    Io(#[from] std::io::Error),
    #[error("el almacén seguro del sistema no responde")]
    VaultLocked,
    /// Decatron respondió que no, con un motivo conocido (series).
    #[error("no se pudo: {0}")]
    Refused(&'static str),
    #[error("respuesta inesperada en {0}")]
    BadData(&'static str),
}

impl Error {
    pub fn code(&self) -> &'static str {
        match self {
            Error::Network(_) => "network",
            Error::Cancelled => "cancelled",
            Error::Declined => "declined",
            Error::CodeExpired => "code_expired",
            Error::SignInAgain => "sign_in_again",
            Error::AppRejectedByMicrosoft(_) => "app_rejected_microsoft",
            Error::AppRejectedByMojang(_) => "app_rejected_mojang",
            Error::Xbox(x) => xbox_code(*x),
            Error::NoGame => "no_game",
            Error::NoProfile => "no_profile",
            Error::TooMany => "too_many",
            Error::Service { .. } => "service",
            Error::Io(_) => "disk",
            Error::VaultLocked => "vault_locked",
            Error::Refused(code) => code,
            Error::BadData(_) => "bad_data",
        }
    }
}

/// Motivos de Xbox (`XErr`). Los que no se conocen quedan como «otro».
fn xbox_code(xerr: u64) -> &'static str {
    match xerr {
        2148916227 => "xbox_banned",
        2148916233 => "xbox_no_account",
        2148916235 => "xbox_country",
        2148916236 | 2148916237 => "xbox_adult_check",
        2148916238 => "xbox_child",
        _ => "xbox_other",
    }
}

impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        // Sin la dirección: por si algún día llevara datos.
        Error::Network(e.without_url().to_string())
    }
}
