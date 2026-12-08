//! Fabric y Quilt: su servidor da el archivo de versión ya listo, que se apoya en el de Mojang.
//! Solo hay que bajar sus bibliotecas.

use crate::{get, hashes, url_part, Endpoints};
use launcher_core::loader::{LoaderKind, LoaderRef, PartialVersion};
use launcher_meta::download::{fetch_all, missing_bytes};
use launcher_meta::install::ensure_space;
use launcher_meta::{Ctx, Error, Phase, Reporter};
use tokio_util::sync::CancellationToken;

pub async fn install(
    ctx: &Ctx,
    ep: &Endpoints,
    mc: &str,
    loader: &LoaderRef,
    id: &str,
    r: &dyn Reporter,
    cancel: &CancellationToken,
) -> Result<PartialVersion, Error> {
    let base = match loader.kind {
        LoaderKind::Fabric => &ep.fabric,
        _ => &ep.quilt,
    };
    let url = format!("{}/versions/loader/{}/{}/profile/json", base.trim_end_matches('/'), url_part(mc), loader.version);
    let body = get(&ctx.client, &url, cancel).await?.ok_or(Error::LoaderUnavailable)?;
    let mut child: PartialVersion = serde_json::from_slice(&body)?;
    if child.inherits_from.as_deref() != Some(mc) {
        return Err(Error::BadData(format!("el loader no es para {mc}")));
    }
    child.id = id.to_string();
    hashes::fill(&ctx.client, &mut child.libraries, cancel).await?;

    let jobs = hashes::jobs(&ctx.layout, &child.libraries, &ctx.platform);
    ensure_space(ctx.layout.root(), missing_bytes(&jobs).await).await?;
    r.phase(Phase::Files);
    fetch_all(&ctx.client, jobs, &ctx.options, cancel, &|p| r.progress(p)).await?;
    Ok(child)
}
