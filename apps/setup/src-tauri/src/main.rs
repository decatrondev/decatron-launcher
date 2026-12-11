//! Instalador propio: una ventana sin marco con la interfaz de `apps/setup` sobre el núcleo de `lib.rs`.
//! Con `--silent` trabaja sin ventana: `--no-desktop` al instalar; `--uninstall [--remove-data]` al quitar.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use launcher_setup_lib::uninstall::{self, Plan, System, UninstallOptions};
use launcher_setup_lib::*;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

#[derive(Default)]
struct Setup {
    busy: AtomicBool,
    exe: Mutex<Option<PathBuf>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Info {
    version: &'static str,
    uninstall: bool,
    /// Idioma del sistema si se conoce (Linux: `LANG`); `None`: que decida el navegador (Windows).
    lang: Option<String>,
}

#[derive(Serialize)]
struct UiError {
    code: &'static str,
    message: String,
}

impl From<SetupError> for UiError {
    fn from(e: SetupError) -> Self {
        eprintln!("error: {e}");
        UiError { code: e.code(), message: e.to_string() }
    }
}

fn has_arg(a: &str) -> bool {
    std::env::args().any(|x| x == a)
}

fn system_lang() -> Option<String> {
    ["LAUNCHER_SETUP_LANG", "LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty() && !v.starts_with("C.") && v != "C" && v != "POSIX"))
        .map(|v| v.chars().take(2).collect::<String>().to_lowercase())
}

/// Corre un trabajo largo aparte; mientras dura, la ventana no se puede cerrar.
async fn work<T: Send + 'static>(state: &Setup, f: impl FnOnce() -> Result<T, SetupError> + Send + 'static) -> Result<T, UiError> {
    if state.busy.swap(true, Ordering::SeqCst) {
        return Err(SetupError::Io("ya hay un trabajo en curso".into()).into());
    }
    let r = tauri::async_runtime::spawn_blocking(f).await;
    state.busy.store(false, Ordering::SeqCst);
    Ok(r.map_err(|e| SetupError::Io(e.to_string()))??)
}

/// Solo al compilar para desarrollo: enlentece el avance para poder verlo.
fn slow() {
    #[cfg(debug_assertions)]
    if let Some(ms) = std::env::var("LAUNCHER_SETUP_SLOW_MS").ok().and_then(|v| v.parse().ok()) {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
}

#[tauri::command]
fn setup_info() -> Info {
    Info { version: VERSION, uninstall: has_arg(UNINSTALL_ARG), lang: system_lang() }
}

#[tauri::command]
async fn setup_install(app: AppHandle, state: State<'_, Setup>, options: Options) -> Result<(), UiError> {
    let receipt = work(&state, move || do_install(&options, &mut |p| { let _ = app.emit("progress", p); slow(); })).await?;
    *state.exe.lock().unwrap() = Some(receipt.exe);
    Ok(())
}

#[tauri::command]
fn setup_launch(app: AppHandle, state: State<'_, Setup>) {
    if let Some(exe) = state.exe.lock().unwrap().clone() {
        let _ = std::process::Command::new(&exe).current_dir(exe.parent().unwrap_or(std::path::Path::new("."))).spawn();
    }
    app.exit(0);
}

#[tauri::command]
async fn uninstall_plan(state: State<'_, Setup>) -> Result<Plan, UiError> {
    work(&state, || uninstall::read_plan(&Layout::for_user()?, AppDirs::for_user().as_ref())).await
}

#[tauri::command]
async fn uninstall_run(app: AppHandle, state: State<'_, Setup>, options: UninstallOptions) -> Result<(), UiError> {
    work(&state, move || do_uninstall(&options, &mut |p| { let _ = app.emit("progress", p); slow(); })).await
}

#[tauri::command]
fn window_minimize(window: WebviewWindow) {
    let _ = window.minimize();
}

#[tauri::command]
fn window_close(window: WebviewWindow) {
    let _ = window.close();
}

#[tauri::command]
fn window_ready(window: WebviewWindow) {
    let _ = window.show();
    let _ = window.set_focus();
}

/// Instala y deja una copia de este instalador como desinstalador, en «Aplicaciones instaladas».
fn do_install(opts: &Options, on: &mut dyn FnMut(Progress)) -> Result<Receipt, SetupError> {
    let me = std::env::current_exe()?;
    install(&Layout::for_user()?, opts, &embedded_payload(), &Extras { uninstaller_src: Some(&me), register_in_system: true }, on)
}

fn do_uninstall(opts: &UninstallOptions, on: &mut dyn FnMut(uninstall::UProgress)) -> Result<(), SetupError> {
    let sys = System {
        trash: &|p| trash::delete(p).map_err(|e| e.to_string()),
        forget_key: &|| launcher_auth::vault::System { service: APP_IDENTIFIER.into() }.forget(),
    };
    uninstall::uninstall(&Layout::for_user()?, AppDirs::for_user().as_ref(), opts, &sys, on)
}

fn silent() -> i32 {
    let r = if has_arg(UNINSTALL_ARG) {
        do_uninstall(&UninstallOptions { remove_data: has_arg("--remove-data") }, &mut |_| {})
    } else {
        do_install(&Options { desktop_shortcut: !has_arg("--no-desktop") }, &mut |_| {}).map(|_| ())
    };
    match r {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("error: {e}");
            1
        }
    }
}

/// Windows: un programa en ejecución no puede borrarse; el desinstalador corre desde una copia en la
/// carpeta temporal y, al terminar, la borra. `true` si ya se relanzó desde ahí.
#[cfg(windows)]
fn relaunch_from_temp() -> bool {
    use std::os::windows::process::CommandExt;
    let (Ok(exe), Ok(layout)) = (std::env::current_exe(), Layout::for_user()) else { return false };
    if !exe.starts_with(&layout.install_dir) {
        return false;
    }
    let copy = std::env::temp_dir().join(format!("{BRAND_SLUG}-uninstall-{}.exe", std::process::id()));
    if std::fs::copy(&exe, &copy).is_err() {
        return false;
    }
    // La carpeta de trabajo no puede ser la del programa: Windows no dejaría borrarla.
    std::process::Command::new(&copy)
        .args(std::env::args().skip(1))
        .current_dir(std::env::temp_dir())
        .creation_flags(0x0000_0008 | 0x0000_0200)
        .spawn()
        .is_ok()
}

#[cfg(not(windows))]
fn relaunch_from_temp() -> bool {
    false
}

/// Carpeta de la ventana (caché del navegador incrustado): temporal, se borra al salir.
fn webview_dir() -> PathBuf {
    std::env::temp_dir().join(format!("{BRAND_SLUG}-setup-{}", std::process::id()))
}

/// Windows: borra la carpeta de la ventana y la copia temporal del desinstalador cuando este proceso
/// (y los de WebView2) ya terminaron.
#[cfg(windows)]
fn clean_up_later() {
    use std::os::windows::process::CommandExt;
    let Ok(exe) = std::env::current_exe() else { return };
    let copy = exe.starts_with(std::env::temp_dir()) && exe.file_name().is_some_and(|n| n.to_string_lossy().contains("-uninstall-"));
    let del = if copy { " & del /f /q \"%SETUP_SELF%\"" } else { "" };
    // `raw_arg`: con `args`, Rust escapa las comillas como \" y cmd no lo entiende.
    // cmd /C quita la primera y la última comilla, y queda: ping … & rd … & del …
    let _ = std::process::Command::new("cmd")
        .arg("/C")
        .raw_arg(format!("\"ping -n 5 127.0.0.1 >nul{del} & rd /s /q \"%SETUP_WEB%\"\""))
        .env("SETUP_SELF", &exe)
        .env("SETUP_WEB", webview_dir())
        .current_dir(std::env::temp_dir())
        .creation_flags(0x0800_0000)
        .spawn();
}

#[cfg(not(windows))]
fn clean_up_later() {
    let _ = std::fs::remove_dir_all(webview_dir());
}

/// Windows no define `LANG`: el idioma del aviso del sistema se le pregunta.
#[cfg(windows)]
fn system_is_spanish() -> bool {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", "(Get-UICulture).TwoLetterISOLanguageName"])
        .creation_flags(0x0800_0000)
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "es")
}

#[cfg(not(windows))]
fn system_is_spanish() -> bool {
    false
}

fn main() {
    if has_arg(UNINSTALL_ARG) && relaunch_from_temp() {
        return;
    }
    if has_arg("--silent") {
        let code = silent();
        clean_up_later();
        std::process::exit(code);
    }
    // Windows sin WebView2: la ventana no podría dibujarse; se explica en vez de cerrarse en silencio.
    if webview2::missing_and_explained(BRAND_NAME, system_is_spanish) {
        std::process::exit(2);
    }
    let code = tauri::Builder::default()
        .manage(Setup::default())
        .invoke_handler(tauri::generate_handler![
            setup_info,
            setup_install,
            setup_launch,
            uninstall_plan,
            uninstall_run,
            window_minimize,
            window_close,
            window_ready
        ])
        .setup(|app| {
            let window = WebviewWindowBuilder::new(app, "setup", WebviewUrl::default())
                .title(BRAND_NAME)
                .decorations(false)
                .resizable(false)
                .maximizable(false)
                .inner_size(640.0, 440.0)
                .center()
                .visible(false)
                .data_directory(webview_dir())
                .build()?;
            // Si algo falla al pintar, igual se muestra a los 3 s.
            let w = window.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(3));
                let _ = w.show();
            });
            // No se puede cerrar a mitad del trabajo: nunca queda un programa a medias.
            let handle = app.handle().clone();
            window.on_window_event(move |ev| {
                if let tauri::WindowEvent::CloseRequested { api, .. } = ev {
                    if handle.state::<Setup>().busy.load(Ordering::SeqCst) {
                        api.prevent_close();
                    }
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("no se pudo iniciar el instalador")
        // `run` sale del proceso sin volver; `run_return` vuelve y deja limpiar.
        .run_return(|_, _| {});
    clean_up_later();
    std::process::exit(code);
}
