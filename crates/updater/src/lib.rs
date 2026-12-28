//! Actualizador de la app, sin ventana ni Tauri para poder probarlo:
//!
//! - [`Updater::check`] baja `manifest.json` y su firma, los verifica con la llave pública y dice
//!   si hay una versión más nueva para esta plataforma;
//! - [`Updater::download`] baja la app nueva en streaming, comprueba tamaño y sha256 y la deja
//!   lista (nunca queda un archivo a medias);
//! - [`apply`] reemplaza el programa instalado de un solo paso (renombrar), con vuelta atrás.
//!
//! Qué se instala y cuándo (nunca jugando ni con descargas en curso) lo decide la app: ver `update.rs`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use launcher_release::{Artifact, Manifest, Notes};
use futures_util::StreamExt;
use sha2::{Digest, Sha256};

pub mod apply;
pub mod trial;
pub use apply::{detect_install, Install};

/// Tope de lo que se acepta descargar (un programa de escritorio nunca se acerca a esto).
pub const MAX_APP_BYTES: u64 = 600 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    #[error("sin conexión con el servidor de descargas")]
    Network,
    #[error("el servidor de descargas respondió {0}")]
    Http(u16),
    /// Lo que contestó no es una lista de versiones (por ejemplo, una página web): no hay nada publicado.
    #[error("el servidor de descargas no tiene versiones publicadas")]
    NotPublished,
    #[error("manifiesto no confiable: {0}")]
    Untrusted(String),
    #[error("este manifiesto no trae la plataforma {0}")]
    NoPlatform(String),
    #[error("la descarga no coincide con el manifiesto: {0}")]
    BadDownload(&'static str),
    #[error("error de disco: {0}")]
    Io(String),
    #[error("no se pudo reemplazar el programa: {0}")]
    Swap(String),
}

impl From<std::io::Error> for UpdateError {
    fn from(e: std::io::Error) -> Self {
        UpdateError::Io(e.to_string())
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    /// `https://<dominio>/descargas/<app>` (sin barra final).
    pub base_url: String,
    /// `estable` o `pruebas`.
    pub channel: String,
    /// `windows-x64` o `linux-x64`.
    pub platform: String,
    /// Versión instalada ahora.
    pub installed: String,
    pub user_agent: String,
}

/// Una versión nueva disponible para este equipo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub version: String,
    pub min_version: String,
    pub notes: Notes,
    /// La versión instalada quedó por debajo de la mínima: se instala sí o sí (antes de seguir usando la app).
    pub forced: bool,
    pub app: Artifact,
}

pub struct Updater {
    client: reqwest::Client,
    cfg: Config,
    key: ed25519_dalek::VerifyingKey,
}

impl Updater {
    pub fn new(cfg: Config, key: ed25519_dalek::VerifyingKey) -> Self {
        let client = reqwest::Client::builder()
            .user_agent(cfg.user_agent.clone())
            .connect_timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::limited(3))
            .build()
            .expect("cliente http");
        Updater { client, cfg, key }
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }

    async fn get(&self, url: &str, timeout: Duration) -> Result<reqwest::Response, UpdateError> {
        let res = self.client.get(url).timeout(timeout).send().await.map_err(|_| UpdateError::Network)?;
        if !res.status().is_success() {
            return Err(UpdateError::Http(res.status().as_u16()));
        }
        Ok(res)
    }

    /// Revisa el canal. `Ok(None)` = ya está al día.
    pub async fn check(&self) -> Result<Option<Offer>, UpdateError> {
        let (bytes, sig) = self.fetch().await?;
        self.offer_from(&bytes, &sig)
    }

    /// Solo la versión más nueva del canal, sin archivos (una copia que actualiza el sistema, como Flatpak).
    pub async fn newest(&self) -> Result<Option<Manifest>, UpdateError> {
        let (bytes, sig) = self.fetch().await?;
        let m = launcher_release::verify_and_parse(&bytes, &sig, &self.key, &self.cfg.channel).map_err(|e| UpdateError::Untrusted(e.to_string()))?;
        Ok(m.is_newer_than(&self.cfg.installed).then_some(m))
    }

    async fn fetch(&self) -> Result<(Vec<u8>, String), UpdateError> {
        let base = format!("{}/{}", self.cfg.base_url.trim_end_matches('/'), self.cfg.channel);
        let t = Duration::from_secs(20);
        let manifest_bytes = self.get(&format!("{base}/manifest.json"), t).await?.bytes().await.map_err(|_| UpdateError::Network)?;
        // Sin nada publicado, un servidor web suele contestar con su página de inicio y no con un 404.
        if serde_json::from_slice::<serde_json::Value>(&manifest_bytes).is_err() {
            return Err(UpdateError::NotPublished);
        }
        if manifest_bytes.len() > 256 * 1024 {
            return Err(UpdateError::Untrusted("manifiesto demasiado grande".into()));
        }
        let sig = self.get(&format!("{base}/manifest.json.sig"), t).await?.text().await.map_err(|_| UpdateError::Network)?;
        Ok((manifest_bytes.to_vec(), sig))
    }

    /// Verifica y decide (separado de la red para probarlo).
    pub fn offer_from(&self, manifest_bytes: &[u8], sig: &str) -> Result<Option<Offer>, UpdateError> {
        let m: Manifest = launcher_release::verify_and_parse(manifest_bytes, sig, &self.key, &self.cfg.channel)
            .map_err(|e| UpdateError::Untrusted(e.to_string()))?;
        if !m.is_newer_than(&self.cfg.installed) {
            return Ok(None);
        }
        let platform = m.platform(&self.cfg.platform).ok_or_else(|| UpdateError::NoPlatform(self.cfg.platform.clone()))?;
        let app = platform.app.clone();
        // El archivo tiene que salir del mismo servidor de descargas, aunque la firma sea válida.
        if !app.url.starts_with(self.cfg.base_url.trim_end_matches('/')) {
            return Err(UpdateError::Untrusted("la app apunta fuera del servidor de descargas".into()));
        }
        if app.size > MAX_APP_BYTES {
            return Err(UpdateError::Untrusted("la app declara un tamaño exagerado".into()));
        }
        Ok(Some(Offer {
            forced: m.requires_update(&self.cfg.installed),
            version: m.version,
            min_version: m.min_version,
            notes: m.notes,
            app,
        }))
    }

    /// Baja la app nueva a `staging/<versión>/app` y devuelve su ruta. Si ya estaba bajada y
    /// verifica, la reutiliza. `on` recibe (bytes bajados, total).
    pub async fn download(&self, offer: &Offer, staging: &Path, on: &mut (dyn FnMut(u64, u64) + Send)) -> Result<PathBuf, UpdateError> {
        let dir = staging.join(&offer.version);
        let target = dir.join("app");
        if target.is_file() && verify_file(&target, &offer.app).is_ok() {
            on(offer.app.size, offer.app.size);
            return Ok(target);
        }
        std::fs::create_dir_all(&dir)?;
        let part = dir.join(".app.part");
        let result = self.download_to(offer, &part, on).await;
        if result.is_err() {
            let _ = std::fs::remove_file(&part);
            return result.map(|_| target);
        }
        make_executable(&part)?;
        std::fs::rename(&part, &target)?;
        Ok(target)
    }

    async fn download_to(&self, offer: &Offer, part: &Path, on: &mut (dyn FnMut(u64, u64) + Send)) -> Result<(), UpdateError> {
        use std::io::Write;
        let res = self.get(&offer.app.url, Duration::from_secs(60 * 60)).await?;
        let total = offer.app.size;
        let mut file = std::fs::File::create(part)?;
        let (mut hasher, mut got) = (Sha256::new(), 0u64);
        let mut stream = res.bytes_stream();
        // Una descarga que se queda muda 30 s se da por caída.
        while let Some(chunk) = tokio::time::timeout(Duration::from_secs(30), stream.next()).await.map_err(|_| UpdateError::Network)? {
            let chunk = chunk.map_err(|_| UpdateError::Network)?;
            got += chunk.len() as u64;
            if got > total {
                return Err(UpdateError::BadDownload("tamaño"));
            }
            hasher.update(&chunk);
            file.write_all(&chunk)?;
            on(got, total);
        }
        if got != total {
            return Err(UpdateError::BadDownload("tamaño"));
        }
        if !hex::encode(hasher.finalize()).eq_ignore_ascii_case(&offer.app.sha256) {
            return Err(UpdateError::BadDownload("sha256"));
        }
        file.sync_all()?;
        Ok(())
    }
}

/// Comprueba un archivo ya en disco contra su artefacto (tamaño y sha256, leyendo por partes).
pub fn verify_file(path: &Path, art: &Artifact) -> Result<(), UpdateError> {
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    if f.metadata()?.len() != art.size {
        return Err(UpdateError::BadDownload("tamaño"));
    }
    let (mut h, mut buf) = (Sha256::new(), vec![0u8; 256 * 1024]);
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    if hex::encode(h.finalize()).eq_ignore_ascii_case(&art.sha256) {
        Ok(())
    } else {
        Err(UpdateError::BadDownload("sha256"))
    }
}

#[cfg(unix)]
fn make_executable(path: &Path) -> Result<(), UpdateError> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    Ok(())
}

#[cfg(windows)]
fn make_executable(_path: &Path) -> Result<(), UpdateError> {
    Ok(())
}

/// Plataforma de esta compilación, con el nombre que usa el manifiesto.
pub const fn platform_name() -> &'static str {
    if cfg!(windows) {
        "windows-x64"
    } else {
        "linux-x64"
    }
}

#[cfg(test)]
mod tests;
