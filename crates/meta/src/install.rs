//! Instalar, reparar y quitar versiones del juego. Reparar es instalar de nuevo: se revisa la huella
//! de cada archivo y solo se baja lo que falta o está dañado.

use crate::download::{fetch_all, fetch_small, missing_bytes};
use crate::{mojang, Ctx, Error, Phase, Reporter};
use launcher_core::assets::{self, AssetIndex, AssetMode};
use launcher_core::layout::{valid_id, Layout};
use launcher_core::model::VersionJson;
use launcher_core::plan;
use launcher_core::rules::Features;
use std::path::{Path, PathBuf};
use tokio_util::sync::CancellationToken;

/// Espacio libre que se deja de margen además de lo que se va a bajar.
const SPACE_MARGIN: u64 = 200 * 1024 * 1024;

pub async fn install_version(ctx: &Ctx, id: &str, r: &dyn Reporter, cancel: &CancellationToken) -> Result<VersionJson, Error> {
    if !valid_id(id) {
        return Err(Error::UnknownVersion(id.into()));
    }
    let l = &ctx.layout;
    r.phase(Phase::Metadata);
    let m = mojang::manifest(ctx).await?.manifest;
    let entry = m.versions.iter().find(|v| v.id == id).ok_or_else(|| Error::UnknownVersion(id.into()))?;

    let bytes = fetch_small(&ctx.client, &entry.url, Some(&entry.sha1), None, &l.version_json(id), &ctx.options, cancel).await?;
    let v: VersionJson = serde_json::from_slice(&bytes)?;
    if v.id != id || !valid_id(&v.asset_index.id) {
        return Err(Error::BadData(format!("el archivo de {id} no corresponde")));
    }
    let ai = &v.asset_index;
    let bytes = fetch_small(&ctx.client, &ai.url, Some(&ai.sha1), Some(ai.size), &l.asset_index(&ai.id), &ctx.options, cancel).await?;
    let idx: AssetIndex = serde_json::from_slice(&bytes)?;

    let features = Features::none();
    let jobs = plan::version_files(l, &v, &idx, &ctx.platform, &features, &ctx.endpoints.resources);
    ensure_space(l.root(), missing_bytes(&jobs).await).await?;

    r.phase(Phase::Files);
    fetch_all(&ctx.client, jobs, &ctx.options, cancel, &|p| r.progress(p)).await?;

    r.phase(Phase::Finishing);
    let natives = plan::natives_to_extract(l, &v, &ctx.platform, &features);
    let natives_dir = l.natives_dir(id);
    let layout = l.clone();
    let mode = idx.mode();
    tokio::task::spawn_blocking(move || -> Result<(), Error> {
        extract_natives(&natives, &natives_dir)?;
        if mode == AssetMode::Virtual {
            copy_named_assets(&layout, &idx, &layout.virtual_legacy())?;
        }
        Ok(())
    })
    .await
    .map_err(|e| Error::BadData(e.to_string()))??;

    tokio::fs::write(l.installed_marker(id), b"").await?;
    Ok(v)
}

/// Comprueba que haya lugar antes de empezar, para no dejar media descarga.
pub async fn ensure_space(root: &Path, needed: u64) -> Result<(), Error> {
    tokio::fs::create_dir_all(root).await?;
    let root = root.to_path_buf();
    let free = tokio::task::spawn_blocking(move || fs2::available_space(&root)).await.map_err(|e| Error::BadData(e.to_string()))??;
    if needed + SPACE_MARGIN > free {
        return Err(Error::NoSpace { needed, free });
    }
    Ok(())
}

pub fn is_installed(l: &Layout, id: &str) -> bool {
    valid_id(id) && l.installed_marker(id).is_file() && l.version_jar(id).is_file()
}

/// Versiones instaladas (con la marca de instalación completa), en orden alfabético.
pub fn installed_versions(l: &Layout) -> Vec<String> {
    let Ok(dir) = std::fs::read_dir(l.versions_dir()) else { return Vec::new() };
    let mut out: Vec<String> = dir
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|id| is_installed(l, id))
        .collect();
    out.sort();
    out
}

/// Lee el archivo de una versión instalada.
pub fn read_version(l: &Layout, id: &str) -> Result<VersionJson, Error> {
    if !valid_id(id) {
        return Err(Error::UnknownVersion(id.into()));
    }
    Ok(serde_json::from_slice(&std::fs::read(l.version_json(id))?)?)
}

/// Quita la carpeta de la versión. Bibliotecas y recursos quedan: los comparten otras versiones.
pub async fn remove_version(l: &Layout, id: &str) -> Result<(), Error> {
    if !valid_id(id) {
        return Err(Error::UnknownVersion(id.into()));
    }
    match tokio::fs::remove_dir_all(l.version_dir(id)).await {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

/// Descomprime las nativas del formato antiguo. La carpeta se vacía antes, para no mezclar versiones.
pub fn extract_natives(natives: &[(PathBuf, Vec<String>)], dir: &Path) -> Result<(), Error> {
    if dir.exists() {
        std::fs::remove_dir_all(dir)?;
    }
    std::fs::create_dir_all(dir)?;
    for (jar, exclude) in natives {
        let file = std::fs::File::open(jar)?;
        let mut zip = zip::ZipArchive::new(file).map_err(|e| Error::BadData(e.to_string()))?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| Error::BadData(e.to_string()))?;
            let name = entry.name().to_string();
            if entry.is_dir() || exclude.iter().any(|x| name.starts_with(x.as_str())) {
                continue;
            }
            // enclosed_name descarta rutas que salen de la carpeta («../»).
            let Some(rel) = entry.enclosed_name() else { continue };
            let out = dir.join(rel);
            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut f = std::fs::File::create(&out)?;
            std::io::copy(&mut entry, &mut f)?;
        }
    }
    Ok(())
}

/// Copia los recursos con su nombre real (formato de 1.6 a 1.7.2 y de antes de 1.6).
pub fn copy_named_assets(l: &Layout, idx: &AssetIndex, dest: &Path) -> Result<(), Error> {
    for (name, obj) in &idx.objects {
        let (true, Some(rel)) = (assets::safe_name(name), assets::object_path(&obj.hash)) else { continue };
        let out = name.split('/').fold(dest.to_path_buf(), |p, s| p.join(s));
        if std::fs::metadata(&out).map(|m| m.len() == obj.size).unwrap_or(false) {
            continue;
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(l.asset_object(&rel), &out)?;
    }
    Ok(())
}

/// Antes de jugar: ¿falta o está incompleto algún archivo? Solo mira tamaños (es rápido); las huellas
/// se revisan al instalar o reparar.
pub fn files_ready(l: &Layout, v: &VersionJson, p: &launcher_core::platform::Platform) -> bool {
    let idx = std::fs::read(l.asset_index(&v.asset_index.id)).ok().and_then(|b| serde_json::from_slice::<AssetIndex>(&b).ok());
    let Some(idx) = idx else { return false };
    let f = Features::none();
    let natives = plan::natives_to_extract(l, v, p, &f);
    // El jar del juego se mira con el classpath: en un loader es el de la versión de Mojang.
    let jar = l.version_jar(&v.id);
    let ok = |path: &Path, size: Option<u64>| std::fs::metadata(path).is_ok_and(|m| m.is_file() && size.is_none_or(|s| s == m.len()));
    plan::version_files(l, v, &idx, p, &f, "").iter().filter(|j| j.path != jar).all(|j| ok(&j.path, j.size))
        && launcher_core::args::classpath(l, v, p, &f).iter().all(|c| ok(c, None))
        && (natives.is_empty() || l.natives_dir(&v.id).is_dir())
}

/// Antes de abrir una versión anterior a 1.6: sus recursos van dentro de la carpeta del juego.
pub fn prepare_game_dir(l: &Layout, v: &VersionJson, game_dir: &Path) -> Result<AssetMode, Error> {
    std::fs::create_dir_all(game_dir)?;
    let idx: AssetIndex = serde_json::from_slice(&std::fs::read(l.asset_index(&v.asset_index.id))?)?;
    let mode = idx.mode();
    if mode == AssetMode::MapToResources {
        copy_named_assets(l, &idx, &game_dir.join("resources"))?;
    }
    Ok(mode)
}
