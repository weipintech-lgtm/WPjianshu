use crate::clipboard::{self, ClipboardTracker};
use crate::config::AppConfig;
use crate::crypto::CryptoContext;
use crate::discovery::{self, PeerRegistry};
use crate::file_transfer::{self, FileTransferManager, TransferRecord};
use crate::input::capture::{self, CaptureControl, CapturedEvent};
use crate::input::inject::InputInjector;
use crate::network::{IncomingPacket, NetworkHub};
use crate::protocol::{DeviceInfo, OsKind, ScreenEdge, SystemAction, WireMessage};
use crate::system_sync::{self, MonitorDimmer};
use crate::topology::{EdgeSwitchGuard, TopologyMap};
use anyhow::Result;
use chrono::Local;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{mpsc, RwLock};
use tracing::{info, warn};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub enum EngineCommand {
    UpdateConfig(AppConfig),
    SwitchToDevice(Uuid),
    ReturnControlLocal,
    ToggleScreenLock,
    SendFile { peer_id: Uuid, path: PathBuf },
    BroadcastLockScreen,
    BroadcastSleep,
    SaveNodePosition { device_id: Uuid, x: f32, y: f32 },
    TestDimming(bool),
    Shutdown,
}

#[derive(Debug, Clone)]
pub struct UiSnapshot {
    pub config: AppConfig,
    pub local_device: DeviceInfo,
    pub active_device_id: Uuid,
    pub controlled_by_peer: Option<Uuid>,
    pub input_permission_granted: bool,
    pub is_dimmed: bool,
    pub nodes: Vec<crate::topology::TopologyNode>,
    pub transfers: Vec<TransferRecord>,
    pub logs: Vec<String>,
}

pub struct EngineHandle {
    pub cmd_tx: mpsc::UnboundedSender<EngineCommand>,
    pub snapshot: Arc<RwLock<UiSnapshot>>,
}

impl EngineHandle {
    pub fn send(&self, cmd: EngineCommand) {
        let _ = self.cmd_tx.send(cmd);
    }
}

pub async fn start_engine(config: AppConfig) -> Result<EngineHandle> {
    let local_device = Arc::new(RwLock::new(DeviceInfo::detect_local(
        config.device_id,
        config.device_name.clone(),
        config.listen_port,
    )));
    let crypto = Arc::new(RwLock::new(CryptoContext::from_password(
        &config.shared_password,
        config.encryption_enabled,
    )));
    let shared_config = Arc::new(RwLock::new(config.clone()));
    let peers: PeerRegistry = Arc::new(RwLock::new(HashMap::new()));
    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    // 1. Start LAN UDP auto-discovery
    discovery::start_discovery(
        local_device.clone(),
        crypto.clone(),
        config.discovery_port,
        peers.clone(),
        shutdown_rx.clone(),
    )
    .await?;

    // 2. Start encrypted TCP server & hub
    let (hub, mut incoming_rx) = NetworkHub::new(local_device.clone(), crypto.clone());
    hub.start_listener(config.listen_port, shutdown_rx.clone())
        .await?;

    // 3. Start global input capture hook
    let capture_ctrl = CaptureControl::new();
    let (capture_tx, mut capture_rx) = mpsc::unbounded_channel();
    capture::spawn_capture_thread(capture_ctrl.clone(), capture_tx);

    // 4. Start clipboard watcher
    let clipboard_tracker = Arc::new(Mutex::new(ClipboardTracker::default()));
    let (cb_out_tx, mut cb_out_rx) = mpsc::unbounded_channel::<WireMessage>();
    clipboard::spawn_clipboard_watcher(
        config.device_id,
        shared_config.clone(),
        clipboard_tracker.clone(),
        cb_out_tx,
        shutdown_rx.clone(),
    );

    let file_mgr = Arc::new(RwLock::new(FileTransferManager::new()));
    let initial_dev = local_device.read().await.clone();
    let mut topology = TopologyMap::default();
    topology.upsert_device(&initial_dev, true, true, true, &config.topology_positions);

    let initial_snapshot = UiSnapshot {
        config: config.clone(),
        local_device: initial_dev.clone(),
        active_device_id: initial_dev.id,
        controlled_by_peer: None,
        input_permission_granted: false,
        is_dimmed: false,
        nodes: topology.nodes.values().cloned().collect(),
        transfers: Vec::new(),
        logs: vec![format!(
            "[{}] ShareMouse-RS 已启动 (监听 TCP :{}, UDP :{})",
            Local::now().format("%H:%M:%S"),
            config.listen_port,
            config.discovery_port
        )],
    };
    let snapshot = Arc::new(RwLock::new(initial_snapshot));
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<EngineCommand>();

    let snap_for_task = snapshot.clone();
    let hub_clone = hub.clone();

    tokio::spawn(async move {
        let mut injector = InputInjector::new(initial_dev.virtual_bounds);
        let mut edge_guard = EdgeSwitchGuard::default();
        let mut dimmer = MonitorDimmer::new();
        let mut active_remote_target: Option<Uuid> = None;
        let mut controlled_by_peer: Option<Uuid> = None;
        let mut logs: Vec<String> = vec![format!(
            "[{}] 引擎就绪，正在局域网自动发现设备...",
            Local::now().format("%H:%M:%S")
        )];

        let mut sync_tick = tokio::time::interval(Duration::from_millis(500));

        let push_log = |logs: &mut Vec<String>, text: String| {
            let line = format!("[{}] {}", Local::now().format("%H:%M:%S"), text);
            info!("{text}");
            logs.insert(0, line);
            logs.truncate(120);
        };

        loop {
            tokio::select! {
                _ = sync_tick.tick() => {
                    let cfg = shared_config.read().await.clone();
                    let local_dev = local_device.read().await.clone();
                    let discovered = peers.read().await.clone();
                    let connected_ids = hub_clone.connected_peer_ids().await;

                    // Auto-connect to discovered peers with matching password
                    for (peer_id, peer) in &discovered {
                        if peer.password_matched && !connected_ids.contains(peer_id) && local_dev.id < *peer_id {
                            hub_clone.connect_peer(*peer_id, peer.tcp_addr()).await;
                        }
                    }

                    // Sync topology nodes
                    topology.upsert_device(&local_dev, true, true, true, &cfg.topology_positions);
                    let active_ids: Vec<Uuid> = discovered.keys().copied().collect();
                    for (pid, peer) in &discovered {
                        topology.upsert_device(
                            &peer.device,
                            false,
                            connected_ids.contains(pid),
                            peer.password_matched,
                            &cfg.topology_positions,
                        );
                    }
                    topology.remove_missing_peers(&active_ids);

                    // If currently controlling a peer that disconnected, return control locally
                    if let Some(target) = active_remote_target {
                        if !connected_ids.contains(&target) {
                            active_remote_target = None;
                            capture_ctrl.set_remote_active(false);
                            dimmer.set_dimmed(false, cfg.dim_opacity);
                            push_log(&mut logs, "远程设备已断开，控制权自动归还本机".into());
                        }
                    }

                    // Update UI snapshot
                    let transfers = file_mgr.read().await.history.clone();
                    let mut s = snap_for_task.write().await;
                    s.config = cfg;
                    s.local_device = local_dev.clone();
                    s.active_device_id = active_remote_target.unwrap_or(local_dev.id);
                    s.controlled_by_peer = controlled_by_peer;
                    s.input_permission_granted = capture_ctrl.permission_granted.load(std::sync::atomic::Ordering::Relaxed);
                    s.is_dimmed = dimmer.is_dimmed();
                    s.nodes = topology.nodes.values().cloned().collect();
                    s.transfers = transfers;
                    s.logs = logs.clone();
                }

                Some(ev) = capture_rx.recv() => {
                    let cfg = shared_config.read().await.clone();
                    let local_dev = local_device.read().await.clone();

                    match ev {
                        CapturedEvent::ToggleScreenLockHotkey => {
                            if active_remote_target.is_some() {
                                active_remote_target = None;
                                capture_ctrl.set_remote_active(false);
                                dimmer.set_dimmed(false, cfg.dim_opacity);
                                push_log(&mut logs, "热键触发：已将键鼠控制权归还本机".into());
                            } else {
                                let mut c = shared_config.write().await;
                                c.locked_to_local_screen = !c.locked_to_local_screen;
                                let _ = c.save();
                                let state = if c.locked_to_local_screen { "已锁定在本机" } else { "已解除锁定" };
                                push_log(&mut logs, format!("热键触发：跨屏切换{state}"));
                            }
                        }
                        CapturedEvent::LocalMousePos { x, y, modifier_held } => {
                            if cfg.locked_to_local_screen || controlled_by_peer.is_some() {
                                edge_guard.reset();
                                continue;
                            }
                            if cfg.require_modifier_to_switch && !modifier_held {
                                edge_guard.reset();
                                continue;
                            }
                            if let Some((edge, norm_pos)) = edge_guard.evaluate(
                                x,
                                y,
                                local_dev.virtual_bounds,
                                cfg.edge_switch_corner_deadzone_px,
                                cfg.edge_switch_resistance_ms,
                            ) {
                                if let Some(target) = topology.find_neighbor(local_dev.id, edge, norm_pos) {
                                    if hub_clone.send_to(
                                        target.target_device_id,
                                        WireMessage::ControlEnter {
                                            from_device: local_dev.id,
                                            entry_edge: target.entry_edge,
                                            normalized_pos: target.normalized_pos,
                                        },
                                    ).await.is_ok() {
                                        active_remote_target = Some(target.target_device_id);
                                        capture_ctrl.set_remote_active(true);
                                        if cfg.dim_inactive_monitors {
                                            dimmer.set_dimmed(true, cfg.dim_opacity);
                                        }
                                        let peer_name = topology
                                            .nodes
                                            .get(&target.target_device_id)
                                            .map(|n| n.name.clone())
                                            .unwrap_or_else(|| target.target_device_id.to_string());
                                        push_log(&mut logs, format!("光标滑入远程设备：{peer_name}"));
                                    }
                                }
                            }
                        }
                        CapturedEvent::RemoteInput(input_ev) => {
                            if let Some(target_id) = active_remote_target {
                                let _ = hub_clone.send_to(
                                    target_id,
                                    WireMessage::Input {
                                        source_os: OsKind::current(),
                                        event: input_ev,
                                    },
                                ).await;
                            }
                        }
                    }
                }

                Some(cb_msg) = cb_out_rx.recv() => {
                    hub_clone.broadcast(cb_msg).await;
                }

                Some(IncomingPacket { from_peer, message }) = incoming_rx.recv() => {
                    let cfg = shared_config.read().await.clone();
                    let local_dev = local_device.read().await.clone();

                    match message {
                        WireMessage::Hello { device, .. } => {
                            push_log(
                                &mut logs,
                                format!("已建立加密连接：{} ({})", device.name, device.os.label()),
                            );
                            topology.upsert_device(&device, false, true, true, &cfg.topology_positions);
                        }
                        WireMessage::ControlEnter { from_device, entry_edge, normalized_pos } => {
                            controlled_by_peer = Some(from_device);
                            active_remote_target = None;
                            capture_ctrl.set_remote_active(false);
                            dimmer.set_dimmed(false, cfg.dim_opacity);
                            let (nx, ny) = TopologyMap::entry_to_screen_coords(
                                local_dev.virtual_bounds,
                                entry_edge,
                                normalized_pos,
                            );
                            injector.update_bounds(local_dev.virtual_bounds);
                            injector.warp_to(nx, ny);
                            edge_guard.reset();
                            push_log(&mut logs, "本机已接管焦点（由远程设备控制）".into());
                        }
                        WireMessage::ControlLeave { exit_edge, normalized_pos, .. } => {
                            active_remote_target = None;
                            capture_ctrl.set_remote_active(false);
                            dimmer.set_dimmed(false, cfg.dim_opacity);
                            let (nx, ny) = TopologyMap::entry_to_screen_coords(
                                local_dev.virtual_bounds,
                                exit_edge.opposite(),
                                normalized_pos,
                            );
                            injector.warp_to(nx, ny);
                            edge_guard.reset();
                            push_log(&mut logs, "控制权已返回本机".into());
                        }
                        WireMessage::Input { source_os, event } => {
                            let (cx, cy) = injector.inject(
                                event,
                                source_os,
                                cfg.swap_cmd_ctrl,
                                cfg.natural_scroll_adapt,
                                cfg.mouse_sensitivity,
                            );
                            // Check if remote cursor moved back off our edge toward controller
                            if let Some(controller_id) = controlled_by_peer {
                                if let Some((edge, norm_pos)) = edge_guard.evaluate(
                                    cx,
                                    cy,
                                    local_dev.virtual_bounds,
                                    cfg.edge_switch_corner_deadzone_px,
                                    cfg.edge_switch_resistance_ms,
                                ) {
                                    if let Some(target) = topology.find_neighbor(local_dev.id, edge, norm_pos) {
                                        if target.target_device_id == controller_id {
                                            controlled_by_peer = None;
                                            if cfg.dim_inactive_monitors {
                                                dimmer.set_dimmed(true, cfg.dim_opacity);
                                            }
                                            let _ = hub_clone.send_to(
                                                controller_id,
                                                WireMessage::ControlLeave {
                                                    to_device: controller_id,
                                                    exit_edge: edge,
                                                    normalized_pos: target.normalized_pos,
                                                },
                                            ).await;
                                        }
                                    }
                                }
                            }
                        }
                        WireMessage::ClipboardText { origin, text, hash } => {
                            if origin != local_dev.id && cfg.clipboard_sync_text {
                                if let Err(e) = clipboard::apply_remote_text(&clipboard_tracker, &text, hash) {
                                    warn!("Failed to apply remote clipboard text: {e}");
                                } else {
                                    push_log(&mut logs, format!("已同步远程文本剪贴板 ({} 字符)", text.chars().count()));
                                }
                            }
                        }
                        WireMessage::ClipboardImage { origin, width, height, png_bytes, hash } => {
                            if origin != local_dev.id && cfg.clipboard_sync_image {
                                if let Err(e) = clipboard::apply_remote_image(&clipboard_tracker, &png_bytes, hash) {
                                    warn!("Failed to apply remote clipboard image: {e}");
                                } else {
                                    push_log(&mut logs, format!("已同步远程图片剪贴板 ({width}x{height})"));
                                }
                            }
                        }
                        WireMessage::FileOffer { transfer_id, file_name, total_size, sha256 } => {
                            if !cfg.file_transfer_enabled {
                                let _ = hub_clone.send_to(from_peer, WireMessage::FileAck {
                                    transfer_id,
                                    accepted: false,
                                    message: "file transfer disabled on receiver".into(),
                                }).await;
                                continue;
                            }
                            let peer_name = topology
                                .nodes
                                .get(&from_peer)
                                .map(|n| n.name.clone())
                                .unwrap_or_else(|| "Peer".into());
                            let ack = file_mgr.write().await.handle_offer(
                                transfer_id,
                                peer_name,
                                &file_name,
                                total_size,
                                sha256,
                                &cfg.download_dir,
                            );
                            push_log(&mut logs, format!("开始接收文件：{file_name} ({:.1} KB)", total_size as f64 / 1024.0));
                            let _ = hub_clone.send_to(from_peer, ack).await;
                        }
                        WireMessage::FileChunk { transfer_id, offset, data } => {
                            file_mgr.write().await.handle_chunk(transfer_id, offset, &data);
                        }
                        WireMessage::FileComplete { transfer_id } => {
                            let ack = file_mgr.write().await.handle_complete(transfer_id);
                            if let WireMessage::FileAck { accepted, ref message, .. } = ack {
                                push_log(&mut logs, format!("文件接收{}: {message}", if accepted { "完成" } else { "失败" }));
                            }
                            let _ = hub_clone.send_to(from_peer, ack).await;
                        }
                        WireMessage::FileAck { message, accepted, .. } => {
                            if !accepted {
                                push_log(&mut logs, format!("文件传输提示：{message}"));
                            }
                        }
                        WireMessage::SystemCommand(action) => {
                            match action {
                                SystemAction::LockScreen if cfg.sync_lock_screen => {
                                    push_log(&mut logs, "收到远程锁屏同步指令".into());
                                    system_sync::lock_local_screen();
                                }
                                SystemAction::Sleep if cfg.sync_sleep => {
                                    push_log(&mut logs, "收到远程休眠同步指令".into());
                                    system_sync::sleep_local_machine();
                                }
                                SystemAction::SetDimming { dimmed, opacity } if cfg.dim_inactive_monitors => {
                                    dimmer.set_dimmed(dimmed, opacity);
                                }
                                _ => {}
                            }
                        }
                        WireMessage::Heartbeat { .. } | WireMessage::TopologyUpdate { .. } => {}
                    }
                }

                Some(cmd) = cmd_rx.recv() => {
                    match cmd {
                        EngineCommand::UpdateConfig(new_cfg) => {
                            let _ = new_cfg.save();
                            *crypto.write().await = CryptoContext::from_password(
                                &new_cfg.shared_password,
                                new_cfg.encryption_enabled,
                            );
                            if !new_cfg.dim_inactive_monitors {
                                dimmer.set_dimmed(false, 0.0);
                            }
                            *shared_config.write().await = new_cfg;
                            push_log(&mut logs, "配置已保存并热生效".into());
                        }
                        EngineCommand::SwitchToDevice(peer_id) => {
                            let local_dev = local_device.read().await.clone();
                            let cfg = shared_config.read().await.clone();
                            if peer_id == local_dev.id {
                                active_remote_target = None;
                                capture_ctrl.set_remote_active(false);
                                dimmer.set_dimmed(false, cfg.dim_opacity);
                                push_log(&mut logs, "已切换回本机控制".into());
                            } else if hub_clone.send_to(
                                peer_id,
                                WireMessage::ControlEnter {
                                    from_device: local_dev.id,
                                    entry_edge: ScreenEdge::Left,
                                    normalized_pos: 0.5,
                                },
                            ).await.is_ok() {
                                active_remote_target = Some(peer_id);
                                capture_ctrl.set_remote_active(true);
                                if cfg.dim_inactive_monitors {
                                    dimmer.set_dimmed(true, cfg.dim_opacity);
                                }
                                push_log(&mut logs, "已手动切换控制权至远程设备".into());
                            } else {
                                push_log(&mut logs, "切换失败：目标设备未连接或密码不匹配".into());
                            }
                        }
                        EngineCommand::ReturnControlLocal => {
                            active_remote_target = None;
                            capture_ctrl.set_remote_active(false);
                            dimmer.set_dimmed(false, 0.0);
                            push_log(&mut logs, "已将控制权归还本机".into());
                        }
                        EngineCommand::ToggleScreenLock => {
                            let mut c = shared_config.write().await;
                            c.locked_to_local_screen = !c.locked_to_local_screen;
                            let _ = c.save();
                        }
                        EngineCommand::SendFile { peer_id, path } => {
                            let peer_name = topology
                                .nodes
                                .get(&peer_id)
                                .map(|n| n.name.clone())
                                .unwrap_or_else(|| "Peer".into());
                            let hub_send = hub_clone.clone();
                            let mgr_send = file_mgr.clone();
                            push_log(&mut logs, format!("正在发送文件到 {peer_name}: {}", path.display()));
                            tokio::spawn(async move {
                                if let Err(e) = file_transfer::send_file_to_peer(
                                    hub_send, mgr_send, peer_id, peer_name, path
                                ).await {
                                    warn!("File transfer failed: {e}");
                                }
                            });
                        }
                        EngineCommand::BroadcastLockScreen => {
                            hub_clone.broadcast(WireMessage::SystemCommand(SystemAction::LockScreen)).await;
                            push_log(&mut logs, "已向所有在线设备广播锁屏指令".into());
                            if shared_config.read().await.sync_lock_screen {
                                system_sync::lock_local_screen();
                            }
                        }
                        EngineCommand::BroadcastSleep => {
                            hub_clone.broadcast(WireMessage::SystemCommand(SystemAction::Sleep)).await;
                            push_log(&mut logs, "已向所有在线设备广播休眠指令".into());
                        }
                        EngineCommand::SaveNodePosition { device_id, x, y } => {
                            topology.move_node_with_snap(device_id, x, y);
                            if let Some(node) = topology.nodes.get(&device_id) {
                                let mut c = shared_config.write().await;
                                c.topology_positions.insert(device_id, (node.x, node.y));
                                let _ = c.save();
                            }
                        }
                        EngineCommand::TestDimming(enable) => {
                            let opacity = shared_config.read().await.dim_opacity;
                            dimmer.set_dimmed(enable, opacity);
                            push_log(&mut logs, format!("屏幕变暗预览：{}", if enable { "开启" } else { "关闭" }));
                        }
                        EngineCommand::Shutdown => {
                            capture_ctrl.stop_flag.store(true, std::sync::atomic::Ordering::SeqCst);
                            capture_ctrl.set_remote_active(false);
                            dimmer.set_dimmed(false, 0.0);
                            let _ = shutdown_tx.send(true);
                            break;
                        }
                    }
                }
            }
        }
    });

    Ok(EngineHandle { cmd_tx, snapshot })
}
