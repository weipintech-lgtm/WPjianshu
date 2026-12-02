pub mod topology_canvas;

use crate::config::AppConfig;
use crate::engine::{EngineCommand, EngineHandle, UiSnapshot};
use crate::file_transfer::{TransferDirection, TransferState};
use crate::ui::topology_canvas::TopologyCanvasState;
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, RichText};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Topology,
    Transfer,
    Settings,
    Logs,
}

pub struct ShareMouseApp {
    engine: EngineHandle,
    active_tab: Tab,
    canvas: TopologyCanvasState,
    draft_config: AppConfig,
    config_dirty: bool,
    show_password: bool,
}

impl ShareMouseApp {
    pub fn new(cc: &eframe::CreationContext<'_>, engine: EngineHandle, initial_cfg: AppConfig) -> Self {
        install_cjk_fonts(&cc.egui_ctx);
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        Self {
            engine,
            active_tab: Tab::Topology,
            canvas: TopologyCanvasState::default(),
            draft_config: initial_cfg,
            config_dirty: false,
            show_password: false,
        }
    }

    fn snapshot(&self) -> UiSnapshot {
        self.engine.snapshot.blocking_read().clone()
    }
}

impl eframe::App for ShareMouseApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(250));
        let snap = self.snapshot();

        if !self.config_dirty {
            self.draft_config = snap.config.clone();
        }

        // Top Navigation & Status Header
        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.heading(RichText::new("ShareMouse-RS Pro").strong().color(Color32::from_rgb(102, 187, 255)));
                ui.separator();

                ui.selectable_value(&mut self.active_tab, Tab::Topology, "多屏拓扑");
                ui.selectable_value(&mut self.active_tab, Tab::Transfer, "剪贴板与文件");
                ui.selectable_value(&mut self.active_tab, Tab::Settings, "Pro 高级设置");
                ui.selectable_value(&mut self.active_tab, Tab::Logs, "运行日志");

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("全体锁屏").on_hover_text("向所有在线设备同步锁屏").clicked() {
                        self.engine.send(EngineCommand::BroadcastLockScreen);
                    }
                    let lock_label = if snap.config.locked_to_local_screen {
                        "已锁定本机 (点击解锁)"
                    } else {
                        "锁定本机 (Ctrl+Alt+L)"
                    };
                    if ui.button(lock_label).clicked() {
                        self.engine.send(EngineCommand::ToggleScreenLock);
                    }
                    let enc_badge = if snap.config.encryption_enabled {
                        RichText::new("AES-256-GCM").color(Color32::from_rgb(110, 230, 150))
                    } else {
                        RichText::new("未加密").color(Color32::from_rgb(245, 180, 80))
                    };
                    ui.label(enc_badge);
                });
            });
            ui.add_space(4.0);
        });

        // Bottom Status Bar
        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let connected_count = snap.nodes.iter().filter(|n| !n.is_local && n.connected).count();
                ui.label(format!(
                    "本机：{} ({}) | TCP :{} | 在线互联设备：{}",
                    snap.local_device.name,
                    snap.local_device.os.label(),
                    snap.local_device.tcp_port,
                    connected_count
                ));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if snap.active_device_id != snap.local_device.id {
                        if ui.button("立即归还控制权").clicked() {
                            self.engine.send(EngineCommand::ReturnControlLocal);
                        }
                    }
                });
            });
        });

        // Main Content
        egui::CentralPanel::default().show(ctx, |ui| {
            if !snap.input_permission_granted {
                egui::Frame::none()
                    .fill(Color32::from_rgb(75, 52, 20))
                    .rounding(6.0)
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new("⚠ 全局键鼠捕获尚未获得系统授权：请在「系统设置 → 隐私与安全性 → 辅助功能」中勾选本程序并重启，即可启用边缘自动切换与远程键鼠控制。")
                                    .color(Color32::from_rgb(255, 220, 140)),
                            );
                        });
                    });
                ui.add_space(6.0);
            }

            match self.active_tab {
                Tab::Topology => self.show_topology_tab(ui, &snap),
                Tab::Transfer => self.show_transfer_tab(ui, &snap),
                Tab::Settings => self.show_settings_tab(ui, &snap),
                Tab::Logs => self.show_logs_tab(ui, &snap),
            }
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.engine.send(EngineCommand::Shutdown);
    }
}

impl ShareMouseApp {
    fn show_topology_tab(&mut self, ui: &mut egui::Ui, snap: &UiSnapshot) {
        self.canvas.show(ui, snap, &self.engine);
        ui.add_space(10.0);
        ui.heading("局域网已发现设备");
        ui.add_space(4.0);

        egui::ScrollArea::vertical().show(ui, |ui| {
            let remotes: Vec<_> = snap.nodes.iter().filter(|n| !n.is_local).collect();
            if remotes.is_empty() {
                ui.label(
                    RichText::new("尚未发现其他局域网设备。请在另一台 macOS 或 Windows 电脑上启动 ShareMouse-RS，并确保配对密码一致。")
                        .color(Color32::GRAY),
                );
            } else {
                for peer in remotes {
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.strong(&peer.name);
                            ui.label(format!("[{}]", peer.os.label()));
                            ui.label(format!(
                                "{}×{}",
                                peer.virtual_bounds.width(),
                                peer.virtual_bounds.height()
                            ));
                            if !peer.password_matched {
                                ui.label(RichText::new("密码不匹配").color(Color32::LIGHT_RED));
                            } else if peer.connected {
                                ui.label(RichText::new("已加密连接").color(Color32::LIGHT_GREEN));
                            } else {
                                ui.label(RichText::new("连接中...").color(Color32::YELLOW));
                            }

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.add_enabled(peer.connected, egui::Button::new("发送文件...")).clicked() {
                                    if let Some(path) = rfd::FileDialog::new().pick_file() {
                                        self.engine.send(EngineCommand::SendFile {
                                            peer_id: peer.device_id,
                                            path,
                                        });
                                    }
                                }
                                if ui.add_enabled(peer.connected, egui::Button::new("接管控制")).clicked() {
                                    self.engine.send(EngineCommand::SwitchToDevice(peer.device_id));
                                }
                            });
                        });
                    });
                    ui.add_space(4.0);
                }
            }
        });
    }

    fn show_transfer_tab(&mut self, ui: &mut egui::Ui, snap: &UiSnapshot) {
        ui.heading("跨设备剪贴板同步");
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.checkbox(&mut self.draft_config.clipboard_sync_text, "同步纯文本").changed() {
                self.apply_config_now();
            }
            if ui.checkbox(&mut self.draft_config.clipboard_sync_image, "同步剪贴板图片 (PNG)").changed() {
                self.apply_config_now();
            }
            if ui.checkbox(&mut self.draft_config.file_transfer_enabled, "允许接收加密文件").changed() {
                self.apply_config_now();
            }
        });
        ui.label(format!("文件接收目录：{}", snap.config.download_dir.display()));

        ui.add_space(12.0);
        ui.separator();
        ui.add_space(6.0);
        ui.heading("加密文件传输记录 (SHA-256 完整性校验)");
        ui.add_space(4.0);

        egui::ScrollArea::vertical().show(ui, |ui| {
            if snap.transfers.is_empty() {
                ui.label(RichText::new("暂无文件传输记录。可在「多屏拓扑」页点击设备旁的「发送文件...」按钮发起传输。").color(Color32::GRAY));
            } else {
                for rec in &snap.transfers {
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let dir = match rec.direction {
                                TransferDirection::Sending => "⬆ 发送至",
                                TransferDirection::Receiving => "⬇ 接收自",
                            };
                            ui.strong(format!("{dir} {} : {}", rec.peer_name, rec.file_name));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                match &rec.state {
                                    TransferState::InProgress => {
                                        ui.label(format!("{:.0}%", rec.progress() * 100.0));
                                    }
                                    TransferState::Completed => {
                                        ui.label(RichText::new("✔ 已完成并校验通过").color(Color32::LIGHT_GREEN));
                                    }
                                    TransferState::Failed(err) => {
                                        ui.label(RichText::new(format!("✕ 失败: {err}")).color(Color32::LIGHT_RED));
                                    }
                                }
                            });
                        });
                        ui.add(egui::ProgressBar::new(rec.progress()).show_percentage());
                    });
                    ui.add_space(4.0);
                }
            }
        });
    }

    fn show_settings_tab(&mut self, ui: &mut egui::Ui, snap: &UiSnapshot) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("1. 安全加密与设备配对");
            ui.horizontal(|ui| {
                ui.label("设备名称：");
                if ui.text_edit_singleline(&mut self.draft_config.device_name).changed() {
                    self.config_dirty = true;
                }
            });
            ui.horizontal(|ui| {
                ui.label("配对密码：");
                let edit = egui::TextEdit::singleline(&mut self.draft_config.shared_password)
                    .password(!self.show_password);
                if ui.add(edit).changed() {
                    self.config_dirty = true;
                }
                ui.checkbox(&mut self.show_password, "显示密码");
            });
            if ui.checkbox(&mut self.draft_config.encryption_enabled, "启用 AES-256-GCM 端到端加密 (PBKDF2 密钥派生)").changed() {
                self.config_dirty = true;
            }

            ui.add_space(10.0);
            ui.separator();
            ui.heading("2. 边缘切换与防误触 (Pro)");
            if ui.add(
                egui::Slider::new(&mut self.draft_config.edge_switch_resistance_ms, 0..=500)
                    .text("边界阻力停留时间 (ms)"),
            ).changed() {
                self.config_dirty = true;
            }
            if ui.add(
                egui::Slider::new(&mut self.draft_config.edge_switch_corner_deadzone_px, 0..=100)
                    .text("屏幕四角防误触死区 (px)"),
            ).changed() {
                self.config_dirty = true;
            }
            if ui.checkbox(&mut self.draft_config.require_modifier_to_switch, "仅在按住修饰键 (Ctrl/Alt/Cmd) 时允许跨屏切换").changed() {
                self.config_dirty = true;
            }

            ui.add_space(10.0);
            ui.separator();
            ui.heading("3. 跨平台键鼠映射 (macOS ↔ Windows)");
            if ui.checkbox(&mut self.draft_config.swap_cmd_ctrl, "自动互换 macOS Command 与 Windows Control").changed() {
                self.config_dirty = true;
            }
            if ui.checkbox(&mut self.draft_config.natural_scroll_adapt, "跨平台自动适配滚轮方向 (自然滚动 ↔ 经典滚动)").changed() {
                self.config_dirty = true;
            }
            if ui.add(
                egui::Slider::new(&mut self.draft_config.mouse_sensitivity, 0.25..=2.5)
                    .text("远程鼠标灵敏度"),
            ).changed() {
                self.config_dirty = true;
            }

            ui.add_space(10.0);
            ui.separator();
            ui.heading("4. 系统联动与非活动屏幕变暗 (Monitor Dimming)");
            if ui.checkbox(&mut self.draft_config.sync_lock_screen, "允许远程同步锁屏").changed() {
                self.config_dirty = true;
            }
            if ui.checkbox(&mut self.draft_config.sync_sleep, "允许远程同步休眠").changed() {
                self.config_dirty = true;
            }
            if ui.checkbox(&mut self.draft_config.dim_inactive_monitors, "控制远程电脑时自动调暗本机屏幕").changed() {
                self.config_dirty = true;
            }
            if ui.add(
                egui::Slider::new(&mut self.draft_config.dim_opacity, 0.05..=0.70)
                    .text("屏幕变暗强度"),
            ).changed() {
                self.config_dirty = true;
            }
            ui.horizontal(|ui| {
                let preview_label = if snap.is_dimmed { "恢复屏幕亮度" } else { "预览屏幕变暗效果" };
                if ui.button(preview_label).clicked() {
                    self.engine.send(EngineCommand::TestDimming(!snap.is_dimmed));
                }
                if ui.button("向所有设备发送休眠").clicked() {
                    self.engine.send(EngineCommand::BroadcastSleep);
                }
            });

            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if ui.button(RichText::new("保存并热生效").strong()).clicked() {
                    self.apply_config_now();
                }
                if self.config_dirty {
                    ui.label(RichText::new("有未保存的更改").color(Color32::YELLOW));
                }
            });
        });
    }

    fn show_logs_tab(&self, ui: &mut egui::Ui, snap: &UiSnapshot) {
        ui.heading("实时事件日志");
        ui.add_space(4.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            for line in &snap.logs {
                ui.monospace(line);
            }
        });
    }

    fn apply_config_now(&mut self) {
        self.engine
            .send(EngineCommand::UpdateConfig(self.draft_config.clone()));
        self.config_dirty = false;
    }
}

/// Attempts to load a native CJK font on macOS or Windows so Chinese UI renders cleanly.
fn install_cjk_fonts(ctx: &egui::Context) {
    let candidates: &[&str] = &[
        "/System/Library/Fonts/PingFang.ttc",
        "/System/Library/Fonts/STHeiti Medium.ttc",
        "/System/Library/Fonts/Hiragino Sans GB.ttc",
        "C:\\Windows\\Fonts\\msyh.ttc",
        "C:\\Windows\\Fonts\\simhei.ttf",
    ];

    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = FontDefinitions::default();
            fonts.font_data.insert(
                "system_cjk".to_owned(),
                FontData::from_owned(bytes).into(),
            );
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "system_cjk".to_owned());
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .push("system_cjk".to_owned());
            ctx.set_fonts(fonts);
            break;
        }
    }
}
