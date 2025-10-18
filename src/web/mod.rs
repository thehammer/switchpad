// Web configuration interface module

use axum::{
    extract::State,
    http::StatusCode,
    response::{Html, Json},
    routing::{get, post, put},
    Router,
};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_http::cors::CorsLayer;
use tracing::{error, info};

use crate::config::Config;
use crate::discovery;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<RwLock<Config>>,
    pub config_path: PathBuf,
}

pub fn create_router(state: AppState) -> Router {
    Router::new()
        // Serve the web UI
        .route("/", get(serve_index))
        // API endpoints
        .route("/api/health", get(health_check))
        .route("/api/config", get(get_config))
        .route("/api/config", put(update_config))
        .route("/api/config/save", post(save_config))
        .route("/api/discovery", get(discover_switches))
        .layer(CorsLayer::permissive())
        .with_state(state)
}

async fn serve_index() -> Html<&'static str> {
    Html(include_str!("../../web-ui/index.html"))
}

async fn health_check() -> &'static str {
    "OK"
}

async fn get_config(State(state): State<AppState>) -> Json<Config> {
    let config = state.config.read().await;
    Json(config.clone())
}

async fn update_config(
    State(state): State<AppState>,
    Json(new_config): Json<Config>,
) -> Result<Json<Config>, StatusCode> {
    let mut config = state.config.write().await;
    *config = new_config;

    info!("Configuration updated (not saved to disk yet)");
    Ok(Json(config.clone()))
}

async fn save_config(State(state): State<AppState>) -> Result<Json<SaveResponse>, StatusCode> {
    let config = state.config.read().await;

    match config.save(&state.config_path) {
        Ok(_) => {
            info!("Configuration saved to {:?}", state.config_path);
            Ok(Json(SaveResponse {
                success: true,
                message: "Configuration saved successfully".to_string(),
            }))
        }
        Err(e) => {
            error!("Failed to save configuration: {}", e);
            Err(StatusCode::INTERNAL_SERVER_ERROR)
        }
    }
}

#[derive(Debug, Serialize)]
struct SaveResponse {
    success: bool,
    message: String,
}

#[derive(Debug, Serialize)]
struct DiscoveryResponse {
    switches: Vec<DiscoveredSwitchWeb>,
}

#[derive(Debug, Serialize)]
struct DiscoveredSwitchWeb {
    ip_address: String,
    model: String,
}

async fn discover_switches() -> Json<DiscoveryResponse> {
    info!("Starting network discovery for TESmart switches");

    // Run discovery (this may take a while - scanning 254 IPs)
    let discovered = discovery::discover_switches(None).await;

    // Convert to web response format
    let switches = discovered
        .into_iter()
        .map(|s| DiscoveredSwitchWeb {
            ip_address: s.ip_address,
            model: s.model,
        })
        .collect();

    Json(DiscoveryResponse { switches })
}

pub async fn start_web_server(
    config: Arc<RwLock<Config>>,
    config_path: PathBuf,
    port: u16,
) -> anyhow::Result<()> {
    let state = AppState {
        config,
        config_path,
    };
    let app = create_router(state);

    let addr = format!("0.0.0.0:{}", port);
    info!("Starting web server on {}", addr);

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
