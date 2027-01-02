//! Avisos antes de los eventos de las series donde la persona juega, mientras el launcher está abierto. Aquí se decide cuándo;
//! el texto lo escribe la interfaz, en su idioma y con la hora del equipo.

use crate::brand;
use crate::commands::{err, R};
use crate::state::AppState;
use launcher_auth::series::{due, Noticed};
use launcher_notify::Note;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, UserAttentionType};

/// Cada cuánto se mira el reloj y cada cuánto se pregunta a Decatron.
const LOOK: Duration = Duration::from_secs(20);
const ASK: Duration = Duration::from_secs(5 * 60);
/// Antes de avisar se pregunta otra vez, por si el streamer acaba de cancelar o mover el evento.
const FRESH: Duration = Duration::from_secs(30);

/// La interfaz ya puede mostrar avisos. Solo el primer pedido empieza la tarea.
#[tauri::command]
pub fn reminders_watch(app: AppHandle) {
    static ON: AtomicBool = AtomicBool::new(false);
    if !ON.swap(true, Ordering::Relaxed) {
        tauri::async_runtime::spawn(watch(app));
    }
}

async fn watch(app: AppHandle) {
    let s = app.state::<AppState>();
    let (mut all, mut asked, mut told): (Vec<Noticed>, Option<Instant>, HashSet<String>) = Default::default();
    loop {
        let (on, muted) = {
            let set = s.settings.lock().unwrap();
            (set.series_notices, set.muted_series.clone())
        };
        if on {
            let now = || chrono::Utc::now();
            let old = |t: Option<Instant>, max: Duration| t.is_none_or(|t| t.elapsed() >= max);
            if old(asked, ASK) || (old(asked, FRESH) && !due(&all, now(), &told, &muted).is_empty()) {
                asked = Some(Instant::now());
                match s.accounts.with_decatron(|d, pass| async move { d.series_notices(&pass).await }).await {
                    Ok(new) => all = new,
                    // Sin cuenta no hay de qué avisar; si Decatron falla, sigue lo último que dijo.
                    Err(e) if matches!(e.code, "no_decatron" | "sign_in_again" | "new_permission" | "not_found") => all.clear(),
                    Err(_) => {}
                }
            }
            for r in due(&all, now(), &told, &muted) {
                told.insert(r.id.clone());
                let _ = app.emit("series-reminder", r);
            }
        }
        tokio::time::sleep(LOOK).await;
    }
}

/// El aviso del sistema, ya escrito. Con el launcher delante no hace falta: ya se ve dentro.
#[tauri::command]
pub async fn reminder_show(app: AppHandle, id: String, code: String, title: String, body: String) -> R<()> {
    let w = app.get_webview_window("main").ok_or(err("internal"))?;
    if w.is_focused().unwrap_or(false) && !w.is_minimized().unwrap_or(false) {
        return Ok(());
    }
    let _ = w.request_user_attention(Some(UserAttentionType::Informational));
    let icon_dir = app.path().app_cache_dir().map_err(|_| err("internal"))?;
    let app_id = app.config().identifier.clone();
    let shown = tauri::async_runtime::spawn_blocking(move || {
        let note = Note { app_id: &app_id, app_name: &brand::name(), icon: include_bytes!("../icons/128x128.png"), icon_dir: &icon_dir, id: &id, title: &title, body: &body };
        launcher_notify::show(&note, move || {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
            let _ = app.emit("series-open", &code);
        })
    });
    if let Ok(Err(e)) = shown.await {
        eprintln!("el sistema no mostró el aviso: {e}");
    }
    Ok(())
}
