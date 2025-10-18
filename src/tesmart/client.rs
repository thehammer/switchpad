use super::protocol::{Command, Response};
use anyhow::{Context, Result};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::Mutex;
use tokio::time::{sleep, Duration};
use tracing::{debug, error, info, warn};

#[derive(Clone)]
pub struct TesmartClient {
    address: String,
    stream: Arc<Mutex<Option<TcpStream>>>,
}

impl TesmartClient {
    pub fn new(ip: &str, port: u16) -> Self {
        Self {
            address: format!("{}:{}", ip, port),
            stream: Arc::new(Mutex::new(None)),
        }
    }

    pub async fn connect(&self) -> Result<()> {
        let mut stream_guard = self.stream.lock().await;

        if stream_guard.is_some() {
            debug!("Already connected to {}", self.address);
            return Ok(());
        }

        info!("Connecting to TESmart switch at {}", self.address);

        let stream = TcpStream::connect(&self.address)
            .await
            .context(format!("Failed to connect to {}", self.address))?;

        info!("Successfully connected to {}", self.address);
        *stream_guard = Some(stream);

        Ok(())
    }

    pub async fn disconnect(&self) {
        let mut stream_guard = self.stream.lock().await;
        if stream_guard.is_some() {
            info!("Disconnecting from {}", self.address);
            *stream_guard = None;
        }
    }

    pub async fn is_connected(&self) -> bool {
        self.stream.lock().await.is_some()
    }

    pub async fn send_command(&self, command: Command) -> Result<Response> {
        let mut retries = 0;
        const MAX_RETRIES: u32 = 3;

        loop {
            match self.try_send_command(&command).await {
                Ok(response) => return Ok(response),
                Err(e) => {
                    retries += 1;
                    if retries >= MAX_RETRIES {
                        return Err(e).context(format!(
                            "Failed to send command after {} retries",
                            MAX_RETRIES
                        ));
                    }

                    warn!(
                        "Command failed (attempt {}/{}): {}. Reconnecting...",
                        retries, MAX_RETRIES, e
                    );

                    // Disconnect and try to reconnect
                    self.disconnect().await;
                    sleep(Duration::from_millis(500)).await;

                    if let Err(conn_err) = self.connect().await {
                        error!("Reconnection failed: {}", conn_err);
                        continue;
                    }
                }
            }
        }
    }

    async fn try_send_command(&self, command: &Command) -> Result<Response> {
        let mut stream_guard = self.stream.lock().await;

        let stream = stream_guard
            .as_mut()
            .context("Not connected to TESmart switch")?;

        let bytes = command.to_bytes();
        debug!("Sending command: {:?} -> {:02X?}", command, bytes);

        stream
            .write_all(&bytes)
            .await
            .context("Failed to write command to stream")?;

        // TESmart switches send responses in multiple packets:
        // 1. First packet: prefix (0xAA 0xBB 0x03)
        // 2. Second packet: command type + data (+ sometimes suffix)
        // We need to read both packets and combine them

        let mut combined_response = Vec::new();

        // Read first packet
        let mut response_buf = vec![0u8; 64];
        let n = tokio::time::timeout(Duration::from_millis(500), stream.read(&mut response_buf))
            .await
            .context("Timeout waiting for first response packet")?
            .context("Failed to read first response packet")?;

        if n == 0 {
            return Err(anyhow::anyhow!("Connection closed by remote"));
        }

        combined_response.extend_from_slice(&response_buf[..n]);
        debug!("Received packet 1 ({} bytes): {:02X?}", n, &response_buf[..n]);

        // Check if we need to read a second packet
        // Responses come in two packets:
        // - Switch/set commands: [0xAA, 0xBB, 0x03] (3 bytes)
        // - Query responses: [0xAA, 0xBB, 0x03, 0x11] (4 bytes) then [DATA]
        let needs_second_packet = (n == 3 && &response_buf[..3] == [0xAA, 0xBB, 0x03])
            || (n == 4 && &response_buf[..4] == [0xAA, 0xBB, 0x03, 0x11]);

        if needs_second_packet {
            debug!("Got prefix packet, reading data packet...");

            let mut data_buf = vec![0u8; 64];
            match tokio::time::timeout(Duration::from_millis(500), stream.read(&mut data_buf)).await {
                Ok(Ok(n2)) if n2 == 0 => {
                    debug!("Second packet was empty, using prefix only");
                }
                Ok(Ok(n2)) => {
                    debug!("Received packet 2 ({} bytes): {:02X?}", n2, &data_buf[..n2]);
                    combined_response.extend_from_slice(&data_buf[..n2]);
                }
                Ok(Err(e)) => {
                    debug!("Error reading second packet: {}, using prefix only", e);
                }
                Err(_) => {
                    debug!("Timeout reading second packet, using prefix only");
                }
            }
        }

        debug!("Combined response ({} bytes): {:02X?}", combined_response.len(), combined_response);

        let response = Response::from_bytes_with_command(&combined_response, command);
        debug!("Parsed response: {:?}", response);

        Ok(response)
    }

    pub async fn switch_input(&self, input: u8) -> Result<()> {
        if input < 1 || input > 16 {
            return Err(anyhow::anyhow!("Invalid input: {} (must be 1-16)", input));
        }

        info!("Switching to input {}", input);
        let response = self.send_command(Command::SwitchInput(input)).await?;

        match response {
            Response::Ack => {
                info!("Successfully switched to input {}", input);
                Ok(())
            }
            Response::Error(e) => Err(anyhow::anyhow!("Switch failed: {}", e)),
            _ => Err(anyhow::anyhow!("Unexpected response: {:?}", response)),
        }
    }

    pub async fn get_active_input(&self) -> Result<u8> {
        debug!("Querying active input");
        let response = self.send_command(Command::QueryActive).await?;

        match response {
            Response::ActiveInput(input) => {
                debug!("Active input: {}", input);
                Ok(input)
            }
            Response::Error(e) => Err(anyhow::anyhow!("Query failed: {}", e)),
            _ => Err(anyhow::anyhow!("Unexpected response: {:?}", response)),
        }
    }

    pub async fn set_buzzer(&self, enabled: bool) -> Result<()> {
        info!("Setting buzzer: {}", if enabled { "on" } else { "off" });
        let response = self.send_command(Command::SetBuzzer(enabled)).await?;

        match response {
            Response::Ack => {
                info!("Buzzer set to: {}", if enabled { "on" } else { "off" });
                Ok(())
            }
            Response::Error(e) => Err(anyhow::anyhow!("Set buzzer failed: {}", e)),
            _ => Err(anyhow::anyhow!("Unexpected response: {:?}", response)),
        }
    }
}
