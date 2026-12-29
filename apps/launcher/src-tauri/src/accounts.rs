//! Cuentas de Microsoft: entrar (navegador o código), elegir, quitar y renovar la sesión (L7).
//! También la cuenta de Decatron: una sola, opcional, no hace falta para jugar (L10).
//! La interfaz nunca recibe datos de la sesión: solo nombre, skin y estado.

use crate::commands::{err, CmdError, R};
use crate::state::AppState;
use launcher_auth::decatron::{Decatron, Tokens};
use launcher_auth::store::{Accounts, DecatronAccount, KeyIn, Store};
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
    decatron: Decatron,
    /// Una renovación a la vez: el bot cambia la sesión en cada una y la anterior deja de servir.
    decatron_turn: tokio::sync::Mutex<()>,
    /// Permiso de Decatron vigente y hasta cuándo. Solo en memoria.
    decatron_pass: Mutex<Option<(String, Instant)>>,
    store: Arc<Store>,
    book: tokio::sync::Mutex<Book>,
    /// Permisos de Minecraft ya obtenidos (id de cuenta → permiso y hasta cuándo). Solo en memoria.
    passes: Mutex<HashMap<String, (String, Instant)>>,
    /// El inicio de sesión en curso (solo uno a la vez).
    login: Mutex<Option<CancellationToken>>,
}

impl AccountsState {
    pub fn new(auth: Auth, decatron: Decatron, store: Store) -> Self {
        AccountsState { auth, decatron, decatron_turn: Default::default(), decatron_pass: Default::default(), store: Arc::new(store), book: Default::default(), passes: Default::default(), login: Mutex::new(None) }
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
            decatron: b.accounts.decatron.as_ref().map(|d| DecatronRow {
                name: d.user.name.clone(),
                login: d.user.login.clone(),
                avatar: d.user.avatar.clone(),
                problem: d.problem.clone(),
            }),
            storage: b.key_in,
            problem,
        }
    }

    /// Renueva la cuenta de Decatron y anota el resultado. Sin conexión no cambia nada.
    async fn renew_decatron(&self) -> Result<(), Error> {
        let _turn = self.decatron_turn.lock().await;
        self.renew_decatron_in_turn().await
    }

    async fn renew_decatron_in_turn(&self) -> Result<(), Error> {
        let old = {
            let mut b = self.book.lock().await;
            self.open(&mut b).await?;
            match &b.accounts.decatron {
                Some(d) => d.refresh_token.clone(),
                None => return Ok(()),
            }
        };
        let done = async {
            let t = self.decatron.refresh(&old).await?;
            // La anterior ya no sirve: se guarda la nueva antes de seguir.
            self.change(|a| {
                if let Some(d) = a.decatron.as_mut() {
                    d.refresh_token = t.refresh_token.clone();
                }
                Ok(())
            })
            .await?;
            self.keep_decatron_pass(&t);
            self.decatron.user(&t.access_token).await
        }
        .await;
        if done.as_ref().is_err_and(passing) {
            return done.map(|_| ());
        }
        self.change(|a| {
            if let Some(d) = a.decatron.as_mut() {
                d.checked = now();
                match &done {
                    Ok(u) => {
                        d.user = u.clone();
                        d.problem = None;
                    }
                    Err(e) => d.problem = Some(e.code().into()),
                }
            }
            Ok(())
        })
        .await?;
        done.map(|_| ())
    }

    fn keep_decatron_pass(&self, t: &Tokens) {
        // Un minuto menos: que no venza a mitad de una consulta.
        let until = Instant::now() + Duration::from_secs(t.expires_in.saturating_sub(60));
        *self.decatron_pass.lock().unwrap() = Some((t.access_token.clone(), until));
    }

    /// Hace una consulta a Decatron con la cuenta conectada. Renueva el permiso si hace falta, y una vez más si el bot ya no lo acepta.
    pub async fn with_decatron<T, F: std::future::Future<Output = Result<T, Error>>>(&self, ask: impl Fn(Decatron, String) -> F) -> R<T> {
        let valid = || self.decatron_pass.lock().unwrap().as_ref().filter(|p| p.1 > Instant::now()).map(|p| p.0.clone());
        if let Some(pass) = valid() {
            match ask(self.decatron.clone(), pass.clone()).await {
                Err(Error::SignInAgain) => {
                    // Solo ese permiso: otra consulta pudo renovarlo mientras tanto.
                    self.decatron_pass.lock().unwrap().take_if(|p| p.0 == pass);
                }
                out => return Ok(out?),
            }
        }
        {
            let mut b = self.book.lock().await;
            self.open(&mut b).await?;
            if b.accounts.decatron.is_none() {
                return Err(err("no_decatron"));
            }
        }
        {
            // Dos consultas a la vez: la segunda espera y aprovecha el permiso que renovó la primera.
            let _turn = self.decatron_turn.lock().await;
            if valid().is_none() {
                self.renew_decatron_in_turn().await?;
            }
        }
        let pass = valid().ok_or(err("sign_in_again"))?;
        Ok(ask(self.decatron.clone(), pass).await?)
    }

    /// Demuestra ante Mojang que la cuenta en uso es de esta persona, con el número que dio Decatron.
    pub async fn prove(&self, a: &launcher_core::args::Account, number: &str) -> R<()> {
        let out = self.auth.prove(&a.access_token, &a.uuid, number).await;
        if matches!(out, Err(Error::Refused("proof_failed"))) {
            // El permiso guardado ya no sirve: el próximo intento pide otro.
            self.passes.lock().unwrap().remove(&a.uuid);
        }
        Ok(out?)
    }

    /// Olvida la cuenta de Decatron en este equipo y le avisa al bot. Sin conexión se olvida igual.
    async fn leave_decatron(&self) -> Result<(), Error> {
        let _turn = self.decatron_turn.lock().await;
        let old = self.change(|a| Ok(a.decatron.take())).await?;
        *self.decatron_pass.lock().unwrap() = None;
        if let Some(d) = old {
            self.revoke_decatron(&d.refresh_token).await;
        }
        Ok(())
    }

    async fn revoke_decatron(&self, refresh_token: &str) {
        let sent = tokio::time::timeout(Duration::from_secs(8), self.decatron.revoke(refresh_token)).await;
        if !matches!(sent, Ok(Ok(()))) {
            eprintln!("cuentas: no se pudo avisar a Decatron de que la sesión terminó");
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

    /// Solo un inicio de sesión a la vez, sea de Microsoft o de Decatron.
    fn begin_login(&self) -> R<CancellationToken> {
        let mut l = self.login.lock().unwrap();
        if l.is_some() {
            return Err(err("login_busy"));
        }
        Ok(l.insert(CancellationToken::new()).clone())
    }

    async fn end_login(&self, app: &AppHandle, out: Result<(), Error>) -> R<AccountsView> {
        *self.login.lock().unwrap() = None;
        out?;
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.set_focus();
        }
        Ok(self.view().await)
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
pub struct DecatronRow {
    name: String,
    login: String,
    avatar: Option<String>,
    problem: Option<String>,
}

#[derive(Serialize)]
pub struct AccountsView {
    accounts: Vec<AccountRow>,
    decatron: Option<DecatronRow>,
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
    let (due, decatron): (Vec<String>, bool) = {
        let mut b = a.book.lock().await;
        if a.open(&mut b).await.is_err() {
            (vec![], false)
        } else {
            let old = |problem: &Option<String>, checked: u64| problem.is_none() && now().saturating_sub(checked) > CHECK_EVERY;
            let due = b.accounts.list.iter().filter(|x| old(&x.problem, x.checked)).map(|x| x.id.clone()).collect();
            (due, b.accounts.decatron.as_ref().is_some_and(|d| old(&d.problem, d.checked)))
        }
    };
    if decatron {
        if let Err(e) = a.renew_decatron().await {
            eprintln!("cuentas: decatron: {e}");
        }
    }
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

impl From<PageTexts> for browser::Page {
    fn from(p: PageTexts) -> Self {
        browser::Page { done_title: p.done_title, failed_title: p.failed_title, body: p.body }
    }
}

/// Si el navegador no abre, la ventana ofrece abrirlo otra vez.
fn open_browser(app: &AppHandle, url: &str) {
    use tauri_plugin_opener::OpenerExt;
    if app.opener().open_url(url, None::<&str>).is_err() {
        eprintln!("cuentas: no se pudo abrir el navegador");
    }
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
    let cancel = s.accounts.begin_login()?;
    let out = login(&app, &s.accounts, method, page, &cancel).await;
    s.accounts.end_login(&app, out).await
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
                let p = page.into();
                let w = browser::Waiting::start(&a.auth, p).await?;
                tell(LoginStep::Browser { url: w.url.clone() });
                open_browser(app, &w.url);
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

/// Entra con la cuenta de Decatron. Si ya había una, la nueva la reemplaza.
#[tauri::command]
pub async fn decatron_login(app: AppHandle, s: State<'_, AppState>, page: PageTexts) -> R<AccountsView> {
    let cancel = s.accounts.begin_login()?;
    let out = login_decatron(&app, &s.accounts, page, &cancel).await;
    s.accounts.end_login(&app, out).await
}

async fn login_decatron(app: &AppHandle, a: &AccountsState, page: PageTexts, cancel: &CancellationToken) -> Result<(), Error> {
    {
        let mut b = a.book.lock().await;
        a.open(&mut b).await?;
    }
    let w = a.decatron.start(page.into()).await?;
    let _ = app.emit("login", LoginStep::Browser { url: w.url.clone() });
    open_browser(app, &w.url);
    let tokens = a.decatron.wait(w, cancel).await?;
    let _ = app.emit("login", LoginStep::Checking);
    let user = tokio::select! {
        _ = cancel.cancelled() => Err(Error::Cancelled),
        r = a.decatron.user(&tokens.access_token) => r,
    };
    let user = match user {
        Ok(u) => u,
        Err(e) => {
            // La sesión ya existe en el bot, pero aquí no se va a guardar.
            a.revoke_decatron(&tokens.refresh_token).await;
            return Err(e);
        }
    };
    let _turn = a.decatron_turn.lock().await;
    let new = DecatronAccount { user, refresh_token: tokens.refresh_token.clone(), checked: now(), problem: None };
    if let Some(old) = a.change(|x| Ok(x.decatron.replace(new))).await? {
        a.revoke_decatron(&old.refresh_token).await;
    }
    a.keep_decatron_pass(&tokens);
    Ok(())
}

/// Comprueba la cuenta de Decatron ahora (botón «Comprobar de nuevo»).
#[tauri::command]
pub async fn decatron_renew(s: State<'_, AppState>) -> R<AccountsView> {
    match s.accounts.renew_decatron().await {
        Err(e) if passing(&e) => return Err(e.into()),
        _ => {}
    }
    Ok(s.accounts.view().await)
}

#[tauri::command]
pub async fn decatron_logout(s: State<'_, AppState>) -> R<AccountsView> {
    s.accounts.leave_decatron().await?;
    Ok(s.accounts.view().await)
}
