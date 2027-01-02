//! Series de Minecraft (S2): verlas, pedir entrar y salir con la cuenta de Decatron conectada; preparar la
//! instancia de una serie con su versión y su modpack, y decidir si se entra a su servidor al jugar.

use crate::commands::{err, R};
use crate::import::{BlockedFile, New};
use crate::state::AppState;
use launcher_auth::series::{own_project, Detail, List, OwnPack, Pass, Series};
use launcher_core::instance::SeriesLink;
use launcher_core::layout::Layout;
use launcher_core::loader::{LoaderKind, LoaderRef};
use launcher_core::series::{instance_name, lacks_fabric, look_works, server, step, Step, Wanted};
use launcher_import::{self as imp, Source};
use launcher_instances::{self as inst, Instance};
use launcher_loaders::Endpoints;
use launcher_look as look;
use launcher_meta::download::file_sha1;
use launcher_meta::install::ensure_space;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager, State};
use tokio_util::sync::CancellationToken;

/// Cuánto se espera a Decatron al pulsar JUGAR.
const DOOR_WAIT: Duration = Duration::from_secs(15);
/// Cuánto se espera al devolver el pase: mientras tanto la instancia no se puede volver a abrir.
const GIVE_BACK_WAIT: Duration = Duration::from_secs(5);

/// Cuánto se espera el aspecto al jugar. Si no alcanza, sigue el guardado o ninguno; lo bajado sirve la próxima vez.
const LOOK_WAIT: Duration = Duration::from_secs(20);
/// Cuánto se espera a agregar Fabric al jugar. Si no alcanza, se abre sin el aspecto y se intenta la próxima vez.
const FABRIC_WAIT: Duration = Duration::from_secs(60);

/// Cada cuánto se renuevan los datos en vivo del aspecto con el juego abierto.
const LIVE_EVERY: Duration = Duration::from_secs(60);

#[tauri::command]
pub async fn series_list(s: State<'_, AppState>) -> R<List> {
    s.accounts.with_decatron(|d, pass| async move { d.series(&pass).await }).await
}

/// `code`: el código de la serie o un enlace que termina en él.
#[tauri::command]
pub async fn series_get(s: State<'_, AppState>, code: String) -> R<Detail> {
    get(&s, &code).await
}

async fn get(s: &AppState, code: &str) -> R<Detail> {
    s.accounts.with_decatron(|d, pass| async move { d.series_get(&pass, code).await }).await
}

/// Pide entrar con la cuenta de Minecraft en uso, después de demostrar ante Mojang que es de esta persona.
#[tauri::command]
pub async fn series_join(s: State<'_, AppState>, code: String, answer: String, accept_rules: bool) -> R<Detail> {
    let player = s.accounts.for_play().await?;
    let number = s.accounts.with_decatron(|d, pass| async move { d.series_proof(&pass).await }).await?;
    s.accounts.prove(&player, &number).await?;
    s.accounts
        .with_decatron(|d, pass| {
            let (code, name, answer) = (code.clone(), player.name.clone(), answer.clone());
            async move { d.series_join(&pass, &code, &name, &answer, accept_rules).await }
        })
        .await
}

#[tauri::command]
pub async fn series_leave(s: State<'_, AppState>, code: String) -> R<()> {
    s.accounts.with_decatron(|d, pass| { let code = code.clone(); async move { d.series_leave(&pass, &code).await } }).await
}

/// Lo que pide la serie. `None` si usa algo que este launcher no conoce.
fn wanted(s: &Series) -> Option<Wanted<'_>> {
    let loader = match s.loader.as_str() {
        "vanilla" => None,
        other => Some(serde_json::from_value::<LoaderKind>(other.into()).ok()?),
    };
    let pack = s.pack_project_id.as_deref().zip(s.pack_version_id.as_deref());
    Some(Wanted { minecraft: &s.mc_version, loader, pack, look: s.has_game_look })
}

/// Si al jugar se entra al servidor de la serie.
pub enum Door {
    NotSeries,
    /// `player`: la cuenta de Minecraft que aceptó el streamer. `renew`: cada cuánto se renueva el pase.
    Open { address: String, player: Option<String>, renew: Duration },
    /// Se juega sin entrar al servidor, y por qué.
    Closed(&'static str),
}

/// Pregunta a Decatron si la persona puede entrar. Con la serie en marcha y la instancia atrasada no se juega:
/// primero se actualiza. También dice si a la instancia le falta Fabric para mostrar el aspecto de la serie.
pub async fn door(s: &AppState, i: &Instance, code: &str) -> R<(Door, bool)> {
    let bare = AtomicBool::new(false);
    let ask = async || -> R<Door> {
        let d = get(s, code).await?;
        bare.store(needs_fabric(&d, i), Ordering::Relaxed);
        if let Err(why) = decide(&d, i)? {
            return Ok(Door::Closed(why));
        }
        let p = pass(s, code).await?;
        Ok(match server(&p.server_address) {
            Some(_) => Door::Open { address: p.server_address.trim().to_string(), player: d.me.mc_uuid, renew: Duration::from_secs(p.renew_seconds.clamp(30, 600)) },
            None => Door::Closed("series_no_address"),
        })
    };
    let door = match tokio::time::timeout(DOOR_WAIT, ask()).await {
        Ok(Err(e)) if e.code == "series_outdated" => return Err(e),
        Ok(Ok(d)) => d,
        Ok(Err(e)) => Door::Closed(match e.code {
            "not_found" | "cannot_play" => "series_closed",
            "no_address" => "series_no_address",
            "no_decatron" | "sign_in_again" | "new_permission" => "series_no_decatron",
            _ => "series_unreachable",
        }),
        Err(_) => Door::Closed("series_unreachable"),
    };
    Ok((door, bare.load(Ordering::Relaxed)))
}

fn needs_fabric(d: &Detail, i: &Instance) -> bool {
    d.me.can_play && wanted(&d.series).is_some_and(|w| lacks_fabric(&i.config, w))
}

/// Agrega Fabric a la instancia para mostrar el aspecto de la serie. `None`: no se pudo, y se juega sin él.
pub async fn add_fabric(s: &AppState, i: &Instance) -> Option<Instance> {
    let mc = &i.config.version;
    let add = async {
        let loader = recommended(s, LoaderKind::Fabric, mc).await?;
        let id = loader.profile_id(mc);
        if !launcher_loaders::is_installed(&s.layout(), mc, &loader) {
            if s.busy(&format!("loader:{id}")) {
                return Err(err("busy"));
            }
            launcher_loaders::install_over(&s.ctx(), &Endpoints::default(), mc, &loader, || async { None }, &launcher_meta::Silent, &CancellationToken::new()).await?;
        }
        Ok(inst::set_loader(&s.layout(), &i.folder, Some(loader))?)
    };
    match tokio::time::timeout(FABRIC_WAIT, add).await {
        Ok(Ok(i)) => Some(i),
        Ok(Err(e)) => {
            eprintln!("no se pudo agregar Fabric para el aspecto de la serie: {}", e.code);
            None
        }
        Err(_) => None,
    }
}

async fn pass(s: &AppState, code: &str) -> R<Pass> {
    s.accounts.with_decatron(|d, pass| async move { d.series_play(&pass, code).await }).await
}

/// Mientras el juego está abierto, mantiene el pase: sin él no podría volver a conectarse. Si Decatron falla se sigue
/// intentando; si dice que ya no puede jugar, no se insiste.
pub async fn keep(s: &AppState, code: &str, every: Duration) {
    loop {
        tokio::time::sleep(every).await;
        if let Err(e) = pass(s, code).await {
            if matches!(e.code, "cannot_play" | "not_found" | "no_address" | "no_decatron" | "sign_in_again") {
                return;
            }
        }
    }
}

/// Devuelve el pase: sin el juego abierto no se entra. Si no se puede, vence solo.
pub async fn give_back(s: &AppState, code: &str) {
    let stop = s.accounts.with_decatron(|d, pass| async move { d.series_stop(&pass, code).await });
    let _ = tokio::time::timeout(GIVE_BACK_WAIT, stop).await;
}

/// Pide a Decatron el aspecto de la serie y lo guarda. Si falla, sigue el de la última vez.
async fn save_look(s: &AppState, code: &str) {
    let Ok(new) = s.accounts.with_decatron(|d, pass| async move { d.series_game_look(&pass, code).await }).await else { return };
    let _one = s.looks.lock().await;
    if let Err(e) = look::save(&s.client, &s.layout(), code, &new).await {
        eprintln!("no se pudo guardar el aspecto de la serie: {e}");
    }
}

/// Mientras el juego está abierto, renueva lo que muestran las partes en vivo del aspecto. Si Decatron falla se sigue intentando: el juego
/// deja de mostrar el servidor cuando el dato es viejo. Si la serie ya no está para esta persona, no se insiste.
pub async fn keep_look(s: &AppState, code: &str) {
    if !look::has_live(&s.layout(), code) {
        return;
    }
    loop {
        tokio::time::sleep(LIVE_EVERY).await;
        let new = match s.accounts.with_decatron(|d, pass| async move { d.series_game_live(&pass, code).await }).await {
            Ok(v) => v,
            Err(e) if matches!(e.code, "not_found" | "no_decatron" | "sign_in_again") => return,
            Err(_) => continue,
        };
        let _one = s.looks.lock().await;
        if let Err(e) = look::save_live(&s.layout(), code, &new) {
            eprintln!("no se pudieron guardar los datos en vivo de la serie: {e}");
        }
    }
}

/// Cómo se abre el juego de la serie: con su aspecto, si lo tiene y se puede. `fresh`: pedirlo antes a Decatron.
pub async fn look_start(s: &AppState, i: &Instance, code: &str, fresh: bool, user: &[String]) -> look::Start {
    let (mc, loader) = (&i.config.version, i.config.loader.as_ref());
    if !loader.is_some_and(|l| look_works(mc, l.kind)) {
        return look::Start::Without;
    }
    if fresh {
        let _ = tokio::time::timeout(LOOK_WAIT, save_look(s, code)).await;
    }
    look::start(&s.layout(), code, mc, loader, user, s.platform.os)
}

/// Baja el aspecto mientras se instala lo demás, y borra los de series que ya no tienen instancia.
fn look_ahead(app: &AppHandle, d: &Detail) {
    let (app, code) = (app.clone(), d.series.code.clone());
    let wants = d.series.has_game_look;
    tauri::async_runtime::spawn(async move {
        let s = app.state::<AppState>();
        if wants {
            save_look(&s, &code).await;
        }
        let _one = s.looks.lock().await;
        let l = s.layout();
        let mut codes: Vec<String> = inst::list(&l).into_iter().filter_map(|i| i.config.series.map(|x| x.code)).collect();
        // Su instancia puede estar todavía a medio armar.
        codes.push(code);
        look::clean(&l, &codes);
    });
}

/// `Ok(Err(por qué))`: se juega sin entrar al servidor.
fn decide(d: &Detail, i: &Instance) -> R<Result<(), &'static str>> {
    if !d.me.can_play {
        return Ok(Err("series_closed"));
    }
    // Que falte Fabric para el aspecto no impide jugar.
    if wanted(&d.series).is_none_or(|w| step(&i.config, Wanted { look: false, ..w }) != Step::Ready) {
        return Err(err("series_outdated"));
    }
    Ok(if d.me.has_address { Ok(()) } else { Err("series_no_address") })
}

/// Une una instancia recién hecha a su serie y suelta la que tenía antes, que queda como una instancia más.
pub fn link(l: &Layout, folder: &str, series: Option<SeriesLink>) -> Result<(), inst::Error> {
    let Some(series) = series else { return Ok(()) };
    let old = inst::of_series(l, &series.code);
    inst::set_series(l, folder, Some(series))?;
    if let Some(old) = old.filter(|o| o.folder != folder) {
        inst::set_series(l, &old.folder, None)?;
    }
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Prepared {
    folder: String,
    /// La tarea que la arma o la actualiza. Sin tarea, ya está.
    task: Option<u64>,
    /// Archivos del modpack que no se pueden bajar.
    blocked: Vec<BlockedFile>,
    /// Archivos que subió el streamer y que la persona todavía no aceptó. Sin su permiso no se instala nada.
    ask: Option<Ask>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ask {
    /// La huella del archivo: aceptar vale solo para este.
    sha1: String,
    files: Vec<String>,
}

/// Deja lista la instancia de la serie: la crea, la actualiza o no hace nada si ya está bien. Instalar
/// Minecraft y el loader lo pide después la interfaz, como al importar.
#[tauri::command]
pub async fn series_prepare(app: AppHandle, s: State<'_, AppState>, code: String, draft: Option<String>, accept: Option<String>) -> R<Prepared> {
    let d = get(&s, &code).await?;
    if let Some(label) = draft {
        let pack = d.series.own_draft.as_ref().ok_or(err("draft_gone"))?;
        return prepare_own(app, &s, &d, pack, Some(&label), accept).await;
    }
    if !d.me.can_play {
        return Err(err("series_closed"));
    }
    let w = wanted(&d.series).ok_or(err("series_unsupported"))?;
    look_ahead(&app, &d);
    if let Some(pack) = &d.series.own_pack {
        return prepare_own(app, &s, &d, pack, None, accept).await;
    }
    let l = s.layout();
    let have = inst::of_series(&l, &d.series.code);
    let done = |folder: String, task: Option<u64>| Prepared { folder, task, blocked: vec![], ask: None };
    if let Some(i) = have {
        let next = step(&i.config, w);
        if next == Step::Ready {
            return Ok(done(i.folder, None));
        }
        crate::packup::idle(&s, &i.folder)?;
        match (next, w.pack) {
            (Step::UpdatePack, Some((project, version))) => {
                let all = s.modrinth.all_versions(project, &CancellationToken::new()).await?;
                let from = i.config.pack.as_ref().and_then(|p| p.version_id.as_deref());
                // Si Modrinth ya no tiene la versión instalada no hay con qué comparar: se arma otra instancia.
                if all.iter().any(|v| Some(v.id.as_str()) == from) {
                    let task = crate::packup::start(app, &s, i.folder.clone(), version.into(), vec![], None)?;
                    return Ok(done(i.folder, Some(task)));
                }
            }
            (Step::ChangeVersion, _) => {
                let loader = pick_loader(&s, w).await?;
                inst::set_version(&l, &i.folder, w.minecraft, loader)?;
                return Ok(done(i.folder, None));
            }
            _ => {}
        }
    }
    let series = SeriesLink { code: d.series.code.clone(), name: d.series.name.clone() };
    let name = Some(instance_name(&d.series.name)).filter(|n| !n.is_empty()).unwrap_or_else(|| d.series.code.clone());
    let Some((project, version)) = w.pack else {
        let loader = pick_loader(&s, w).await?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let i = inst::create(&l, &name, w.minecraft, loader, now)?;
        link(&l, &i.folder, Some(series))?;
        return Ok(done(i.folder, None));
    };
    let (path, v) = imp::fetch_pack(&s.modrinth, &l, project, Some(version), &CancellationToken::new()).await?;
    let src = crate::import::inspect_path(path.clone()).await?;
    let blocked = match &src.source {
        Source::Mrpack { plan, .. } => plan.blocked.iter().map(|(p, r)| BlockedFile { path: p.clone(), reason: *r }).collect(),
        Source::Mmc { .. } => return Err(err("pack_format")),
    };
    // Los ids, como los escribe la serie: con ellos se compara después.
    let new = New { path, src, name, optional: vec![], project_id: Some(project.into()), version_id: Some(v.id), series: Some(series), own: false };
    let started = crate::import::start(app, &s, new).await?;
    Ok(Prepared { folder: started.folder, task: Some(started.task), blocked, ask: None })
}

/// Baja el modpack propio, o usa el que ya se bajó. Su huella es la que dice Decatron.
async fn own_file(s: &AppState, code: &str, pack: &OwnPack) -> R<PathBuf> {
    let dir = imp::imports_dir(&s.layout());
    std::fs::create_dir_all(&dir).map_err(|_| err("disk"))?;
    let path = dir.join(format!("own-{}.mrpack", pack.id));
    let good = async || file_sha1(&path).await.is_some_and(|h| h.eq_ignore_ascii_case(&pack.sha1));
    if !good().await {
        ensure_space(&dir, pack.size).await?;
        s.accounts.with_decatron(|d, pass| { let path = path.clone(); async move { d.series_pack(&pass, code, pack, &path).await } }).await?;
        if !good().await {
            let _ = std::fs::remove_file(&path);
            return Err(err("pack_damaged"));
        }
    }
    Ok(path)
}

/// Lo que el archivo trae dentro, que no viene de Modrinth.
async fn files_in(path: PathBuf) -> R<Vec<(String, String)>> {
    let list = tauri::async_runtime::spawn_blocking(move || imp::update::own_files(&path)).await.map_err(|_| err("internal"))??;
    Ok(list.into_iter().map(|o| (o.path, o.sha1)).collect())
}

/// La instancia con el modpack propio. `draft`: la del borrador, aparte de la que se juega, con cómo llamarla.
async fn prepare_own(app: AppHandle, s: &AppState, d: &Detail, pack: &OwnPack, draft: Option<&str>, accept: Option<String>) -> R<Prepared> {
    let (l, code) = (s.layout(), &d.series.code);
    let (project, version) = (own_project(code, draft.is_some()), pack.id.to_string());
    let have = match draft {
        Some(_) => inst::list(&l).into_iter().find(|i| i.config.pack.as_ref().is_some_and(|p| p.project_id.as_deref() == Some(&project))),
        None => inst::of_series(&l, code),
    };
    let have = have.filter(|i| i.config.pack.as_ref().is_some_and(|p| p.project_id.as_deref() == Some(&project)));
    let current = have.as_ref().and_then(|i| i.config.pack.as_ref()?.version_id.clone());
    if let Some(i) = have.as_ref().filter(|_| current.as_deref() == Some(&version)) {
        return Ok(Prepared { folder: i.folder.clone(), task: None, blocked: vec![], ask: None });
    }
    if let Some(i) = &have {
        crate::packup::idle(s, &i.folder)?;
    }
    let path = own_file(s, code, pack).await?;
    let old = have.as_ref().zip(current).map(|(i, v)| (i, imp::kept_pack(&l.instance_dir(&i.folder), &v))).filter(|(_, p)| p.is_file());
    let known: Vec<(String, String)> = match &old {
        Some((_, p)) => files_in(p.clone()).await?,
        None => vec![],
    };
    let files = unknown_files(files_in(path.clone()).await?, &known);
    if !files.is_empty() && accept.as_deref() != Some(&pack.sha1) {
        return Ok(Prepared { folder: String::new(), task: None, blocked: vec![], ask: Some(Ask { sha1: pack.sha1.clone(), files }) });
    }
    if let Some((i, _)) = old {
        let task = crate::packup::start_own(app, s, i.folder.clone(), version, path)?;
        return Ok(Prepared { folder: i.folder.clone(), task: Some(task), blocked: vec![], ask: None });
    }
    let src = crate::import::inspect_path(path.clone()).await?;
    let base = match draft {
        Some(label) => format!("{} · {}", label.trim(), d.series.name),
        None => d.series.name.clone(),
    };
    let name = Some(instance_name(&base)).filter(|n| !n.is_empty()).unwrap_or_else(|| code.clone());
    let series = draft.is_none().then(|| SeriesLink { code: code.clone(), name: d.series.name.clone() });
    let started = crate::import::start(app, s, New { path, src, name, optional: vec![], project_id: Some(project), version_id: Some(version), series, own: true }).await?;
    Ok(Prepared { folder: started.folder, task: Some(started.task), blocked: vec![], ask: None })
}

/// Lo que la persona todavía no aceptó: lo nuevo y lo que cambió por dentro.
fn unknown_files(new: Vec<(String, String)>, known: &[(String, String)]) -> Vec<String> {
    new.into_iter().filter(|(_, sha1)| !known.iter().any(|(_, k)| k == sha1)).map(|(p, _)| p.rsplit('/').next().unwrap_or(&p).to_string()).collect()
}

/// Si la instancia es un borrador: el código de su serie y qué versión es.
pub fn draft_of(i: &Instance) -> Option<(String, u64)> {
    let p = i.config.pack.as_ref().filter(|p| p.source == crate::import::OWN)?;
    Some((p.project_id.as_deref()?.strip_prefix("draft-")?.to_string(), p.version_id.as_deref()?.parse().ok()?))
}

/// El juego cargó con el borrador: el panel lo muestra como probado.
pub async fn tested(s: &AppState, code: &str, pack: u64) {
    if let Err(e) = s.accounts.with_decatron(|d, pass| async move { d.series_tested(&pass, code, pack).await }).await {
        eprintln!("no se pudo avisar que el borrador funciona: {}", e.code);
    }
}

/// Serie sin modpack: la versión recomendada del loader. Si Fabric era solo para el aspecto y no se puede, va sin él.
async fn pick_loader(s: &AppState, w: Wanted<'_>) -> R<Option<LoaderRef>> {
    if w.fabric_for_look() {
        return Ok(recommended(s, LoaderKind::Fabric, w.minecraft).await.ok());
    }
    match w.loader {
        Some(kind) => recommended(s, kind, w.minecraft).await.map(Some),
        None => Ok(None),
    }
}

async fn recommended(s: &AppState, kind: LoaderKind, minecraft: &str) -> R<LoaderRef> {
    let list = launcher_loaders::versions(&s.ctx(), &Endpoints::default(), kind, minecraft).await?.versions;
    let v = list.iter().find(|v| v.recommended).or(list.first()).ok_or(err("loader_unavailable"))?;
    Ok(LoaderRef { kind, version: v.id.clone() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn detail(can_play: bool, address: bool, mc: &str, loader: &str) -> Detail {
        serde_json::from_value(serde_json::json!({
            "series": { "code": "abcdefghij", "name": "Islas", "description": "", "imageUrl": null, "status": "open", "maxPlayers": 20, "accepted": 1,
                "mcVersion": mc, "loader": loader, "packProjectId": null, "packVersionId": null, "packTitle": null, "packVersionName": null,
                "startsAt": null, "endsAt": null, "rules": "", "question": "", "host": { "login": "a", "displayName": "A", "platform": "twitch" },
                "requirement": { "mode": "everyone", "minSubTier": 1, "minFollowDays": 0, "approval": "manual" } },
            "me": { "isOwner": false, "blocked": false, "status": "accepted", "mcName": "Ana", "mcUuid": "abc", "canPlay": can_play, "hasAddress": address }
        }))
        .unwrap()
    }

    fn setup() -> (tempfile::TempDir, Layout, Instance) {
        let dir = tempfile::tempdir().unwrap();
        let l = Layout::new(dir.path());
        let i = inst::create(&l, "Islas", "26.3", None, 0).unwrap();
        (dir, l, i)
    }

    #[test]
    fn cuando_se_entra_al_servidor() {
        let (_d, _l, i) = setup();
        let why = |d: Detail| match decide(&d, &i) {
            Ok(Ok(())) => "entra".into(),
            Ok(Err(w)) => w.to_string(),
            Err(e) => format!("error {}", e.code),
        };
        assert_eq!(why(detail(true, true, "26.3", "vanilla")), "entra");
        assert_eq!(why(detail(true, false, "26.3", "vanilla")), "series_no_address");
        // En marcha y con otra versión: primero se actualiza.
        assert_eq!(why(detail(true, true, "26.4", "vanilla")), "error series_outdated");
        assert_eq!(why(detail(true, true, "26.3", "desconocido")), "error series_outdated");
        // Le falta Fabric para el aspecto: se juega igual.
        let mut plain = detail(true, true, "26.4.1", "vanilla");
        plain.series.has_game_look = true;
        let i2 = inst::set_version(&_l, &i.folder, "26.4.1", None).unwrap();
        assert!(matches!(decide(&plain, &i2), Ok(Ok(()))));
        assert!(needs_fabric(&plain, &i2));
        plain.me.can_play = false;
        assert!(!needs_fabric(&plain, &i2), "a quien ya no está no se le toca la instancia");
        // Fuera o terminada: se juega sin servidor, aunque la versión sea otra.
        assert_eq!(why(detail(false, false, "26.4", "vanilla")), "series_closed");
    }

    #[test]
    fn que_archivos_hay_que_aceptar() {
        let m = |v: &[(&str, &str)]| v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
        let new = m(&[("mods/igual.jar", "1"), ("mods/renombrado-2.jar", "2"), ("mods/cambió.jar", "9"), ("mods/nuevo.jar", "4")]);
        assert_eq!(unknown_files(new.clone(), &m(&[("mods/igual.jar", "1"), ("mods/renombrado-1.jar", "2"), ("mods/cambió.jar", "3")])), ["cambió.jar", "nuevo.jar"]);
        assert_eq!(unknown_files(new, &[]).len(), 4);
    }

    #[test]
    fn cual_es_un_borrador() {
        let (_d, _l, mut i) = setup();
        let pack = |source: &str, project: &str| Some(launcher_core::instance::PackOrigin { source: source.into(), name: "x".into(), version: None, project_id: Some(project.into()), version_id: Some("12".into()) });
        assert_eq!(draft_of(&i), None);
        i.config.pack = pack("decatron", &own_project("abcdefghij", true));
        assert_eq!(draft_of(&i), Some(("abcdefghij".into(), 12)));
        i.config.pack = pack("decatron", &own_project("abcdefghij", false));
        assert_eq!(draft_of(&i), None);
        i.config.pack = pack("modrinth", "draft-abcdefghij");
        assert_eq!(draft_of(&i), None);
    }

    #[test]
    fn una_sola_instancia_por_serie() {
        let (_d, l, a) = setup();
        let series = || Some(SeriesLink { code: "abcdefghij".into(), name: "Islas".into() });
        link(&l, &a.folder, series()).unwrap();
        let b = inst::create(&l, "Islas", "26.4", None, 0).unwrap();
        link(&l, &b.folder, series()).unwrap();
        assert_eq!(inst::of_series(&l, "abcdefghij").unwrap().folder, b.folder);
        assert_eq!(inst::load(&l, &a.folder).unwrap().config.series, None);
        link(&l, &a.folder, None).unwrap();
        assert_eq!(inst::of_series(&l, "abcdefghij").unwrap().folder, b.folder);
    }
}
