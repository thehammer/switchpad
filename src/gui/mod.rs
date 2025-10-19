use crate::config::Config;
use crate::tesmart::TesmartClient;
use anyhow::Result;
use notify::{Watcher, RecursiveMode, Event, EventKind};
use slint::{ComponentHandle, Image, ModelRc, SharedPixelBuffer, VecModel};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, error, info, warn};
use qrcode::QrCode;

slint::include_modules!();

/// Display configuration for window dimensions
#[derive(Debug, Clone, Copy)]
pub struct DisplayConfig {
    pub width: u32,
    pub height: u32,
}

/// Layout configuration for button grid
#[derive(Debug, Clone, Copy)]
struct GridLayout {
    rows: usize,
    cols: usize,
    button_size: f32,
}

/// Calculate optimal grid layout for buttons to maximize size while fitting all inputs
///
/// Algorithm:
/// 1. Try different row/col combinations that can fit n buttons
/// 2. For each combination, calculate the maximum square button size that fits
/// 3. Choose the combination that gives the largest buttons
///
/// Constraints:
/// - Buttons are square (width = height)
/// - All buttons must fit on screen with padding
/// - Maximize button size for best touch experience
fn calculate_grid_layout(
    display_width: u32,
    display_height: u32,
    num_buttons: usize,
    padding: f32,
    spacing: f32,
) -> GridLayout {
    if num_buttons == 0 {
        return GridLayout {
            rows: 0,
            cols: 0,
            button_size: 0.0,
        };
    }

    let width = display_width as f32;
    let height = display_height as f32;

    let mut best_layout = GridLayout {
        rows: 1,
        cols: num_buttons,
        button_size: 0.0,
    };

    // Try all possible row counts from 1 to num_buttons
    for rows in 1..=num_buttons {
        // Calculate minimum columns needed for this row count
        let cols = (num_buttons as f32 / rows as f32).ceil() as usize;

        // Calculate available space for buttons
        let available_width = width - (2.0 * padding) - ((cols - 1) as f32 * spacing);
        let available_height = height - (2.0 * padding) - ((rows - 1) as f32 * spacing);

        // Calculate max button size (square) that fits in this grid
        let max_button_width = available_width / cols as f32;
        let max_button_height = available_height / rows as f32;

        // Buttons are square, so use the smaller dimension
        let button_size = max_button_width.min(max_button_height);

        // Keep track of the layout with the largest buttons
        if button_size > best_layout.button_size {
            best_layout = GridLayout {
                rows,
                cols,
                button_size,
            };
        }
    }

    info!(
        "Optimal layout for {} buttons: {}×{} grid with {}px buttons",
        num_buttons, best_layout.rows, best_layout.cols, best_layout.button_size
    );

    best_layout
}

/// Loads an image from a file path and converts it to a Slint Image
fn load_image(path: &Path) -> Option<Image> {
    if !path.exists() {
        return None;
    }

    match image::open(path) {
        Ok(img) => {
            let img = img.to_rgba8();
            let (width, height) = img.dimensions();
            let buffer = SharedPixelBuffer::clone_from_slice(
                img.as_raw(),
                width,
                height,
            );
            Some(Image::from_rgba8(buffer))
        }
        Err(e) => {
            warn!("Failed to load image {:?}: {}", path, e);
            None
        }
    }
}

/// Gets the local IP address of this device
fn get_local_ip() -> String {
    match local_ip_address::local_ip() {
        Ok(ip) => ip.to_string(),
        Err(_) => {
            warn!("Failed to get local IP, using localhost");
            "localhost".to_string()
        }
    }
}

/// Generates a QR code image for the given URL
fn generate_qr_code(url: &str) -> Option<Image> {
    match QrCode::new(url) {
        Ok(code) => {
            // Render QR code as a simple black and white image
            let size = 250;
            let qr_size = code.width();
            let scale = size / qr_size;
            let actual_size = qr_size * scale;

            let mut buffer = vec![255u8; (actual_size * actual_size * 4) as usize];

            for y in 0..qr_size {
                for x in 0..qr_size {
                    if code[(x, y)] != qrcode::Color::Light {
                        // Draw a scaled square for each QR module
                        for dy in 0..scale {
                            for dx in 0..scale {
                                let px = (x * scale + dx) as usize;
                                let py = (y * scale + dy) as usize;
                                let idx = (py * actual_size as usize + px) * 4;
                                if idx + 3 < buffer.len() {
                                    buffer[idx] = 0;     // R
                                    buffer[idx + 1] = 0; // G
                                    buffer[idx + 2] = 0; // B
                                    buffer[idx + 3] = 255; // A
                                }
                            }
                        }
                    }
                }
            }

            let pixel_buffer = SharedPixelBuffer::clone_from_slice(
                &buffer,
                actual_size as u32,
                actual_size as u32,
            );
            Some(Image::from_rgba8(pixel_buffer))
        }
        Err(e) => {
            warn!("Failed to generate QR code: {}", e);
            None
        }
    }
}

pub struct GuiApp {
    config: Config,
    config_path: PathBuf,
    client: Option<TesmartClient>,
    display_config: DisplayConfig,
}

impl GuiApp {
    pub fn new(config: Config, config_path: PathBuf, display_config: DisplayConfig) -> Self {
        let client = config.switch.ip_address.as_ref().map(|ip| {
            TesmartClient::new(ip, config.switch.port)
        });

        Self { config, config_path, client, display_config }
    }

    pub async fn run(self) -> Result<()> {
        // Check if we have a switch configured
        let switch_configured = self.client.is_some();

        let initial_active = if let Some(ref client) = self.client {
            // Try to connect to the switch
            info!("Connecting to TESmart switch...");
            match client.connect().await {
                Ok(_) => {
                    info!("Connected successfully");
                    // Get initial active input
                    match client.get_active_input().await {
                        Ok(active) => {
                            info!("Initial active input: {}", active);
                            active as i32
                        }
                        Err(e) => {
                            error!("Failed to get initial active input: {}", e);
                            0
                        }
                    }
                }
                Err(e) => {
                    error!("Failed to connect to switch: {}", e);
                    0
                }
            }
        } else {
            info!("No switch configured, showing setup screen");
            0
        };

        // Create the Slint UI
        let ui = MainWindow::new()?;

        // Set window dimensions based on display configuration
        // Setting width/height properties (not preferred-*) disables window resizing
        ui.set_window_width((self.display_config.width as f32).into());
        ui.set_window_height((self.display_config.height as f32).into());

        // If no switch configured, show setup screen
        if !switch_configured {
            ui.set_show_setup(true);

            // Get local IP address
            let local_ip = get_local_ip();
            let config_url = format!("http://{}:8080", local_ip);
            ui.set_config_url(config_url.as_str().into());

            // Generate QR code
            if let Some(qr_image) = generate_qr_code(&config_url) {
                ui.set_qr_code(qr_image);
            }

            info!("Setup screen displayed. Config URL: {}", config_url);
        } else {
            ui.set_show_setup(false);
        }

        // Convert config inputs to Slint InputButton structs with loaded images
        // Filter out disabled inputs so they don't appear in the UI
        let input_buttons: Vec<InputButton> = self.config.inputs.iter()
            .filter(|input| input.enabled)  // Only show enabled inputs
            .map(|input| {
                let (has_image, custom_image) = if let Some(ref path) = input.image_path {
                    if let Some(img) = load_image(Path::new(path)) {
                        (true, img)
                    } else {
                        (false, Image::default())
                    }
                } else {
                    (false, Image::default())
                };

                InputButton {
                    id: input.id as i32,
                    label: input.label.clone().into(),
                    enabled: input.enabled,
                    has_image,
                    custom_image,
                }
            })
            .collect();

        // Calculate optimal grid layout based on number of buttons and display size
        const PADDING: f32 = 10.0;   // Padding around the grid
        const SPACING: f32 = 10.0;   // Spacing between buttons

        let num_buttons = input_buttons.len();
        let layout = calculate_grid_layout(
            self.display_config.width,
            self.display_config.height,
            num_buttons,
            PADDING,
            SPACING,
        );

        // Organize inputs into rows based on calculated layout
        let input_rows: Vec<InputRow> = input_buttons
            .chunks(layout.cols)
            .map(|chunk| InputRow {
                buttons: ModelRc::new(VecModel::from(chunk.to_vec())),
            })
            .collect();

        let rows_model = ModelRc::new(VecModel::from(input_rows));
        ui.set_input_rows(rows_model);
        ui.set_button_size(layout.button_size.into());
        ui.set_active_input(initial_active);

        // Set up input click handler (only if we have a client)
        let client_clone = self.client.clone();
        let ui_weak = ui.as_weak();
        ui.on_input_clicked(move |input_id| {
            let client = client_clone.clone();
            let ui = ui_weak.clone();

            tokio::spawn(async move {
                if let Some(client) = client {
                    info!("Input {} clicked", input_id);

                    match client.switch_input(input_id as u8).await {
                        Ok(_) => {
                            info!("Successfully switched to input {}", input_id);

                            // Update UI to show new active input (must be done on UI thread)
                            let ui_handle = ui.clone();
                            let _ = slint::invoke_from_event_loop(move || {
                                if let Some(ui) = ui_handle.upgrade() {
                                    ui.set_active_input(input_id);
                                }
                            });
                        }
                        Err(e) => {
                            error!("Failed to switch input: {}", e);
                        }
                    }
                } else {
                    warn!("Input clicked but no switch configured");
                }
            });
        });

        // Start polling for active input state in background
        // We need to use a Slint timer instead of tokio::spawn because the UI event loop
        // needs to be running for weak references to work
        // Wrap client in Arc<RwLock> so we can update it when config changes
        let poll_client = Arc::new(RwLock::new(self.client.clone()));
        let poll_ui = ui.as_weak();
        let poll_interval_ms = self.config.switch.polling_interval_ms;

        info!("Setting up polling timer with interval {}ms", poll_interval_ms);

        // Create channels for config changes from the file watcher
        // One for polling interval changes, one for full config reloads (images/inputs)
        let (interval_tx, interval_rx) = std::sync::mpsc::channel::<u64>();
        let (config_tx, config_rx) = std::sync::mpsc::channel::<Config>();

        // Clone poll_client for various uses before moving into closures
        let poll_client_for_timer = poll_client.clone();
        let poll_client_for_update = poll_client.clone();
        let poll_client_for_watcher = poll_client;

        // Track consecutive failures and poll counter for exponential backoff
        // Shared between timer closure using Arc<Mutex>
        let backoff_state = Arc::new(std::sync::Mutex::new((0u32, 0u32))); // (failures, poll_count)
        let backoff_for_timer = backoff_state.clone();

        let timer = slint::Timer::default();
        timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_millis(poll_interval_ms),
            move || {
                let client_lock = poll_client_for_timer.clone();
                let ui = poll_ui.clone();
                let backoff = backoff_for_timer.clone();

                // Spawn async task to query the switch (only if we have a client)
                tokio::spawn(async move {
                    let client_opt = client_lock.read().await;
                    if let Some(ref client) = *client_opt {
                        // Check if we should skip this poll due to backoff
                        let should_skip = {
                            let mut state = backoff.lock().unwrap();
                            let (failures, poll_count) = *state;
                            state.1 += 1; // Increment poll counter

                            if failures > 0 {
                                // Exponential backoff: only poll every 2^failures attempts
                                // failures=1: poll every 2 attempts (1s delay at 500ms interval)
                                // failures=2: poll every 4 attempts (2s delay)
                                // failures=3: poll every 8 attempts (4s delay)
                                // failures=5+: poll every 32 attempts (16s delay max)
                                let backoff_interval = 2u32.pow(failures.min(5));
                                let skip = poll_count % backoff_interval != 0;
                                if skip {
                                    debug!("Skipping poll due to backoff (failure level {}, next poll in {}ms)",
                                           failures, (backoff_interval - (poll_count % backoff_interval)) * poll_interval_ms as u32);
                                }
                                skip
                            } else {
                                false
                            }
                        };

                        if should_skip {
                            return;
                        }

                        debug!("Polling active input...");
                        match client.get_active_input().await {
                            Ok(active) => {
                                debug!("Polled active input: {}", active);

                                // Reset failure counter on success
                                {
                                    let mut state = backoff.lock().unwrap();
                                    if state.0 > 0 {
                                        info!("Connection recovered after {} failures, resetting backoff", state.0);
                                        state.0 = 0;
                                        state.1 = 0;
                                    }
                                }

                                // Update UI on the event loop thread
                                let _ = slint::invoke_from_event_loop(move || {
                                    if let Some(ui_instance) = ui.upgrade() {
                                        let current = ui_instance.get_active_input();
                                        if current != active as i32 {
                                            info!("Active input changed: {} -> {}", current, active);
                                            ui_instance.set_active_input(active as i32);
                                        } else {
                                            debug!("Active input unchanged: {}", active);
                                        }
                                    }
                                });
                            }
                            Err(e) => {
                                // Increment failure counter
                                let mut state = backoff.lock().unwrap();
                                state.0 += 1;
                                let backoff_interval = 2u32.pow(state.0.min(5));
                                warn!("Failed to poll active input (consecutive failure {}, will poll every {}ms): {}",
                                      state.0, backoff_interval * poll_interval_ms as u32, e);
                            }
                        }
                    }
                });
            },
        );

        // Watch config file for changes and update polling interval dynamically
        let config_path = self.config_path.clone();

        std::thread::spawn(move || {
            let (tx, rx) = std::sync::mpsc::channel();

            let mut watcher = match notify::recommended_watcher(tx) {
                Ok(w) => w,
                Err(e) => {
                    error!("Failed to create config file watcher: {}", e);
                    return;
                }
            };

            if let Err(e) = watcher.watch(&config_path, RecursiveMode::NonRecursive) {
                error!("Failed to watch config file: {}", e);
                return;
            }

            info!("Watching config file for changes: {:?}", config_path);

            let mut current_interval = poll_interval_ms;

            for res in rx {
                match res {
                    Ok(Event { kind: EventKind::Modify(_), .. }) => {
                        info!("Config file changed, reloading...");

                        // Small delay to ensure file write is complete
                        std::thread::sleep(std::time::Duration::from_millis(100));

                        match Config::load(&config_path) {
                            Ok(new_config) => {
                                let new_interval = new_config.switch.polling_interval_ms;

                                if new_interval != current_interval {
                                    info!("Polling interval changed: {}ms -> {}ms", current_interval, new_interval);
                                    current_interval = new_interval;

                                    // Send message to restart timer on UI thread
                                    let _ = interval_tx.send(new_interval);
                                }

                                // Send full config for input/image updates
                                let _ = config_tx.send(new_config);
                            }
                            Err(e) => {
                                warn!("Failed to reload config: {}", e);
                            }
                        }
                    }
                    Ok(_) => {} // Ignore other event types
                    Err(e) => {
                        error!("Config file watch error: {}", e);
                    }
                }
            }
        });

        // Check for interval updates using a fast Slint timer on the UI thread
        let update_timer = slint::Timer::default();
        let restart_client = poll_client_for_update.clone();
        let restart_backoff = backoff_state.clone();
        let restart_ui = ui.as_weak();
        let display_config_for_reload = self.display_config;

        update_timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_millis(100),
            move || {
                // Check if there's a new interval to apply
                if let Ok(new_interval) = interval_rx.try_recv() {
                    info!("Restarting polling timer with interval {}ms", new_interval);

                    // Restart the polling timer with new interval
                    let client_lock = restart_client.clone();
                    let backoff = restart_backoff.clone();
                    let ui = restart_ui.clone();

                    timer.stop();
                    timer.start(
                        slint::TimerMode::Repeated,
                        std::time::Duration::from_millis(new_interval),
                        move || {
                            let client_lock = client_lock.clone();
                            let backoff = backoff.clone();
                            let ui = ui.clone();

                            tokio::spawn(async move {
                                let client_opt = client_lock.read().await;
                                if let Some(ref client) = *client_opt {
                                    // Check if we should skip this poll due to backoff
                                    let should_skip = {
                                        let mut state = backoff.lock().unwrap();
                                        let (failures, poll_count) = *state;
                                        state.1 += 1;

                                        if failures > 0 {
                                            let backoff_interval = 2u32.pow(failures.min(5));
                                            let skip = poll_count % backoff_interval != 0;
                                            if skip {
                                                debug!("Skipping poll due to backoff (failure level {}, next poll in {}ms)",
                                                       failures, (backoff_interval - (poll_count % backoff_interval)) * new_interval as u32);
                                            }
                                            skip
                                        } else {
                                            false
                                        }
                                    };

                                    if should_skip {
                                        return;
                                    }

                                    debug!("Polling active input...");
                                    match client.get_active_input().await {
                                        Ok(active) => {
                                            debug!("Polled active input: {}", active);

                                            // Reset failure counter on success
                                            {
                                                let mut state = backoff.lock().unwrap();
                                                if state.0 > 0 {
                                                    info!("Connection recovered after {} failures, resetting backoff", state.0);
                                                    state.0 = 0;
                                                    state.1 = 0;
                                                }
                                            }

                                            let _ = slint::invoke_from_event_loop(move || {
                                                if let Some(ui_instance) = ui.upgrade() {
                                                    let current = ui_instance.get_active_input();
                                                    if current != active as i32 {
                                                        info!("Active input changed: {} -> {}", current, active);
                                                        ui_instance.set_active_input(active as i32);
                                                    } else {
                                                        debug!("Active input unchanged: {}", active);
                                                    }
                                                }
                                            });
                                        }
                                        Err(e) => {
                                            // Increment failure counter
                                            let mut state = backoff.lock().unwrap();
                                            state.0 += 1;
                                            let backoff_interval = 2u32.pow(state.0.min(5));
                                            warn!("Failed to poll active input (consecutive failure {}, will poll every {}ms): {}",
                                                  state.0, backoff_interval * new_interval as u32, e);
                                        }
                                    }
                                }
                            });
                        },
                    );
                }

                // Check if there's a new config to reload (images/inputs changed)
                if let Ok(new_config) = config_rx.try_recv() {
                    info!("Config changed, reloading inputs and images...");

                    // Check if switch IP was just configured
                    let switch_now_configured = new_config.switch.ip_address.is_some();

                    // If switch was just configured, create and connect client
                    if switch_now_configured {
                        let client_lock = poll_client_for_watcher.clone();
                        let ip = new_config.switch.ip_address.clone().unwrap();
                        let port = new_config.switch.port;

                        tokio::spawn(async move {
                            info!("Creating new client for {}:{}", ip, port);
                            let new_client = TesmartClient::new(&ip, port);

                            match new_client.connect().await {
                                Ok(_) => {
                                    info!("Successfully connected to switch");
                                    let mut client_guard = client_lock.write().await;
                                    *client_guard = Some(new_client);
                                }
                                Err(e) => {
                                    error!("Failed to connect to switch: {}", e);
                                }
                            }
                        });
                    }

                    // Rebuild input buttons with new config
                    let input_buttons: Vec<InputButton> = new_config.inputs.iter()
                        .filter(|input| input.enabled)
                        .map(|input| {
                            let (has_image, custom_image) = if let Some(ref path) = input.image_path {
                                if let Some(img) = load_image(Path::new(path)) {
                                    (true, img)
                                } else {
                                    (false, Image::default())
                                }
                            } else {
                                (false, Image::default())
                            };

                            InputButton {
                                id: input.id as i32,
                                label: input.label.clone().into(),
                                enabled: input.enabled,
                                has_image,
                                custom_image,
                            }
                        })
                        .collect();

                    // Calculate optimal grid layout based on number of buttons
                    const PADDING: f32 = 10.0;
                    const SPACING: f32 = 10.0;

                    let num_buttons = input_buttons.len();
                    let layout = calculate_grid_layout(
                        display_config_for_reload.width,
                        display_config_for_reload.height,
                        num_buttons,
                        PADDING,
                        SPACING,
                    );

                    // Organize into rows based on calculated layout
                    let input_rows: Vec<InputRow> = input_buttons
                        .chunks(layout.cols)
                        .map(|chunk| InputRow {
                            buttons: ModelRc::new(VecModel::from(chunk.to_vec())),
                        })
                        .collect();

                    // Update UI with new inputs
                    if let Some(ui_instance) = restart_ui.upgrade() {
                        // If switch was just configured, hide setup screen
                        if switch_now_configured {
                            info!("Switch IP configured, hiding setup screen");
                            ui_instance.set_show_setup(false);
                        }

                        let rows_model = ModelRc::new(VecModel::from(input_rows));
                        ui_instance.set_input_rows(rows_model);
                        ui_instance.set_button_size(layout.button_size.into());
                        info!("Inputs and images reloaded successfully");
                    }
                }
            },
        );

        // Run the UI (blocking call)
        info!("Starting UI event loop");
        ui.run()?;

        Ok(())
    }
}
