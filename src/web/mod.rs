// Web configuration interface module

use axum::{
    extract::{Multipart, Path, State},
    http::StatusCode,
    response::{Html, Json},
    routing::{delete, get, post, put},
    Router,
};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use tower::ServiceBuilder;
use tower_http::cors::CorsLayer;
use tower_http::services::ServeDir;
use tracing::{error, info, warn};

use crate::config::Config;
use crate::discovery;
use crate::images::ImageProcessor;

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
        // Image endpoints
        .route("/api/images/:input_id", post(upload_image))
        .route("/api/images/:input_id", delete(delete_image))
        // Serve static assets (images)
        .nest_service("/assets", ServeDir::new("assets"))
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

async fn upload_image(
    Path(input_id): Path<u8>,
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<Json<ImageResponse>, StatusCode> {
    info!("Uploading image for input {}", input_id);

    // Validate input_id is within range
    let config = state.config.read().await;
    if !config.inputs.iter().any(|i| i.id == input_id) {
        warn!("Invalid input_id: {}", input_id);
        return Err(StatusCode::BAD_REQUEST);
    }
    drop(config);

    // Get the uploaded file
    while let Some(field) = multipart.next_field().await.map_err(|e| {
        error!("Failed to read multipart field: {}", e);
        StatusCode::BAD_REQUEST
    })? {
        if field.name() == Some("image") {
            let data = field.bytes().await.map_err(|e| {
                error!("Failed to read image data: {}", e);
                StatusCode::BAD_REQUEST
            })?;

            // Process and save the image
            let image_path = ImageProcessor::get_input_image_path(input_id);

            // Ensure directory exists
            if let Some(parent) = image_path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| {
                    error!("Failed to create images directory: {}", e);
                    StatusCode::INTERNAL_SERVER_ERROR
                })?;
            }

            match ImageProcessor::process_and_save(&data, &image_path) {
                Ok(_) => {
                    info!("Image saved for input {}: {:?}", input_id, image_path);

                    // Update config with image path
                    let mut config = state.config.write().await;
                    if let Some(input) = config.inputs.iter_mut().find(|i| i.id == input_id) {
                        input.image_path = Some(image_path.to_string_lossy().to_string());
                    }
                    drop(config);

                    // Save config to disk
                    let config = state.config.read().await;
                    if let Err(e) = config.save(&state.config_path) {
                        error!("Failed to save config after image upload: {}", e);
                    }

                    return Ok(Json(ImageResponse {
                        success: true,
                        message: "Image uploaded successfully".to_string(),
                        image_path: Some(image_path.to_string_lossy().to_string()),
                    }));
                }
                Err(e) => {
                    error!("Failed to process image: {}", e);
                    return Ok(Json(ImageResponse {
                        success: false,
                        message: format!("Failed to process image: {}", e),
                        image_path: None,
                    }));
                }
            }
        }
    }

    Err(StatusCode::BAD_REQUEST)
}

async fn delete_image(
    Path(input_id): Path<u8>,
    State(state): State<AppState>,
) -> Result<Json<ImageResponse>, StatusCode> {
    info!("Deleting image for input {}", input_id);

    match ImageProcessor::delete_input_image(input_id) {
        Ok(_) => {
            // Update config to remove image path
            let mut config = state.config.write().await;
            if let Some(input) = config.inputs.iter_mut().find(|i| i.id == input_id) {
                input.image_path = None;
            }
            drop(config);

            // Save config to disk
            let config = state.config.read().await;
            if let Err(e) = config.save(&state.config_path) {
                error!("Failed to save config after image deletion: {}", e);
            }

            Ok(Json(ImageResponse {
                success: true,
                message: "Image deleted successfully".to_string(),
                image_path: None,
            }))
        }
        Err(e) => {
            error!("Failed to delete image: {}", e);
            Ok(Json(ImageResponse {
                success: false,
                message: format!("Failed to delete image: {}", e),
                image_path: None,
            }))
        }
    }
}

#[derive(Debug, Serialize)]
struct ImageResponse {
    success: bool,
    message: String,
    image_path: Option<String>,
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
