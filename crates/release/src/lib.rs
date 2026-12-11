//! Manifiesto de versiones de la app.
//!
//! Se publica en `https://<dominio>/descargas/<canal>/manifest.json` junto a `manifest.json.sig`
//! (firma ed25519, en base64, sobre los bytes exactos del manifiesto). La app solo confía en
//! un manifiesto cuya firma verifique con la llave pública incrustada, y en un archivo cuyo
//! tamaño y sha256 coincidan con los del manifiesto.

use std::collections::BTreeMap;

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Llave pública de publicación (la privada vive solo en el servidor de publicación).
pub const PUBLIC_KEY_B64: &str = include_str!("../keys/release-public.b64");

pub const SCHEMA: u32 = 1;
pub const CHANNELS: [&str; 2] = ["estable", "pruebas"];
pub const PLATFORMS: [&str; 2] = ["windows-x64", "linux-x64"];

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ReleaseError {
    #[error("la firma del manifiesto no es válida")]
    BadSignature,
    #[error("llave o firma mal formada")]
    BadKey,
    #[error("manifiesto ilegible: {0}")]
    Malformed(String),
    #[error("el manifiesto es de otro canal ({found}, se esperaba {expected})")]
    WrongChannel { found: String, expected: String },
    #[error("esquema de manifiesto no soportado ({0})")]
    Schema(u32),
    #[error("el archivo no coincide con el manifiesto: {0}")]
    FileMismatch(&'static str),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Notes {
    pub es: String,
    pub en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Artifact {
    /// Dirección absoluta (https) del archivo.
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

/// Los dos archivos de una plataforma: el instalador (lo que baja la gente) y la app
/// sola (lo que reemplaza el actualizador dentro de un equipo ya instalado).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Platform {
    pub installer: Artifact,
    pub app: Artifact,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub schema: u32,
    pub channel: String,
    pub version: String,
    /// Por debajo de esta versión la actualización es obligatoria (se instala en cuanto se puede,
    /// nunca jugando).
    pub min_version: String,
    /// RFC 3339, UTC.
    pub published_at: String,
    pub notes: Notes,
    pub platforms: BTreeMap<String, Platform>,
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

pub fn public_key() -> Result<VerifyingKey, ReleaseError> {
    // Solo en compilaciones de desarrollo y pruebas (nunca en un release) se puede usar otra llave,
    // para firmar manifiestos de prueba sin tocar la llave real del servidor.
    #[cfg(debug_assertions)]
    if let Ok(k) = std::env::var("LAUNCHER_RELEASE_PUBKEY_B64") {
        return verifying_key_from_b64(&k);
    }
    verifying_key_from_b64(PUBLIC_KEY_B64.trim())
}

pub fn verifying_key_from_b64(b64: &str) -> Result<VerifyingKey, ReleaseError> {
    let raw = B64.decode(b64.trim()).map_err(|_| ReleaseError::BadKey)?;
    let arr: [u8; 32] = raw.try_into().map_err(|_| ReleaseError::BadKey)?;
    VerifyingKey::from_bytes(&arr).map_err(|_| ReleaseError::BadKey)
}

pub fn signing_key_from_pem(pem: &str) -> Result<SigningKey, ReleaseError> {
    use ed25519_dalek::pkcs8::DecodePrivateKey;
    SigningKey::from_pkcs8_pem(pem).map_err(|_| ReleaseError::BadKey)
}

/// Firma los bytes exactos del manifiesto; devuelve la firma en base64.
pub fn sign(manifest_bytes: &[u8], key: &SigningKey) -> String {
    B64.encode(key.sign(manifest_bytes).to_bytes())
}

/// Verifica la firma y, solo si es válida, interpreta el manifiesto. `expected_channel` evita
/// que un manifiesto de «pruebas» pase por «estable».
pub fn verify_and_parse(
    manifest_bytes: &[u8],
    signature_b64: &str,
    key: &VerifyingKey,
    expected_channel: &str,
) -> Result<Manifest, ReleaseError> {
    let sig_raw = B64.decode(signature_b64.trim()).map_err(|_| ReleaseError::BadKey)?;
    let sig_arr: [u8; 64] = sig_raw.try_into().map_err(|_| ReleaseError::BadKey)?;
    key.verify(manifest_bytes, &Signature::from_bytes(&sig_arr)).map_err(|_| ReleaseError::BadSignature)?;
    let m: Manifest = serde_json::from_slice(manifest_bytes).map_err(|e| ReleaseError::Malformed(e.to_string()))?;
    if m.schema != SCHEMA {
        return Err(ReleaseError::Schema(m.schema));
    }
    if m.channel != expected_channel {
        return Err(ReleaseError::WrongChannel { found: m.channel, expected: expected_channel.to_string() });
    }
    validate(&m)?;
    Ok(m)
}

fn validate(m: &Manifest) -> Result<(), ReleaseError> {
    let bad = |s: &str| ReleaseError::Malformed(s.to_string());
    semver::Version::parse(&m.version).map_err(|_| bad("version"))?;
    semver::Version::parse(&m.min_version).map_err(|_| bad("minVersion"))?;
    if parse(&m.min_version) > parse(&m.version) {
        return Err(bad("minVersion mayor que version"));
    }
    if m.platforms.is_empty() {
        return Err(bad("sin plataformas"));
    }
    for (name, p) in &m.platforms {
        if !PLATFORMS.contains(&name.as_str()) {
            return Err(bad("plataforma desconocida"));
        }
        for a in [&p.installer, &p.app] {
            if !a.url.starts_with("https://") && !(cfg!(debug_assertions) && is_local_http(&a.url)) {
                return Err(bad("url sin https"));
            }
            if a.sha256.len() != 64 || !a.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(bad("sha256"));
            }
            if a.size == 0 {
                return Err(bad("size"));
            }
        }
        if p.installer.url == p.app.url {
            return Err(bad("instalador y app apuntan al mismo archivo"));
        }
    }
    Ok(())
}

/// Solo en desarrollo y pruebas: un servidor falso en esta misma máquina.
fn is_local_http(url: &str) -> bool {
    url.starts_with("http://127.0.0.1") || url.starts_with("http://localhost")
}

fn parse(v: &str) -> semver::Version {
    semver::Version::parse(v).unwrap_or_else(|_| semver::Version::new(0, 0, 0))
}

impl Manifest {
    pub fn platform(&self, platform: &str) -> Option<&Platform> {
        self.platforms.get(platform)
    }
    /// ¿Hay una versión más nueva que la instalada?
    pub fn is_newer_than(&self, installed: &str) -> bool {
        parse(&self.version) > parse(installed)
    }
    /// ¿La versión instalada quedó por debajo de la mínima?
    pub fn requires_update(&self, installed: &str) -> bool {
        parse(installed) < parse(&self.min_version)
    }
}

impl Artifact {
    /// Comprueba un archivo descargado contra el manifiesto (tamaño y sha256).
    pub fn check(&self, bytes: &[u8]) -> Result<(), ReleaseError> {
        if bytes.len() as u64 != self.size {
            return Err(ReleaseError::FileMismatch("tamaño"));
        }
        if !sha256_hex(bytes).eq_ignore_ascii_case(&self.sha256) {
            return Err(ReleaseError::FileMismatch("sha256"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
