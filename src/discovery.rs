use crate::crypto::CryptoContext;
use crate::protocol::DeviceInfo;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use socket2::{Domain, Protocol, Socket, Type};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;
use tracing::{debug, warn};
use uuid::Uuid;

const BEACON_INTERVAL: Duration = Duration::from_secs(2);
const PEER_TIMEOUT: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveryBeacon {
    pub device: DeviceInfo,
    pub auth_fingerprint: [u8; 8],
    pub encryption_enabled: bool,
}

#[derive(Debug, Clone)]
pub struct DiscoveredPeer {
    pub device: DeviceInfo,
    pub ip: IpAddr,
    pub password_matched: bool,
    pub encryption_enabled: bool,
    pub last_seen: Instant,
}

impl DiscoveredPeer {
    pub fn tcp_addr(&self) -> SocketAddr {
        SocketAddr::new(self.ip, self.device.tcp_port)
    }
}

pub type PeerRegistry = Arc<RwLock<HashMap<Uuid, DiscoveredPeer>>>;

fn build_broadcast_socket(port: u16) -> Result<UdpSocket> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_reuse_address(true)?;
    #[cfg(unix)]
    {
        let _ = socket.set_reuse_port(true);
    }
    socket.set_broadcast(true)?;
    socket.set_nonblocking(true)?;
    let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), port);
    socket.bind(&addr.into())?;
    Ok(socket.into())
}

/// Spawns background UDP beacon broadcaster & listener tasks for zero-config LAN discovery.
pub async fn start_discovery(
    local_device: Arc<RwLock<DeviceInfo>>,
    crypto: Arc<RwLock<CryptoContext>>,
    discovery_port: u16,
    peers: PeerRegistry,
    mut shutdown: tokio::sync::watch::Receiver<bool>,
) -> Result<()> {
    let std_sock = build_broadcast_socket(discovery_port)?;
    let sock = Arc::new(tokio::net::UdpSocket::from_std(std_sock)?);

    // Broadcaster loop
    let tx_sock = sock.clone();
    let tx_device = local_device.clone();
    let tx_crypto = crypto.clone();
    let mut tx_shutdown = shutdown.clone();
    tokio::spawn(async move {
        let broadcast_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::BROADCAST), discovery_port);
        let mut interval = tokio::time::interval(BEACON_INTERVAL);
        loop {
            tokio::select! {
                _ = tx_shutdown.changed() => {
                    if *tx_shutdown.borrow() { break; }
                }
                _ = interval.tick() => {
                    let dev = tx_device.read().await.clone();
                    let (fp, enc) = {
                        let c = tx_crypto.read().await;
                        (c.discovery_fingerprint(), c.is_enabled())
                    };
                    let beacon = DiscoveryBeacon {
                        device: dev,
                        auth_fingerprint: fp,
                        encryption_enabled: enc,
                    };
                    if let Ok(payload) = serde_json::to_vec(&beacon) {
                        if let Err(e) = tx_sock.send_to(&payload, broadcast_addr).await {
                            debug!("UDP broadcast send error: {e}");
                        }
                    }
                }
            }
        }
    });

    // Receiver + stale peer reaper loop
    let rx_sock = sock;
    let rx_device = local_device;
    let rx_crypto = crypto;
    let rx_peers = peers;
    tokio::spawn(async move {
        let mut buf = vec![0u8; 64 * 1024];
        let mut prune_interval = tokio::time::interval(Duration::from_secs(3));
        loop {
            tokio::select! {
                _ = shutdown.changed() => {
                    if *shutdown.borrow() { break; }
                }
                _ = prune_interval.tick() => {
                    let now = Instant::now();
                    let mut map = rx_peers.write().await;
                    map.retain(|_, peer| now.duration_since(peer.last_seen) < PEER_TIMEOUT);
                }
                recv = rx_sock.recv_from(&mut buf) => {
                    match recv {
                        Ok((len, src_addr)) => {
                            if let Ok(beacon) = serde_json::from_slice::<DiscoveryBeacon>(&buf[..len]) {
                                let local_id = rx_device.read().await.id;
                                if beacon.device.id == local_id {
                                    continue;
                                }
                                let local_fp = rx_crypto.read().await.discovery_fingerprint();
                                let matched = beacon.auth_fingerprint == local_fp;
                                let mut map = rx_peers.write().await;
                                map.insert(
                                    beacon.device.id,
                                    DiscoveredPeer {
                                        device: beacon.device,
                                        ip: src_addr.ip(),
                                        password_matched: matched,
                                        encryption_enabled: beacon.encryption_enabled,
                                        last_seen: Instant::now(),
                                    },
                                );
                            }
                        }
                        Err(e) => {
                            warn!("UDP discovery recv error: {e}");
                            tokio::time::sleep(Duration::from_millis(200)).await;
                        }
                    }
                }
            }
        }
    });

    Ok(())
}
