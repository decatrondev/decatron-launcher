//! Importar (L6): un modpack de Modrinth (`.mrpack`, desde un archivo o desde Explorar) o una instancia
//! de MultiMC o Prism (carpeta o zip). Las reglas (qué formato es, qué rutas y servidores se aceptan, qué
//! ajustes se traen) están en `launcher_core::import`; aquí se lee el disco, se baja y se copia.
//!
//! Lo importado se arma en una carpeta temporal de `launcher-instances` (`stage`/`commit`): si algo falla
//! o se cancela, no queda una instancia a medias. La instancia original de MultiMC/Prism nunca se toca.

pub mod update;

use launcher_core::import::{
    chosen_files, detect, loader_matches, mmc_game_dir, override_target, pack_file, parse_instance_cfg, pick_pack_version, plan_mmc, plan_mrpack,
    safe_rel_path, Kind, MmcPack, MmcPlan, MrpackIndex, PackPlan, INDEX_MAX_BYTES, PACK_HOSTS,
};
use launcher_core::layout::Layout;
use launcher_core::loader::{LoaderKind, LoaderRef};
use launcher_core::modrinth::MrVersion;
use launcher_core::plan::FileJob;
use launcher_meta::download::{fetch_all, Progress};
use launcher_meta::install::ensure_space;
use launcher_meta::{Ctx, Error, Options, Phase, Reporter};
use launcher_mods::Modrinth;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

/// Tamaño máximo de `instance.cfg` y `mmc-pack.json` (los reales pesan unos pocos KB).
const SMALL_FILE_MAX: u64 = 1024 * 1024;

/// De dónde se copia la carpeta del juego de una instancia de MultiMC/Prism.
#[derive(Clone, Debug)]
pub enum MmcFrom {
    Dir(PathBuf),
    /// Zip y el prefijo de la carpeta del juego dentro de él («Mi serie/.minecraft/»).
    Zip { path: PathBuf, prefix: String },
}

#[derive(Clone, Debug)]
pub enum Source {
    Mrpack { path: PathBuf, plan: PackPlan },
    Mmc { from: MmcFrom, plan: MmcPlan },
}

/// Lo que se sabe de un archivo o carpeta antes de importarlo.
#[derive(Clone, Debug)]
pub struct Inspected {
    pub source: Source,
    /// Archivos y bytes que se copian del zip o de la carpeta (los ajustes del pack o la carpeta del juego).
    pub copy_files: u64,
    pub copy_bytes: u64,
    /// Entradas del zip con rutas inseguras: no se copian.
    pub skipped: u64,
}

impl Inspected {
    pub fn name(&self) -> &str {
        match &self.source {
            Source::Mrpack { plan, .. } => &plan.name,
            Source::Mmc { plan, .. } => &plan.name,
        }
    }

    pub fn minecraft(&self) -> &str {
        match &self.source {
            Source::Mrpack { plan, .. } => &plan.minecraft,
            Source::Mmc { plan, .. } => &plan.minecraft,
        }
    }

    /// El loader como lo escribe el archivo (en Forge, sin la versión de Minecraft adelante).
    pub fn loader_raw(&self) -> Option<&(LoaderKind, String)> {
        match &self.source {
            Source::Mrpack { plan, .. } => plan.loader.as_ref(),
            Source::Mmc { plan, .. } => plan.loader.as_ref(),
        }
    }
}

fn import_err(code: &'static str) -> Error {
    Error::Import(code)
}

fn read_small(r: impl Read, max: u64) -> Result<Vec<u8>, Error> {
    let mut buf = vec![];
    r.take(max + 1).read_to_end(&mut buf)?;
    if buf.len() as u64 > max {
        return Err(import_err("pack_format"));
    }
    Ok(buf)
}

fn is_symlink_entry<R: Read>(f: &zip::read::ZipFile<'_, R>) -> bool {
    f.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000)
}

/// Mira qué es `path` (zip o carpeta) y arma el plan. No baja nada ni escribe en disco.
/// Es lento con carpetas grandes (cuenta sus archivos): llamarlo fuera del hilo de la interfaz.
pub fn inspect(path: &Path) -> Result<Inspected, Error> {
    if path.is_dir() {
        return inspect_dir(path);
    }
    let file = File::open(path)?;
    let mut zip = zip::ZipArchive::new(file).map_err(|_| import_err("import_unknown"))?;
    let names: Vec<String> = zip.file_names().map(str::to_string).collect();
    let (kind, root) = detect(names.iter().map(String::as_str));
    match kind {
        Kind::Mrpack => {
            let entry = zip.by_name("modrinth.index.json").map_err(|_| import_err("pack_format"))?;
            let idx: MrpackIndex = serde_json::from_slice(&read_small(entry, INDEX_MAX_BYTES)?).map_err(|_| import_err("pack_format"))?;
            let plan = plan_mrpack(&idx).map_err(|e| import_err(e.code()))?;
            let (mut files, mut bytes, mut skipped) = (0, 0, 0);
            for i in 0..zip.len() {
                let f = zip.by_index_raw(i).map_err(|_| import_err("pack_format"))?;
                if f.is_dir() || ["overrides/", "client-overrides/"].iter().all(|p| !f.name().starts_with(p)) {
                    continue;
                }
                if override_target(f.name()).is_some() && !is_symlink_entry(&f) {
                    files += 1;
                    bytes += f.size();
                } else {
                    skipped += 1;
                }
            }
            Ok(Inspected { source: Source::Mrpack { path: path.to_path_buf(), plan }, copy_files: files, copy_bytes: bytes, skipped })
        }
        Kind::Mmc => {
            let cfg = {
                let e = zip.by_name(&format!("{root}instance.cfg")).map_err(|_| import_err("mmc_format"))?;
                parse_instance_cfg(&String::from_utf8_lossy(&read_small(e, SMALL_FILE_MAX)?))
            };
            let pack: MmcPack = {
                let e = zip.by_name(&format!("{root}mmc-pack.json")).map_err(|_| import_err("mmc_format"))?;
                serde_json::from_slice(&read_small(e, SMALL_FILE_MAX)?).map_err(|_| import_err("mmc_format"))?
            };
            let fallback = root.trim_end_matches('/').rsplit('/').next().filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| stem(path));
            let plan = plan_mmc(&cfg, &pack, &fallback).map_err(|e| import_err(e.code()))?;
            let has = |d: &str| names.iter().any(|n| n.starts_with(&format!("{root}{d}/")));
            let prefix = format!("{root}{}/", mmc_game_dir(has(".minecraft"), has("minecraft")));
            let (mut files, mut bytes, mut skipped) = (0, 0, 0);
            for i in 0..zip.len() {
                let f = zip.by_index_raw(i).map_err(|_| import_err("mmc_format"))?;
                let Some(rest) = f.name().strip_prefix(&prefix) else { continue };
                if f.is_dir() || rest.is_empty() {
                    continue;
                }
                if safe_rel_path(rest) && !is_symlink_entry(&f) {
                    files += 1;
                    bytes += f.size();
                } else {
                    skipped += 1;
                }
            }
            Ok(Inspected { source: Source::Mmc { from: MmcFrom::Zip { path: path.to_path_buf(), prefix }, plan }, copy_files: files, copy_bytes: bytes, skipped })
        }
        Kind::CurseForge => Err(import_err("curseforge_needs_key")),
        Kind::Unknown => Err(import_err("import_unknown")),
    }
}

fn stem(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

fn inspect_dir(dir: &Path) -> Result<Inspected, Error> {
    let cfg_path = dir.join("instance.cfg");
    if !cfg_path.is_file() {
        return Err(import_err("import_unknown"));
    }
    let cfg = parse_instance_cfg(&String::from_utf8_lossy(&read_small(File::open(cfg_path)?, SMALL_FILE_MAX)?));
    let pack_path = dir.join("mmc-pack.json");
    if !pack_path.is_file() {
        return Err(import_err("mmc_format"));
    }
    let pack: MmcPack = serde_json::from_slice(&read_small(File::open(pack_path)?, SMALL_FILE_MAX)?).map_err(|_| import_err("mmc_format"))?;
    let plan = plan_mmc(&cfg, &pack, &stem(dir)).map_err(|e| import_err(e.code()))?;
    let game = dir.join(mmc_game_dir(dir.join(".minecraft").is_dir(), dir.join("minecraft").is_dir()));
    let (files, bytes) = count_dir(&game);
    Ok(Inspected { source: Source::Mmc { from: MmcFrom::Dir(game), plan }, copy_files: files, copy_bytes: bytes, skipped: 0 })
}

/// Archivos y bytes de una carpeta, sin seguir enlaces.
fn count_dir(dir: &Path) -> (u64, u64) {
    let Ok(rd) = std::fs::read_dir(dir) else { return (0, 0) };
    let mut out = (0, 0);
    for e in rd.filter_map(|e| e.ok()) {
        let Ok(t) = e.file_type() else { continue };
        if t.is_dir() {
            let (f, b) = count_dir(&e.path());
            out = (out.0 + f, out.1 + b);
        } else if t.is_file() {
            out = (out.0 + 1, out.1 + e.metadata().map_or(0, |m| m.len()));
        }
    }
    out
}

/// La versión del loader en nuestra lista que corresponde a la que escribió el pack o MultiMC/Prism
/// (en Forge la nuestra lleva la de Minecraft adelante). Sin conexión se usa la lista guardada.
pub async fn resolve_loader(ctx: &Ctx, ep: &launcher_loaders::Endpoints, mc: &str, raw: &(LoaderKind, String)) -> Result<LoaderRef, Error> {
    let (kind, wanted) = raw;
    let list = launcher_loaders::versions(ctx, ep, *kind, mc).await?;
    list.versions
        .iter()
        .find(|v| loader_matches(&v.id, &v.name, wanted))
        .map(|v| LoaderRef { kind: *kind, version: v.id.clone() })
        .ok_or(import_err("loader_version_missing"))
}

/// Opciones de una importación.
pub struct Run<'a> {
    pub client: &'a reqwest::Client,
    /// Rutas de los archivos opcionales del pack que eligió la persona.
    pub optional: &'a [String],
    /// Solo en pruebas: reemplaza `https://<servidor permitido>` por un servidor falso local. La regla de
    /// qué servidores se aceptan se revisa antes, con la dirección original.
    pub file_base: Option<&'a str>,
}

fn rewrite(url: &str, base: Option<&str>) -> String {
    let Some(base) = base else { return url.to_string() };
    PACK_HOSTS
        .iter()
        .find_map(|h| url.strip_prefix(&format!("https://{h}")).map(|rest| format!("{}{rest}", base.trim_end_matches('/'))))
        .unwrap_or_else(|| url.to_string())
}

/// Baja y copia todo a `game_dir` (la carpeta del juego de la instancia que se está armando).
pub async fn run(src: &Inspected, game_dir: &Path, opts: Run<'_>, r: Arc<dyn Reporter>, cancel: &CancellationToken) -> Result<(), Error> {
    match &src.source {
        Source::Mrpack { path, plan } => {
            let files = chosen_files(plan, opts.optional);
            ensure_space(game_dir, files.iter().map(|f| f.size).sum::<u64>() + src.copy_bytes).await?;
            r.phase(Phase::Files);
            let jobs: Vec<FileJob> = files
                .iter()
                .map(|f| FileJob { url: rewrite(&f.url, opts.file_base), path: game_dir.join(&f.path), sha1: Some(f.sha1.clone()), size: Some(f.size).filter(|s| *s > 0), executable: false })
                .collect();
            let rr = r.clone();
            fetch_all(opts.client, jobs, &Options::default(), cancel, &move |p| rr.progress(p)).await?;
            r.phase(Phase::Finishing);
            let (path, dir, c) = (path.clone(), game_dir.to_path_buf(), cancel.clone());
            let total = (src.copy_files, src.copy_bytes);
            blocking(move || extract_overrides(&path, &dir, total, r.as_ref(), &c)).await
        }
        Source::Mmc { from, .. } => {
            ensure_space(game_dir, src.copy_bytes).await?;
            r.phase(Phase::Files);
            let (from, dir, c) = (from.clone(), game_dir.to_path_buf(), cancel.clone());
            let total = (src.copy_files, src.copy_bytes);
            blocking(move || {
                let mut done = Counter::new(total);
                match &from {
                    MmcFrom::Dir(src) => copy_dir(src, &dir, &mut done, r.as_ref(), &c),
                    MmcFrom::Zip { path, prefix } => {
                        let p = prefix.clone();
                        extract(path, &dir, |name| name.strip_prefix(&p).filter(|s| !s.is_empty() && safe_rel_path(s)).map(str::to_string), &mut done, r.as_ref(), &c)
                    }
                }
            })
            .await
        }
    }
}

async fn blocking(f: impl FnOnce() -> Result<(), Error> + Send + 'static) -> Result<(), Error> {
    tokio::task::spawn_blocking(f).await.map_err(|e| Error::BadData(e.to_string()))?
}

struct Counter {
    p: Progress,
}

impl Counter {
    fn new((files, bytes): (u64, u64)) -> Self {
        Counter { p: Progress { done_files: 0, total_files: files as usize, done_bytes: 0, total_bytes: bytes } }
    }

    fn add(&mut self, bytes: u64, r: &dyn Reporter) {
        self.p.done_files += 1;
        self.p.done_bytes += bytes;
        r.progress(self.p);
    }
}

fn extract_overrides(path: &Path, dir: &Path, total: (u64, u64), r: &dyn Reporter, cancel: &CancellationToken) -> Result<(), Error> {
    let mut done = Counter::new(total);
    r.progress(done.p);
    // Primero `overrides/` y después `client-overrides/`, que pisa lo anterior.
    for layer in 0..2 {
        extract(path, dir, |name| override_target(name).filter(|(l, _)| *l == layer).map(|(_, rest)| rest.to_string()), &mut done, r, cancel)?;
    }
    Ok(())
}

/// Copia las entradas del zip que `target` acepte (le da la ruta dentro de `dir`). Sin carpetas ni
/// enlaces, y como mucho el tamaño que declara cada entrada.
fn extract(path: &Path, dir: &Path, target: impl Fn(&str) -> Option<String>, done: &mut Counter, r: &dyn Reporter, cancel: &CancellationToken) -> Result<(), Error> {
    let mut zip = zip::ZipArchive::new(File::open(path)?).map_err(|_| import_err("pack_format"))?;
    for i in 0..zip.len() {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let mut f = zip.by_index(i).map_err(|_| import_err("pack_format"))?;
        if f.is_dir() || is_symlink_entry(&f) {
            continue;
        }
        let Some(rel) = target(f.name()) else { continue };
        let dest = dir.join(&rel);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let size = f.size();
        let mut out = File::create(&dest)?;
        let n = std::io::copy(&mut (&mut f).take(size), &mut out)?;
        out.flush()?;
        done.add(n, r);
    }
    Ok(())
}

/// Copia una carpeta sin seguir enlaces (no se copia nada de fuera de ella).
fn copy_dir(from: &Path, to: &Path, done: &mut Counter, r: &dyn Reporter, cancel: &CancellationToken) -> Result<(), Error> {
    std::fs::create_dir_all(to)?;
    let Ok(rd) = std::fs::read_dir(from) else { return Ok(()) };
    for e in rd {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let e = e?;
        let t = e.file_type()?;
        let dest = to.join(e.file_name());
        if t.is_dir() {
            copy_dir(&e.path(), &dest, done, r, cancel)?;
        } else if t.is_file() {
            let n = std::fs::copy(e.path(), &dest)?;
            done.add(n, r);
        }
    }
    Ok(())
}

/// Carpeta donde se guardan los `.mrpack` bajados de Explorar hasta importarlos.
pub fn imports_dir(l: &Layout) -> PathBuf {
    l.root().join("imports")
}

/// El `.mrpack` con que se armó una instancia, cuando no se puede volver a bajar de Modrinth: con él se compara al actualizar.
pub fn kept_pack(instance_dir: &Path, version_id: &str) -> PathBuf {
    instance_dir.join(format!("pack-{version_id}.mrpack"))
}

/// Borra los `.mrpack` bajados (al abrir la app o después de importar uno).
pub fn clean_imports(l: &Layout) {
    let _ = std::fs::remove_dir_all(imports_dir(l));
}

/// Baja el `.mrpack` de un modpack de Modrinth (la versión pedida o la mejor) a `imports/`, con huella.
pub async fn fetch_pack(m: &Modrinth, l: &Layout, project: &str, version_id: Option<&str>, cancel: &CancellationToken) -> Result<(PathBuf, MrVersion), Error> {
    let versions = m.all_versions(project, cancel).await?;
    let v = match version_id {
        Some(id) => versions.iter().find(|v| v.id == id),
        None => pick_pack_version(&versions),
    }
    .ok_or(Error::ModUnavailable)?;
    let f = pack_file(v).ok_or(Error::ModUnavailable)?;
    let id = launcher_mods::url_part(&v.id)?;
    let path = imports_dir(l).join(format!("{id}.mrpack"));
    let job = FileJob { url: m.download_url(&f.url), path: path.clone(), sha1: Some(f.hashes.sha1.clone()), size: Some(f.size).filter(|s| *s > 0), executable: false };
    ensure_space(l.root(), f.size).await?;
    fetch_all(&m.client, vec![job], &Options::default(), cancel, &|_| {}).await?;
    Ok((path, v.clone()))
}

/// ¿Qué versión de qué modpack de Modrinth es este archivo? Por su huella, así que da igual su nombre.
/// `None` si no está en Modrinth o no se pudo preguntar: es una ayuda, no hace falta para importar.
pub async fn recognize(m: &Modrinth, path: &Path, cancel: &CancellationToken) -> Option<MrVersion> {
    let sha1 = launcher_meta::download::file_sha1(path).await?;
    let v = m.by_hashes(std::slice::from_ref(&sha1), cancel).await.ok()?.remove(&sha1)?;
    pack_file(&v).is_some_and(|f| f.hashes.sha1.eq_ignore_ascii_case(&sha1)).then_some(v)
}
