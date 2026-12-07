//! `launcher-web`: API JSON de la web del launcher.
//!
//! La web es un build estático que sirve nginx; este binario solo responde `/api/*`.
//! Fase W0: salud (con chequeo de la base) y marca. El panel `/admin` llega en W2b.

mod brand;
mod config;

use axum::{extract::State, http::StatusCode, routing::get, Json, Router};
use sqlx::{postgres::PgPoolOptions, PgPool};
use tower_http::trace::TraceLayer;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    init_tracing();
    let db = connect().await?;

    let app = Router::new()
        .route("/api/health", get(health))
        .route("/api/brand", get(|| async { Json(brand::Brand::load()) }))
        .layer(TraceLayer::new_for_http())
        .with_state(db);

    let addr = config::or_default("BIND_ADDR", "127.0.0.1:3036");
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!(%addr, name = %brand::Brand::load().name, "escuchando");
    axum::serve(listener, app).await?;
    Ok(())
}

/// `ok` si el proceso responde y la base contesta; 503 sin detalles internos si no.
async fn health(State(db): State<PgPool>) -> (StatusCode, &'static str) {
    match sqlx::query("SELECT 1").execute(&db).await {
        Ok(_) => (StatusCode::OK, "ok"),
        Err(e) => {
            tracing::error!(error = %e, "la base no responde");
            (StatusCode::SERVICE_UNAVAILABLE, "db")
        }
    }
}

/// Conecta y aplica las migraciones pendientes (son idempotentes).
async fn connect() -> anyhow::Result<PgPool> {
    let db = PgPoolOptions::new()
        .max_connections(5)
        .connect(&config::required("DATABASE_URL")?)
        .await?;
    sqlx::migrate!("./migrations").run(&db).await?;
    Ok(db)
}

/// Texto plano a stdout: screen → /tmp/launcher-web.log → Promtail → Loki.
fn init_tracing() {
    use tracing_subscriber::{fmt, EnvFilter};
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    fmt().with_env_filter(filter).with_target(false).init();
}
