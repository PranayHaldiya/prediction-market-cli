use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub path: PathBuf,
    pub data: ConfigFile,
}

impl AppConfig {
    pub fn load() -> Result<Self> {
        let path = default_config_path();
        let data = if path.exists() {
            let raw = fs::read_to_string(&path)?;
            toml::from_str(&raw)?
        } else {
            ConfigFile::default()
        };

        Ok(Self { path, data })
    }

    pub fn save(&self) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }

        let raw = toml::to_string_pretty(&self.data).context("failed to serialize config")?;
        fs::write(&self.path, raw).context("failed to write config file")?;
        Ok(())
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConfigFile {
    pub default_data_provider: Option<String>,
    pub default_execution_venue: Option<String>,
    pub predexon_api_key: Option<String>,
    pub predexon_trading_api_key: Option<String>,
    pub predexon_user_id: Option<String>,
    pub max_order_notional_usdc: Option<f64>,
    pub max_order_shares: Option<f64>,
    pub max_market_exposure_usdc: Option<f64>,
    pub max_market_shares: Option<f64>,
    pub allowed_execution_venues: Option<Vec<String>>,
}

pub fn default_config_path() -> PathBuf {
    if let Some(dir) = std::env::var_os("PMX_CONFIG_DIR") {
        let mut base = PathBuf::from(dir);
        base.push("config.toml");
        return base;
    }

    let mut base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    base.push("pmx");
    base.push("config.toml");
    base
}
