//! Loaders: Fabric, Quilt, Forge y NeoForge. Todo se baja de sus servidores oficiales y cada archivo se
//! comprueba con su huella (la del archivo de versión o la que publica su repositorio al lado, `.sha1`).
//! Las reglas (juntar con Mojang, planear los pasos de Forge) están en `launcher-core`.
//!
//! Cada loader instalado queda como una versión más en `versions/<id>/`:
//!
//! ```text
//! versions/fabric-loader-0.16.10-1.21.4/
//!   fabric-loader-0.16.10-1.21.4.json   archivo del loader (se apoya en el de 1.21.4)
//!   loader.json                          qué loader es, su versión y la de Minecraft
//!   .installed                           marca de instalación completa
//! ```

pub mod fabric;
pub mod forge;
pub mod hashes;
pub mod lists;

use launcher_core::layout::{valid_id, Layout};
use launcher_core::loader::{merge, LoaderKind, LoaderRef, PartialVersion};
use launcher_core::model::VersionJson;
use launcher_meta::install::{self, extract_natives};
use launcher_meta::{Ctx, Error, Phase, Reporter};
use serde::{Deserialize, Serialize};
use std::future::Future;
use std::path::{Path, PathBuf};
use tokio_util::sync::CancellationToken;

pub use lists::{versions, VersionsResult};

/// Servidores oficiales de cada loader. En las pruebas apuntan a un servidor falso local.
#[derive(Clone, Debug)]
pub struct Endpoints {
    pub fabric: String,
    pub quilt: String,
    pub forge_maven: String,
    pub forge_promotions: String,
    pub neoforge_maven: String,
    pub neoforge_api: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Endpoints {
            fabric: "https://meta.fabricmc.net/v2".into(),
            quilt: "https://meta.quiltmc.org/v3".into(),
            forge_maven: "https://maven.minecraftforge.net".into(),
            forge_promotions: "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json".into(),
            neoforge_maven: "https://maven.neoforged.net/releases".into(),
            neoforge_api: "https://maven.neoforged.net/api/maven/versions/releases".into(),
        }
    }
}

/// Lo que se guarda junto a cada loader instalado (`loader.json`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledLoader {
    pub id: String,
    pub kind: LoaderKind,
    pub version: String,
    pub minecraft: String,
}

fn meta_path(l: &Layout, id: &str) -> PathBuf {
    l.version_dir(id).join("loader.json")
}

/// Carpeta temporal de una instalación (instalador y archivos que saca de él). Se borra al terminar.
fn work_dir(l: &Layout, id: &str) -> PathBuf {
    l.root().join("loaders").join("tmp").join(id)
}

/// Registro de los pasos del instalador de Forge o NeoForge, para entender un error.
pub fn log_path(l: &Layout, id: &str) -> PathBuf {
    l.root().join("loaders").join("logs").join(format!("{id}.log"))
}

/// Loaders instalados (con la marca de instalación completa), por id.
pub fn installed(l: &Layout) -> Vec<InstalledLoader> {
    let Ok(dir) = std::fs::read_dir(l.versions_dir()) else { return Vec::new() };
    let mut out: Vec<InstalledLoader> = dir
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|id| valid_id(id) && l.installed_marker(id).is_file())
        .filter_map(|id| {
            let m: InstalledLoader = serde_json::from_slice(&std::fs::read(meta_path(l, &id)).ok()?).ok()?;
            (m.id == id).then_some(m)
        })
        .collect();
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

/// ¿Está listo este loader para esta versión de Minecraft? (Minecraft también tiene que estar instalado.)
pub fn is_installed(l: &Layout, mc: &str, loader: &LoaderRef) -> bool {
    let id = loader.profile_id(mc);
    loader.is_valid() && valid_id(&id) && l.installed_marker(&id).is_file() && meta_path(l, &id).is_file() && install::is_installed(l, mc)
}

/// El archivo de versión completo (Mojang + loader), para saber qué Java pide y armar el comando.
pub fn read_merged(l: &Layout, mc: &str, loader: &LoaderRef) -> Result<VersionJson, Error> {
    let id = loader.profile_id(mc);
    if !loader.is_valid() || !valid_id(&id) {
        return Err(Error::LoaderUnavailable);
    }
    let parent = install::read_version(l, mc)?;
    let child: PartialVersion = serde_json::from_slice(&std::fs::read(l.version_json(&id))?)?;
    Ok(merge(&parent, &child))
}

/// Quita un loader instalado. Solo borra carpetas de loaders (nunca una versión de Mojang).
pub async fn remove(l: &Layout, id: &str) -> Result<(), Error> {
    if !valid_id(id) || !meta_path(l, id).is_file() {
        return Err(Error::LoaderUnavailable);
    }
    tokio::fs::remove_dir_all(l.version_dir(id)).await?;
    Ok(())
}

/// Instala (o repara) Minecraft y el loader. `java` se pide solo si el loader necesita ejecutar pasos
/// de su instalador (Forge y NeoForge); si no hay Java, devuelve `Error::JavaNeeded`.
pub async fn install<J, F>(
    ctx: &Ctx,
    ep: &Endpoints,
    mc: &str,
    loader: &LoaderRef,
    java: J,
    r: &dyn Reporter,
    cancel: &CancellationToken,
) -> Result<String, Error>
where
    J: FnOnce() -> F,
    F: Future<Output = Option<PathBuf>>,
{
    let id = loader.profile_id(mc);
    if !loader.is_valid() || !valid_id(mc) || !valid_id(&id) {
        return Err(Error::LoaderUnavailable);
    }
    // Primero Minecraft (si ya está, solo revisa las huellas).
    install::install_version(ctx, mc, r, cancel).await?;
    install_over(ctx, ep, mc, loader, java, r, cancel).await
}

/// Solo el loader, sobre un Minecraft que ya está instalado: no lo vuelve a revisar.
pub async fn install_over<J, F>(
    ctx: &Ctx,
    ep: &Endpoints,
    mc: &str,
    loader: &LoaderRef,
    java: J,
    r: &dyn Reporter,
    cancel: &CancellationToken,
) -> Result<String, Error>
where
    J: FnOnce() -> F,
    F: Future<Output = Option<PathBuf>>,
{
    let id = loader.profile_id(mc);
    if !loader.is_valid() || !valid_id(mc) || !valid_id(&id) {
        return Err(Error::LoaderUnavailable);
    }
    let l = &ctx.layout;
    let parent = install::read_version(l, mc)?;
    r.phase(Phase::Metadata);

    let child = match loader.kind {
        LoaderKind::Fabric | LoaderKind::Quilt => fabric::install(ctx, ep, mc, loader, &id, r, cancel).await?,
        LoaderKind::Forge | LoaderKind::NeoForge => {
            let work = work_dir(l, &id);
            let result = forge::install(ctx, ep, mc, loader, &id, &work, java, r, cancel).await;
            let _ = tokio::fs::remove_dir_all(&work).await;
            result?
        }
    };

    r.phase(Phase::Finishing);
    // Nativas del formato viejo (Forge 1.7.10 a 1.12.2 usan las de Mojang): van en la carpeta del loader.
    let merged = merge(&parent, &child);
    let natives = launcher_core::plan::natives_to_extract(l, &merged, &ctx.platform, &launcher_core::rules::Features::none());
    if !natives.is_empty() {
        let dir = l.natives_dir(&id);
        tokio::task::spawn_blocking(move || extract_natives(&natives, &dir)).await.map_err(|e| Error::BadData(e.to_string()))??;
    }
    save(l, &id, &child, &InstalledLoader { id: id.clone(), kind: loader.kind, version: loader.version.clone(), minecraft: mc.to_string() })?;
    Ok(id)
}

fn save(l: &Layout, id: &str, child: &PartialVersion, meta: &InstalledLoader) -> Result<(), Error> {
    let dir = l.version_dir(id);
    std::fs::create_dir_all(&dir)?;
    let mut child = child.clone();
    child.id = id.to_string();
    write_atomic(&l.version_json(id), &serde_json::to_vec_pretty(&child)?)?;
    write_atomic(&meta_path(l, id), &serde_json::to_vec_pretty(meta)?)?;
    std::fs::write(l.installed_marker(id), b"")?;
    Ok(())
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(tmp, path)?;
    Ok(())
}

/// GET que devuelve el cuerpo. Un 404 (o 400) es `None`: el loader no tiene eso.
pub(crate) async fn get(client: &reqwest::Client, url: &str, cancel: &CancellationToken) -> Result<Option<Vec<u8>>, Error> {
    let req = async {
        let resp = client.get(url).send().await?;
        let status = resp.status();
        if status == reqwest::StatusCode::NOT_FOUND || status == reqwest::StatusCode::BAD_REQUEST {
            return Ok(None);
        }
        if !status.is_success() {
            return Err(Error::Network(format!("{status} en {url}")));
        }
        Ok(Some(resp.bytes().await?.to_vec()))
    };
    tokio::select! {
        _ = cancel.cancelled() => Err(Error::Cancelled),
        r = req => r,
    }
}

/// Las versiones de Minecraft llevan a veces espacios («1.14 Pre-Release 1»).
pub(crate) fn url_part(s: &str) -> String {
    s.replace(' ', "%20")
}
