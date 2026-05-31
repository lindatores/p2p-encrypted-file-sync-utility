//! config.rs
//! Handles application configuration loading, saving, and management.

use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::{path::{PathBuf, Path}, fs};
use dirs::config_dir;

/// Structure to hold the application's configuration.
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AppConfig {
    /// Unique Peer ID for this P2PSync instance.
    pub peer_id: String,
    /// Identity keypair for libp2p, protobuf encoded.
    pub identity_keypair: Option<Vec<u8>>,
    /// Hex-encoded master encryption key for file data.
    /// This key is used to derive session keys for file transfers.
    pub encryption_key: String,
    /// List of directories to be synchronized.
    pub sync_dirs: Vec<PathBuf>,
    /// List of known peer IDs to try connecting to.
    pub known_peers: Vec<String>,
}

impl AppConfig {
    /// Creates a new default AppConfig instance.
    pub fn new() -> Self {
        AppConfig {
            peer_id: String::new(),
            identity_keypair: None,
            encryption_key: String::new(),
            sync_dirs: Vec::new(),
            known_peers: Vec::new(),
        }
    }

    /// Returns the default path for the configuration file.
    fn default_config_path() -> Result<PathBuf, AppError> {
        let mut config_path = config_dir()
            .ok_or_else(|| AppError::ConfigError("Could not determine config directory.".to_string()))?;
        config_path.push("p2psync");
        config_path.push("config.json");
        Ok(config_path)
    }

    /// Loads the configuration from the default path.
    pub fn load() -> Result<Self, AppError> {
        let config_file_path = Self::default_config_path()?;
        if !config_file_path.exists() {
            log::info!("Config file not found at {:?}. Initializing a new configuration.", config_file_path);
            let new_config = AppConfig::new();
            new_config.save()?;
            return Ok(new_config);
        }

        let config_str = fs::read_to_string(&config_file_path)
            .map_err(|e| AppError::ConfigError(format!("Failed to read config file: {}", e)))?;
        let config: AppConfig = serde_json::from_str(&config_str)
            .map_err(|e| AppError::ConfigError(format!("Failed to parse config file: {}", e)))?;
        log::info!("Configuration loaded from {:?}", config_file_path);
        Ok(config)
    }

    /// Saves the current configuration to the default path.
    pub fn save(&self) -> Result<(), AppError> {
        let config_file_path = Self::default_config_path()?;
        let parent_dir = config_file_path.parent()
            .ok_or_else(|| AppError::ConfigError("Invalid config file path.".to_string()))?;

        if !parent_dir.exists() {
            fs::create_dir_all(parent_dir)
                .map_err(|e| AppError::ConfigError(format!("Failed to create config directory: {}", e)))?;
        }

        let config_str = serde_json::to_string_pretty(self)
            .map_err(|e| AppError::ConfigError(format!("Failed to serialize config: {}", e)))?;
        fs::write(&config_file_path, config_str)
            .map_err(|e| AppError::ConfigError(format!("Failed to write config file: {}", e)))?;
        log::info!("Configuration saved to {:?}", config_file_path);
        Ok(())
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self::new()
    }
}
