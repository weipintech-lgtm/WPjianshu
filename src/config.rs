use anyhow::{Context, Result};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use uuid::Uuid;

pub const DEFAULT_TCP_PORT: u16 = 59880;
pub const DEFAULT_DISCOVERY_PORT: u16 = 59881;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub device_id: Uuid,
    pub device_name: String,
    pub listen_port: u16,
    pub discovery_port: u16,

    // Security & Pairing
    pub shared_password: String,
    pub encryption_enabled: bool,

    // Clipboard Sync
    pub clipboard_sync_text: bool,
    pub clipboard_sync_image: bool,
    pub max_clipboard_image_mb: usize,

    // File Transfer
    pub file_transfer_enabled: bool,
    pub download_dir: PathBuf,

    // Edge Switching & Anti-Accidental-Switch (Pro)
    pub edge_switch_resistance_ms: u64,
    pub edge_switch_corner_deadzone_px: i32,
    pub require_modifier_to_switch: bool,
    pub locked_to_local_screen: bool,

    // Cross-platform Ergonomics (Pro)
    pub swap_cmd_ctrl: bool,
    pub natural_scroll_adapt: bool,
    pub mouse_sensitivity: f32,

    // System Sync & Monitor Dimming (Pro)
    pub sync_lock_screen: bool,
    pub sync_sleep: bool,
    pub dim_inactive_monitors: bool,
    pub dim_opacity: f32,

    // Visual Topology Layout (device_id -> normalized canvas position in logical pixels)
    pub topology_positions: HashMap<Uuid, (f32, f32)>,
}

impl Default for AppConfig {
    fn default() -> Self {
        let device_name = hostname::get()
            .ok()
            .and_then(|s| s.into_string().ok())
            .unwrap_or_else(|| "ShareMouse-Node".to_string());

        let download_dir = directories::UserDirs::new()
            .and_then(|d| d.download_dir().map(|p| p.join("ShareMouse-RS")))
            .unwrap_or_else(|| PathBuf::from("./downloads"));

        Self {
            device_id: Uuid::new_v4(),
            device_name,
            listen_port: DEFAULT_TCP_PORT,
            discovery_port: DEFAULT_DISCOVERY_PORT,
            shared_password: "sharemouse-default-pass".to_string(),
            encryption_enabled: true,
            clipboard_sync_text: true,
            clipboard_sync_image: true,
            max_clipboard_image_mb: 16,
            file_transfer_enabled: true,
            download_dir,
            edge_switch_resistance_ms: 120,
            edge_switch_corner_deadzone_px: 32,
            require_modifier_to_switch: false,
            locked_to_local_screen: false,
            swap_cmd_ctrl: true,
            natural_scroll_adapt: true,
            mouse_sensitivity: 1.0,
            sync_lock_screen: true,
            sync_sleep: false,
            dim_inactive_monitors: true,
            dim_opacity: 0.30,
            topology_positions: HashMap::new(),
        }
    }
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        if let Some(proj) = ProjectDirs::from("io", "sharemouse-rs", "ShareMouse-RS") {
            proj.config_dir().join("config.json")
        } else {
            PathBuf::from("sharemouse-rs.config.json")
        }
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&content) {
                return cfg;
            }
        }
        let cfg = Self::default();
        let _ = cfg.save();
        cfg
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).context("failed to create config directory")?;
        }
        let json = serde_json::to_string_pretty(self)?;
        fs::write(&path, json).context("failed to write config file")?;
        Ok(())
    }
}
