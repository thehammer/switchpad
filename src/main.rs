use anyhow::Result;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::info;

use switchpad::config::Config;
use switchpad::gui::GuiApp;
use switchpad::web::start_web_server;

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logging
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    info!("Starting Switchpad v{}", env!("CARGO_PKG_VERSION"));

    // Load or create default configuration
    let config_path = PathBuf::from("config.toml");
    let config = if config_path.exists() {
        info!("Loading configuration from {:?}", config_path);
        Config::load(&config_path)?
    } else {
        info!("No configuration found, creating default config");
        let config = Config::default();
        config.save(&config_path)?;
        config
    };

    let config = Arc::new(RwLock::new(config));

    // Start web server in background
    let web_config = config.clone();
    let web_config_path = config_path.clone();
    tokio::spawn(async move {
        if let Err(e) = start_web_server(web_config, web_config_path, 8080).await {
            tracing::error!("Web server error: {}", e);
        }
    });

    // Start GUI application
    info!("Starting GUI application");
    let gui_config = config.read().await.clone();
    let app = GuiApp::new(gui_config, config_path.clone());
    app.run().await?;

    Ok(())
}
