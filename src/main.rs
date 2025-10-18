use anyhow::Result;
use clap::{Parser, ValueEnum};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::info;

use switchpad::config::Config;
use switchpad::gui::{DisplayConfig, GuiApp};
use switchpad::web::start_web_server;

/// Switchpad - Touch-friendly HDMI switch controller
#[derive(Parser, Debug)]
#[command(name = "switchpad")]
#[command(version, about, long_about = None)]
struct Args {
    /// Display preset to use
    #[arg(short, long, value_enum, default_value_t = DisplayPreset::TouchDisplay2Landscape)]
    display: DisplayPreset,
}

/// Display presets for different Raspberry Pi touchscreens
#[derive(Debug, Clone, Copy, ValueEnum)]
enum DisplayPreset {
    /// Original 7" Touch Display (800×480)
    Original7Inch,
    /// Touch Display 2 - 7" Portrait (720×1280)
    TouchDisplay2Portrait,
    /// Touch Display 2 - 7" Landscape (1280×720) - Default
    TouchDisplay2Landscape,
}

impl DisplayPreset {
    fn to_config(self) -> DisplayConfig {
        match self {
            DisplayPreset::Original7Inch => DisplayConfig {
                width: 800,
                height: 480,
            },
            DisplayPreset::TouchDisplay2Portrait => DisplayConfig {
                width: 720,
                height: 1280,
            },
            DisplayPreset::TouchDisplay2Landscape => DisplayConfig {
                width: 1280,
                height: 720,
            },
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    // Parse command-line arguments
    let args = Args::parse();

    // Initialize logging
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    info!("Starting Switchpad v{}", env!("CARGO_PKG_VERSION"));
    info!("Display preset: {:?}", args.display);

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
    let display_config = args.display.to_config();
    let app = GuiApp::new(gui_config, config_path.clone(), display_config);
    app.run().await?;

    Ok(())
}
