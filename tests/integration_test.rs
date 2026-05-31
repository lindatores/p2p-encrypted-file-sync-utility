//! integration_test.rs
//! Defines integration tests for the P2PSync utility.

use p2psync::{config::AppConfig, error::AppError, sync, crypto};
use std::{collections::HashMap, path::PathBuf, fs};
use tokio::runtime::Runtime;

// Helper to create a temporary directory for tests
fn create_temp_dir(test_name: &str) -> PathBuf {
    let mut temp_dir = std::env::temp_dir();
    temp_dir.push("p2psync_test");
    temp_dir.push(test_name);
    if temp_dir.exists() {
        fs::remove_dir_all(&temp_dir).unwrap();
    }
    fs::create_dir_all(&temp_dir).unwrap();
    temp_dir
}

#[test]
fn test_directory_scan() -> Result<(), AppError> {
    let rt = Runtime::new().unwrap();
    rt.block_on(async {
        let test_dir = create_temp_dir("test_directory_scan");
        fs::write(test_dir.join("file1.txt"), b"hello")?;
        fs::create_dir(test_dir.join("subdir"))?;
        fs::write(test_dir.join("subdir/file2.txt"), b"world")?;

        let scanned_files = sync::scan_directory(&test_dir).await?;

        assert!(scanned_files.contains_key(&PathBuf::from("file1.txt")));
        assert!(scanned_files.contains_key(&PathBuf::from("subdir/file2.txt")));
        assert!(scanned_files.contains_key(&PathBuf::from("subdir")));

        let file1_meta = scanned_files.get(&PathBuf::from("file1.txt")).unwrap();
        assert_eq!(file1_meta.size, 5);
        assert!(!file1_meta.hash.is_empty());

        fs::remove_dir_all(&test_dir)?;
        Ok(())
    })
}

#[test]
fn test_compare_states_initial_sync() -> Result<(), AppError> {
    let rt = Runtime::new().unwrap();
    rt.block_on(async {
        let local_state = HashMap::new(); // Empty local

        let mut remote_state = HashMap::new();
        remote_state.insert(PathBuf::from("remote_file.txt"), sync::FileMetadata {
            path: PathBuf::from("remote_file.txt"),
            hash: "somehash".to_string(),
            last_modified: 100,
            size: 10,
            is_dir: false,
        });

        let (updates_to_apply, paths_to_request) = sync::compare_states(&local_state, &remote_state);

        assert_eq!(updates_to_apply.len(), 1);
        assert_eq!(paths_to_request.len(), 1);
        assert_eq!(paths_to_request[0], PathBuf::from("remote_file.txt"));

        Ok(())
    })
}

#[test]
fn test_compare_states_update_remote_newer() -> Result<(), AppError> {
    let rt = Runtime::new().unwrap();
    rt.block_on(async {
        let mut local_state = HashMap::new();
        local_state.insert(PathBuf::from("file.txt"), sync::FileMetadata {
            path: PathBuf::from("file.txt"),
            hash: "oldhash".to_string(),
            last_modified: 100,
            size: 5,
            is_dir: false,
        });

        let mut remote_state = HashMap::new();
        remote_state.insert(PathBuf::from("file.txt"), sync::FileMetadata {
            path: PathBuf::from("file.txt"),
            hash: "newhash".to_string(), // Different hash
            last_modified: 101, // Newer timestamp
            size: 10,
            is_dir: false,
        });

        let (updates_to_apply, paths_to_request) = sync::compare_states(&local_state, &remote_state);

        assert_eq!(updates_to_apply.len(), 1);
        assert_eq!(paths_to_request.len(), 1);

        Ok(())
    })
}

#[test]
fn test_apply_updates_file_creation() -> Result<(), AppError> {
    let rt = Runtime::new().unwrap();
    rt.block_on(async {
        let test_dir = create_temp_dir("test_apply_updates_file_creation");
        let encryption_key = crypto::generate_encryption_key();

        let file_path = PathBuf::from("new_file.txt");
        let original_content = b"This is new content.";
        let (encrypted_content, nonce) = crypto::encrypt(&encryption_key, original_content.as_ref())?;

        let mut encrypted_data_map = HashMap::new();
        encrypted_data_map.insert(file_path.clone(), (encrypted_content, nonce));

        let updates = vec![sync::FileMetadata {
            path: file_path.clone(),
            hash: "somehash".to_string(),
            last_modified: 200,
            size: original_content.len() as u64,
            is_dir: false,
        }];

        sync::apply_updates(&test_dir, updates, encrypted_data_map, &encryption_key).await?;

        let created_file_path = test_dir.join(&file_path);
        assert!(created_file_path.exists());
        assert_eq!(fs::read(&created_file_path)?, original_content.to_vec());

        fs::remove_dir_all(&test_dir)?;
        Ok(())
    })
}
