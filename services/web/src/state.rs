use crate::{config, limiter::LoginLimiter};
use sqlx::{postgres::PgPoolOptions, PgPool};
use std::{path::PathBuf, sync::Arc};

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub jwt_secret: String,
    pub docs_root: PathBuf,
    pub limiter: Arc<LoginLimiter>,
}

impl AppState {
    pub async fn init() -> anyhow::Result<Self> {
        let db = connect().await?;
        let docs_root = PathBuf::from(config::required("DOCS_ROOT")?);
        Self::new(db, config::required("JWT_SECRET")?, docs_root)
    }

    /// Arma el estado con piezas dadas (la base de pruebas y una carpeta temporal en los tests).
    pub fn new(db: PgPool, jwt_secret: String, docs_root: PathBuf) -> anyhow::Result<Self> {
        let docs_root = docs_root.canonicalize()?;
        anyhow::ensure!(docs_root.is_dir(), "DOCS_ROOT no es una carpeta");
        anyhow::ensure!(
            jwt_secret.len() >= 32,
            "JWT_SECRET debe tener al menos 32 caracteres"
        );
        Ok(Self {
            db,
            jwt_secret,
            docs_root,
            limiter: Arc::new(LoginLimiter::default()),
        })
    }
}

/// Conecta y aplica las migraciones pendientes (son idempotentes).
pub async fn connect() -> anyhow::Result<PgPool> {
    connect_to(&config::required("DATABASE_URL")?).await
}

pub async fn connect_to(url: &str) -> anyhow::Result<PgPool> {
    let db = PgPoolOptions::new().max_connections(5).connect(url).await?;
    sqlx::migrate!("./migrations").run(&db).await?;
    Ok(db)
}
