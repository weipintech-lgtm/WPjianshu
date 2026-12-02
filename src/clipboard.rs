use crate::config::AppConfig;
use crate::protocol::WireMessage;
use anyhow::{anyhow, Result};
use arboard::{Clipboard, ImageData};
use std::borrow::Cow;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::Cursor;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{mpsc, RwLock};
use tracing::{debug, warn};
use uuid::Uuid;

#[derive(Default)]
pub struct ClipboardTracker {
    last_text_hash: u64,
    last_image_hash: u64,
}

impl ClipboardTracker {
    pub fn record_remote_text(&mut self, hash: u64) {
        self.last_text_hash = hash;
    }

    pub fn record_remote_image(&mut self, hash: u64) {
        self.last_image_hash = hash;
    }
}

pub fn hash_bytes(data: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    data.hash(&mut hasher);
    hasher.finish()
}

pub fn encode_rgba_to_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(Cursor::new(&mut out), width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(rgba)?;
    }
    Ok(out)
}

pub fn decode_png_to_rgba(png_bytes: &[u8]) -> Result<(usize, usize, Vec<u8>)> {
    let decoder = png::Decoder::new(Cursor::new(png_bytes));
    let mut reader = decoder.read_info()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf)?;
    let bytes = &buf[..info.buffer_size()];

    let rgba = match info.color_type {
        png::ColorType::Rgba => bytes.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for chunk in bytes.chunks_exact(3) {
                out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
            out
        }
        other => return Err(anyhow!("unsupported PNG color type: {other:?}")),
    };

    Ok((info.width as usize, info.height as usize, rgba))
}

/// Applies an incoming remote clipboard text to the OS clipboard while preventing echo loops.
pub fn apply_remote_text(tracker: &Arc<Mutex<ClipboardTracker>>, text: &str, hash: u64) -> Result<()> {
    {
        let mut t = tracker.lock().unwrap();
        t.record_remote_text(hash);
    }
    let mut cb = Clipboard::new().map_err(|e| anyhow!("clipboard open failed: {e}"))?;
    cb.set_text(text.to_string())
        .map_err(|e| anyhow!("clipboard set_text failed: {e}"))?;
    Ok(())
}

/// Applies an incoming remote clipboard PNG image to the OS clipboard while preventing echo loops.
pub fn apply_remote_image(
    tracker: &Arc<Mutex<ClipboardTracker>>,
    png_bytes: &[u8],
    hash: u64,
) -> Result<()> {
    let (width, height, rgba) = decode_png_to_rgba(png_bytes)?;
    {
        let mut t = tracker.lock().unwrap();
        t.record_remote_image(hash);
    }
    let mut cb = Clipboard::new().map_err(|e| anyhow!("clipboard open failed: {e}"))?;
    cb.set_image(ImageData {
        width,
        height,
        bytes: Cow::Owned(rgba),
    })
    .map_err(|e| anyhow!("clipboard set_image failed: {e}"))?;
    Ok(())
}

/// Spawns a background task that watches the local OS clipboard and broadcasts changes to peers.
pub fn spawn_clipboard_watcher(
    local_id: Uuid,
    config: Arc<RwLock<AppConfig>>,
    tracker: Arc<Mutex<ClipboardTracker>>,
    outbound_tx: mpsc::UnboundedSender<WireMessage>,
    mut shutdown: tokio::sync::watch::Receiver<bool>,
) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(350));
        loop {
            tokio::select! {
                _ = shutdown.changed() => {
                    if *shutdown.borrow() { break; }
                }
                _ = interval.tick() => {
                    let (sync_text, sync_image, max_mb) = {
                        let cfg = config.read().await;
                        (cfg.clipboard_sync_text, cfg.clipboard_sync_image, cfg.max_clipboard_image_mb)
                    };
                    if !sync_text && !sync_image {
                        continue;
                    }

                    let tracker_clone = tracker.clone();
                    let result = tokio::task::spawn_blocking(move || {
                        poll_once(local_id, sync_text, sync_image, max_mb, &tracker_clone)
                    }).await;

                    if let Ok(Some(msg)) = result {
                        let _ = outbound_tx.send(msg);
                    }
                }
            }
        }
    });
}

fn poll_once(
    local_id: Uuid,
    sync_text: bool,
    sync_image: bool,
    max_mb: usize,
    tracker: &Arc<Mutex<ClipboardTracker>>,
) -> Option<WireMessage> {
    let mut cb = Clipboard::new().ok()?;

    if sync_text {
        if let Ok(text) = cb.get_text() {
            if !text.is_empty() {
                let h = hash_bytes(text.as_bytes());
                let mut t = tracker.lock().unwrap();
                if h != t.last_text_hash {
                    t.last_text_hash = h;
                    debug!("Local clipboard text changed ({} bytes)", text.len());
                    return Some(WireMessage::ClipboardText {
                        origin: local_id,
                        text,
                        hash: h,
                    });
                }
            }
        }
    }

    if sync_image {
        if let Ok(img) = cb.get_image() {
            let max_bytes = max_mb.max(1) * 1024 * 1024;
            if img.bytes.len() <= max_bytes * 4 {
                let h = hash_bytes(&img.bytes);
                let changed = {
                    let mut t = tracker.lock().unwrap();
                    if h != t.last_image_hash {
                        t.last_image_hash = h;
                        true
                    } else {
                        false
                    }
                };
                if changed {
                    match encode_rgba_to_png(img.width as u32, img.height as u32, &img.bytes) {
                        Ok(png_bytes) if png_bytes.len() <= max_bytes => {
                            debug!(
                                "Local clipboard image changed ({}x{}, {} KB PNG)",
                                img.width,
                                img.height,
                                png_bytes.len() / 1024
                            );
                            return Some(WireMessage::ClipboardImage {
                                origin: local_id,
                                width: img.width as u32,
                                height: img.height as u32,
                                png_bytes,
                                hash: h,
                            });
                        }
                        Ok(_) => warn!("Clipboard image exceeds max_clipboard_image_mb limit"),
                        Err(e) => warn!("Clipboard image PNG encode error: {e}"),
                    }
                }
            }
        }
    }

    None
}
