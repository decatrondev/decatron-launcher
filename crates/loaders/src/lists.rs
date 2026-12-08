//! Versiones de cada loader para una versión de Minecraft. Se guarda una copia de cada lista para poder
//! mostrarla sin conexión.

use crate::{get, url_part, Endpoints};
use launcher_core::layout::valid_id;
use launcher_core::loader::{finish_list, forge_versions, is_prerelease, neoforge_source, neoforge_versions, LoaderKind, LoaderVersion};
use launcher_meta::{Ctx, Error};
use serde::Deserialize;
use std::collections::BTreeMap;
use tokio_util::sync::CancellationToken;

pub struct VersionsResult {
    pub versions: Vec<LoaderVersion>,
    /// `true`: no hubo conexión y se muestra la copia guardada.
    pub from_cache: bool,
}

#[derive(Deserialize)]
struct MetaEntry {
    loader: MetaLoader,
}

#[derive(Deserialize)]
struct MetaLoader {
    version: String,
    /// Fabric lo marca; Quilt no (se mira el nombre).
    #[serde(default)]
    stable: Option<bool>,
}

#[derive(Deserialize)]
struct Promotions {
    promos: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct NeoList {
    versions: Vec<String>,
}

pub async fn versions(ctx: &Ctx, ep: &Endpoints, kind: LoaderKind, mc: &str) -> Result<VersionsResult, Error> {
    if !valid_id(mc) {
        return Err(Error::UnknownVersion(mc.into()));
    }
    let cache = ctx.layout.root().join("loaders").join("lists").join(format!("{}-{mc}.json", kind.as_str()));
    let cancel = CancellationToken::new();
    match fetch(ctx, ep, kind, mc, &cancel).await {
        Ok(list) => {
            if let Some(dir) = cache.parent() {
                tokio::fs::create_dir_all(dir).await?;
            }
            let tmp = cache.with_extension("json.tmp");
            tokio::fs::write(&tmp, serde_json::to_vec(&list)?).await?;
            tokio::fs::rename(&tmp, &cache).await?;
            Ok(VersionsResult { versions: list, from_cache: false })
        }
        Err(e @ Error::Network(_)) => match tokio::fs::read(&cache).await {
            Ok(bytes) => Ok(VersionsResult { versions: serde_json::from_slice(&bytes)?, from_cache: true }),
            Err(_) => Err(e),
        },
        Err(e) => Err(e),
    }
}

async fn fetch(ctx: &Ctx, ep: &Endpoints, kind: LoaderKind, mc: &str, cancel: &CancellationToken) -> Result<Vec<LoaderVersion>, Error> {
    let c = &ctx.client;
    match kind {
        LoaderKind::Fabric | LoaderKind::Quilt => {
            let base = if kind == LoaderKind::Fabric { &ep.fabric } else { &ep.quilt };
            let url = format!("{}/versions/loader/{}", base.trim_end_matches('/'), url_part(mc));
            let Some(body) = get(c, &url, cancel).await? else { return Ok(Vec::new()) };
            let entries: Vec<MetaEntry> = serde_json::from_slice(&body)?;
            Ok(meta_list(entries))
        }
        LoaderKind::Forge => {
            if !launcher_core::loader::forge_supported(mc) {
                return Ok(Vec::new());
            }
            let xml_url = format!("{}/net/minecraftforge/forge/maven-metadata.xml", ep.forge_maven.trim_end_matches('/'));
            let xml = get(c, &xml_url, cancel).await?.ok_or_else(|| Error::Network("sin lista de Forge".into()))?;
            // Sin lista de promociones se recomienda la más nueva (no impide elegir).
            let promos: BTreeMap<String, String> = match get(c, &ep.forge_promotions, cancel).await {
                Ok(Some(b)) => serde_json::from_slice::<Promotions>(&b).map(|p| p.promos).unwrap_or_default(),
                _ => BTreeMap::new(),
            };
            let rec = promos.get(&format!("{mc}-recommended")).map(String::as_str);
            let latest = promos.get(&format!("{mc}-latest")).map(String::as_str);
            Ok(forge_versions(&String::from_utf8_lossy(&xml), mc, rec, latest))
        }
        LoaderKind::NeoForge => {
            let Some((artifact, _)) = neoforge_source(mc) else { return Ok(Vec::new()) };
            let url = format!("{}/net/neoforged/{artifact}", ep.neoforge_api.trim_end_matches('/'));
            let body = get(c, &url, cancel).await?.ok_or_else(|| Error::Network("sin lista de NeoForge".into()))?;
            let list: NeoList = serde_json::from_slice(&body)?;
            Ok(neoforge_versions(&list.versions, mc))
        }
    }
}

fn meta_list(entries: Vec<MetaEntry>) -> Vec<LoaderVersion> {
    let list = entries
        .into_iter()
        .filter(|e| launcher_core::loader::valid_loader_version(&e.loader.version))
        .map(|e| {
            let stable = e.loader.stable.unwrap_or_else(|| !is_prerelease(&e.loader.version));
            LoaderVersion { id: e.loader.version.clone(), name: e.loader.version, stable, recommended: false }
        })
        .collect();
    finish_list(list, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quilt_list_is_sorted_and_marks_stable() {
        // Quilt devuelve su lista desordenada y sin marcar las estables.
        let entries: Vec<MetaEntry> = serde_json::from_str(
            r#"[{"loader":{"version":"0.20.0-beta.9"}},{"loader":{"version":"0.29.2"}},{"loader":{"version":"0.31.0-beta.6"}},{"loader":{"version":"0.30.2"}}]"#,
        )
        .unwrap();
        let l = meta_list(entries);
        assert_eq!(l.iter().map(|v| v.id.as_str()).collect::<Vec<_>>(), ["0.31.0-beta.6", "0.30.2", "0.29.2", "0.20.0-beta.9"]);
        assert!(!l[0].stable && l[1].stable && l[1].recommended);
    }

    #[test]
    fn fabric_stable_flag_wins() {
        let entries: Vec<MetaEntry> = serde_json::from_str(
            r#"[{"loader":{"version":"0.20.1","stable":true}},{"loader":{"version":"0.20.0","stable":false}}]"#,
        )
        .unwrap();
        let l = meta_list(entries);
        assert!(l[0].recommended && l[0].stable && !l[1].stable);
    }
}
