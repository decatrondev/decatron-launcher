//! Peticiones a la API de Modrinth. Cada una se puede cancelar; los errores llevan un código corto.

use launcher_core::modrinth::{Content, MrVersion};
use launcher_meta::Error;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

#[derive(Clone)]
pub struct Modrinth {
    pub client: reqwest::Client,
    pub api: String,
    /// Solo en pruebas: de dónde se bajan los archivos en vez de `https://cdn.modrinth.com`. La regla de
    /// qué direcciones se aceptan no cambia.
    pub file_base: Option<String>,
}

/// Orden de la búsqueda (los que acepta Modrinth).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    Relevance,
    Downloads,
    Updated,
    Newest,
}

impl Sort {
    fn as_str(self) -> &'static str {
        match self {
            Sort::Relevance => "relevance",
            Sort::Downloads => "downloads",
            Sort::Updated => "updated",
            Sort::Newest => "newest",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Hit {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub display_categories: Vec<String>,
    #[serde(default)]
    pub date_modified: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SearchPage {
    pub hits: Vec<Hit>,
    pub total_hits: u64,
    pub offset: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Project {
    pub id: String,
    pub slug: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub icon_url: Option<String>,
}

impl Modrinth {
    pub fn new(user_agent: &str, api: &str) -> Self {
        let client = reqwest::Client::builder()
            .user_agent(user_agent)
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(60))
            .build()
            .expect("cliente HTTP");
        Modrinth { client, api: api.trim_end_matches('/').to_string(), file_base: None }
    }

    async fn send<T: for<'de> Deserialize<'de>>(&self, req: reqwest::RequestBuilder, cancel: &CancellationToken) -> Result<Option<T>, Error> {
        let work = async {
            let resp = req.send().await?;
            let status = resp.status();
            if status == reqwest::StatusCode::NOT_FOUND {
                return Ok(None);
            }
            if !status.is_success() {
                return Err(Error::Network(format!("Modrinth respondió {status}")));
            }
            let bytes = resp.bytes().await?;
            Ok(Some(serde_json::from_slice(&bytes)?))
        };
        tokio::select! {
            _ = cancel.cancelled() => Err(Error::Cancelled),
            r = work => r,
        }
    }

    pub fn download_url(&self, url: &str) -> String {
        match &self.file_base {
            Some(b) => url.replacen("https://cdn.modrinth.com", b, 1),
            None => url.to_string(),
        }
    }

    /// Lo de ese tipo para esa versión de Minecraft y esas etiquetas.
    #[allow(clippy::too_many_arguments)]
    pub async fn search(&self, kind: Content, query: &str, mc: &str, tags: &[&str], sort: Sort, offset: u64, cancel: &CancellationToken) -> Result<SearchPage, Error> {
        let facets = launcher_core::modrinth::search_facets(kind, mc, tags);
        let offset = offset.to_string();
        let req = self.client.get(format!("{}/search", self.api)).query(&[
            ("query", query.trim()),
            ("facets", facets.as_str()),
            ("index", sort.as_str()),
            ("limit", "20"),
            ("offset", offset.as_str()),
        ]);
        Ok(self.send(req, cancel).await?.unwrap_or(SearchPage { hits: vec![], total_hits: 0, offset: 0 }))
    }

    /// Modpacks de Modrinth (de cualquier versión y loader: cada uno trae los suyos).
    pub async fn search_packs(&self, query: &str, sort: Sort, offset: u64, cancel: &CancellationToken) -> Result<SearchPage, Error> {
        let facets = serde_json::json!([["project_type:modpack"]]).to_string();
        let offset = offset.to_string();
        let req = self.client.get(format!("{}/search", self.api)).query(&[
            ("query", query.trim()),
            ("facets", facets.as_str()),
            ("index", sort.as_str()),
            ("limit", "20"),
            ("offset", offset.as_str()),
        ]);
        Ok(self.send(req, cancel).await?.unwrap_or(SearchPage { hits: vec![], total_hits: 0, offset: 0 }))
    }

    /// Todas las versiones de un proyecto (para los modpacks, que no se filtran por instancia).
    pub async fn all_versions(&self, project: &str, cancel: &CancellationToken) -> Result<Vec<MrVersion>, Error> {
        let req = self.client.get(format!("{}/project/{}/version", self.api, url_part(project)?)).query(&[("include_changelog", "false")]);
        Ok(self.send(req, cancel).await?.unwrap_or_default())
    }

    /// Versiones de un mod que sirven para esa versión de Minecraft y esos loaders (sin notas de cambios).
    pub async fn versions(&self, project: &str, mc: &str, tags: &[&str], cancel: &CancellationToken) -> Result<Vec<MrVersion>, Error> {
        let loaders = serde_json::to_string(tags)?;
        let mcs = serde_json::to_string(&[mc])?;
        let req = self
            .client
            .get(format!("{}/project/{}/version", self.api, url_part(project)?))
            .query(&[("loaders", loaders.as_str()), ("game_versions", mcs.as_str()), ("include_changelog", "false")]);
        Ok(self.send(req, cancel).await?.unwrap_or_default())
    }

    pub async fn versions_by_id(&self, ids: &[String], cancel: &CancellationToken) -> Result<Vec<MrVersion>, Error> {
        if ids.is_empty() {
            return Ok(vec![]);
        }
        let ids = serde_json::to_string(ids)?;
        let req = self.client.get(format!("{}/versions", self.api)).query(&[("ids", ids.as_str()), ("include_changelog", "false")]);
        Ok(self.send(req, cancel).await?.unwrap_or_default())
    }

    pub async fn projects(&self, ids: &[String], cancel: &CancellationToken) -> Result<Vec<Project>, Error> {
        let mut out = Vec::new();
        for chunk in ids.chunks(100) {
            let ids = serde_json::to_string(chunk)?;
            let req = self.client.get(format!("{}/projects", self.api)).query(&[("ids", ids.as_str())]);
            out.extend(self.send::<Vec<Project>>(req, cancel).await?.unwrap_or_default());
        }
        Ok(out)
    }

    /// Qué versión de Modrinth es cada archivo, por su SHA-1. Los que no están en Modrinth no vienen.
    pub async fn by_hashes(&self, sha1: &[String], cancel: &CancellationToken) -> Result<HashMap<String, MrVersion>, Error> {
        let mut out = HashMap::new();
        for chunk in sha1.chunks(200) {
            let body = serde_json::json!({ "hashes": chunk, "algorithm": "sha1" });
            let req = self.client.post(format!("{}/version_files", self.api)).json(&body);
            out.extend(self.send::<HashMap<String, MrVersion>>(req, cancel).await?.unwrap_or_default());
        }
        Ok(out)
    }

    /// La versión más nueva de cada mod (por SHA-1) para esa versión de Minecraft y esos loaders.
    pub async fn latest(&self, sha1: &[String], mc: &str, tags: &[&str], cancel: &CancellationToken) -> Result<HashMap<String, MrVersion>, Error> {
        let mut out = HashMap::new();
        for chunk in sha1.chunks(200) {
            let body = serde_json::json!({ "hashes": chunk, "algorithm": "sha1", "loaders": tags, "game_versions": [mc] });
            let req = self.client.post(format!("{}/version_files/update", self.api)).json(&body);
            out.extend(self.send::<HashMap<String, MrVersion>>(req, cancel).await?.unwrap_or_default());
        }
        Ok(out)
    }
}

/// Un id o slug de Modrinth en la dirección: solo letras, números, «-», «_» y «.».
pub fn url_part(s: &str) -> Result<&str, Error> {
    let ok = !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) && s != "." && s != "..";
    if ok {
        Ok(s)
    } else {
        Err(Error::ModUnavailable)
    }
}
