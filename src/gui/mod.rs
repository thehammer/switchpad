use crate::config::Config;
use crate::tesmart::TesmartClient;
use anyhow::Result;
use slint::{ComponentHandle, ModelRc, VecModel};
use tokio::time::{interval, Duration};
use tracing::{debug, error, info};

slint::include_modules!();

pub struct GuiApp {
    config: Config,
    client: TesmartClient,
}

impl GuiApp {
    pub fn new(config: Config) -> Self {
        let client = TesmartClient::new(
            &config.switch.ip_address,
            config.switch.port,
        );

        Self { config, client }
    }

    pub async fn run(self) -> Result<()> {
        // Connect to the switch
        info!("Connecting to TESmart switch...");
        self.client.connect().await?;
        info!("Connected successfully");

        // Get initial active input
        let initial_active = match self.client.get_active_input().await {
            Ok(active) => {
                info!("Initial active input: {}", active);
                active as i32
            }
            Err(e) => {
                error!("Failed to get initial active input: {}", e);
                0
            }
        };

        // Create the Slint UI
        let ui = MainWindow::new()?;

        // Convert config inputs to Slint InputButton structs
        let input_buttons: Vec<InputButton> = self.config.inputs.iter()
            .map(|input| InputButton {
                id: input.id as i32,
                label: input.label.clone().into(),
                enabled: input.enabled,
            })
            .collect();

        let inputs_model = ModelRc::new(VecModel::from(input_buttons));
        ui.set_inputs(inputs_model);
        ui.set_active_input(initial_active);

        // Set up input click handler
        let client_clone = self.client.clone();
        let ui_weak = ui.as_weak();
        ui.on_input_clicked(move |input_id| {
            let client = client_clone.clone();
            let ui = ui_weak.clone();

            tokio::spawn(async move {
                info!("Input {} clicked", input_id);

                match client.switch_input(input_id as u8).await {
                    Ok(_) => {
                        info!("Successfully switched to input {}", input_id);

                        // Update UI to show new active input
                        if let Some(ui) = ui.upgrade() {
                            ui.set_active_input(input_id);
                        }
                    }
                    Err(e) => {
                        error!("Failed to switch input: {}", e);
                    }
                }
            });
        });

        // Start polling for active input state in background
        let poll_client = self.client.clone();
        let poll_ui = ui.as_weak();
        let poll_interval_ms = self.config.switch.polling_interval_ms;

        tokio::spawn(async move {
            let mut ticker = interval(Duration::from_millis(poll_interval_ms));

            loop {
                ticker.tick().await;

                match poll_client.get_active_input().await {
                    Ok(active) => {
                        if let Some(ui) = poll_ui.upgrade() {
                            let current = ui.get_active_input();
                            if current != active as i32 {
                                debug!("Active input changed: {} -> {}", current, active);
                                ui.set_active_input(active as i32);
                            }
                        } else {
                            // UI has been closed
                            break;
                        }
                    }
                    Err(e) => {
                        debug!("Failed to poll active input: {}", e);
                    }
                }
            }
        });

        // Run the UI (blocking call)
        info!("Starting UI event loop");
        ui.run()?;

        Ok(())
    }
}
