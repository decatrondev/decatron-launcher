//! `launcher-web`: API JSON de la web del launcher.
//!
//! La web es un build estático que sirve nginx; este binario solo responde
//! `/api/*`: salud, marca y el panel `/admin` (login propio con roles, usuarios
//! y documentos internos en Markdown leídos de `DOCS_ROOT`, filtrados por rol).
//!
//! Subcomandos para el servidor (claves temporales por la salida estándar):
//!   launcher-web create-user <correo> <VIEWER|ADMIN|SUPERADMIN>
//!   launcher-web reset-password <correo>

mod auth;
mod brand;
mod cli;
mod config;
mod docs;
mod error;
mod limiter;
mod state;
mod users;

#[cfg(test)]
mod db_tests;

use axum::{extract::State, http::StatusCode, routing::get, Json, Router};
use state::AppState;
use tower_http::trace::TraceLayer;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        return cli::run(&args).await;
    }

    init_tracing();
    let state = AppState::init().await?;

    let addr = config::or_default("BIND_ADDR", "127.0.0.1:3036");
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!(%addr, name = %brand::Brand::load().name, "escuchando");
    axum::serve(listener, app(state)).await?;
    Ok(())
}

pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/brand", get(|| async { Json(brand::Brand::load()) }))
        .nest("/api/auth", auth::router())
        .nest("/api/docs", docs::router())
        .nest("/api/users", users::router())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

/// `ok` si el proceso responde y la base contesta; 503 sin detalles internos si no.
async fn health(State(state): State<AppState>) -> (StatusCode, &'static str) {
    match sqlx::query("SELECT 1").execute(&state.db).await {
        Ok(_) => (StatusCode::OK, "ok"),
        Err(e) => {
            tracing::error!(error = %e, "la base no responde");
            (StatusCode::SERVICE_UNAVAILABLE, "db")
        }
    }
}

/// Texto plano a stdout: screen → /tmp/launcher-web.log → Promtail → Loki.
fn init_tracing() {
    use tracing_subscriber::{fmt, EnvFilter};
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    fmt().with_env_filter(filter).with_target(false).init();
}
