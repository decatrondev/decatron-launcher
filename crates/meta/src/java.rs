//! Java de Mojang: el mismo que usa el launcher oficial, con huella por archivo.

use crate::download::{fetch_all, fetch_small, missing_bytes};
use crate::install::ensure_space;
use crate::{Ctx, Error, Phase, Reporter};
use launcher_core::java::{self, RuntimeIndex, RuntimeManifest};
use launcher_core::layout::{valid_id, Layout};
use launcher_core::plan;
use std::path::PathBuf;
use tokio_util::sync::CancellationToken;

/// Lo que se le muestra a la persona antes de instalar Java.
#[derive(Clone, Debug)]
pub struct JavaOffer {
    pub component: String,
    pub version_name: String,
    pub download_size: u64,
}

async fn index(ctx: &Ctx, cancel: &CancellationToken) -> Result<RuntimeIndex, Error> {
    // La lista cambia cuando Mojang publica un Java nuevo: siempre se pide de nuevo (no trae huella).
    let dest = ctx.layout.runtimes_dir().join("index.json");
    let _ = tokio::fs::remove_file(&dest).await;
    let bytes = fetch_small(&ctx.client, &ctx.endpoints.java_index, None, None, &dest, &ctx.options, cancel).await?;
    Ok(serde_json::from_slice(&bytes)?)
}

async fn manifest(ctx: &Ctx, component: &str, cancel: &CancellationToken) -> Result<(String, RuntimeManifest), Error> {
    if !valid_id(component) {
        return Err(Error::NoJavaForPlatform);
    }
    let key = ctx.platform.java_platform().ok_or(Error::NoJavaForPlatform)?;
    let idx = index(ctx, cancel).await?;
    let entry = java::pick(&idx, key, component).ok_or(Error::NoJavaForPlatform)?;
    let dest = ctx.layout.runtimes_dir().join(format!("{component}.manifest.json"));
    let m = &entry.manifest;
    let bytes = fetch_small(&ctx.client, &m.url, Some(&m.sha1), Some(m.size), &dest, &ctx.options, cancel).await?;
    Ok((entry.version.name.clone(), serde_json::from_slice(&bytes)?))
}

pub async fn offer(ctx: &Ctx, component: &str) -> Result<JavaOffer, Error> {
    let (version_name, m) = manifest(ctx, component, &CancellationToken::new()).await?;
    Ok(JavaOffer { component: component.into(), version_name, download_size: m.download_size() })
}

/// Instala (o repara) un Java y devuelve la ruta del ejecutable con el que se abre el juego.
pub async fn install_java(ctx: &Ctx, component: &str, r: &dyn Reporter, cancel: &CancellationToken) -> Result<PathBuf, Error> {
    r.phase(Phase::Metadata);
    let (version_name, m) = manifest(ctx, component, cancel).await?;
    let dir = ctx.layout.runtime_dir(component);
    let p = plan::runtime_files(&dir, &m);
    ensure_space(ctx.layout.root(), missing_bytes(&p.files).await).await?;
    for d in &p.dirs {
        tokio::fs::create_dir_all(d).await?;
    }
    r.phase(Phase::Files);
    fetch_all(&ctx.client, p.files, &ctx.options, cancel, &|x| r.progress(x)).await?;
    r.phase(Phase::Finishing);
    make_links(&p.links)?;
    let bin = java::game_binary(&dir, &ctx.platform);
    if !bin.is_file() {
        return Err(Error::BadData(format!("el paquete {component} no trae el ejecutable de Java")));
    }
    tokio::fs::write(ctx.layout.runtime_marker(component), version_name.as_bytes()).await?;
    Ok(bin)
}

#[cfg(unix)]
fn make_links(links: &[(PathBuf, String)]) -> Result<(), Error> {
    for (link, target) in links {
        if let Some(parent) = link.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if std::fs::symlink_metadata(link).is_ok() {
            std::fs::remove_file(link)?;
        }
        std::os::unix::fs::symlink(target, link)?;
    }
    Ok(())
}

#[cfg(not(unix))]
fn make_links(_: &[(PathBuf, String)]) -> Result<(), Error> {
    Ok(())
}

/// Versión instalada de un paquete de Java (`None` si no está completo).
pub fn installed(l: &Layout, platform: &launcher_core::platform::Platform, component: &str) -> Option<String> {
    if !valid_id(component) {
        return None;
    }
    let name = std::fs::read_to_string(l.runtime_marker(component)).ok()?;
    java::game_binary(&l.runtime_dir(component), platform).is_file().then_some(name)
}
