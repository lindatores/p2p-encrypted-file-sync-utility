//! sync.rs
//! Handles the core file synchronization logic, including directory scanning,
//! change detection, conflict resolution, and coordinating with network/crypto modules.

use crate::{config::AppConfig, crypto, error::AppError, network::NetworkCommander};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use sha2::{Digest, Sha256};
use walkdir::WalkDir;
use tokio::sync::mpsc;
use notify::{Watcher, RecursiveMode, RecommendedWatcher};

/// Represents metadata for a file or directory.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileMetadata {
    pub path: PathBuf,
    pub hash: String, // SHA256 hash of file content
    pub last_modified: u64, // Unix timestamp in seconds
    pub size: u64,
    pub is_dir: bool,
}

/// Enum for messages exchanged between peers to coordinate synchronization.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SyncMessage {
    /// Announce local changes, typically a list of `FileMetadata`.
    UpdateAnnouncement {
        peer_id: String,
        metadata: HashMap<PathBuf, FileMetadata>,
    },
    /// Request a specific file's content.
    FileRequest {
        peer_id: String,
        path: PathBuf,
    },
    /// Response with encrypted file content.
    FileResponse {
        peer_id: String,
        path: PathBuf,
        encrypted_content: Vec<u8>,
        nonce: Vec<u8>,
    },
    // More message types could be added for delete, rename, conflict resolution, etc.
}

/// Scans a directory and builds a map of file paths to their metadata.
pub async fn scan_directory(path: &Path) -> Result<HashMap<PathBuf, FileMetadata>, AppError> {
    let mut metadata_map = HashMap::new();
    for entry in WalkDir::new(path).into_iter().filter_map(|e| e.ok()) {
        let entry_path = entry.path().to_path_buf();
        let relative_path = entry_path.strip_prefix(path)
            .map_err(|e| AppError::SyncError(format!("Failed to strip prefix: {}", e)))?;

        let file_type = entry.file_type();
        let is_dir = file_type.is_dir();

        let last_modified = entry.metadata()?.modified()? // SystemTime
            .duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();

        let mut hash = String::new();
        let mut size = 0;

        if file_type.is_file() {
            let mut file = fs::File::open(&entry_path)?;
            let mut hasher = Sha256::new();
            std::io::copy(&mut file, &mut hasher)?;
            hash = hex::encode(hasher.finalize());
            size = file.metadata()?.len();
        }

        metadata_map.insert(
            relative_path.to_path_buf(),
            FileMetadata {
                path: relative_path.to_path_buf(),
                hash,
                last_modified,
                size,
                is_dir,
            },
        );
    }
    Ok(metadata_map)
}

/// Compares local and remote metadata and identifies changes.
/// Returns a tuple of (files_to_update_locally, files_to_request_from_remote).
pub fn compare_states(
    local_state: &HashMap<PathBuf, FileMetadata>,
    remote_state: &HashMap<PathBuf, FileMetadata>,
) -> (Vec<FileMetadata>, Vec<PathBuf>) {
    let mut files_to_update_locally = Vec::new();
    let mut files_to_request_from_remote = Vec::new();

    // Identify files that are in remote but not local, or are different
    for (remote_path, remote_meta) in remote_state {
        match local_state.get(remote_path) {
            Some(local_meta) => {
                if remote_meta.hash != local_meta.hash || remote_meta.last_modified > local_meta.last_modified {
                    // Remote file is different or newer, needs update
                    files_to_update_locally.push(remote_meta.clone());
                    files_to_request_from_remote.push(remote_path.clone());
                }
            }
            None => {
                // File exists remotely but not locally, needs to be created/copied
                files_to_update_locally.push(remote_meta.clone());
                files_to_request_from_remote.push(remote_path.clone());
            }
        }
    }

    // TODO: Handle deletions (files in local but not remote) and conflicts more robustly

    (files_to_update_locally, files_to_request_from_remote)
}

/// Applies a list of file updates to the local file system.
/// This function would involve decrypting and writing files.
pub async fn apply_updates(
    base_dir: &Path,
    updates: Vec<FileMetadata>,
    encrypted_file_data: HashMap<PathBuf, (Vec<u8>, Vec<u8>)>, // path -> (ciphertext, nonce)
    encryption_key: &[u8],
) -> Result<(), AppError> {
    log::info!("Applying {} updates to {:?}", updates.len(), base_dir);

    for meta in updates {
        let full_path = base_dir.join(&meta.path);
        if meta.is_dir {
            fs::create_dir_all(&full_path)?;
        } else {
            let (ciphertext, nonce) = encrypted_file_data.get(&meta.path)
                .ok_or_else(|| AppError::SyncError(format!("Missing encrypted data for path: {:?}", meta.path)))?;
            let plaintext = crypto::decrypt(encryption_key, ciphertext, nonce)?;

            if let Some(parent) = full_path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&full_path, plaintext)?;
            log::info!("Updated file: {:?}", full_path);
        }
    }
    Ok(())
}

/// Starts the main synchronization process.
/// This includes starting the P2P network, monitoring local directories,
/// and processing incoming sync messages.
pub async fn start_sync_process(config: AppConfig) -> Result<(), AppError> {
    log::info!("P2PSync process started for Peer ID: {}", config.peer_id);
    let encryption_key_bytes = hex::decode(&config.encryption_key)
        .map_err(|e| AppError::CryptoError(format!("Invalid encryption key hex: {}", e)))?;

    let (tx_sync_messages, mut rx_sync_messages) = mpsc::channel::<SyncMessage>(100);
    let tx_network_commander = tx_sync_messages.clone(); // Clone for network module to send updates

    // Start the P2P network node in a separate task
    let network_config = config.clone();
    tokio::spawn(async move {
        if let Err(e) = crate::network::start_p2p_node(network_config, tx_network_commander).await {
            log::error!("P2P Network failed: {}", e);
        }
    });

    // Initialize file watcher
    let watcher_config = config.clone();
    let mut watcher = RecommendedWatcher::new(move |event: Result<notify::Event, notify::Error>| {
        match event {
            Ok(event) => {
                log::debug!("Filesystem event: {:?}", event.kind);
                // Here, you'd typically re-scan affected directories and publish an update.
                // For simplicity, we'll just log and assume periodic full scans or a more complex event handling.
                // For a real-world app, this would trigger a re-scan of relevant `config.sync_dirs`
                // and then publishing a `SyncMessage::UpdateAnnouncement`.
            }
            Err(e) => log::error!("Watch error: {:?}", e),
        }
    }, notify::Config::default())
    .map_err(|e| AppError::SyncError(format!("Failed to create file watcher: {}", e)))?;

    for dir in &config.sync_dirs {
        watcher.watch(dir.as_ref(), RecursiveMode::Recursive)
            .map_err(|e| AppError::SyncError(format!("Failed to watch directory {:?}: {}", dir, e)))?;
        log::info!("Watching directory: {:?}", dir);
    }

    // Main sync loop
    loop {
        tokio::select! {
            // Process incoming sync messages from the network
            Some(message) = rx_sync_messages.recv() => {
                log::info!("Received sync message: {:?}", message);
                match message {
                    SyncMessage::UpdateAnnouncement { peer_id: remote_peer_id, metadata: remote_state } => {
                        log::info!("Received UpdateAnnouncement from {}. Processing updates...", remote_peer_id);
                        for base_dir in &config.sync_dirs {
                            let local_state = scan_directory(base_dir).await?;
                            let (updates_to_apply, paths_to_request) = compare_states(&local_state, &remote_state);

                            if !updates_to_apply.is_empty() {
                                log::info!("Identified {} files to update locally for base_dir {:?}.", updates_to_apply.len(), base_dir);
                                // In a real system, you would now send FileRequest messages for `paths_to_request`
                                // and then call `apply_updates` once you receive the `FileResponse` messages.
                                log::warn!("File content requests and application are not fully implemented. Identified updates: {:?}", updates_to_apply.len());
                                // Placeholder for requesting file content:
                                for path in paths_to_request {
                                    log::info!("Would request file {:?} from peer {}", path, remote_peer_id);
                                    // tx_sync_messages.send(SyncMessage::FileRequest { peer_id: config.peer_id.clone(), path }).await?;
                                }
                            }
                        }
                    },
                    SyncMessage::FileRequest { peer_id: requester_peer_id, path } => {
                        log::info!("Received FileRequest for {:?} from {}", path, requester_peer_id);
                        // Here, locate the file, encrypt its content, and send a FileResponse.
                        // For simplicity, we'll assume the path is relative to the first sync_dir.
                        if let Some(base_dir) = config.sync_dirs.first() {
                            let full_path = base_dir.join(&path);
                            if full_path.is_file() {
                                let content = fs::read(&full_path)?;
                                let (encrypted_content, nonce) = crypto::encrypt(&encryption_key_bytes, &content)?;
                                log::info!("Sending FileResponse for {:?} to {}", path, requester_peer_id);
                                // This should be sent back to the specific `requester_peer_id`
                                // via a direct message channel, not Gossipsub.
                                // For this example, we'll just log.
                                // tx_sync_messages.send(SyncMessage::FileResponse { ... }).await?;
                            } else {
                                log::warn!("Requested file not found: {:?}", full_path);
                            }
                        }
                    },
                    SyncMessage::FileResponse { peer_id: sender_peer_id, path, encrypted_content, nonce } => {
                        log::info!("Received FileResponse for {:?} from {}", path, sender_peer_id);
                        // This is where you'd typically decrypt and write the file.
                        if let Some(base_dir) = config.sync_dirs.first() {
                            let full_path = base_dir.join(&path);
                            if let Some(parent) = full_path.parent() {
                                fs::create_dir_all(parent)?;
                            }
                            let plaintext = crypto::decrypt(&encryption_key_bytes, &encrypted_content, &nonce)?;
                            fs::write(&full_path, plaintext)?;
                            log::info!("File {:?} written successfully.", full_path);
                        }
                    }
                }
            }
            // Periodically scan local directories and announce updates
            _ = tokio::time::sleep(Duration::from_secs(60)) => {
                log::info!("Performing periodic directory scan and announcing updates.");
                let network_commander = crate::network::P2PSyncNetworkCommander::new(); // Placeholder

                for base_dir in &config.sync_dirs {
                    let local_state = scan_directory(base_dir).await?;
                    let update_msg = SyncMessage::UpdateAnnouncement {
                        peer_id: config.peer_id.clone(),
                        metadata: local_state,
                    };
                    // In a real app, `network_commander` would send this to the swarm's gossipsub behaviour.
                    network_commander.publish_sync_message(update_msg).await?;
                }
            }
        }
    }
}
