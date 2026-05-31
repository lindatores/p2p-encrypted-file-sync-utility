//! error.rs
//! Defines custom error types for the P2PSync application.

use thiserror::Error;

#[derive(Error, Debug)]
pub enum AppError {
    #[error("Configuration error: {0}")]
    ConfigError(String),

    #[error("Network error: {0}")]
    NetworkError(String),

    #[error("Cryptographic error: {0}")]
    CryptoError(String),

    #[error("Synchronization error: {0}")]
    SyncError(String),

    #[error("Invalid path provided: {0}")]
    InvalidPath(String),

    #[error("I/O error: {0}")]
    IoError(#[from] std::io::Error),

    #[error("Serialization/Deserialization error: {0}")]
    SerdeError(#[from] serde_json::Error),

    #[error("Libp2p error: {0}")]
    Libp2pError(#[from] libp2p::core::either::Error<std::io::Error>),

    #[error("Unexpected error: {0}")]
    Other(String),
}
