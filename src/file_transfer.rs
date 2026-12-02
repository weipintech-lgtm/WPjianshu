use crate::network::NetworkHub;
use crate::protocol::WireMessage;
use anyhow::{anyhow, Context, Result};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, warn};
use uuid::Uuid;

const CHUNK_SIZE: usize = 256 * 1024; // 256 KiB per encrypted chunk

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransferDirection {
    Sending,
    Receiving,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransferState {
    InProgress,
    Completed,
    Failed(String),
}

#[derive(Debug, Clone)]
pub struct TransferRecord {
    pub transfer_id: Uuid,
    pub peer_name: String,
    pub file_name: String,
    pub direction: TransferDirection,
    pub bytes_done: u64,
    pub total_bytes: u64,
    pub state: TransferState,
    pub saved_path: Option<PathBuf>,
}

impl TransferRecord {
    pub fn progress(&self) -> f32 {
        if self.total_bytes == 0 {
            1.0
        } else {
            (self.bytes_done as f32 / self.total_bytes as f32).clamp(0.0, 1.0)
        }
    }
}

struct ActiveIncoming {
    file: File,
    path: PathBuf,
    expected_sha256: [u8; 32],
    hasher: Sha256,
    received_bytes: u64,
    total_size: u64,
}

pub struct FileTransferManager {
    incoming: HashMap<Uuid, ActiveIncoming>,
    pub history: Vec<TransferRecord>,
}

impl FileTransferManager {
    pub fn new() -> Self {
        Self {
            incoming: HashMap::new(),
            history: Vec::new(),
        }
    }

    pub fn handle_offer(
        &mut self,
        transfer_id: Uuid,
        peer_name: String,
        raw_file_name: &str,
        total_size: u64,
        sha256: [u8; 32],
        download_dir: &Path,
    ) -> WireMessage {
        if let Err(e) = fs::create_dir_all(download_dir) {
            return WireMessage::FileAck {
                transfer_id,
                accepted: false,
                message: format!("cannot create download dir: {e}"),
            };
        }

        let safe_name = sanitize_filename(raw_file_name);
        let dest_path = unique_dest_path(download_dir, &safe_name);

        match File::create(&dest_path) {
            Ok(file) => {
                self.incoming.insert(
                    transfer_id,
                    ActiveIncoming {
                        file,
                        path: dest_path.clone(),
                        expected_sha256: sha256,
                        hasher: Sha256::new(),
                        received_bytes: 0,
                        total_size,
                    },
                );
                self.history.insert(
                    0,
                    TransferRecord {
                        transfer_id,
                        peer_name,
                        file_name: safe_name,
                        direction: TransferDirection::Receiving,
                        bytes_done: 0,
                        total_bytes: total_size,
                        state: TransferState::InProgress,
                        saved_path: Some(dest_path),
                    },
                );
                WireMessage::FileAck {
                    transfer_id,
                    accepted: true,
                    message: "accepted".to_string(),
                }
            }
            Err(e) => WireMessage::FileAck {
                transfer_id,
                accepted: false,
                message: format!("failed to create file: {e}"),
            },
        }
    }

    pub fn handle_chunk(&mut self, transfer_id: Uuid, _offset: u64, data: &[u8]) {
        if let Some(active) = self.incoming.get_mut(&transfer_id) {
            if let Err(e) = active.file.write_all(data) {
                warn!("File chunk write error: {e}");
                self.mark_state(transfer_id, TransferState::Failed(e.to_string()));
                self.incoming.remove(&transfer_id);
                return;
            }
            active.hasher.update(data);
            active.received_bytes += data.len() as u64;
            if let Some(rec) = self.history.iter_mut().find(|r| r.transfer_id == transfer_id) {
                rec.bytes_done = active.received_bytes;
            }
        }
    }

    pub fn handle_complete(&mut self, transfer_id: Uuid) -> WireMessage {
        let Some(mut active) = self.incoming.remove(&transfer_id) else {
            return WireMessage::FileAck {
                transfer_id,
                accepted: false,
                message: "unknown transfer id".to_string(),
            };
        };

        let _ = active.file.flush();
        let actual: [u8; 32] = active.hasher.finalize().into();
        if actual != active.expected_sha256 || active.received_bytes != active.total_size {
            let _ = fs::remove_file(&active.path);
            let msg = "SHA-256 integrity verification failed".to_string();
            self.mark_state(transfer_id, TransferState::Failed(msg.clone()));
            return WireMessage::FileAck {
                transfer_id,
                accepted: false,
                message: msg,
            };
        }

        info!("File received and verified: {}", active.path.display());
        self.mark_state(transfer_id, TransferState::Completed);
        WireMessage::FileAck {
            transfer_id,
            accepted: true,
            message: format!("Saved to {}", active.path.display()),
        }
    }

    pub fn mark_state(&mut self, transfer_id: Uuid, state: TransferState) {
        if let Some(rec) = self.history.iter_mut().find(|r| r.transfer_id == transfer_id) {
            rec.state = state;
        }
    }

    pub fn update_progress(&mut self, transfer_id: Uuid, done: u64) {
        if let Some(rec) = self.history.iter_mut().find(|r| r.transfer_id == transfer_id) {
            rec.bytes_done = done;
        }
    }
}

/// Streams a local file to a connected peer with SHA-256 verification over the encrypted TCP channel.
pub async fn send_file_to_peer(
    hub: NetworkHub,
    manager: Arc<RwLock<FileTransferManager>>,
    peer_id: Uuid,
    peer_name: String,
    file_path: PathBuf,
) -> Result<()> {
    let meta = fs::metadata(&file_path).context("failed to read file metadata")?;
    if !meta.is_file() {
        return Err(anyhow!("path is not a regular file"));
    }
    let total_size = meta.len();
    let file_name = file_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("file.bin")
        .to_string();

    let sha256 = compute_file_sha256(&file_path)?;
    let transfer_id = Uuid::new_v4();

    {
        let mut mgr = manager.write().await;
        mgr.history.insert(
            0,
            TransferRecord {
                transfer_id,
                peer_name,
                file_name: file_name.clone(),
                direction: TransferDirection::Sending,
                bytes_done: 0,
                total_bytes: total_size,
                state: TransferState::InProgress,
                saved_path: Some(file_path.clone()),
            },
        );
    }

    hub.send_to(
        peer_id,
        WireMessage::FileOffer {
            transfer_id,
            file_name,
            total_size,
            sha256,
        },
    )
    .await?;

    let mut file = File::open(&file_path)?;
    let mut buf = vec![0u8; CHUNK_SIZE];
    let mut offset = 0u64;

    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hub.send_to(
            peer_id,
            WireMessage::FileChunk {
                transfer_id,
                offset,
                data: buf[..n].to_vec(),
            },
        )
        .await?;
        offset += n as u64;
        manager.write().await.update_progress(transfer_id, offset);
    }

    hub.send_to(peer_id, WireMessage::FileComplete { transfer_id })
        .await?;
    manager
        .write()
        .await
        .mark_state(transfer_id, TransferState::Completed);

    Ok(())
}

pub fn compute_file_sha256(path: &Path) -> Result<[u8; 32]> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().into())
}

pub fn sanitize_filename(raw: &str) -> String {
    let base = Path::new(raw)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("received_file");
    let cleaned: String = base
        .chars()
        .map(|c| match c {
            '/' | '\\' | '\0' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => c,
        })
        .collect();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        "received_file".to_string()
    } else {
        cleaned
    }
}

fn unique_dest_path(dir: &Path, file_name: &str) -> PathBuf {
    let initial = dir.join(file_name);
    if !initial.exists() {
        return initial;
    }
    let stem = Path::new(file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("file");
    let ext = Path::new(file_name).extension().and_then(|s| s.to_str());
    for i in 1..10_000 {
        let candidate = match ext {
            Some(e) => dir.join(format!("{stem}_{i}.{e}")),
            None => dir.join(format!("{stem}_{i}")),
        };
        if !candidate.exists() {
            return candidate;
        }
    }
    dir.join(format!("{}_{}", Uuid::new_v4(), file_name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_filename_prevents_path_traversal() {
        assert_eq!(sanitize_filename("../../etc/passwd"), "passwd");
        assert_eq!(sanitize_filename("report:2026?.pdf"), "report_2026_.pdf");
        assert_eq!(sanitize_filename(".."), "received_file");
    }

    #[test]
    fn test_file_transfer_integrity_verification() {
        let tmp = std::env::temp_dir().join(format!("sm_test_{}", Uuid::new_v4()));
        let payload = b"ShareMouse-RS encrypted chunked file payload test!";
        let mut hasher = Sha256::new();
        hasher.update(payload);
        let digest: [u8; 32] = hasher.finalize().into();

        let mut mgr = FileTransferManager::new();
        let tid = Uuid::new_v4();
        let offer_ack = mgr.handle_offer(
            tid,
            "MacBook".into(),
            "hello.txt",
            payload.len() as u64,
            digest,
            &tmp,
        );
        assert!(matches!(offer_ack, WireMessage::FileAck { accepted: true, .. }));

        mgr.handle_chunk(tid, 0, &payload[..20]);
        mgr.handle_chunk(tid, 20, &payload[20..]);
        let done_ack = mgr.handle_complete(tid);
        assert!(matches!(done_ack, WireMessage::FileAck { accepted: true, .. }));

        let saved = fs::read(tmp.join("hello.txt")).unwrap();
        assert_eq!(saved.as_slice(), payload);
        let _ = fs::remove_dir_all(&tmp);
    }
}
