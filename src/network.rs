use crate::crypto::CryptoContext;
use crate::protocol::{DeviceInfo, WireMessage, MAX_FRAME_BYTES, PROTOCOL_VERSION};
use anyhow::{anyhow, Result};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, RwLock};
use tracing::{debug, info, warn};
use uuid::Uuid;

#[derive(Debug)]
pub struct IncomingPacket {
    pub from_peer: Uuid,
    pub message: WireMessage,
}

#[derive(Clone)]
pub struct NetworkHub {
    local_device: Arc<RwLock<DeviceInfo>>,
    crypto: Arc<RwLock<CryptoContext>>,
    peers: Arc<RwLock<HashMap<Uuid, mpsc::Sender<WireMessage>>>>,
    incoming_tx: mpsc::Sender<IncomingPacket>,
}

impl NetworkHub {
    pub fn new(
        local_device: Arc<RwLock<DeviceInfo>>,
        crypto: Arc<RwLock<CryptoContext>>,
    ) -> (Self, mpsc::Receiver<IncomingPacket>) {
        let (incoming_tx, incoming_rx) = mpsc::channel(2048);
        let hub = Self {
            local_device,
            crypto,
            peers: Arc::new(RwLock::new(HashMap::new())),
            incoming_tx,
        };
        (hub, incoming_rx)
    }

    pub async fn start_listener(
        &self,
        port: u16,
        mut shutdown: tokio::sync::watch::Receiver<bool>,
    ) -> Result<()> {
        let listener = TcpListener::bind(("0.0.0.0", port)).await?;
        info!("ShareMouse-RS TCP server listening on 0.0.0.0:{port}");
        let hub = self.clone();

        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = shutdown.changed() => {
                        if *shutdown.borrow() { break; }
                    }
                    accept_res = listener.accept() => {
                        match accept_res {
                            Ok((stream, addr)) => {
                                let hub_clone = hub.clone();
                                tokio::spawn(async move {
                                    if let Err(e) = hub_clone.handle_connection(stream, addr, false).await {
                                        warn!("Incoming connection from {addr} closed: {e}");
                                    }
                                });
                            }
                            Err(e) => {
                                warn!("TCP accept error: {e}");
                            }
                        }
                    }
                }
            }
        });
        Ok(())
    }

    pub async fn connect_peer(&self, peer_id: Uuid, addr: SocketAddr) {
        if self.is_connected(peer_id).await {
            return;
        }
        let hub = self.clone();
        tokio::spawn(async move {
            match tokio::time::timeout(
                std::time::Duration::from_secs(4),
                TcpStream::connect(addr),
            )
            .await
            {
                Ok(Ok(stream)) => {
                    if let Err(e) = hub.handle_connection(stream, addr, true).await {
                        debug!("Outbound connection to {addr} ended: {e}");
                    }
                }
                Ok(Err(e)) => debug!("Failed to connect to peer {addr}: {e}"),
                Err(_) => debug!("Connection timeout to peer {addr}"),
            }
        });
    }

    pub async fn is_connected(&self, peer_id: Uuid) -> bool {
        self.peers.read().await.contains_key(&peer_id)
    }

    pub async fn connected_peer_ids(&self) -> Vec<Uuid> {
        self.peers.read().await.keys().copied().collect()
    }

    pub async fn send_to(&self, peer_id: Uuid, msg: WireMessage) -> Result<()> {
        let tx = {
            let map = self.peers.read().await;
            map.get(&peer_id).cloned()
        };
        if let Some(tx) = tx {
            tx.send(msg)
                .await
                .map_err(|_| anyhow!("peer channel closed"))?;
            Ok(())
        } else {
            Err(anyhow!("peer {peer_id} is not connected"))
        }
    }

    pub async fn broadcast(&self, msg: WireMessage) {
        let senders: Vec<mpsc::Sender<WireMessage>> =
            self.peers.read().await.values().cloned().collect();
        for tx in senders {
            let _ = tx.try_send(msg.clone());
        }
    }

    async fn handle_connection(
        &self,
        stream: TcpStream,
        addr: SocketAddr,
        is_outbound: bool,
    ) -> Result<()> {
        let _ = stream.set_nodelay(true);
        let (mut reader, mut writer) = stream.into_split();

        let crypto_snapshot = self.crypto.read().await.clone();
        let local_dev = self.local_device.read().await.clone();
        let token = crypto_snapshot.handshake_token(local_dev.id);

        let hello = WireMessage::Hello {
            device: local_dev.clone(),
            auth_token: token,
            protocol_version: PROTOCOL_VERSION,
        };

        // Handshake: outbound sends first, inbound reads first (or both exchange)
        let remote_device = if is_outbound {
            write_frame(&mut writer, &hello, &crypto_snapshot).await?;
            let reply = read_frame(&mut reader, &crypto_snapshot).await?;
            verify_hello(reply, &crypto_snapshot)?
        } else {
            let first = read_frame(&mut reader, &crypto_snapshot).await?;
            let dev = verify_hello(first, &crypto_snapshot)?;
            write_frame(&mut writer, &hello, &crypto_snapshot).await?;
            dev
        };

        let peer_id = remote_device.id;
        if peer_id == local_dev.id {
            return Err(anyhow!("ignoring loopback self-connection"));
        }

        info!(
            "Authenticated peer '{}' ({}) at {addr}",
            remote_device.name,
            remote_device.os.label()
        );

        let (out_tx, mut out_rx) = mpsc::channel::<WireMessage>(512);
        {
            let mut map = self.peers.write().await;
            map.insert(peer_id, out_tx);
        }

        // Notify engine about initial Hello
        let _ = self
            .incoming_tx
            .send(IncomingPacket {
                from_peer: peer_id,
                message: WireMessage::Hello {
                    device: remote_device,
                    auth_token: [0u8; 32],
                    protocol_version: PROTOCOL_VERSION,
                },
            })
            .await;

        let write_crypto = self.crypto.clone();
        let writer_task = tokio::spawn(async move {
            while let Some(msg) = out_rx.recv().await {
                let c = write_crypto.read().await.clone();
                if write_frame(&mut writer, &msg, &c).await.is_err() {
                    break;
                }
            }
        });

        let read_crypto = self.crypto.clone();
        let incoming_tx = self.incoming_tx.clone();
        loop {
            let c = read_crypto.read().await.clone();
            match read_frame(&mut reader, &c).await {
                Ok(msg) => {
                    if incoming_tx
                        .send(IncomingPacket {
                            from_peer: peer_id,
                            message: msg,
                        })
                        .await
                        .is_err()
                    {
                        break;
                    }
                }
                Err(e) => {
                    debug!("Peer {peer_id} read loop ended: {e}");
                    break;
                }
            }
        }

        writer_task.abort();
        self.peers.write().await.remove(&peer_id);
        info!("Peer {peer_id} disconnected");
        Ok(())
    }
}

fn verify_hello(msg: WireMessage, crypto: &CryptoContext) -> Result<DeviceInfo> {
    match msg {
        WireMessage::Hello {
            device,
            auth_token,
            protocol_version,
        } => {
            if protocol_version != PROTOCOL_VERSION {
                return Err(anyhow!("protocol version mismatch: {protocol_version}"));
            }
            if !crypto.verify_handshake_token(device.id, &auth_token) {
                return Err(anyhow!("authentication failed: pairing password mismatch"));
            }
            Ok(device)
        }
        _ => Err(anyhow!("expected Hello handshake message")),
    }
}

async fn write_frame(
    writer: &mut tokio::net::tcp::OwnedWriteHalf,
    msg: &WireMessage,
    crypto: &CryptoContext,
) -> Result<()> {
    let encoded = msg.encode()?;
    let sealed = crypto.seal(&encoded)?;
    if sealed.len() > MAX_FRAME_BYTES {
        return Err(anyhow!("outbound frame exceeds max size"));
    }
    let len_bytes = (sealed.len() as u32).to_be_bytes();
    writer.write_all(&len_bytes).await?;
    writer.write_all(&sealed).await?;
    Ok(())
}

async fn read_frame(
    reader: &mut tokio::net::tcp::OwnedReadHalf,
    crypto: &CryptoContext,
) -> Result<WireMessage> {
    let mut len_buf = [0u8; 4];
    reader.read_exact(&mut len_buf).await?;
    let len = u32::from_be_bytes(len_buf) as usize;
    if len == 0 || len > MAX_FRAME_BYTES {
        return Err(anyhow!("invalid frame length: {len}"));
    }
    let mut payload = vec![0u8; len];
    reader.read_exact(&mut payload).await?;
    let opened = crypto.open(&payload)?;
    WireMessage::decode(&opened)
}
