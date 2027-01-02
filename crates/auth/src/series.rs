//! Las series de Minecraft de Decatron: verlas, pedir entrar y salir, en nombre de la cuenta conectada.
//! La dirección del servidor solo llega al jugar, a quien fue aceptado, y no se muestra.

use crate::decatron::Decatron;
use crate::{parse, send, service, Error};
use chrono::{DateTime, Duration as Span, Utc};
use reqwest::{RequestBuilder, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;
use tokio::io::AsyncWriteExt;

/// Las imágenes de las series salen solo de aquí.
const IMAGES: &str = "/api/public/series/assets/";
const MAX_CODE: usize = 16;
/// Cuánto puede tardar en bajar un modpack propio, y cuánto puede pesar.
const PACK_WAIT: Duration = Duration::from_secs(40 * 60);
const PACK_MAX: u64 = 512 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Host {
    pub login: String,
    pub display_name: String,
    /// twitch | kick | other
    pub platform: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub code: String,
    pub name: String,
    pub image_url: Option<String>,
    #[serde(default)]
    pub logo_url: Option<String>,
    pub status: String,
    pub max_players: u32,
    pub accepted: u32,
    pub mc_version: String,
    pub loader: String,
    pub pack_title: Option<String>,
    pub starts_at: Option<String>,
    pub ends_at: Option<String>,
    pub host: Host,
    /// Situación de la persona: pending | accepted | rejected | removed.
    pub me: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct List {
    pub mine: Vec<Card>,
    pub open: Vec<Card>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Requirement {
    pub mode: String,
    pub min_sub_tier: u32,
    pub min_follow_days: u32,
    pub approval: String,
}

/// Una red de la serie: twitch, kick, youtube, discord, tiktok, instagram, x o web.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub kind: String,
    pub url: String,
}

/// Una noticia de la serie: la fijada llega primero y después las más nuevas.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct News {
    pub id: u64,
    pub title: String,
    pub body: String,
    pub image_url: Option<String>,
    pub pinned: bool,
    pub created_at: String,
}

/// Una fecha del calendario, ya calculada por Decatron. `date` es el día que tocaba, aunque se haya movido.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub event_id: u64,
    pub date: String,
    pub title: String,
    #[serde(default)]
    pub note: String,
    pub starts_at: String,
    /// Falta si el streamer no dijo cuánto dura.
    #[serde(default)]
    pub ends_at: Option<String>,
    #[serde(default)]
    pub weekly: bool,
    #[serde(default)]
    pub canceled: bool,
    #[serde(default)]
    pub moved: bool,
}

/// Una serie donde la persona juega y que avisa antes de sus eventos. Decatron manda solo los de las próximas horas, sin los cancelados.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Noticed {
    pub code: String,
    pub name: String,
    pub minutes: u32,
    pub events: Vec<NoticedEvent>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoticedEvent {
    /// Cambia si el evento se mueve: entonces se vuelve a avisar.
    pub key: String,
    pub title: String,
    pub starts_at: DateTime<Utc>,
    pub text: Texts,
}

/// El texto del aviso en cada idioma, con `{minutes}` y `{time}` por poner.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Texts {
    pub es: String,
    pub en: String,
}

/// Un aviso que toca mostrar ahora.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    /// Uno por serie, evento y hora.
    pub id: String,
    pub code: String,
    pub series: String,
    pub title: String,
    pub starts_at: DateTime<Utc>,
    pub text: Texts,
}

/// Los avisos que tocan: eventos que empiezan dentro del tiempo que eligió el streamer, sin los ya avisados (`told`) ni los de
/// series que la persona silenció.
pub fn due(all: &[Noticed], now: DateTime<Utc>, told: &HashSet<String>, muted: &[String]) -> Vec<Reminder> {
    let mut out: Vec<Reminder> = all
        .iter()
        .filter(|s| !muted.contains(&s.code))
        .flat_map(|s| s.events.iter().map(move |e| (s, e)))
        .filter(|(s, e)| e.starts_at > now && e.starts_at - now <= Span::minutes(s.minutes.min(24 * 60).into()))
        .map(|(s, e)| Reminder { id: format!("{}/{}", s.code, e.key), code: s.code.clone(), series: s.name.clone(), title: e.title.clone(), starts_at: e.starts_at, text: e.text.clone() })
        .filter(|r| !told.contains(&r.id))
        .collect();
    out.sort_by_key(|r| r.starts_at);
    out
}

/// Quien apoya la serie. Sin página, `url` va vacía. Solo se muestra en el launcher, nunca en Minecraft.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sponsor {
    pub name: String,
    pub url: String,
    pub logo: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Series {
    pub code: String,
    pub name: String,
    pub description: String,
    pub image_url: Option<String>,
    /// Franja de arriba de la ficha (1920×480); sin ella se usa la imagen.
    #[serde(default)]
    pub banner_url: Option<String>,
    #[serde(default)]
    pub logo_url: Option<String>,
    /// Fondo del Inicio; sin él se usa la imagen.
    #[serde(default)]
    pub background_url: Option<String>,
    /// Color propio, `#rrggbb`.
    #[serde(default)]
    pub accent: Option<String>,
    /// La serie tiene su aspecto dentro de Minecraft. El diseño se pide aparte, al jugar.
    #[serde(default)]
    pub has_game_look: bool,
    #[serde(default)]
    pub links: Vec<Link>,
    #[serde(default)]
    pub news: Vec<News>,
    #[serde(default)]
    pub events: Vec<Event>,
    /// Cuántos minutos antes de cada evento avisa el launcher. Falta si el streamer no encendió el aviso.
    #[serde(default)]
    pub notice_minutes: Option<u32>,
    #[serde(default)]
    pub sponsors: Vec<Sponsor>,
    pub status: String,
    pub max_players: u32,
    pub accepted: u32,
    pub mc_version: String,
    pub loader: String,
    pub pack_project_id: Option<String>,
    pub pack_version_id: Option<String>,
    pub pack_title: Option<String>,
    pub pack_version_name: Option<String>,
    /// Modpack propio publicado. `pack_project_id` y `pack_version_id` ya dicen el suyo.
    #[serde(default)]
    pub own_pack: Option<OwnPack>,
    /// El que todavía no se publicó: solo le llega al dueño de la serie, para probarlo.
    #[serde(default)]
    pub own_draft: Option<OwnPack>,
    pub starts_at: Option<String>,
    pub ends_at: Option<String>,
    pub rules: String,
    pub question: String,
    pub host: Host,
    pub requirement: Requirement,
}

/// Una versión del modpack que subió el streamer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnPack {
    pub id: u64,
    pub number: u32,
    pub name: String,
    /// Qué cambió.
    #[serde(default)]
    pub note: String,
    pub mc_version: String,
    pub loader: String,
    pub size: u64,
    pub sha1: String,
    /// Problemas que encontró la revisión del panel y que impiden abrir el juego.
    #[serde(default)]
    pub blocking: u32,
    #[serde(default)]
    pub tested_at: Option<String>,
}

/// Con qué se reconoce en una instancia el modpack propio de una serie. No son ids de Modrinth.
pub fn own_project(code: &str, draft: bool) -> String {
    format!("{}-{code}", if draft { "draft" } else { "series" })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Me {
    pub is_owner: bool,
    pub blocked: bool,
    pub status: Option<String>,
    /// Con qué cuenta de Minecraft pidió entrar.
    pub mc_name: Option<String>,
    pub mc_uuid: Option<String>,
    pub can_play: bool,
    /// Si el streamer ya puso la dirección. La dirección no viaja aquí.
    #[serde(default)]
    pub has_address: bool,
}

/// Lo que se recibe al jugar. Sin `Debug` ni `Serialize`: la dirección no debe llegar a la interfaz ni a un registro.
#[derive(Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pass {
    pub server_address: String,
    /// Cada cuánto hay que pedirlo otra vez mientras el juego está abierto.
    pub renew_seconds: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Detail {
    pub series: Series,
    pub me: Me,
}

/// El aspecto de la serie dentro de Minecraft.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameLook {
    pub name: String,
    #[serde(default)]
    pub accent: Option<String>,
    #[serde(default)]
    pub logo_url: Option<String>,
    /// Carpeta de donde se bajan las imágenes del diseño. Termina en «/».
    pub images: String,
    /// `None`: la serie no tiene aspecto propio, o lo apagó.
    #[serde(default)]
    pub design: Option<Value>,
    /// Lo que muestran las partes «en vivo»: servidor, noticia, reglas y redes, ya escrito, y los próximos eventos.
    #[serde(default)]
    pub live: Option<Value>,
}

/// Lo que se escribe para abrir una serie: el código solo, o un enlace que termina en él.
pub fn read_code(text: &str) -> Option<String> {
    let t = text.trim();
    let t = t.split(['?', '#']).next().unwrap_or_default().trim_end_matches('/');
    let code = t.rsplit('/').next()?.trim().to_ascii_lowercase();
    let good = (6..=MAX_CODE).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_alphanumeric());
    good.then_some(code)
}

impl Decatron {
    pub async fn series(&self, pass: &str) -> Result<List, Error> {
        let mut l: List = self.ask(self.client.get(self.at("")), pass).await?;
        for c in l.mine.iter_mut().chain(l.open.iter_mut()) {
            c.image_url = self.image(c.image_url.take());
            c.logo_url = self.image(c.logo_url.take());
        }
        Ok(l)
    }

    pub async fn series_get(&self, pass: &str, code: &str) -> Result<Detail, Error> {
        let code = checked(code)?;
        self.detail(self.client.get(self.at(&format!("/{code}"))), pass).await
    }

    /// Los eventos cercanos de las series donde la persona juega y que avisan en el launcher.
    pub async fn series_notices(&self, pass: &str) -> Result<Vec<Noticed>, Error> {
        #[derive(Deserialize)]
        struct All {
            series: Vec<Noticed>,
        }
        let mut all: All = self.ask(self.client.get(self.at("/event-notices")), pass).await?;
        all.series.retain(|s| checked(&s.code).is_ok());
        Ok(all.series)
    }

    pub async fn series_game_look(&self, pass: &str, code: &str) -> Result<GameLook, Error> {
        let code = checked(code)?;
        let mut g: GameLook = self.ask(self.client.get(self.at(&format!("/{code}/game-look?live=true&events=true"))), pass).await?;
        g.logo_url = self.image(g.logo_url.take());
        g.accent = g.accent.take().filter(|c| is_color(c));
        g.images = self.image(Some(g.images)).filter(|i| i.ends_with('/')).ok_or(Error::BadData("series"))?;
        Ok(g)
    }

    /// Solo los datos en vivo del aspecto, para renovarlos con el juego abierto.
    pub async fn series_game_live(&self, pass: &str, code: &str) -> Result<Value, Error> {
        let code = checked(code)?;
        let mut v: Value = self.ask(self.client.get(self.at(&format!("/{code}/game-look/live"))), pass).await?;
        Some(v["live"].take()).filter(Value::is_object).ok_or(Error::BadData("series"))
    }

    /// El pase para la puerta del servidor y su dirección. También lo renueva.
    pub async fn series_play(&self, pass: &str, code: &str) -> Result<Pass, Error> {
        let code = checked(code)?;
        self.ask(self.client.post(self.at(&format!("/{code}/play"))), pass).await
    }

    /// Baja el modpack propio a `to` (sin comprobar su huella). Nunca escribe más de lo anunciado.
    pub async fn series_pack(&self, pass: &str, code: &str, pack: &OwnPack, to: &Path) -> Result<(), Error> {
        let code = checked(code)?;
        let req = self.client.get(self.at(&format!("/{code}/pack/{}/file", pack.id))).bearer_auth(pass).timeout(PACK_WAIT);
        let mut res = req.send().await?;
        let status = res.status();
        if !status.is_success() {
            let v: Value = serde_json::from_slice(&res.bytes().await?).unwrap_or_default();
            return Err(failed(status, &v));
        }
        if pack.size > PACK_MAX {
            return Err(Error::BadData("series"));
        }
        let mut out = tokio::fs::File::create(to).await?;
        let mut done = 0;
        while let Some(part) = res.chunk().await? {
            done += part.len() as u64;
            if done > pack.size {
                return Err(Error::BadData("series"));
            }
            out.write_all(&part).await?;
        }
        Ok(out.flush().await?)
    }

    /// El dueño abrió su borrador y el juego cargó.
    pub async fn series_tested(&self, pass: &str, code: &str, pack: u64) -> Result<(), Error> {
        let code = checked(code)?;
        self.ask::<Value>(self.client.post(self.at(&format!("/{code}/pack/{pack}/tested"))), pass).await.map(|_| ())
    }

    /// Devuelve el pase al cerrar el juego.
    pub async fn series_stop(&self, pass: &str, code: &str) -> Result<(), Error> {
        let code = checked(code)?;
        self.ask::<Value>(self.client.post(self.at(&format!("/{code}/stop"))), pass).await.map(|_| ())
    }

    /// El número que hay que presentar a Mojang antes de pedir entrar. Sirve una vez.
    pub async fn series_proof(&self, pass: &str) -> Result<String, Error> {
        let v: Value = self.ask(self.client.post(self.at("/minecraft-proof")), pass).await?;
        let n = v["serverId"].as_str().filter(|n| (16..=64).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_hexdigit()));
        n.map(str::to_string).ok_or(Error::BadData("series"))
    }

    pub async fn series_join(&self, pass: &str, code: &str, mc_name: &str, answer: &str, accept_rules: bool) -> Result<Detail, Error> {
        let code = checked(code)?;
        let body = json!({ "mcName": mc_name, "answer": answer, "acceptRules": accept_rules });
        self.detail(self.client.post(self.at(&format!("/{code}/join"))).json(&body), pass).await
    }

    pub async fn series_leave(&self, pass: &str, code: &str) -> Result<(), Error> {
        let code = checked(code)?;
        self.ask::<Value>(self.client.post(self.at(&format!("/{code}/leave"))), pass).await.map(|_| ())
    }

    fn at(&self, path: &str) -> String {
        format!("{}/api/launcher/series{path}", self.site)
    }

    async fn detail(&self, req: RequestBuilder, pass: &str) -> Result<Detail, Error> {
        let mut d: Detail = self.ask(req, pass).await?;
        d.series.image_url = self.image(d.series.image_url.take());
        d.series.banner_url = self.image(d.series.banner_url.take());
        d.series.logo_url = self.image(d.series.logo_url.take());
        d.series.background_url = self.image(d.series.background_url.take());
        d.series.accent = d.series.accent.take().filter(|c| is_color(c));
        // Así lo demás no distingue de dónde sale el modpack.
        if let Some(p) = &d.series.own_pack {
            d.series.pack_project_id = Some(own_project(&d.series.code, false));
            d.series.pack_version_id = Some(p.id.to_string());
        }
        d.series.links.retain(|l| is_web(&l.url));
        for n in &mut d.series.news {
            n.image_url = self.image(n.image_url.take());
        }
        for s in &mut d.series.sponsors {
            s.logo = self.image(s.logo.take());
            if !is_web(&s.url) {
                s.url.clear();
            }
        }
        Ok(d)
    }

    async fn ask<T: for<'de> Deserialize<'de>>(&self, req: RequestBuilder, pass: &str) -> Result<T, Error> {
        let (status, v) = send(req.bearer_auth(pass)).await?;
        if status.is_success() {
            return parse(v, "series");
        }
        Err(failed(status, &v))
    }

    fn image(&self, path: Option<String>) -> Option<String> {
        path.filter(|p| p.starts_with(IMAGES) && !p.contains("..")).map(|p| format!("{}{p}", self.site))
    }
}

fn failed(status: StatusCode, v: &Value) -> Error {
    match (status, v["error"].as_str()) {
        (StatusCode::UNAUTHORIZED, _) => Error::SignInAgain,
        (_, Some(e)) => refused(e).map(Error::Refused).unwrap_or_else(|| service("series", status)),
        _ => service("series", status),
    }
}

fn is_color(c: &str) -> bool {
    c.strip_prefix('#').is_some_and(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Los enlaces se abren en el navegador: solo páginas https.
fn is_web(url: &str) -> bool {
    url.len() <= 300 && reqwest::Url::parse(url).is_ok_and(|u| u.scheme() == "https" && u.host_str().is_some() && u.username().is_empty())
}

fn checked(code: &str) -> Result<String, Error> {
    read_code(code).ok_or(Error::Refused("bad_code"))
}

/// Motivos del bot que la interfaz sabe explicar.
fn refused(e: &str) -> Option<&'static str> {
    const KNOWN: [&str; 17] = [
        "not_found", "no_account", "not_open", "rules_required", "invalid_mc", "proof_expired", "proof_failed", "mojang_down",
        "not_eligible", "full", "blocked", "rejected", "removed", "mc_taken", "invalid_status",
        "cannot_play", "no_address",
    ];
    match e {
        // La sesión se dio antes de que existieran las series: hay que aceptar el permiso nuevo.
        "insufficient_scope" => Some("new_permission"),
        "module_not_included" => Some("not_found"),
        e => KNOWN.iter().find(|k| **k == e).copied(),
    }
}
