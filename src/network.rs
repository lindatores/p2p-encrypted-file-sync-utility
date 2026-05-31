//! network.rs
//! Manages the P2P network communication using libp2p.
//! Handles peer discovery, connection management, and message passing.

use crate::{config::AppConfig, error::AppError, sync::SyncMessage};
use libp2p::{futures::StreamExt, gossipsub, identity, kad, mdns, swarm::{NetworkBehaviour, SwarmEvent}, PeerId, Swarm, TransportError};
use std::time::Duration;
use async_trait::async_trait;
use tokio::sync::mpsc;

/// Generates a new `PeerId` and its corresponding `identity::Keypair`.
pub fn generate_peer_id() -> (PeerId, identity::Keypair) {
    let keypair = identity::Keypair::generate_ed25519();
    let peer_id = PeerId::from(keypair.public());
    (peer_id, keypair)
}

/// `P2PSyncBehaviour` combines all the necessary `libp2p` behaviours for P2PSync.
#[derive(NetworkBehaviour)]
#[behaviour(to_swarm = "P2PSyncEvent")]
pub struct P2PSyncBehaviour {
    pub gossipsub: gossipsub::Behaviour,
    pub mdns: mdns::tokio::Behaviour,
    pub kademlia: kad::Behaviour,
    // pub request_response: request_response::Behaviour<Request, Response> // For direct file requests
}

#[derive(Debug)]
pub enum P2PSyncEvent {
    Gossipsub(gossipsub::Event),
    Mdns(mdns::Event),
    Kademlia(kad::Event),
    // RequestResponse(request_response::Event<Request, Response>)
}

impl From<gossipsub::Event> for P2PSyncEvent {
    fn from(event: gossipsub::Event) -> Self { P2PSyncEvent::Gossipsub(event) }
}
impl From<mdns::Event> for P2PSyncEvent {
    fn from(event: mdns::Event) -> Self { P2PSyncEvent::Mdns(event) }
}
impl From<kad::Event> for P2PSyncEvent {
    fn from(event: kad::Event) -> Self { P2PSyncEvent::Kademlia(event) }
}

/// Initializes and runs the libp2p swarm for peer discovery and communication.
pub async fn start_p2p_node(
    config: AppConfig,
    tx_sync_messages: mpsc::Sender<SyncMessage>,
) -> Result<(), AppError> {
    let keypair_bytes = config.identity_keypair.ok_or_else(|| AppError::ConfigError("Identity keypair not found. Run `p2psync init`.".to_string()))?;
    let local_key = identity::Keypair::try_from_protobuf_encoding(&keypair_bytes)
        .map_err(|e| AppError::CryptoError(format!("Failed to load identity keypair: {}", e)))?;
    let local_peer_id = PeerId::from(local_key.public());
    log::info!("Local Peer ID: {}", local_peer_id);

    // Create a transport
    let transport = libp2p::development_transport(local_key.clone())
        .await
        .map_err(|e| AppError::NetworkError(format!("Failed to create transport: {:?}", e)))?;

    // Create a Gossipsub topic for announcing file changes
    let gossip_topic = gossipsub::Topic::new("p2psync-updates");

    // Create a Swarm to manage peers and events
    let mut swarm = {
        let message_id_fn = |message: &gossipsub::Message| {
            let mut s = sha2::Sha256::new();
            s.update(&message.data);
            libp2p::gossipsub::MessageId::from(s.finalize().as_ref())
        };
        let gossipsub_config = gossipsub::ConfigBuilder::default()
            .heartbeat_interval(Duration::from_secs(10)) // This is set to 10s.
            .validation_mode(gossipsub::ValidationMode::Strict) // This sets the kind of message validation. The default is Strict (all messages checked by their signature).
            .message_id_fn(message_id_fn) // Content-address messages.
            .build()
            .map_err(|e| AppError::NetworkError(format!("Failed to build Gossipsub config: {}", e)))?;
        let mut gossipsub = gossipsub::Behaviour::new(
            gossipsub::MessageAuthenticity::Signed(local_key.clone()),
            gossipsub_config,
        ).map_err(|e| AppError::NetworkError(format!("Failed to create Gossipsub behaviour: {}", e)))?;
        gossipsub.subscribe(&gossip_topic).map_err(|e| AppError::NetworkError(format!("Failed to subscribe to topic: {}", e)))?;

        let mdns = mdns::tokio::Behaviour::new(
            mdns::Config::default(),
            local_peer_id,
        ).map_err(|e| AppError::NetworkError(format!("Failed to create mDNS behaviour: {}", e)))?;

        let mut kademlia = kad::Behaviour::new(
            local_peer_id, 
            kad::Config::default().set_query_timeout(Duration::from_secs(60))
        );
        // Add known peers to Kademlia DHT for bootstrapping
        for peer_addr in config.known_peers.iter() {
            if let Ok(multiaddr) = peer_addr.parse() {
                kademlia.add_address(&local_peer_id, multiaddr);
            }
        }

        Swarm::new(
            transport,
            P2PSyncBehaviour { gossipsub, mdns, kademlia },
            local_peer_id,
        )
    };

    // Listen on all interfaces
    let addr = "/ip4/0.0.0.0/tcp/0".parse().unwrap();
    swarm.listen_on(addr)
        .map_err(|e| AppError::NetworkError(format!("Failed to listen on address: {}", e)))?;
    log::info!("Listening on: {:?}", swarm.listeners());

    // Event loop for the Swarm
    loop {
        tokio::select! {
            event = swarm.select_next_some() => match event {
                SwarmEvent::NewListenAddr { address, .. } => {
                    log::info!("Local node listening on {:#?}", address);
                }
                SwarmEvent::Behaviour(event) => match event {
                    P2PSyncEvent::Mdns(mdns::Event::Discovered(list)) => {
                        for (peer, addr) in list {
                            log::info!("mDNS discovered peer: {} at {}", peer, addr);
                            swarm.behaviour_mut().gossipsub.add_explicit_peer(&peer);
                            swarm.behaviour_mut().kademlia.add_address(&peer, addr);
                        }
                    },
                    P2PSyncEvent::Mdns(mdns::Event::Expired(list)) => {
                        for (peer, addr) in list {
                            log::info!("mDNS peer expired: {} at {}", peer, addr);
                            swarm.behaviour_mut().gossipsub.remove_explicit_peer(&peer);
                            // Consider removing from Kademlia or handling appropriately
                        }
                    },
                    P2PSyncEvent::Gossipsub(gossipsub::Event::Message { propagation_source, message_id, message }) => {
                        log::debug!(
                            "Received Gossipsub message: {:?} from {:?} with id {:?}",
                            String::from_utf8_lossy(&message.data),
                            propagation_source,
                            message_id
                        );
                        // In a real app, parse `message.data` as SyncMessage and send to sync logic
                        if let Ok(sync_msg) = serde_json::from_slice::<SyncMessage>(&message.data) {
                            log::info!("Forwarding sync message to sync module.");
                            if let Err(e) = tx_sync_messages.send(sync_msg).await {
                                log::error!("Failed to send sync message to processing channel: {}", e);
                            }
                        }
                    },
                    P2PSyncEvent::Kademlia(event) => {
                        match event {
                            kad::Event::OutboundQueryProgressed { id, result, stats, step } => {
                                log::debug!("Kademlia query progressed: {:?}", result);
                            },
                            kad::Event::InboundRequest { request } => {
                                log::debug!("Kademlia inbound request: {:?}", request);
                            },
                            _ => {}
                        }
                    },
                    _ => {},
                },
                SwarmEvent::ConnectionEstablished { peer_id, .. } => {
                    log::info!("Connection established with peer: {}", peer_id);
                    // Add peer to Kademlia routing table
                    swarm.behaviour_mut().kademlia.bootstrap().ok(); // Try to bootstrap once a peer connects
                },
                SwarmEvent::ConnectionClosed { peer_id, .. } => {
                    log::info!("Connection closed with peer: {}", peer_id);
                },
                SwarmEvent::ListenerError { error, .. } => {
                    log::error!("Listener error: {}", error);
                },
                SwarmEvent::Dialing { peer_id: Some(peer_id), .. } => {
                    log::info!("Dialing peer: {}", peer_id);
                },
                _ => {},
            },
        }
    }
}

/// Interface for interacting with the P2P network, sending sync messages etc.
#[async_trait]
pub trait NetworkCommander {
    async fn publish_sync_message(&self, message: SyncMessage) -> Result<(), AppError>;
}

/// A simple implementation of `NetworkCommander` for internal use or testing.
pub struct P2PSyncNetworkCommander {
    // In a full implementation, this would hold a sender to the swarm's event loop
    // to publish messages through gossipsub.
    // For now, it's a placeholder.
}

impl P2PSyncNetworkCommander {
    pub fn new() -> Self {
        Self {}
    }
}

#[async_trait]
impl NetworkCommander for P2PSyncNetworkCommander {
    async fn publish_sync_message(&self, message: SyncMessage) -> Result<(), AppError> {
        let _serialized_message = serde_json::to_vec(&message)
            .map_err(|e| AppError::SerdeError(e))?;
        log::info!("Simulating publishing sync message: {:?}", message);
        // In a real implementation, send `serialized_message` to gossipsub via the swarm.
        Ok(())
    }
}
