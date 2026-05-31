//! crypto.rs
//! Provides cryptographic utilities for key generation, encryption, and decryption.

use crate::error::AppError;
use aes_gcm::{
    aead::{Aead, KeyInit, Nonce, OsRng},
    Aes256Gcm,
    Key,
};
use rand::RngCore;
use zeroize::Zeroizing;
use hex;

/// Generates a new cryptographically secure AES-256 key.
/// The key is returned as a `Zeroizing` byte array to ensure it's zeroed out when dropped.
pub fn generate_encryption_key() -> Zeroizing<[u8; 32]> {
    let mut key_bytes = [0u8; 32];
    OsRng.fill_bytes(&mut key_bytes);
    Zeroizing::new(key_bytes)
}

/// Encrypts data using AES-256 GCM with a given key.
/// Returns the ciphertext and the nonce used.
/// The key must be 32 bytes long (AES-256).
pub fn encrypt(
    key_bytes: &[u8],
    data: &[u8],
) -> Result<(Vec<u8>, Vec<u8>), AppError> {
    let key = Key::<Aes256Gcm>::from_slice(key_bytes);
    let cipher = Aes256Gcm::new(key);

    let mut nonce_bytes = [0u8; 12]; // GCM nonces are typically 12 bytes
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let ciphertext = cipher
        .encrypt(nonce, data)
        .map_err(|e| AppError::CryptoError(format!("Encryption failed: {}", e)))?;

    Ok((ciphertext, nonce_bytes.to_vec()))
}

/// Decrypts data using AES-256 GCM with a given key and nonce.
/// Returns the plaintext data.
/// The key must be 32 bytes long, and the nonce 12 bytes.
pub fn decrypt(
    key_bytes: &[u8],
    ciphertext: &[u8],
    nonce_bytes: &[u8],
) -> Result<Vec<u8>, AppError> {
    let key = Key::<Aes256Gcm>::from_slice(key_bytes);
    let cipher = Aes256Gcm::new(key);

    let nonce = Nonce::from_slice(nonce_bytes);

    let plaintext = cipher
        .decrypt(nonce, ciphertext)
        .map_err(|e| AppError::CryptoError(format!("Decryption failed: {}", e)))?;

    Ok(plaintext)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encryption_decryption() -> Result<(), AppError> {
        let key = generate_encryption_key();
        let original_data = b"This is a secret message.";

        let (ciphertext, nonce) = encrypt(&key, original_data)?;
        assert_ne!(original_data.to_vec(), ciphertext);

        let decrypted_data = decrypt(&key, &ciphertext, &nonce)?;
        assert_eq!(original_data.to_vec(), decrypted_data);

        Ok(())
    }

    #[test]
    fn test_decryption_failure_wrong_key() -> Result<(), AppError> {
        let key1 = generate_encryption_key();
        let key2 = generate_encryption_key(); // Different key
        let original_data = b"Test data.";

        let (ciphertext, nonce) = encrypt(&key1, original_data)?;

        let result = decrypt(&key2, &ciphertext, &nonce);
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), AppError::CryptoError(_)));

        Ok(())
    }

    #[test]
    fn test_decryption_failure_wrong_nonce() -> Result<(), AppError> {
        let key = generate_encryption_key();
        let original_data = b"Test data.";

        let (ciphertext, _nonce) = encrypt(&key, original_data)?;
        let mut wrong_nonce = [0u8; 12];
        OsRng.fill_bytes(&mut wrong_nonce); // Random, incorrect nonce

        let result = decrypt(&key, &ciphertext, &wrong_nonce);
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), AppError::CryptoError(_)));

        Ok(())
    }
}
