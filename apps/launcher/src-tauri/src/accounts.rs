//! Cuentas de Microsoft: entrar (navegador o código), elegir, quitar y renovar la sesión (L7).
//! La interfaz nunca recibe datos de la sesión: solo nombre, skin y estado.

use crate::commands::{err, CmdError, R};
use crate::state::AppState;
use launcher_auth::store::{Accounts, KeyIn, Store};
use launcher_auth::{browser, Auth, Error, MicrosoftTokens, Session};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio_util::sync::CancellationToken;

/// Cada cuánto se vuelve a comprobar una cuenta al abrir la app (además de al jugar).
const CHECK_EVERY: u64 = 24 * 60 * 60;
/// Al jugar, el permiso de Minecraft tiene que durar al menos esto (lo que dura una partida larga).
const PASS_MARGIN: Duration = Duration::from_secs(12 * 60 * 60);

impl From<Error> for CmdError {
    fn from(e: Error) -> Self {
        eprintln!("cuentas: {e}");
        CmdError { code: e.code() }
    }
}

#[derive(Default)]
pub struct Book {
    accounts: Accounts,
    loaded: bool,
    key_in: Option<KeyIn>,
    lost: bool,
}

pub struct AccountsState {
    pub auth: Auth,
    store: Arc<Store>,
    book: tokio::sync::Mutex<Book>,
    /// Permisos de Minecraft ya obtenidos (id de cuenta → permiso y hasta cuándo). Solo en memoria.
    passes: Mutex<HashMap<String, (String, Instant)>>,
    /// El inicio de sesión en curso (solo uno a la vez).
    login: Mutex<Option<CancellationToken>>,
}

impl AccountsState {
    pub fn new(auth: Auth, store: Store) -> Self {
        AccountsState { auth, store: Arc::new(store), book: Default::default(), passes: Default::default(), login: Mutex::new(None) }
    }

    /// Abre las cuentas la primera vez. Si el almacén está bloqueado, se vuelve a intentar en la próxima.
    async fn open(&self, b: &mut Book) -> Result<(), Error> {
        if b.loaded {
            return Ok(());
        }
        let store = self.store.clone();
        // En otro hilo: el sistema puede pedir que se desbloquee el llavero y tardar.
        let o = blocking(move || store.open()).await?;
        *b = Book { accounts: o.accounts, loaded: true, key_in: o.key_in, lost: o.lost };
        Ok(())
    }

    /// Cambia las cuentas y las guarda. Si no se pueden guardar, queda todo como estaba.
    async fn change<T>(&self, f: impl FnOnce(&mut Accounts) -> Result<T, Error>) -> Result<T, Error> {
        let mut b = self.book.lock().await;
        self.open(&mut b).await?;
        let mut next = b.accounts.clone();
        let out = f(&mut next)?;
        let store = self.store.clone();
        let copy = next.clone();
        let key_in = blocking(move || store.save(&copy)).await?;
        *b = Book { accounts: next, loaded: true, key_in: Some(key_in), lost: false };
        Ok(out)
    }

    async fn view(&self) -> AccountsView {
        let mut b = self.book.lock().await;
        let problem = match self.open(&mut b).await {
            Err(e) => Some(e.code()),
            Ok(()) if b.lost => Some("accounts_lost"),
            Ok(()) => None,
        };
        AccountsView {
            accounts: b
                .accounts
                .list
                .iter()
                .map(|a| AccountRow {
                    id: a.id.clone(),
                    name: a.name.clone(),
                    skin: a.skin.clone(),
                    active: b.accounts.active.as_ref() == Some(&a.id),
                    problem: a.problem.clone(),
                })
                .collect(),
            storage: b.key_in,
            problem,
        }
    }

    /// Renueva una cuenta y anota el resultado. Sin conexión (o si Mojang no responde) no cambia nada.
    async fn renew(&self, id: &str) -> Result<(), Error> {
        let token = {
            let mut b = self.book.lock().await;
            self.open(&mut b).await?;
            match b.accounts.get(id) {
                Some(a) => a.refresh_token.clone(),
                None => return Ok(()),
            }
        };
        let ms = match self.auth.refresh(&token).await {
            Ok(ms) => ms,
            Err(e) => return self.note_problem(id, e).await,
        };
        // Microsoft ya dio un dato nuevo: se guarda antes de seguir, aunque lo siguiente falle.
        let newer = ms.refresh_token.clone();
        self.change(|a| {
            if let Some(x) = a.list.iter_mut().find(|x| x.id == id) {
                x.refresh_token = newer;
            }
            Ok(())
        })
        .await?;
        match self.auth.session(ms).await {
            // Si mientras tanto se quitó la cuenta, no vuelve a aparecer.
            Ok(s) => {
                self.keep_pass(&s);
                self.change(|a| {
                    if a.get(&s.profile.id).is_some() {
                        a.put(&s, now());
                    }
                    Ok(())
                })
                .await
            }
            Err(e) => self.note_problem(id, e).await,
        }
    }

    fn keep_pass(&self, s: &Session) {
        let until = Instant::now() + Duration::from_secs(s.minecraft.expires_in);
        self.passes.lock().unwrap().insert(s.profile.id.clone(), (s.minecraft.access_token.clone(), until));
    }

    /// La cuenta en uso, lista para abrir el juego (renueva la sesión si hace falta).
    pub async fn for_play(&self) -> R<launcher_core::args::Account> {
        let id = {
            let mut b = self.book.lock().await;
            self.open(&mut b).await?;
            b.accounts.active.clone().ok_or(err("no_account"))?
        };
        let pass = || self.passes.lock().unwrap().get(&id).filter(|p| p.1 > Instant::now() + PASS_MARGIN).map(|p| p.0.clone());
        let mut token = pass();
        if token.is_none() {
            self.renew(&id).await?;
            // Recién dado vale aunque Mojang lo diera por menos tiempo.
            token = self.passes.lock().unwrap().get(&id).map(|p| p.0.clone());
        }
        let b = self.book.lock().await;
        let (Some(a), Some(access_token)) = (b.accounts.get(&id), token) else { return Err(err("no_account")) };
        Ok(launcher_core::args::Account {
            name: a.name.clone(),
            uuid: a.id.clone(),
            access_token,
            xuid: "0".into(),
            client_id: launcher_auth::CLIENT_ID.into(),
            user_type: "msa".into(),
        })
    }

    /// Anota por qué no se puede usar la cuenta y devuelve ese mismo error.
    async fn note_problem(&self, id: &str, e: Error) -> Result<(), Error> {
        if passing(&e) {
            return Err(e);
        }
        let code = e.code();
        self.change(|a| {
            if let Some(x) = a.list.iter_mut().find(|x| x.id == id) {
                x.problem = Some(code.into());
                x.checked = now();
            }
            Ok(())
        })
        .await?;
        Err(e)
    }
}

/// Fallos que no dicen nada de la cuenta: se arreglan solos.
fn passing(e: &Error) -> bool {
    matches!(e, Error::Network(_) | Error::TooMany | Error::Service { .. } | Error::BadData(_) | Error::Cancelled | Error::Io(_) | Error::VaultLocked)
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, Error> + Send + 'static) -> Result<T, Error> {
    tokio::task::spawn_blocking(f).await.unwrap_or(Err(Error::VaultLocked))
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[derive(Serialize)]
pub struct AccountRow {
    id: String,
    name: String,
    skin: Option<String>,
    active: bool,
    problem: Option<String>,
}

#[derive(Serialize)]
pub struct AccountsView {
    accounts: Vec<AccountRow>,
    /// «vault» o «file» (el equipo no tiene almacén seguro y la interfaz lo avisa).
    storage: Option<KeyIn>,
    /// `vault_locked` (no se pudieron abrir), `accounts_lost` (hay que volver a agregarlas) o `disk`.
    problem: Option<&'static str>,
}

#[tauri::command]
pub async fn accounts_list(s: State<'_, AppState>) -> R<AccountsView> {
    Ok(s.accounts.view().await)
}

/// Al abrir la app: renueva las que llevan un día sin comprobarse.
#[tauri::command]
pub async fn accounts_check(s: State<'_, AppState>) -> R<AccountsView> {
    let a = &s.accounts;
    let due: Vec<String> = {
        let mut b = a.book.lock().await;
        if a.open(&mut b).await.is_err() {
            vec![]
        } else {
            b.accounts.list.iter().filter(|x| x.problem.is_none() && now().saturating_sub(x.checked) > CHECK_EVERY).map(|x| x.id.clone()).collect()
        }
    };
    for id in due {
        if let Err(e) = a.renew(&id).await {
            eprintln!("cuentas: {e}");
        }
    }
    Ok(a.view().await)
}

/// Comprueba una cuenta ahora (botón «Comprobar de nuevo»).
#[tauri::command]
pub async fn account_renew(s: State<'_, AppState>, id: String) -> R<AccountsView> {
    match s.accounts.renew(&id).await {
        // Un problema de la cuenta ya quedó anotado y se ve en la lista.
        Err(e) if passing(&e) => return Err(e.into()),
        _ => {}
    }
    Ok(s.accounts.view().await)
}

#[tauri::command]
pub async fn account_select(s: State<'_, AppState>, id: String) -> R<AccountsView> {
    s.accounts.change(|a| Ok(a.select(&id))).await?;
    Ok(s.accounts.view().await)
}

#[tauri::command]
pub async fn account_remove(s: State<'_, AppState>, id: String) -> R<AccountsView> {
    s.accounts.change(|a| {
            a.remove(&id);
            Ok(())
        })
        .await?;
    s.accounts.passes.lock().unwrap().remove(&id);
    Ok(s.accounts.view().await)
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Method {
    Browser,
    Code,
}

/// Textos de la página que se ve en el navegador al terminar.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageTexts {
    done_title: String,
    failed_title: String,
    body: String,
}

/// En qué va el inicio de sesión.
#[derive(Clone, Serialize)]
#[serde(tag = "step", rename_all = "lowercase", rename_all_fields = "camelCase")]
enum LoginStep {
    Browser { url: String },
    Code { user_code: String, url: String, minutes: u64 },
    Checking,
}

/// Entra con una cuenta y la deja como activa. Termina cuando la persona acaba, cancela o falla.
#[tauri::command]
pub async fn account_login(app: AppHandle, s: State<'_, AppState>, method: Method, page: PageTexts) -> R<AccountsView> {
    let cancel = CancellationToken::new();
    {
        let mut l = s.accounts.login.lock().unwrap();
        if l.is_some() {
            return Err(err("login_busy"));
        }
        *l = Some(cancel.clone());
    }
    let out = login(&app, &s.accounts, method, page, &cancel).await;
    *s.accounts.login.lock().unwrap() = None;
    out?;
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_focus();
    }
    Ok(s.accounts.view().await)
}

async fn login(app: &AppHandle, a: &AccountsState, method: Method, page: PageTexts, cancel: &CancellationToken) -> Result<(), Error> {
    // Si el almacén está bloqueado, se dice antes de pedirle a la persona que entre.
    {
        let mut b = a.book.lock().await;
        a.open(&mut b).await?;
    }
    let tell = |step: LoginStep| {
        let _ = app.emit("login", step);
    };
    let work = async {
        let ms: MicrosoftTokens = match method {
            Method::Browser => {
                let p = browser::Page { done_title: page.done_title, failed_title: page.failed_title, body: page.body };
                let w = browser::Waiting::start(&a.auth, p).await?;
                tell(LoginStep::Browser { url: w.url.clone() });
                use tauri_plugin_opener::OpenerExt;
                // Si el navegador no abre, la ventana ofrece abrirlo otra vez o usar un código.
                if app.opener().open_url(&w.url, None::<&str>).is_err() {
                    eprintln!("cuentas: no se pudo abrir el navegador");
                }
                w.wait(&a.auth, cancel).await?
            }
            Method::Code => {
                let c = a.auth.device_code().await?;
                tell(LoginStep::Code { user_code: c.user_code.clone(), url: c.verification_uri.clone(), minutes: c.expires_in / 60 });
                a.auth.wait_device(&c, cancel).await?
            }
        };
        tell(LoginStep::Checking);
        a.auth.session(ms).await
    };
    let session = tokio::select! {
        _ = cancel.cancelled() => return Err(Error::Cancelled),
        r = work => r?,
    };
    a.keep_pass(&session);
    a.change(|x| {
        x.put(&session, now());
        x.select(&session.profile.id);
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn account_login_cancel(s: State<AppState>) {
    if let Some(c) = s.accounts.login.lock().unwrap().as_ref() {
        c.cancel();
    }
}
