//! lib.rs
//! This crate provides the core functionality for the P2P Encrypted File Sync Utility.
//! It includes modules for configuration, cryptography, network communication, and synchronization logic.

pub mod config;
pub mod crypto;
pub mod error;
pub mod network;
pub mod sync;

pub use anyhow::Result;

/// A placeholder for common utility functions or types that might be globally useful.
pub type SharedKey = zeroize::Zeroizing<[u8; 32]>; // AES-256 key size
