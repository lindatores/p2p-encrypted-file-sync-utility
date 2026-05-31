# P2P Encrypted File Sync Utility (P2PSync)

![Rust Build](https://github.com/your-username/p2p-encrypted-file-sync-utility/actions/workflows/rust.yml/badge.svg)
![Crates.io](https://img.shields.io/crates/v/p2psync.svg)
![License](https://img.shields.io/badge/license-MIT-blue.svg)

## Table of Contents

*   [Introduction](#introduction)
*   [Features](#features)
*   [How it Works](#how-it-works)
*   [Installation](#installation)
    *   [Prerequisites](#prerequisites)
    *   [Build from Source](#build-from-source)
*   [Usage](#usage)
    *   [Initialize](#initialize)
    *   [Add a Directory to Sync](#add-a-directory-to-sync)
    *   [Start Synchronization](#start-synchronization)
    *   [List Synced Directories](#list-synced-directories)
*   [Configuration](#configuration)
*   [Security Considerations](#security-considerations)
*   [Contributing](#contributing)
*   [License](#license)
*   [Contact](#contact)

## Introduction

P2PSync is a decentralized, peer-to-peer file synchronization utility designed to provide a secure and private way to keep your files in sync across multiple devices. Leveraging the power of Rust for performance and reliability, and `libp2p` for robust P2P networking, P2PSync ensures that your data is encrypted end-to-end before being transferred, guaranteeing privacy even on untrusted networks.

Unlike cloud-based solutions, P2PSync gives you complete control over your data by eliminating reliance on central servers. Your files are exchanged directly between your trusted devices.

## Features

*   **Peer-to-Peer Synchronization**: Direct file transfer between your devices without intermediary servers.
*   **End-to-End Encryption**: All data is encrypted using AES-256 GCM before transmission, ensuring confidentiality.
*   **Cryptographically Secure Hashing**: Files are hashed using SHA256 to detect changes and ensure data integrity.
*   **Automatic Conflict Resolution**: Basic conflict resolution mechanisms (e.g., last-modified wins) to handle concurrent file changes.
*   **Directory Monitoring**: Watch for file system changes to trigger automatic synchronization.
*   **User-Friendly CLI**: Simple command-line interface for easy setup and management.
*   **Cross-Platform**: Built with Rust, designed to run on various operating systems.

## How it Works

1.  **Initialization**: Each P2PSync instance generates a unique peer ID and a master encryption key (or uses an existing one).
2.  **Configuration**: Users specify directories they wish to synchronize.
3.  **Discovery**: Devices discover each other using `libp2p`'s Kademlia DHT, forming a network of trusted peers.
4.  **Handshake & Authentication**: Peers establish secure, authenticated channels (e.g., using Noise protocol in `libp2p`).
5.  **File Scanning**: Local directories are scanned, and metadata (file paths, hashes, modification times) is collected.
6.  **Comparison & Sync**: Metadata is exchanged between peers. Differences are identified, and files needing synchronization are determined.
7.  **Encrypted Transfer**: When a file needs to be transferred, it is encrypted using a session-specific key derived from the master key, then streamed to the peer. The peer decrypts it upon reception.
8.  **Conflict Resolution**: If both sides have modified the same file, a predefined strategy (e.g., timestamp-based) resolves the conflict.

## Installation

### Prerequisites

To build and run P2PSync, you'll need:

*   [Rust](https://www.rust-lang.org/tools/install) (latest stable version recommended)
*   `cargo` (Rust's package manager, installed with Rust)

### Build from Source

1.  **Clone the repository:**
    ```bash
    git clone https://github.com/your-username/p2p-encrypted-file-sync-utility.git
    cd p2p-encrypted-file-sync-utility
    ```

2.  **Build the project:**
    ```bash
    cargo build --release
    ```

3.  **Run tests (optional):**
    ```bash
    cargo test
    ```

4.  **Install the executable (optional, but recommended for easy access):**
    ```bash
    cargo install --path .
    ```
    This will install `p2psync` to your Cargo bin directory (usually `~/.cargo/bin`), making it available system-wide.

## Usage

Once installed, you can use the `p2psync` command-line utility.

### Initialize

Before using P2PSync, you must initialize your node. This generates a unique peer ID and an encryption key if one doesn't exist.

```bash
p2psync init
```

Upon initialization, you will see your Peer ID. Share this ID with other devices you want to sync with. You will also be prompted to provide or generate an encryption key. **Keep this key secure!**

### Add a Directory to Sync

Add a local directory that you want to include in the synchronization process. You can add multiple directories.

```bash
p2psync add /path/to/your/sync/folder
```

### Start Synchronization

Begin the synchronization process. This command will start the P2P node, discover peers, and continuously monitor your added directories for changes, syncing them with connected peers.

```bash
p2psync sync
```

### List Synced Directories

View all directories currently configured for synchronization.

```bash
p2psync list
```

## Configuration

P2PSync stores its configuration (peer ID, encryption key, synced directories, known peers) in a JSON file, typically located in your system's configuration directory (e.g., `~/.config/p2psync/config.json` on Linux, `%APPDATA%\p2psync\config.json` on Windows). You can manually edit this file for advanced configurations, but it's generally managed through the CLI.

## Security Considerations

*   **Master Encryption Key**: The master encryption key is paramount. If it's lost, you cannot decrypt your files. If it's compromised, an attacker can decrypt your files. Store it securely and consider using a strong passphrase.
*   **Trusted Peers**: Only connect to and exchange data with devices you explicitly trust and own. P2PSync focuses on private syncing between your *own* devices.
*   **Network Security**: While data is encrypted, always be mindful of your local network security. Ensure your firewall is configured correctly.
*   **Data Integrity**: SHA256 hashes are used to verify file integrity during transfer, protecting against accidental corruption. However, this doesn't prevent malicious modification by a compromised peer.

## Contributing

We welcome contributions to P2PSync! If you're interested in improving this utility, please consider:

1.  Forking the repository.
2.  Creating a new branch (`git checkout -b feature/your-feature-name`).
3.  Making your changes and committing them with descriptive messages.
4.  Pushing your branch (`git push origin feature/your-feature-name`).
5.  Opening a Pull Request.

Before submitting, please ensure your code adheres to Rust's best practices, includes appropriate tests, and passes `cargo fmt` and `cargo clippy`.

## License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.

## Contact

If you have any questions, suggestions, or feedback, please open an issue on the [GitHub repository](https://github.com/your-username/p2p-encrypted-file-sync-utility/issues).
