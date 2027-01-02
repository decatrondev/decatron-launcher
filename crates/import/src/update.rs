//! Actualizar un modpack de Modrinth (L12). Las reglas (qué cambia y qué se queda) están en
//! `launcher_core::packup`; aquí se bajan las dos versiones del pack, se mira el disco y se hace el cambio.
//!
//! Todo se baja y se comprueba en una carpeta aparte (`instances/.actualizando-<carpeta>/`). Recién entonces
//! se cambian los archivos, y lo que sale de su lugar se guarda ahí hasta el final: si algo falla (o la app se
//! cierra a la fuerza), un diario (`journal.json`) dice cómo dejar la instancia como estaba.

use crate::{blocking, count_dir, extract, fetch_pack, inspect, is_symlink_entry, rewrite, Counter, Inspected, Source};
use launcher_core::import::{override_target, Blocked, PackPlan};
use launcher_core::instance::PackOrigin;
use launcher_core::layout::Layout;
use launcher_core::loader::LoaderRef;
use launcher_core::modrinth::{fits, Content};
use launcher_core::packup::{self as rules, content_of, diff, key, Changes, Disk, DiskItem, Items, Line, Override, Src, SAVED_DIR};
use launcher_core::plan::FileJob;
use launcher_instances::{self as inst, Instance};
use launcher_meta::download::{fetch_all, file_sha1, hex};
use launcher_meta::install::ensure_space;
use launcher_meta::{Error, Options, Phase, Reporter};
use launcher_mods::{active, index, Modrinth, Target};
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

const WORK_PREFIX: &str = ".actualizando-";
const JOURNAL: &str = "journal.json";

/// La actualización lista para mostrarse o hacerse.
pub struct Prepared {
    folder: String,
    origin: PackOrigin,
    /// El `.mrpack` nuevo y lo que trae.
    pub source: Inspected,
    pack: PathBuf,
    old_pack: PathBuf,
    pub changes: Changes,
    /// Nombre de cada proyecto que sale en el resumen.
    titles: HashMap<String, String>,
    /// Mods de la persona que quizás no sirvan con la versión nueva.
    pub unfit: Vec<String>,
    /// Lo que ocupa la instancia entera (por si se quiere una copia).
    pub instance_bytes: u64,
}

impl Prepared {
    pub fn plan(&self) -> &PackPlan {
        match &self.source.source {
            Source::Mrpack { plan, .. } => plan,
            Source::Mmc { .. } => unreachable!("se revisa al preparar"),
        }
    }

    /// Borra los `.mrpack` bajados, que ya no hacen falta.
    pub fn clean(&self) {
        for f in [&self.pack, &self.old_pack] {
            let _ = std::fs::remove_file(f);
        }
    }

    /// Lo que hay que bajar de internet.
    pub fn download_bytes(&self) -> u64 {
        self.changes.put.iter().filter(|p| matches!(p.item.src, Src::Url(_))).map(|p| p.item.size).sum()
    }

    pub fn title(&self, l: &Line) -> Option<&str> {
        l.project.as_ref().and_then(|p| self.titles.get(p)).map(String::as_str)
    }
}

fn origin_ids(i: &Instance) -> Option<(&PackOrigin, &str, &str)> {
    let p = i.config.pack.as_ref()?;
    Some((p, p.project_id.as_deref()?, p.version_id.as_deref()?))
}

fn inspect_pack(path: &Path) -> Result<(Inspected, Vec<Override>), Error> {
    let src = inspect(path)?;
    if !matches!(src.source, Source::Mrpack { .. }) {
        return Err(Error::Import("pack_format"));
    }
    let bad = |_| Error::Import("pack_format");
    let mut zip = zip::ZipArchive::new(File::open(path)?).map_err(bad)?;
    let mut out = vec![];
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(bad)?;
        if f.is_dir() || is_symlink_entry(&f) {
            continue;
        }
        let entry = f.name().to_string();
        let Some((layer, rel)) = override_target(&entry) else { continue };
        let mut h = Sha1::new();
        let size = std::io::copy(&mut f, &mut h)?;
        out.push(Override { layer, path: rel.to_string(), sha1: hex(&h.finalize()), size, entry: entry.clone() });
    }
    Ok((src, out))
}

/// Lo que el archivo trae dentro y no viene de Modrinth, sino de quien hizo el modpack: los `.jar` (son programas), estén donde
/// estén, y los paquetes y shaders. Los ajustes no cuentan.
pub fn own_files(path: &Path) -> Result<Vec<Override>, Error> {
    Ok(inspect_pack(path)?.1.into_iter().filter(|o| content_of(&o.path).is_some() || o.path.to_ascii_lowercase().ends_with(".jar")).collect())
}

fn plan_of(src: &Inspected) -> &PackPlan {
    match &src.source {
        Source::Mrpack { plan, .. } => plan,
        Source::Mmc { .. } => unreachable!("se revisó en inspect_pack"),
    }
}

/// Lo que hay en la instancia: todo su contenido (mods, paquetes, shaders) y los ajustes que toca el pack.
async fn read_disk(m: &Modrinth, t: Target<'_>, packs: [&Items; 2], cancel: &CancellationToken) -> Result<(Disk, HashMap<String, index::Entry>), Error> {
    let (mut disk, mut entries) = (Disk::new(), HashMap::new());
    let game = t.layout.instance_game_dir(t.folder);
    for kind in Content::ALL {
        let t = t.with(kind);
        let rows = index::list(Some(m), t, cancel).await?;
        let known: HashMap<String, index::Entry> = index::read_index(t).mods.into_iter().map(|e| (e.file.clone(), e)).collect();
        for r in rows {
            let off = kind == Content::Mod && !r.enabled;
            let path = format!("{}/{}{}", kind.dir(), r.file, if off { launcher_core::modrinth::DISABLED_SUFFIX } else { "" });
            if content_of(&path).is_none() || !game.join(&path).is_file() {
                continue; // Una carpeta suelta: un pack no la trae así.
            }
            let e = known.get(&r.file).cloned().ok_or_else(|| Error::BadData("índice de mods".into()))?;
            // Sin saber de qué mod es cada archivo no se puede comparar bien.
            if !e.checked {
                return Err(Error::Network("Modrinth no reconoció los archivos".into()));
            }
            disk.insert(key(&path), DiskItem { path: path.clone(), off, sha1: e.sha1.to_ascii_lowercase(), project: e.version.as_ref().map(|v| v.project_id.clone()) });
            entries.insert(key(&path), e);
        }
    }
    for (k, i) in packs.into_iter().flatten().filter(|(_, i)| content_of(&i.path).is_none()) {
        if disk.contains_key(k) {
            continue;
        }
        let path = game.join(&i.path);
        if path.is_file() {
            let sha1 = file_sha1(&path).await.ok_or_else(|| std::io::Error::other(format!("no se pudo leer {}", i.path)))?;
            disk.insert(k.clone(), DiskItem { path: i.path.clone(), off: false, sha1, project: None });
        }
    }
    Ok((disk, entries))
}

/// Baja las dos versiones del pack, compara y arma el resumen. No cambia nada en la instancia.
pub async fn prepare(m: &Modrinth, l: &Layout, i: &Instance, to: &str, chosen: &[String], cancel: &CancellationToken) -> Result<Prepared, Error> {
    let (_, project, from) = origin_ids(i).ok_or(Error::Import("pack_not_updatable"))?;
    recover_one(l, &i.folder)?;
    let project = project.to_string();
    let gone = |e| if matches!(e, Error::ModUnavailable) { Error::Import("pack_version_gone") } else { e };
    let (old_path, _) = fetch_pack(m, l, &project, Some(from), cancel).await.map_err(gone)?;
    let (pack, version) = fetch_pack(m, l, &project, Some(to), cancel).await.map_err(gone)?;
    compare(m, l, i, (old_path, pack), &version.id, chosen, cancel).await
}

/// Lo mismo con los dos `.mrpack` ya en disco: (el instalado, el nuevo). `to`: el id de la versión nueva.
pub async fn compare(m: &Modrinth, l: &Layout, i: &Instance, (old_path, pack): (PathBuf, PathBuf), to: &str, chosen: &[String], cancel: &CancellationToken) -> Result<Prepared, Error> {
    let (origin, project, _) = origin_ids(i).ok_or(Error::Import("pack_not_updatable"))?;
    recover_one(l, &i.folder)?;
    let (new_path, old_pack) = (pack.clone(), old_path.clone());
    let ((old_src, old_over), (source, new_over)) = tokio::task::spawn_blocking(move || Ok::<_, Error>((inspect_pack(&old_path)?, inspect_pack(&new_path)?)))
        .await
        .map_err(|e| Error::BadData(e.to_string()))??;
    let (old_plan, plan) = (plan_of(&old_src), plan_of(&source));
    let (mut old, mut new) = (rules::items(old_plan, &old_over), rules::items(plan, &new_over));

    // De qué mod es lo que el pack no baja de Modrinth (lo que trae dentro o viene de otro sitio).
    let unknown: BTreeSet<String> = [&old, &new].into_iter().flat_map(|x| x.values()).filter(|i| i.project.is_none() && content_of(&i.path).is_some()).map(|i| i.sha1.clone()).collect();
    let found = m.by_hashes(&unknown.into_iter().collect::<Vec<_>>(), cancel).await?;
    for i in old.values_mut().chain(new.values_mut()).filter(|i| i.project.is_none()) {
        i.project = found.get(&i.sha1).map(|v| v.project_id.clone());
    }

    let t = Target { layout: l, folder: &i.folder, mc: &i.config.version, loader: i.config.loader.as_ref().map(|x| x.kind), kind: Content::Mod };
    let (mut disk, entries) = read_disk(m, t, [&old, &new], cancel).await?;
    // El mismo archivo es del mismo proyecto que en el pack (puede estar publicado en más de uno).
    let by_sha: HashMap<&str, &String> = new.values().chain(old.values()).filter_map(|i| Some((i.sha1.as_str(), i.project.as_ref()?))).collect();
    for d in disk.values_mut() {
        if let Some(p) = by_sha.get(d.sha1.as_str()) {
            d.project = Some((*p).clone());
        }
    }
    let blocked: HashSet<String> = plan.blocked.iter().filter(|(_, b)| *b != Blocked::BadPath).map(|(p, _)| key(p)).collect();
    let changes = diff(&old, &new, &blocked, &disk, chosen);

    let new_kind = plan.loader.as_ref().map(|(k, _)| *k);
    let moved = plan.minecraft != i.config.version || new_kind != t.loader;
    let tags = Content::Mod.tags(new_kind, &plan.minecraft);
    let unfit = changes
        .own
        .iter()
        .filter(|k| moved && content_of(k) == Some(Content::Mod))
        .filter_map(|k| entries.get(k))
        .filter(|e| e.version.as_ref().is_none_or(|v| !fits(v, &plan.minecraft, &tags)))
        .map(|e| e.project.as_ref().map_or_else(|| e.file.clone(), |p| p.title.clone()))
        .collect();

    // Los nombres son para mostrar: sin ellos se ve el del archivo.
    let ids: BTreeSet<String> = [&changes.updated, &changes.added, &changes.removed, &changes.left_out].into_iter().flatten().filter_map(|x| x.project.clone()).collect();
    let titles = m.projects(&ids.into_iter().collect::<Vec<_>>(), cancel).await.unwrap_or_default().into_iter().map(|p| (p.id, p.title)).collect();
    let dir = l.instance_dir(&i.folder);
    let instance_bytes = tokio::task::spawn_blocking(move || count_dir(&dir).1).await.unwrap_or(0);
    let origin = PackOrigin { source: origin.source.clone(), name: plan.name.clone(), version: Some(plan.version_id.clone()), project_id: Some(project.to_string()), version_id: Some(to.to_string()) };
    Ok(Prepared { folder: i.folder.clone(), origin, pack, old_pack, changes, titles, unfit, instance_bytes, source })
}

pub struct Apply<'a> {
    /// El loader que pide la versión nueva, ya buscado en su lista.
    pub loader: Option<LoaderRef>,
    /// Nombre de la copia completa que se hace antes (`None`: sin copia).
    pub backup: Option<&'a str>,
    pub now: u64,
}

/// Hace la actualización. Si falla o se cancela, la instancia queda como estaba.
pub async fn apply(m: &Modrinth, l: &Layout, p: &Prepared, opts: Apply<'_>, r: Arc<dyn Reporter>, cancel: &CancellationToken) -> Result<(), Error> {
    recover_one(l, &p.folder)?;
    let work = work_dir(l, &p.folder);
    std::fs::create_dir_all(work.join("new"))?;
    let mut copy = None;
    let result = steps(m, l, p, &opts, &work, &mut copy, r, cancel).await;
    if let Err(e) = result {
        // Primero lo importante: la instancia. La copia recién hecha ya no hace falta.
        let back = recover_one(l, &p.folder);
        if let (Some(c), Ok(())) = (&copy, &back) {
            let _ = std::fs::remove_dir_all(l.instance_dir(c));
        }
        back?;
        return Err(e);
    }
    let _ = std::fs::remove_dir_all(&work);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn steps(m: &Modrinth, l: &Layout, p: &Prepared, opts: &Apply<'_>, work: &Path, copy: &mut Option<String>, r: Arc<dyn Reporter>, cancel: &CancellationToken) -> Result<(), Error> {
    let new = work.join("new");
    let total: u64 = p.changes.put.iter().map(|x| x.item.size).sum();
    ensure_space(l.root(), total + if opts.backup.is_some() { p.instance_bytes } else { 0 }).await?;

    r.phase(Phase::Files);
    let mut jobs = vec![];
    let mut inside: HashMap<String, String> = HashMap::new();
    for x in &p.changes.put {
        match &x.item.src {
            Src::Url(u) => jobs.push(FileJob {
                url: rewrite(u, m.file_base.as_deref()),
                path: new.join(&x.path),
                sha1: Some(x.item.sha1.clone()),
                size: Some(x.item.size).filter(|s| *s > 0),
                executable: false,
            }),
            Src::Entry(e) => {
                inside.insert(e.clone(), x.path.clone());
            }
        }
    }
    let rr = r.clone();
    fetch_all(&m.client, jobs, &Options::default(), cancel, &move |x| rr.progress(x)).await?;

    r.phase(Phase::Finishing);
    let (pack, dir, c, rr) = (p.pack.clone(), new.clone(), cancel.clone(), r.clone());
    let count = (inside.len() as u64, 0);
    blocking(move || extract(&pack, &dir, |name| inside.get(name).cloned(), &mut Counter::new(count), rr.as_ref(), &c)).await?;

    if let Some(name) = opts.backup {
        let (l2, folder, name, now) = (l.clone(), p.folder.clone(), name.to_string(), opts.now);
        let made = tokio::task::spawn_blocking(move || inst::duplicate(&l2, &folder, &name, now)).await.map_err(|e| Error::BadData(e.to_string()))?;
        *copy = Some(made.map_err(inst_err)?.folder);
    }
    if cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }

    // De aquí en adelante no se cancela: o termina, o se vuelve atrás.
    let (l2, folder, changes, work2) = (l.clone(), p.folder.clone(), p.changes.clone(), work.to_path_buf());
    let (mc, loader, origin) = (p.plan().minecraft.clone(), opts.loader.clone(), p.origin.clone());
    blocking(move || {
        swap(&l2, &folder, &work2, &changes)?;
        inst::set_pack(&l2, &folder, &mc, loader, origin).map_err(inst_err)?;
        // Sin diario ya no hay vuelta atrás: quedó hecho.
        std::fs::remove_file(work2.join(JOURNAL))?;
        Ok(())
    })
    .await
}

fn inst_err(e: inst::Error) -> Error {
    match e {
        inst::Error::Io(e) => Error::Io(e),
        inst::Error::BadName => Error::Import("bad_name"),
        e => Error::BadData(e.to_string()),
    }
}

// ---------------------------------------------------------------------------------------------
// El cambio y la vuelta atrás
// ---------------------------------------------------------------------------------------------

/// Todo lo que se va a tocar, escrito antes de empezar.
#[derive(Serialize, Deserialize)]
struct Journal {
    /// Rutas que existían: lo que había queda en `old/`.
    moved: Vec<String>,
    /// Rutas que se ponen.
    created: Vec<String>,
    /// Carpeta con lo de la persona que cambió (relativa a la del juego).
    saved: Option<String>,
}

fn work_dir(l: &Layout, folder: &str) -> PathBuf {
    l.instances_dir().join(format!("{WORK_PREFIX}{folder}"))
}

fn move_to(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(d) = to.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::rename(from, to)
}

fn copy_to(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(d) = to.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::copy(from, to).map(|_| ())
}

fn exists(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok()
}

/// Nombre para la carpeta de lo guardado: la versión anterior del pack, sin repetir.
fn saved_name(game: &Path, version: Option<&str>) -> String {
    let base: String = version.unwrap_or("").chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '-' }).take(40).collect();
    let base = match base.trim_matches(['.', '-']) {
        "" => "pack",
        b => b,
    };
    std::iter::once(base.to_string()).chain((2..).map(|n| format!("{base}-{n}"))).map(|n| format!("{SAVED_DIR}/{n}")).find(|n| !exists(&game.join(n))).expect("siempre hay un número libre")
}

fn swap(l: &Layout, folder: &str, work: &Path, c: &Changes) -> Result<(), Error> {
    let (game, old, new) = (l.instance_game_dir(folder), work.join("old"), work.join("new"));
    let i = inst::load(l, folder).map_err(inst_err)?;
    let t = Target { layout: l, folder, mc: &i.config.version, loader: i.config.loader.as_ref().map(|x| x.kind), kind: Content::ResourcePack };

    let created: Vec<String> = c.put.iter().map(|p| p.path.clone()).collect();
    let mut moved: BTreeSet<String> = c.take.clone();
    moved.extend(created.iter().filter(|p| exists(&game.join(p))).cloned());
    // Los ajustes donde dice qué paquete está activo se cambian en su lugar: se guarda una copia.
    let mut edited = vec![];
    if !c.renamed.is_empty() {
        for f in active::files(t) {
            if !moved.contains(&f) && game.join(&f).is_file() {
                copy_to(&game.join(&f), &old.join(&f))?;
                edited.push(f);
            }
        }
    }
    let saved = (!c.save.is_empty()).then(|| saved_name(&game, i.config.pack.as_ref().and_then(|p| p.version.as_deref())));
    copy_to(&l.instance_config(folder), &work.join("instance.json"))?;
    let journal = Journal { moved: moved.iter().cloned().chain(edited).collect(), created, saved: saved.clone() };
    {
        let tmp = work.join("journal.tmp");
        let mut f = File::create(&tmp)?;
        std::io::Write::write_all(&mut f, &serde_json::to_vec(&journal)?)?;
        f.sync_all()?;
        std::fs::rename(tmp, work.join(JOURNAL))?;
    }

    if let Some(dir) = &saved {
        for p in &c.save {
            copy_to(&game.join(p), &game.join(dir).join(p))?;
        }
    }
    for p in &moved {
        move_to(&game.join(p), &old.join(p))?;
    }
    for p in &c.put {
        move_to(&new.join(&p.path), &game.join(&p.path))?;
    }
    for (kind, a, b) in &c.renamed {
        active::rename(t.with(*kind), a, b)?;
    }
    Ok(())
}

/// Deja la instancia como estaba. Se puede repetir si algo la interrumpe.
fn rollback(l: &Layout, folder: &str, work: &Path) -> Result<(), Error> {
    let j: Journal = serde_json::from_slice(&std::fs::read(work.join(JOURNAL))?)?;
    let (game, old) = (l.instance_game_dir(folder), work.join("old"));
    // Sin distinguir mayúsculas, como Windows: «A.jar» y «a.jar» pueden ser el mismo archivo.
    let was: HashMap<String, &String> = j.moved.iter().map(|p| (p.to_lowercase(), p)).collect();
    for p in &j.created {
        // Si lo de antes todavía no se había movido, lo que hay es de la persona.
        let ours = was.get(&p.to_lowercase()).is_none_or(|o| exists(&old.join(o)));
        if ours && exists(&game.join(p)) {
            std::fs::remove_file(game.join(p))?;
        }
    }
    for p in j.moved.iter().filter(|p| exists(&old.join(p))) {
        move_to(&old.join(p), &game.join(p))?;
    }
    if let Some(s) = &j.saved {
        if exists(&game.join(s)) {
            std::fs::remove_dir_all(game.join(s))?;
        }
        // Solo si quedó vacía.
        let _ = std::fs::remove_dir(game.join(SAVED_DIR));
    }
    let (cfg, tmp) = (l.instance_config(folder), l.instance_config(folder).with_extension("json.tmp"));
    std::fs::copy(work.join("instance.json"), &tmp)?;
    std::fs::rename(tmp, cfg)?;
    std::fs::remove_file(work.join(JOURNAL))?;
    Ok(())
}

/// Si una actualización quedó a medias, la instancia vuelve a como estaba.
pub fn recover_one(l: &Layout, folder: &str) -> Result<(), Error> {
    let work = work_dir(l, folder);
    if work.join(JOURNAL).is_file() {
        rollback(l, folder, &work)?;
    }
    if work.exists() {
        std::fs::remove_dir_all(&work)?;
    }
    Ok(())
}

/// Al abrir la app: lo mismo con todas.
pub fn recover(l: &Layout) {
    let Ok(dir) = std::fs::read_dir(l.instances_dir()) else { return };
    for e in dir.filter_map(|e| e.ok()) {
        if let Some(folder) = e.file_name().to_str().and_then(|n| n.strip_prefix(WORK_PREFIX)) {
            if let Err(e) = recover_one(l, folder) {
                eprintln!("no se pudo dejar «{folder}» como estaba: {e}");
            }
        }
    }
}
