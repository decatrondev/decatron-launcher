//! Estado de la app: ajustes, descargas en curso y presencia en Discord.

use crate::discord::Presence;
use crate::settings::Settings;
use launcher_core::layout::Layout;
use launcher_core::platform::Platform;
use launcher_meta::{Ctx, Endpoints, Options};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::Mutex;
use tokio_util::sync::CancellationToken;

pub struct Task {
    /// «version:26.3» o «java:java-runtime-delta»: no puede haber dos tareas sobre lo mismo.
    pub key: String,
    pub cancel: CancellationToken,
}

pub struct AppState {
    pub accounts: crate::accounts::AccountsState,
    pub settings: Mutex<Settings>,
    pub settings_path: PathBuf,
    pub default_data_dir: PathBuf,
    pub platform: Platform,
    pub client: reqwest::Client,
    /// Cliente de Modrinth, con el `User-Agent` propio que pide su API.
    pub modrinth: launcher_mods::Modrinth,
    pub tasks: Mutex<HashMap<u64, Task>>,
    pub next_task: AtomicU64,
    pub presence: Presence,
    pub games: crate::play::Games,
    /// Uno a la vez: preparar la serie y jugar pueden guardar el mismo aspecto.
    pub looks: tokio::sync::Mutex<()>,
}

impl AppState {
    pub fn data_dir(&self) -> PathBuf {
        self.settings.lock().unwrap().data_dir.clone().unwrap_or_else(|| self.default_data_dir.clone())
    }

    pub fn layout(&self) -> Layout {
        Layout::new(self.data_dir())
    }

    pub fn ctx(&self) -> Ctx {
        Ctx {
            client: self.client.clone(),
            endpoints: Endpoints::default(),
            layout: self.layout(),
            platform: self.platform.clone(),
            options: Options::default(),
        }
    }

    pub fn busy(&self, key: &str) -> bool {
        self.tasks.lock().unwrap().values().any(|t| t.key == key)
    }

    pub fn any_task(&self) -> bool {
        !self.tasks.lock().unwrap().is_empty()
    }
}
