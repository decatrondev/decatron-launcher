//! Lista oficial de versiones. Se guarda una copia para poder mostrarla sin conexión.

use crate::{Ctx, Error};
use launcher_core::model::Manifest;

pub struct ManifestResult {
    pub manifest: Manifest,
    /// `true`: no hubo conexión y se muestra la copia guardada.
    pub from_cache: bool,
}

pub async fn manifest(ctx: &Ctx) -> Result<ManifestResult, Error> {
    let cache = ctx.layout.manifest_cache();
    match fetch_fresh(ctx).await {
        Ok((m, bytes)) => {
            if let Some(dir) = cache.parent() {
                tokio::fs::create_dir_all(dir).await?;
            }
            let tmp = cache.with_extension("json.tmp");
            tokio::fs::write(&tmp, &bytes).await?;
            tokio::fs::rename(&tmp, &cache).await?;
            Ok(ManifestResult { manifest: m, from_cache: false })
        }
        Err(e @ Error::Network(_)) => match tokio::fs::read(&cache).await {
            Ok(bytes) => Ok(ManifestResult { manifest: serde_json::from_slice(&bytes)?, from_cache: true }),
            Err(_) => Err(e),
        },
        Err(e) => Err(e),
    }
}

async fn fetch_fresh(ctx: &Ctx) -> Result<(Manifest, Vec<u8>), Error> {
    let resp = ctx.client.get(&ctx.endpoints.manifest).send().await?;
    if !resp.status().is_success() {
        return Err(Error::Network(format!("{} en la lista de versiones", resp.status())));
    }
    let bytes = resp.bytes().await?.to_vec();
    let m: Manifest = serde_json::from_slice(&bytes)?;
    Ok((m, bytes))
}

/// Lee la copia guardada sin ir a la red (para saber datos de versiones ya instaladas).
pub async fn cached_manifest(ctx: &Ctx) -> Option<Manifest> {
    let bytes = tokio::fs::read(ctx.layout.manifest_cache()).await.ok()?;
    serde_json::from_slice(&bytes).ok()
}
