//! Forge y NeoForge: se baja su instalador oficial y se hace lo mismo que hace él al elegir «cliente»,
//! sin abrir su ventana: bajar sus bibliotecas, sacar las que trae adentro y ejecutar sus pasos
//! («procesadores») con Java. Cada archivo que deja un paso se comprueba con la huella que publica.

use crate::{get, hashes, Endpoints};
use launcher_core::assets::safe_name;
use launcher_core::forge::{self as rules, bundled_entry, InstallProfile, PlannedProcessor, ProcessorEnv};
use launcher_core::library::{self, maven_path};
use launcher_core::loader::{neoforge_source, LoaderKind, LoaderRef, PartialVersion};
use launcher_core::model::{Artifact, Library, LibraryDownloads};
use launcher_core::plan::FileJob;
use launcher_core::rules::Features;
use launcher_meta::download::{fetch_all, file_sha1, missing_bytes};
use launcher_meta::install::ensure_space;
use launcher_meta::{Ctx, Error, Phase, Reporter};
use std::future::Future;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

/// Un paso que tarde más que esto se da por colgado.
const STEP_TIMEOUT: Duration = Duration::from_secs(15 * 60);

/// Dirección del instalador oficial.
pub fn installer_url(ep: &Endpoints, loader: &LoaderRef, mc: &str) -> Option<String> {
    let v = &loader.version;
    match loader.kind {
        LoaderKind::Forge => Some(format!("{}/net/minecraftforge/forge/{v}/forge-{v}-installer.jar", ep.forge_maven.trim_end_matches('/'))),
        LoaderKind::NeoForge => {
            let (artifact, _) = neoforge_source(mc)?;
            Some(format!("{}/net/neoforged/{artifact}/{v}/{artifact}-{v}-installer.jar", ep.neoforge_maven.trim_end_matches('/')))
        }
        _ => None,
    }
}

fn zip_err(e: zip::result::ZipError) -> Error {
    Error::BadData(format!("instalador: {e}"))
}

fn read_entry(installer: &Path, name: &str) -> Result<Option<Vec<u8>>, Error> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(installer)?).map_err(zip_err)?;
    let mut entry = match zip.by_name(name) {
        Ok(e) => e,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(e) => return Err(zip_err(e)),
    };
    let mut buf = Vec::new();
    entry.read_to_end(&mut buf)?;
    Ok(Some(buf))
}

/// Saca archivos del instalador. Devuelve los que no estaban adentro.
fn extract(installer: &Path, items: &[(String, PathBuf)]) -> Result<Vec<String>, Error> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(installer)?).map_err(zip_err)?;
    let mut missing = Vec::new();
    for (name, dest) in items {
        let mut entry = match zip.by_name(name) {
            Ok(e) => e,
            Err(zip::result::ZipError::FileNotFound) => {
                missing.push(name.clone());
                continue;
            }
            Err(e) => return Err(zip_err(e)),
        };
        if let Some(dir) = dest.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = dest.with_extension("part");
        let mut f = std::fs::File::create(&tmp)?;
        std::io::copy(&mut entry, &mut f)?;
        drop(f);
        std::fs::rename(&tmp, dest)?;
    }
    Ok(missing)
}

/// Clase principal de un `.jar` (la línea `Main-Class` de su manifiesto).
pub fn main_class(manifest: &str) -> Option<String> {
    manifest.lines().find_map(|l| l.strip_prefix("Main-Class:")).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

async fn sha_ok(path: &Path, want: Option<&str>) -> bool {
    match want {
        Some(w) => file_sha1(path).await.is_some_and(|g| g.eq_ignore_ascii_case(w)),
        None => tokio::fs::metadata(path).await.is_ok_and(|m| m.is_file()),
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn install<J, F>(
    ctx: &Ctx,
    ep: &Endpoints,
    mc: &str,
    loader: &LoaderRef,
    id: &str,
    work: &Path,
    java: J,
    r: &dyn Reporter,
    cancel: &CancellationToken,
) -> Result<PartialVersion, Error>
where
    J: FnOnce() -> F,
    F: Future<Output = Option<PathBuf>>,
{
    let l = &ctx.layout;
    let url = installer_url(ep, loader, mc).ok_or(Error::LoaderUnavailable)?;
    tokio::fs::create_dir_all(work).await?;

    // 1. El instalador, comprobado con la huella que publica su repositorio.
    let want = get(&ctx.client, &format!("{url}.sha1"), cancel).await?.as_deref().and_then(hashes::parse_sha1);
    let bytes = get(&ctx.client, &url, cancel).await?.ok_or(Error::LoaderUnavailable)?;
    let installer = work.join("installer.jar");
    tokio::fs::write(&installer, &bytes).await?;
    if !sha_ok(&installer, want.as_deref()).await {
        return Err(Error::Hash(url));
    }

    // 2. Qué trae.
    let inst = installer.clone();
    let profile_bytes = tokio::task::spawn_blocking(move || read_entry(&inst, "install_profile.json"))
        .await
        .map_err(|e| Error::BadData(e.to_string()))??
        .ok_or_else(|| Error::BadData("el instalador no trae install_profile.json".into()))?;
    let profile: InstallProfile = serde_json::from_slice(&profile_bytes)?;
    if profile.minecraft() != Some(mc) {
        return Err(Error::BadData(format!("el instalador no es para {mc}")));
    }

    if profile.is_legacy() {
        return legacy(ctx, &profile, &installer, id, r, cancel).await;
    }

    let entry = profile.version_entry().ok_or_else(|| Error::BadData("el instalador no dice dónde está su versión".into()))?;
    let inst = installer.clone();
    let child_bytes = tokio::task::spawn_blocking(move || read_entry(&inst, &entry))
        .await
        .map_err(|e| Error::BadData(e.to_string()))??
        .ok_or_else(|| Error::BadData("el instalador no trae su archivo de versión".into()))?;
    let mut child: PartialVersion = serde_json::from_slice(&child_bytes)?;
    child.id = id.to_string();
    let mut tools = profile.libraries.clone();
    hashes::fill(&ctx.client, &mut child.libraries, cancel).await?;
    hashes::fill(&ctx.client, &mut tools, cancel).await?;

    // 3. Las bibliotecas que vienen dentro del instalador (sin dirección de descarga).
    let all: Vec<Library> = child.libraries.iter().chain(tools.iter()).cloned().collect();
    let bundled: Vec<(String, PathBuf)> = library::resolve(&all, &ctx.platform, &Features::none())
        .into_iter()
        .filter(|lib| lib.url.is_empty() && safe_name(&lib.path))
        .map(|lib| (bundled_entry(&lib.path), l.library(&lib.path)))
        .collect();
    let inst = installer.clone();
    tokio::task::spawn_blocking(move || extract(&inst, &bundled)).await.map_err(|e| Error::BadData(e.to_string()))??;

    // 4. Las demás, de sus repositorios.
    let mut jobs: Vec<FileJob> = hashes::jobs(l, &child.libraries, &ctx.platform);
    for j in hashes::jobs(l, &tools, &ctx.platform) {
        if !jobs.iter().any(|x| x.path == j.path) {
            jobs.push(j);
        }
    }
    ensure_space(l.root(), missing_bytes(&jobs).await).await?;
    r.phase(Phase::Files);
    fetch_all(&ctx.client, jobs, &ctx.options, cancel, &|p| r.progress(p)).await?;

    // 5. Los pasos del instalador.
    if !profile.processors.is_empty() {
        r.phase(Phase::Processing);
        let java = java().await.ok_or(Error::JavaNeeded)?;
        let env = ProcessorEnv { layout: l, minecraft: mc, installer: installer.clone(), work_dir: work.join("data") };
        let plan = rules::plan(&profile, &env).map_err(|rules::ForgeError::Unsupported(e)| Error::BadData(e))?;
        let inst = installer.clone();
        let items = plan.extract.clone();
        let missing = tokio::task::spawn_blocking(move || extract(&inst, &items)).await.map_err(|e| Error::BadData(e.to_string()))??;
        if let Some(m) = missing.first() {
            return Err(Error::BadData(format!("el instalador no trae {m}")));
        }
        let log = crate::log_path(l, id);
        if let Some(dir) = log.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&log, format!("{id}\n"))?;
        for (i, step) in plan.steps.iter().enumerate() {
            run_step(&java, step, ctx.platform.classpath_separator(), work, &log, i + 1, cancel).await?;
        }
    }

    // 6. Todo lo que pide el juego tiene que estar (lo que dejan los pasos no se puede bajar).
    for lib in library::resolve(&child.libraries, &ctx.platform, &Features::none()) {
        if lib.url.is_empty() && !sha_ok(&l.library(&lib.path), lib.sha1.as_deref()).await {
            return Err(Error::Processor(format!("falta {}", lib.path)));
        }
    }
    Ok(child)
}

/// Formato viejo (Forge 1.7.10 a 1.12.2 de antes de 2018): la versión va en el perfil y Forge es un
/// `.jar` dentro del instalador. Se saca y se anota su huella para poder revisarlo después.
async fn legacy(
    ctx: &Ctx,
    profile: &InstallProfile,
    installer: &Path,
    id: &str,
    r: &dyn Reporter,
    cancel: &CancellationToken,
) -> Result<PartialVersion, Error> {
    let l = &ctx.layout;
    let inst_info = profile.install.as_ref().expect("formato viejo");
    let mut child = profile.version_info.clone().expect("formato viejo");
    child.id = id.to_string();
    let rel = maven_path(&inst_info.path).filter(|p| safe_name(p)).ok_or_else(|| Error::BadData("ruta de Forge".into()))?;
    if !safe_name(&inst_info.file_path) {
        return Err(Error::BadData("ruta de Forge".into()));
    }
    let dest = l.library(&rel);
    let (inst, item) = (installer.to_path_buf(), vec![(inst_info.file_path.clone(), dest.clone())]);
    let missing = tokio::task::spawn_blocking(move || extract(&inst, &item)).await.map_err(|e| Error::BadData(e.to_string()))??;
    if !missing.is_empty() {
        return Err(Error::BadData("el instalador no trae Forge".into()));
    }
    let sha = file_sha1(&dest).await;
    let size = tokio::fs::metadata(&dest).await.ok().map(|m| m.len());
    for lib in child.libraries.iter_mut().filter(|lib| lib.name == inst_info.path) {
        lib.url = None;
        lib.downloads = Some(LibraryDownloads {
            artifact: Some(Artifact { path: Some(rel.clone()), sha1: sha.clone(), size, url: String::new() }),
            classifiers: None,
        });
    }
    hashes::fill(&ctx.client, &mut child.libraries, cancel).await?;
    let jobs = hashes::jobs(l, &child.libraries, &ctx.platform);
    ensure_space(l.root(), missing_bytes(&jobs).await).await?;
    r.phase(Phase::Files);
    fetch_all(&ctx.client, jobs, &ctx.options, cancel, &|p| r.progress(p)).await?;
    Ok(child)
}

async fn run_step(
    java: &Path,
    step: &PlannedProcessor,
    sep: &str,
    work: &Path,
    log: &Path,
    n: usize,
    cancel: &CancellationToken,
) -> Result<(), Error> {
    // Si lo que deja el paso ya está bien (una reparación), no se repite.
    if !step.outputs.is_empty() {
        let mut all = true;
        for (f, sha) in &step.outputs {
            all &= sha_ok(f, Some(sha)).await;
        }
        if all {
            return Ok(());
        }
    }
    let jar = step.jar.clone();
    let main = tokio::task::spawn_blocking(move || -> Result<Option<String>, Error> {
        let bytes = read_entry(&jar, "META-INF/MANIFEST.MF")?;
        Ok(bytes.and_then(|b| main_class(&String::from_utf8_lossy(&b))))
    })
    .await
    .map_err(|e| Error::BadData(e.to_string()))??
    .ok_or_else(|| Error::Processor(format!("el paso {n} no dice qué ejecutar")))?;

    let cp: Vec<String> = std::iter::once(&step.jar).chain(step.classpath.iter()).map(|p| p.to_string_lossy().into_owned()).collect();
    let mut cmd = tokio::process::Command::new(java);
    cmd.arg("-cp").arg(cp.join(sep)).arg(&main).args(&step.args).current_dir(work).kill_on_drop(true);
    #[cfg(windows)]
    {
        // Sin abrir una ventana de consola.
        cmd.creation_flags(0x0800_0000);
    }
    let out = tokio::select! {
        _ = cancel.cancelled() => return Err(Error::Cancelled),
        r = tokio::time::timeout(STEP_TIMEOUT, cmd.output()) => match r {
            Err(_) => return Err(Error::Processor(format!("el paso {n} tardó demasiado"))),
            Ok(o) => o?,
        },
    };
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(log) {
        let _ = writeln!(f, "== paso {n}: {main} {}\n{}{}", step.args.join(" "), String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    }
    if !out.status.success() {
        return Err(Error::Processor(format!("el paso {n} ({main}) terminó con {}", out.status)));
    }
    for (f, sha) in &step.outputs {
        if !sha_ok(f, Some(sha)).await {
            return Err(Error::Hash(format!("{} (paso {n})", f.display())));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_main_class() {
        let m = "Manifest-Version: 1.0\r\nMain-Class: net.minecraftforge.installertools.ConsoleTool\r\nX: y\r\n";
        assert_eq!(main_class(m).as_deref(), Some("net.minecraftforge.installertools.ConsoleTool"));
        assert_eq!(main_class("Manifest-Version: 1.0\n"), None);
    }

    #[test]
    fn installer_urls() {
        let ep = Endpoints::default();
        let r = |kind, v: &str| LoaderRef { kind, version: v.into() };
        assert_eq!(
            installer_url(&ep, &r(LoaderKind::Forge, "1.21.4-54.1.22"), "1.21.4").unwrap(),
            "https://maven.minecraftforge.net/net/minecraftforge/forge/1.21.4-54.1.22/forge-1.21.4-54.1.22-installer.jar"
        );
        assert_eq!(
            installer_url(&ep, &r(LoaderKind::NeoForge, "26.3.0.119"), "26.3").unwrap(),
            "https://maven.neoforged.net/releases/net/neoforged/neoforge/26.3.0.119/neoforge-26.3.0.119-installer.jar"
        );
        assert_eq!(
            installer_url(&ep, &r(LoaderKind::NeoForge, "1.20.1-47.1.106"), "1.20.1").unwrap(),
            "https://maven.neoforged.net/releases/net/neoforged/forge/1.20.1-47.1.106/forge-1.20.1-47.1.106-installer.jar"
        );
    }
}
