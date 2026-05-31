//! main.rs
//! Main entry point for the P2P Encrypted File Sync Utility (p2psync).
//! Handles command-line argument parsing and dispatches to core logic.

use clap::{Parser, Subcommand};
use p2psync::{
    config::AppConfig,
    error::AppError,
    network,
    sync,
};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[clap(
    author,
    version,
    about = "A P2P Encrypted File Sync Utility in Rust.",
    long_about = "P2PSync provides secure, end-to-end encrypted file synchronization between trusted peer devices without central servers."
)]
pub struct Args {
    #[clap(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Initializes the P2PSync node, generating a Peer ID and encryption key.
    Init {},
    /// Adds a directory to be synchronized with peers.
    Add {
        /// Path to the directory to add.
        #[clap(value_parser)]
        path: PathBuf,
    },
    /// Starts the P2P synchronization process, monitoring directories for changes.
    Sync {},
    /// Lists all directories currently configured for synchronization.
    List {},
}

#[tokio::main]
async fn main() -> Result<(), AppError> {
    // Initialize logging
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .init();

    let args = Args::parse();

    match &args.command {
        Commands::Init {} => {
            log::info!("Initializing P2PSync node...");
            let mut config = AppConfig::load().unwrap_or_else(|_| AppConfig::new());
            if config.peer_id.is_empty() {
                let (peer_id, keypair) = network::generate_peer_id();
                config.peer_id = peer_id.to_string();
                config.identity_keypair = Some(keypair.to_protobuf_encoding()?);
                log::info!("Generated new Peer ID: {}", config.peer_id);
            } else {
                log::info!("Existing Peer ID found: {}", config.peer_id);
            }

            // Prompt for encryption key if not set
            if config.encryption_key.is_empty() {
                log::info!("No encryption key found. Generating a new one...");
                let new_key = p2psync::crypto::generate_encryption_key();
                config.encryption_key = hex::encode(new_key.as_slice());
                log::info!("Generated new encryption key. PLEASE SAVE THIS KEY SECURELY: {}", config.encryption_key);
            } else {
                log::info!("Using existing encryption key.");
            }

            config.save()?;
            log::info!("P2PSync node initialized successfully.");
        }
        Commands::Add { path } => {
            log::info!("Adding directory for synchronization: {:?}", path);
            if !path.is_dir() {
                return Err(AppError::InvalidPath(format!("Path is not a directory: {:?}", path)));
            }
            let mut config = AppConfig::load()?;
            if !config.sync_dirs.contains(path) {
                config.sync_dirs.push(path.clone());
                config.save()?;
                log::info!("Directory '{:?}' added to sync list.", path);
            } else {
                log::warn!("Directory '{:?}' is already in the sync list.", path);
            }
        }
        Commands::Sync {} => {
            log::info!("Starting P2PSync process...");
            let config = AppConfig::load()?;
            if config.sync_dirs.is_empty() {
                log::warn!("No directories configured for synchronization. Use `p2psync add <path>`.");
                return Ok(());
            }
            if config.encryption_key.is_empty() || config.peer_id.is_empty() {
                return Err(AppError::ConfigError("Node not initialized. Run `p2psync init` first.".to_string()));
            }
            sync::start_sync_process(config).await?;
        }
        Commands::List {} => {
            log::info!("Listing synchronized directories:");
            let config = AppConfig::load()?;
            if config.sync_dirs.is_empty() {
                log::info!("No directories configured for synchronization.");
            } else {
                for dir in &config.sync_dirs {
                    log::info!("- {:?}", dir);
                }
            }
        }
    }

    Ok(())
}
