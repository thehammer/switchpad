// Web configuration interface module
// Will be implemented in Phase 2

use axum::{
    extract::State,
    http::StatusCode,
    response::Json,
    routing::{get, post},
    Router,
};
use serde::Deserialize;
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_http::cors::CorsLayer;
use tracing::info;

use crate::config::Config;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<RwLock<Config>>,
}

pub fn create_router(state: AppState) -> Router {
    Router::new()
        .route("/api/config", get(get_config))
        .route("/api/config", post(update_config))
        .route("/api/health", get(health_check))
        .layer(CorsLayer::permissive())
        .with_state(state)
}

async fn health_check() -> &'static str {
    "OK"
}

async fn get_config(State(state): State<AppState>) -> Json<Config> {
    let config = state.config.read().await;
    Json(config.clone())
}

#[derive(Debug, Deserialize)]
struct UpdateConfigRequest {
    config: Config,
}

async fn update_config(
    State(state): State<AppState>,
    Json(payload): Json<UpdateConfigRequest>,
) -> Result<Json<Config>, StatusCode> {
    let mut config = state.config.write().await;
    *config = payload.config;

    // TODO: Save config to disk
    // TODO: Notify GUI of config changes

    info!("Configuration updated");
    Ok(Json(config.clone()))
}

pub async fn start_web_server(config: Arc<RwLock<Config>>, port: u16) -> anyhow::Result<()> {
    let state = AppState { config };
    let app = create_router(state);

    let addr = format!("0.0.0.0:{}", port);
    info!("Starting web server on {}", addr);

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
