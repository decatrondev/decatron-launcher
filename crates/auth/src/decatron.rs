//! La cuenta de Decatron, por el OAuth del bot. El programa es público: usa PKCE y no lleva secreto.
//!
//! El bot solo vuelve a direcciones https registradas, así que el navegador pasa por la web del launcher
//! (`/auth/decatron`), que lo manda a la dirección local de este equipo. El puerto viaja dentro de `state`
//! (`<puerto>.<azar>`), y sin el dato que guarda el launcher el código que pasa por ahí no sirve.

use crate::browser::{within_limit, Local, Page};
use crate::{parse, send, service, Error};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;
use tokio_util::sync::CancellationToken;
use url::Url;

/// Número público de la app en Decatron (no es un secreto).
pub const CLIENT_ID: &str = "deca_UHW321Lk9DzXGwj9Lhe5";
const SCOPE: &str = "read:profile action:series";
/// De dónde puede venir el avatar (Twitch, Kick y Discord). De otro sitio no se carga.
const AVATARS: [&str; 3] = ["static-cdn.jtvnw.net", "files.kick.com", "cdn.discordapp.com"];

#[derive(Clone)]
pub struct Decatron {
    pub(crate) client: reqwest::Client,
    /// `https://decatron.net` (en las pruebas, un servidor falso).
    pub(crate) site: String,
    /// La página de la web que devuelve al launcher; tiene que ser la registrada en el bot.
    redirect: String,
}

#[derive(Deserialize)]
pub struct Tokens {
    pub access_token: String,
    pub refresh_token: String,
    /// Segundos que dura el permiso.
    #[serde(default = "an_hour")]
    pub expires_in: u64,
}

fn an_hour() -> u64 {
    3600
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    pub login: String,
    pub name: String,
    #[serde(default)]
    pub avatar: Option<String>,
}

pub struct Waiting {
    /// Dirección que hay que abrir en el navegador.
    pub url: String,
    local: Local,
}

impl Decatron {
    pub fn new(user_agent: &str, site: &str, redirect: &str) -> Self {
        let client = reqwest::Client::builder()
            .user_agent(user_agent)
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("cliente HTTP");
        Decatron { client, site: site.trim_end_matches('/').into(), redirect: redirect.into() }
    }

    pub async fn start(&self, page: Page) -> Result<Waiting, Error> {
        let mut local = Local::open(page).await?;
        local.state = format!("{}.{}", local.port, local.state);
        let mut url = Url::parse(&format!("{}/oauth/authorize", self.site)).map_err(|_| Error::BadData("decatron"))?;
        url.query_pairs_mut().extend_pairs([
            ("client_id", CLIENT_ID),
            ("response_type", "code"),
            ("redirect_uri", &self.redirect),
            ("scope", SCOPE),
            ("state", &local.state),
            ("code_challenge", &local.challenge()),
            ("code_challenge_method", "S256"),
        ]);
        Ok(Waiting { url: url.into(), local })
    }

    pub async fn wait(&self, w: Waiting, cancel: &CancellationToken) -> Result<Tokens, Error> {
        within_limit(cancel, async {
            let code = w.local.code().await?;
            self.tokens(&[
                ("grant_type", "authorization_code"),
                ("client_id", CLIENT_ID),
                ("code", &code),
                ("redirect_uri", &self.redirect),
                ("code_verifier", &w.local.verifier),
            ])
            .await
        })
        .await
    }

    /// Renueva la sesión. El bot da una sesión nueva cada vez y la anterior deja de servir.
    pub async fn refresh(&self, refresh_token: &str) -> Result<Tokens, Error> {
        self.tokens(&[("grant_type", "refresh_token"), ("client_id", CLIENT_ID), ("refresh_token", refresh_token)]).await
    }

    async fn tokens(&self, form: &[(&str, &str)]) -> Result<Tokens, Error> {
        let (status, v) = send(self.client.post(format!("{}/api/oauth/token", self.site)).form(form)).await?;
        if !status.is_success() {
            return Err(match v["error"].as_str() {
                Some("invalid_grant") => Error::SignInAgain,
                _ => service("decatron", status),
            });
        }
        parse(v, "decatron")
    }

    pub async fn user(&self, access_token: &str) -> Result<User, Error> {
        let (status, v) = send(self.client.get(format!("{}/api/oauth/userinfo", self.site)).bearer_auth(access_token)).await?;
        match status {
            s if s.is_success() => read_user(&v).ok_or(Error::BadData("decatron")),
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(Error::SignInAgain),
            s => Err(service("decatron", s)),
        }
    }

    /// Le dice al bot que la sesión ya no vale.
    pub async fn revoke(&self, refresh_token: &str) -> Result<(), Error> {
        let (status, _) = send(self.client.post(format!("{}/api/oauth/revoke", self.site)).form(&[("token", refresh_token)])).await?;
        if status.is_success() { Ok(()) } else { Err(service("decatron", status)) }
    }
}

fn read_user(v: &Value) -> Option<User> {
    // Los ids pueden llegar como texto o como número.
    let id = v["sub"].as_str().map(str::to_string).or(v["sub"].as_u64().map(|n| n.to_string())).filter(|s| !s.is_empty())?;
    let login = v["login"].as_str().filter(|s| !s.is_empty())?.to_string();
    let name = v["display_name"].as_str().filter(|s| !s.is_empty()).unwrap_or(&login).to_string();
    Some(User { id, name, login, avatar: v["picture"].as_str().and_then(avatar_url) })
}

fn avatar_url(url: &str) -> Option<String> {
    let u = Url::parse(url).ok()?;
    let good = u.scheme() == "https" && u.port().is_none() && u.host_str().is_some_and(|h| AVATARS.contains(&h));
    good.then(|| u.into())
}
