//! App de escritorio. Ventana propia sin marco del sistema (la barra de título la dibuja la interfaz),
//! versiones de Minecraft y Java con descarga verificada (L1), instancias (L2), loaders (L3), mods (L4), importar (L6), cuentas (L7) y presencia en Discord.

mod accounts;
mod brand;
mod commands;
mod discord;
mod import;
mod instances;
mod javaprobe;
mod loaders;
mod mods;
mod packup;
mod settings;
mod play;
mod reminders;
mod series;
mod state;
mod update;

use launcher_core::platform::Platform;
use state::AppState;
use std::sync::atomic::AtomicU64;
use std::sync::Mutex;
use tauri::{Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

/// Tamaño inicial y mínimo de la ventana principal (en píxeles lógicos).
const SIZE: (f64, f64) = (1280.0, 800.0);
const MIN_SIZE: (f64, f64) = (960.0, 600.0);

pub fn run() {
    // El vigilante de una versión recién instalada no abre ventana (ver update.rs).
    update::run_watch_if_asked();
    update::wait_for_previous_instance();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let paths = app.path();
            let settings_path = paths.app_config_dir()?.join("settings.json");
            let default_data_dir = paths.app_data_dir()?;
            let settings = settings::Settings::load(&settings_path);

            let handle = app.handle().clone();
            let presence = discord::Presence::start(
                brand::discord_app_id(),
                brand::website(),
                brand::name(),
                settings.discord,
                move |st| {
                    let _ = handle.emit("discord-status", st);
                },
            );
            // Al abrir no hay tareas: se borra lo que quedó a medio importar o copiar y los modpacks bajados,
            // y se deshace una actualización de modpack a medias.
            {
                let l = launcher_core::layout::Layout::new(settings.data_dir.clone().unwrap_or_else(|| default_data_dir.clone()));
                launcher_instances::clean_staging(&l);
                launcher_import::update::recover(&l);
                launcher_import::clean_imports(&l);
            }
            let version = app.package_info().version.to_string();
            let agent = format!("{}/{version}", brand::slug());
            let accounts = accounts::AccountsState::new(
                launcher_auth::Auth::new(&agent, Default::default()),
                launcher_auth::decatron::Decatron::new(&agent, &brand::org_url(), &format!("{}/auth/decatron", brand::website())),
                launcher_auth::store::Store {
                    path: paths.app_config_dir()?.join("accounts.json"),
                    vault: Box::new(launcher_auth::vault::System { service: app.config().identifier.clone() }),
                },
            );
            app.manage(AppState {
                accounts,
                settings: Mutex::new(settings),
                settings_path,
                default_data_dir,
                platform: Platform::current(os_info::get().version().to_string()),
                client: launcher_meta::http_client(&brand::slug(), &version),
                modrinth: launcher_mods::Modrinth::new(&launcher_mods::user_agent(&brand::repo(), &version, &brand::contact()), launcher_mods::API),
                tasks: Mutex::new(Default::default()),
                next_task: AtomicU64::new(0),
                presence,
                games: Default::default(),
                looks: Default::default(),
            });
            let updates = update::UpdateService::new(app.handle().clone());
            app.manage(updates.clone());
            tauri::async_runtime::spawn(updates.run());

            // La ventana se crea aquí y no en tauri.conf.json para que el título salga de brand.json.
            WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title(brand::name())
                .inner_size(SIZE.0, SIZE.1)
                .min_inner_size(MIN_SIZE.0, MIN_SIZE.1)
                .decorations(false)
                .center()
                .build()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::settings_get,
            commands::settings_set_data_dir,
            commands::settings_set_java,
            commands::settings_set_discord,
            commands::settings_set_memory,
            commands::java_probe,
            commands::open_data_dir,
            commands::discord_set_activity,
            commands::versions_list,
            commands::version_java,
            commands::version_install,
            commands::version_remove,
            commands::java_install,
            commands::task_cancel,
            commands::platform_info,
            instances::instances_list,
            instances::instance_create,
            instances::instance_select,
            instances::instance_rename,
            instances::instance_set_options,
            instances::instance_duplicate,
            instances::instance_delete,
            instances::instance_open_dir,
            instances::instance_set_loader,
            loaders::loader_versions,
            loaders::loader_install,
            loaders::loaders_installed,
            loaders::loader_remove,
            mods::mods_search,
            mods::mod_versions,
            mods::mod_plan,
            mods::mod_install,
            mods::mods_list,
            mods::mods_updates,
            mods::mod_set_enabled,
            mods::mod_remove,
            mods::mods_open_dir,
            mods::packs_info,
            mods::pack_move,
            import::import_inspect,
            import::import_start,
            import::modpacks_search,
            import::modpack_versions,
            import::modpack_fetch,
            packup::pack_updates,
            packup::pack_update_preview,
            packup::pack_update_start,
            commands::settings_set_minimize,
            commands::settings_set_series_notices,
            commands::series_mute,
            play::play,
            play::game_stop,
            play::games_list,
            play::game_log,
            accounts::accounts_list,
            accounts::accounts_check,
            accounts::account_renew,
            accounts::account_select,
            accounts::account_remove,
            accounts::account_login,
            accounts::account_login_cancel,
            accounts::decatron_login,
            accounts::decatron_renew,
            accounts::decatron_logout,
            series::series_list,
            series::series_get,
            series::series_join,
            series::series_leave,
            series::series_prepare,
            reminders::reminders_watch,
            reminders::reminder_show,
            update::update_status,
            update::update_check,
            update::update_apply,
            update::update_set_channel,
            update::app_ready,
        ])
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar la app");
}
