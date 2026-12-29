//! Entrar con una cuenta de Microsoft y llegar hasta Minecraft:
//! Microsoft → Xbox → permiso para Minecraft (XSTS) → Minecraft → ¿compró el juego? → perfil.
//!
//! La app es pública: no lleva secreto. Los tipos con datos de la sesión no implementan `Debug`
//! para que no acaben en un registro por descuido.

pub mod browser;
pub mod decatron;
mod error;
pub mod series;
pub mod store;
pub mod vault;
pub use error::Error;

use reqwest::{RequestBuilder, StatusCode};
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

/// Número público de la app en Azure (no es un secreto).
pub const CLIENT_ID: &str = "ba71980a-d061-4fd0-b044-745ede2738d9";
const SCOPE: &str = "XboxLive.signin offline_access";

/// Direcciones de cada servicio (en las pruebas apuntan a un servidor falso).
#[derive(Clone)]
pub struct Endpoints {
    pub microsoft: String,
    pub xbox: String,
    pub xsts: String,
    pub minecraft: String,
    /// Donde un jugador demuestra quién es al entrar a un servidor.
    pub sessions: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Endpoints {
            microsoft: "https://login.microsoftonline.com/consumers/oauth2/v2.0".into(),
            xbox: "https://user.auth.xboxlive.com".into(),
            xsts: "https://xsts.auth.xboxlive.com".into(),
            minecraft: "https://api.minecraftservices.com".into(),
            sessions: "https://sessionserver.mojang.com".into(),
        }
    }
}

#[derive(Clone)]
pub struct Auth {
    client: reqwest::Client,
    at: Endpoints,
}

/// Lo que se le muestra a la persona para entrar con código, más el dato interno para preguntar.
#[derive(Deserialize)]
pub struct DeviceCode {
    device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    #[serde(default = "five")]
    pub interval: u64,
}

fn five() -> u64 {
    5
}

#[derive(Deserialize)]
pub struct MicrosoftTokens {
    pub access_token: String,
    pub refresh_token: String,
}

pub struct XboxToken {
    token: String,
    user_hash: String,
}

#[derive(Deserialize)]
pub struct MinecraftToken {
    pub access_token: String,
    /// Segundos que dura.
    pub expires_in: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    /// Identificador del jugador, sin guiones.
    pub id: String,
    pub name: String,
    /// Imagen de la skin que usa, solo si está en el servidor de Mojang.
    pub skin: Option<String>,
}

/// Todo lo que hace falta para jugar, recién comprobado.
pub struct Session {
    pub profile: Profile,
    pub minecraft: MinecraftToken,
    /// El que hay que guardar (Microsoft da uno nuevo cada vez).
    pub refresh_token: String,
}

impl Auth {
    pub fn new(user_agent: &str, at: Endpoints) -> Self {
        let client = reqwest::Client::builder()
            .user_agent(user_agent)
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(60))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("cliente HTTP");
        Auth { client, at }
    }

    /// Pide a Microsoft un código para entrar desde cualquier navegador.
    pub async fn device_code(&self) -> Result<DeviceCode, Error> {
        let form = [("client_id", CLIENT_ID), ("scope", SCOPE)];
        let (status, v) = send(self.client.post(format!("{}/devicecode", self.at.microsoft)).form(&form)).await?;
        if !status.is_success() {
            return Err(microsoft_error(status, &v));
        }
        parse(v, "microsoft")
    }

    /// Espera a que la persona entre con el código.
    pub async fn wait_device(&self, code: &DeviceCode, cancel: &CancellationToken) -> Result<MicrosoftTokens, Error> {
        let mut every = Duration::from_secs(code.interval);
        let work = async {
            loop {
                tokio::time::sleep(every).await;
                let form = [
                    ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                    ("client_id", CLIENT_ID),
                    ("device_code", &code.device_code),
                ];
                let sent = send(self.client.post(format!("{}/token", self.at.microsoft)).form(&form)).await;
                let (status, v) = match sent {
                    // Un corte breve de la red no debe perder el código que la persona ya está escribiendo.
                    Err(Error::Network(_)) => continue,
                    other => other?,
                };
                if status.is_success() {
                    return parse(v, "microsoft");
                }
                match v["error"].as_str() {
                    Some("authorization_pending") => {}
                    Some("slow_down") => every += Duration::from_secs(5),
                    _ => return Err(microsoft_error(status, &v)),
                }
            }
        };
        tokio::select! {
            _ = cancel.cancelled() => Err(Error::Cancelled),
            r = tokio::time::timeout(Duration::from_secs(code.expires_in), work) => r.unwrap_or(Err(Error::CodeExpired)),
        }
    }

    /// Renueva la sesión sin pedir nada a la persona.
    pub async fn refresh(&self, refresh_token: &str) -> Result<MicrosoftTokens, Error> {
        let form = [("grant_type", "refresh_token"), ("client_id", CLIENT_ID), ("refresh_token", refresh_token), ("scope", SCOPE)];
        let (status, v) = send(self.client.post(format!("{}/token", self.at.microsoft)).form(&form)).await?;
        if !status.is_success() {
            return Err(microsoft_error(status, &v));
        }
        parse(v, "microsoft")
    }

    pub async fn xbox(&self, microsoft_access: &str) -> Result<XboxToken, Error> {
        let body = json!({
            "Properties": { "AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": format!("d={microsoft_access}") },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT",
        });
        self.xbox_call(format!("{}/user/authenticate", self.at.xbox), body, "xbox").await
    }

    pub async fn xsts(&self, xbox: &XboxToken) -> Result<XboxToken, Error> {
        let body = json!({
            "Properties": { "SandboxId": "RETAIL", "UserTokens": [xbox.token] },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT",
        });
        self.xbox_call(format!("{}/xsts/authorize", self.at.xsts), body, "xsts").await
    }

    async fn xbox_call(&self, url: String, body: Value, step: &'static str) -> Result<XboxToken, Error> {
        let (status, v) = send(self.client.post(url).header("Accept", "application/json").json(&body)).await?;
        if !status.is_success() {
            return Err(match v["XErr"].as_u64() {
                Some(x) => Error::Xbox(x),
                None => service(step, status),
            });
        }
        let token = v["Token"].as_str().ok_or(Error::BadData(step))?.to_string();
        let user_hash = v["DisplayClaims"]["xui"][0]["uhs"].as_str().ok_or(Error::BadData(step))?.to_string();
        Ok(XboxToken { token, user_hash })
    }

    /// Aquí es donde Mojang revisa si la app está aprobada.
    pub async fn minecraft(&self, xsts: &XboxToken) -> Result<MinecraftToken, Error> {
        let body = json!({ "identityToken": format!("XBL3.0 x={};{}", xsts.user_hash, xsts.token) });
        let req = self.client.post(format!("{}/authentication/login_with_xbox", self.at.minecraft));
        let (status, v) = send(req.header("Accept", "application/json").json(&body)).await?;
        if status == StatusCode::FORBIDDEN {
            let why = v["errorMessage"].as_str().or(v["error"].as_str()).unwrap_or("403");
            return Err(Error::AppRejectedByMojang(why.chars().take(200).collect()));
        }
        if !status.is_success() {
            return Err(service("minecraft", status));
        }
        parse(v, "minecraft")
    }

    /// Nombres de lo que la cuenta tiene (`game_minecraft` es Java Edition).
    pub async fn entitlements(&self, mc: &MinecraftToken) -> Result<Vec<String>, Error> {
        let url = format!("{}/entitlements/license?requestId={}", self.at.minecraft, uuid::Uuid::new_v4());
        let (status, v) = send(self.client.get(url).bearer_auth(&mc.access_token)).await?;
        if !status.is_success() {
            return Err(service("license", status));
        }
        let items = v["items"].as_array().ok_or(Error::BadData("license"))?;
        Ok(items.iter().filter_map(|i| i["name"].as_str().map(str::to_string)).collect())
    }

    /// De Microsoft hasta Minecraft, comprobando la compra.
    pub async fn session(&self, ms: MicrosoftTokens) -> Result<Session, Error> {
        let xbox = self.xbox(&ms.access_token).await?;
        let minecraft = self.minecraft(&self.xsts(&xbox).await?).await?;
        let owned = self.entitlements(&minecraft).await?;
        let profile = player(&owned, self.profile(&minecraft).await?)?;
        Ok(Session { profile, minecraft, refresh_token: ms.refresh_token })
    }

    /// Demuestra ante Mojang que la cuenta es de quien usa el launcher, igual que al entrar a un servidor de Minecraft.
    /// Quien dio el número le pregunta después a Mojang quién lo presentó: el permiso de Minecraft no sale hacia nadie más.
    pub async fn prove(&self, access_token: &str, player_id: &str, number: &str) -> Result<(), Error> {
        let body = json!({ "accessToken": access_token, "selectedProfile": player_id, "serverId": number });
        let (status, v) = send(self.client.post(format!("{}/session/minecraft/join", self.at.sessions)).json(&body)).await?;
        if status.is_success() {
            return Ok(());
        }
        Err(match (status, v["error"].as_str()) {
            (StatusCode::FORBIDDEN, Some("InsufficientPrivilegesException")) => Error::Refused("mc_no_multiplayer"),
            (StatusCode::FORBIDDEN, Some("UserBannedException")) => Error::Refused("mc_banned"),
            (StatusCode::FORBIDDEN | StatusCode::UNAUTHORIZED, _) => Error::Refused("proof_failed"),
            (s, _) => service("sessions", s),
        })
    }

    /// `None` si la cuenta todavía no tiene nombre de jugador.
    pub async fn profile(&self, mc: &MinecraftToken) -> Result<Option<Profile>, Error> {
        let req = self.client.get(format!("{}/minecraft/profile", self.at.minecraft)).bearer_auth(&mc.access_token);
        let (status, v) = send(req).await?;
        match status {
            StatusCode::NOT_FOUND => Ok(None),
            s if s.is_success() => read_profile(&v).ok_or(Error::BadData("profile")).map(Some),
            s => Err(service("profile", s)),
        }
    }
}

fn read_profile(v: &Value) -> Option<Profile> {
    let id = v["id"].as_str().filter(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let skin = v["skins"].as_array().and_then(|l| l.iter().find(|s| s["state"] == "ACTIVE")).and_then(|s| s["url"].as_str()).and_then(skin_url);
    Some(Profile { id: id.to_ascii_lowercase(), name: v["name"].as_str()?.to_string(), skin })
}

/// Solo imágenes del servidor de skins de Mojang, siempre por https.
fn skin_url(url: &str) -> Option<String> {
    let hash = url.split_once("://textures.minecraft.net/texture/")?.1;
    let good = !hash.is_empty() && hash.len() <= 128 && hash.bytes().all(|b| b.is_ascii_hexdigit());
    good.then(|| format!("https://textures.minecraft.net/texture/{hash}"))
}

/// ¿Puede jugar a Java Edition?
pub fn can_play(entitlements: &[String]) -> bool {
    entitlements.iter().any(|n| n == "game_minecraft")
}

/// Regla final: sin el juego comprado no se entra.
pub fn player(entitlements: &[String], profile: Option<Profile>) -> Result<Profile, Error> {
    if !can_play(entitlements) {
        return Err(Error::NoGame);
    }
    profile.ok_or(Error::NoProfile)
}

async fn send(req: RequestBuilder) -> Result<(StatusCode, Value), Error> {
    let resp = req.send().await?;
    let status = resp.status();
    let body = resp.bytes().await?;
    Ok((status, serde_json::from_slice(&body).unwrap_or(Value::Null)))
}

fn parse<T: for<'de> Deserialize<'de>>(v: Value, step: &'static str) -> Result<T, Error> {
    serde_json::from_value(v).map_err(|_| Error::BadData(step))
}

fn service(step: &'static str, status: StatusCode) -> Error {
    match status {
        StatusCode::TOO_MANY_REQUESTS => Error::TooMany,
        s => Error::Service { step, status: s.as_u16() },
    }
}

fn microsoft_error(status: StatusCode, v: &Value) -> Error {
    match v["error"].as_str() {
        Some("authorization_declined" | "access_denied") => Error::Declined,
        Some("expired_token") => Error::CodeExpired,
        Some("invalid_grant" | "interaction_required" | "consent_required") => Error::SignInAgain,
        Some("invalid_client" | "unauthorized_client" | "invalid_scope") => {
            // Solo el código de Microsoft (AADSTS…), sin el resto del mensaje.
            let text = v["error_description"].as_str().unwrap_or_default();
            Error::AppRejectedByMicrosoft(text.split(':').next().unwrap_or_default().chars().take(40).collect())
        }
        _ => service("microsoft", status),
    }
}
