use crate::input::InputEvent;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const PROTOCOL_VERSION: u32 = 1;
pub const MAX_FRAME_BYTES: usize = 32 * 1024 * 1024; // 32 MiB

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OsKind {
    MacOS,
    Windows,
    Linux,
}

impl OsKind {
    pub fn current() -> Self {
        #[cfg(target_os = "macos")]
        {
            OsKind::MacOS
        }
        #[cfg(target_os = "windows")]
        {
            OsKind::Windows
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            OsKind::Linux
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            OsKind::MacOS => "macOS",
            OsKind::Windows => "Windows",
            OsKind::Linux => "Linux",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScreenEdge {
    Left,
    Right,
    Top,
    Bottom,
}

impl ScreenEdge {
    pub fn opposite(self) -> Self {
        match self {
            ScreenEdge::Left => ScreenEdge::Right,
            ScreenEdge::Right => ScreenEdge::Left,
            ScreenEdge::Top => ScreenEdge::Bottom,
            ScreenEdge::Bottom => ScreenEdge::Top,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorRect {
    pub id: u32,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale_factor: f32,
    pub is_primary: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
pub struct VirtualBounds {
    pub min_x: i32,
    pub min_y: i32,
    pub max_x: i32,
    pub max_y: i32,
}

impl VirtualBounds {
    pub fn width(&self) -> i32 {
        (self.max_x - self.min_x).max(1)
    }

    pub fn height(&self) -> i32 {
        (self.max_y - self.min_y).max(1)
    }

    pub fn from_monitors(monitors: &[MonitorRect]) -> Self {
        if monitors.is_empty() {
            return Self {
                min_x: 0,
                min_y: 0,
                max_x: 1920,
                max_y: 1080,
            };
        }
        let mut min_x = i32::MAX;
        let mut min_y = i32::MAX;
        let mut max_x = i32::MIN;
        let mut max_y = i32::MIN;
        for m in monitors {
            min_x = min_x.min(m.x);
            min_y = min_y.min(m.y);
            max_x = max_x.max(m.x + m.width as i32);
            max_y = max_y.max(m.y + m.height as i32);
        }
        Self {
            min_x,
            min_y,
            max_x,
            max_y,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub id: Uuid,
    pub name: String,
    pub os: OsKind,
    pub tcp_port: u16,
    pub monitors: Vec<MonitorRect>,
    pub virtual_bounds: VirtualBounds,
}

impl DeviceInfo {
    pub fn detect_local(id: Uuid, name: String, tcp_port: u16) -> Self {
        let monitors = detect_local_monitors();
        let virtual_bounds = VirtualBounds::from_monitors(&monitors);
        Self {
            id,
            name,
            os: OsKind::current(),
            tcp_port,
            monitors,
            virtual_bounds,
        }
    }
}

pub fn detect_local_monitors() -> Vec<MonitorRect> {
    match display_info::DisplayInfo::all() {
        Ok(list) if !list.is_empty() => list
            .into_iter()
            .map(|d| MonitorRect {
                id: d.id,
                x: d.x,
                y: d.y,
                width: d.width,
                height: d.height,
                scale_factor: d.scale_factor,
                is_primary: d.is_primary,
            })
            .collect(),
        _ => vec![MonitorRect {
            id: 0,
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            scale_factor: 1.0,
            is_primary: true,
        }],
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SystemAction {
    LockScreen,
    Sleep,
    SetDimming { dimmed: bool, opacity: f32 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WireMessage {
    Hello {
        device: DeviceInfo,
        auth_token: [u8; 32],
        protocol_version: u32,
    },
    Heartbeat {
        timestamp_ms: u64,
    },
    TopologyUpdate {
        monitors: Vec<MonitorRect>,
    },
    ControlEnter {
        from_device: Uuid,
        entry_edge: ScreenEdge,
        /// Normalized coordinate along the entering edge in `[0.0, 1.0]`
        normalized_pos: f32,
    },
    ControlLeave {
        to_device: Uuid,
        exit_edge: ScreenEdge,
        normalized_pos: f32,
    },
    Input {
        source_os: OsKind,
        event: InputEvent,
    },
    ClipboardText {
        origin: Uuid,
        text: String,
        hash: u64,
    },
    ClipboardImage {
        origin: Uuid,
        width: u32,
        height: u32,
        png_bytes: Vec<u8>,
        hash: u64,
    },
    FileOffer {
        transfer_id: Uuid,
        file_name: String,
        total_size: u64,
        sha256: [u8; 32],
    },
    FileChunk {
        transfer_id: Uuid,
        offset: u64,
        data: Vec<u8>,
    },
    FileComplete {
        transfer_id: Uuid,
    },
    FileAck {
        transfer_id: Uuid,
        accepted: bool,
        message: String,
    },
    SystemCommand(SystemAction),
}

impl WireMessage {
    pub fn encode(&self) -> anyhow::Result<Vec<u8>> {
        Ok(bincode::serialize(self)?)
    }

    pub fn decode(bytes: &[u8]) -> anyhow::Result<Self> {
        Ok(bincode::deserialize(bytes)?)
    }
}
