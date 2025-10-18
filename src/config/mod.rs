use serde::{Deserialize, Serialize};
use std::path::Path;
use anyhow::{Context, Result};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub switch: SwitchConfig,
    pub display: DisplayConfig,
    pub inputs: Vec<InputConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwitchConfig {
    pub ip_address: Option<String>,
    pub port: u16,
    pub model: SwitchModel,
    pub polling_interval_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SwitchModel {
    #[serde(rename = "8x1")]
    EightByOne,
    #[serde(rename = "16x1")]
    SixteenByOne,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisplayConfig {
    pub brightness: u8,
    pub timeout_seconds: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InputConfig {
    pub id: u8,
    pub label: String,
    pub enabled: bool,
    pub image_path: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            switch: SwitchConfig {
                ip_address: None,  // No default IP - user must configure
                port: 5000,
                model: SwitchModel::SixteenByOne,
                polling_interval_ms: 1000,
            },
            display: DisplayConfig {
                brightness: 100,
                timeout_seconds: None,
            },
            inputs: (1..=16)
                .map(|i| InputConfig {
                    id: i,
                    label: format!("Input {}", i),
                    enabled: true,
                    image_path: None,
                })
                .collect(),
        }
    }
}

impl Config {
    /// Minimum allowed polling interval in milliseconds to avoid network warnings
    pub const MIN_POLLING_INTERVAL_MS: u64 = 500;

    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self> {
        let content = std::fs::read_to_string(&path)
            .context("Failed to read config file")?;
        let mut config: Config = toml::from_str(&content)
            .context("Failed to parse config file")?;

        // Validate and enforce minimum polling interval
        config.validate_and_fix();

        Ok(config)
    }

    pub fn save<P: AsRef<Path>>(&self, path: P) -> Result<()> {
        let content = toml::to_string_pretty(self)
            .context("Failed to serialize config")?;
        std::fs::write(&path, content)
            .context("Failed to write config file")?;
        Ok(())
    }

    /// Validates config and fixes any invalid values
    pub fn validate_and_fix(&mut self) {
        // Enforce minimum polling interval
        if self.switch.polling_interval_ms < Self::MIN_POLLING_INTERVAL_MS {
            tracing::warn!(
                "Polling interval {}ms is below minimum {}ms, adjusting to minimum",
                self.switch.polling_interval_ms,
                Self::MIN_POLLING_INTERVAL_MS
            );
            self.switch.polling_interval_ms = Self::MIN_POLLING_INTERVAL_MS;
        }
    }
}
