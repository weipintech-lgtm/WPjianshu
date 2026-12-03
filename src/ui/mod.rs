pub mod theme;
pub mod topology_canvas;

use crate::config::AppConfig;
use crate::engine::{EngineCommand, EngineHandle, UiSnapshot};
use crate::file_transfer::{TransferDirection, TransferState};
use crate::ui::theme::{
    apply_theme, card, card_divider, draw_brand_icon, primary_button, secondary_button,
    section_title, setting_row, sidebar_item, status_pill, toggle_switch, Palette, ThemeMode,
};
use crate::ui::topology_canvas::TopologyCanvasState;
use eframe::egui::{self, FontData, FontDefinitions, FontFamily, RichText, Rounding, Stroke, Vec2};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NavSection {
    Monitors,
    NetworkSecurity,
    Switching,
    InputClipboard,
    FileTransfer,
    SystemSync,
    Logs,
}

impl NavSection {
    fn header(self) -> (&'static str, &'static str) {
        match self {
            NavSection::Monitors => (
                "显示器布局",
                "拖动调整每台电脑的物理摆放位置，鼠标移至相邻边缘即可自动跨屏控制",
            ),
            NavSection::NetworkSecurity => (
                "网络与安全",
                "配置设备名称、局域网配对密码与 AES-256-GCM 端到端加密通道",
            ),
            NavSection::Switching => (
                "边缘切换与防误触",
                "精细调节跨屏边界阻力、四角死区与热键门控，避免工作时误切屏幕",
            ),
            NavSection::InputClipboard => (
                "键鼠与剪贴板",
                "自动适配 macOS 与 Windows 键位、滚轮方向及跨设备文本/图片剪贴板",
            ),
            NavSection::FileTransfer => (
                "加密文件传输",
                "通过 AES-256-GCM 通道分块流式发送文件，并进行 SHA-256 完整性校验",
            ),
            NavSection::SystemSync => (
                "系统联动与屏幕变暗",
                "同步锁屏或休眠状态，并在操作远程电脑时柔和调暗非活动屏幕",
            ),
            NavSection::Logs => ("运行日志", "查看局域网发现、握手认证与跨屏切换的实时事件记录"),
        }
    }
}

pub struct ShareMouseApp {
    engine: EngineHandle,
    active_nav: NavSection,
    theme_mode: ThemeMode,
    canvas: TopologyCanvasState,
    draft_config: AppConfig,
    text_dirty: bool,
    show_password: bool,
}

impl ShareMouseApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        engine: EngineHandle,
        initial_cfg: AppConfig,
    ) -> Self {
        install_cjk_fonts(&cc.egui_ctx);
        let theme_mode = ThemeMode::Light;
        apply_theme(&cc.egui_ctx, theme_mode);
        Self {
            engine,
            active_nav: NavSection::Monitors,
            theme_mode,
            canvas: TopologyCanvasState::default(),
            draft_config: initial_cfg,
            text_dirty: false,
            show_password: false,
        }
    }

    fn snapshot(&self) -> UiSnapshot {
        self.engine.snapshot.blocking_read().clone()
    }

    fn apply_config_now(&mut self) {
        self.engine
            .send(EngineCommand::UpdateConfig(self.draft_config.clone()));
        self.text_dirty = false;
    }
}

impl eframe::App for ShareMouseApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(250));
        let p = apply_theme(ctx, self.theme_mode);
        let snap = self.snapshot();

        if !self.text_dirty {
            self.draft_config = snap.config.clone();
        }

        let online_peers = snap
            .nodes
            .iter()
            .filter(|n| !n.is_local && n.connected)
            .count();

        // 1. Left ShareMouse-style Sidebar Navigation
        egui::SidePanel::left("sidebar_panel")
            .resizable(false)
            .exact_width(214.0)
            .frame(
                egui::Frame::none()
                    .fill(p.bg_sidebar)
                    .stroke(Stroke::new(1.0_f32, p.border_subtle))
                    .inner_margin(egui::Margin::symmetric(12.0, 14.0)),
            )
            .show(ctx, |ui| {
                self.show_sidebar(ui, &snap, online_peers, &p);
            });

        // 2. Main Right Content Area
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(p.bg_window)
                    .inner_margin(egui::Margin::symmetric(22.0, 16.0)),
            )
            .show(ctx, |ui| {
                self.show_header_bar(ui, &snap, &p);
                ui.add_space(10.0);

                if !snap.input_permission_granted {
                    self.show_permission_banner(ui, &p);
                    ui.add_space(10.0);
                }

                match self.active_nav {
                    NavSection::Monitors => self.show_monitors_page(ui, &snap, &p),
                    NavSection::NetworkSecurity => self.show_network_security_page(ui, &snap, &p),
                    NavSection::Switching => self.show_switching_page(ui, &p),
                    NavSection::InputClipboard => self.show_input_clipboard_page(ui, &p),
                    NavSection::FileTransfer => self.show_file_transfer_page(ui, &snap, &p),
                    NavSection::SystemSync => self.show_system_sync_page(ui, &snap, &p),
                    NavSection::Logs => self.show_logs_page(ui, &snap, &p),
                }
            });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.engine.send(EngineCommand::Shutdown);
    }
}

impl ShareMouseApp {
    fn show_sidebar(
        &mut self,
        ui: &mut egui::Ui,
        snap: &UiSnapshot,
        online_peers: usize,
        p: &Palette,
    ) {
        // Brand Header
        ui.horizontal(|ui| {
            draw_brand_icon(ui, 30.0, p);
            ui.add_space(2.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("ShareMouse")
                            .size(14.5)
                            .strong()
                            .color(p.text_primary),
                    );
                    egui::Frame::none()
                        .fill(p.accent_soft)
                        .rounding(Rounding::same(4.0))
                        .inner_margin(egui::Margin::symmetric(5.0, 1.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new("PRO").size(9.5).strong().color(p.accent));
                        });
                });
                ui.label(
                    RichText::new("跨平台键鼠共享引擎")
                        .size(10.5)
                        .color(p.text_secondary),
                );
            });
        });

        ui.add_space(16.0);

        let peer_badge = if online_peers > 0 {
            Some(online_peers.to_string())
        } else {
            None
        };
        let active_transfers = snap
            .transfers
            .iter()
            .filter(|t| matches!(t.state, TransferState::InProgress))
            .count();
        let transfer_badge = if active_transfers > 0 {
            Some(active_transfers.to_string())
        } else {
            None
        };

        let nav_items: &[(NavSection, &str, &str, Option<&str>)] = &[
            (NavSection::Monitors, "▣", "显示器布局", peer_badge.as_deref()),
            (NavSection::NetworkSecurity, "◈", "网络与安全", None),
            (NavSection::Switching, "⇄", "边缘切换", None),
            (NavSection::InputClipboard, "⌘", "键鼠与剪贴板", None),
            (NavSection::FileTransfer, "⇅", "文件传输", transfer_badge.as_deref()),
            (NavSection::SystemSync, "◐", "系统联动", None),
            (NavSection::Logs, "≡", "运行日志", None),
        ];

        ui.spacing_mut().item_spacing.y = 3.0;
        for &(section, icon, label, badge) in nav_items {
            if sidebar_item(ui, icon, label, self.active_nav == section, badge, p).clicked() {
                self.active_nav = section;
            }
        }

        // Bottom Device Summary & Theme Switcher
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.add_space(2.0);
            let theme_label = match self.theme_mode {
                ThemeMode::Light => "☾  切换深色外观",
                ThemeMode::Dark => "☀  切换浅色外观",
            };
            if ui
                .add_sized(
                    Vec2::new(ui.available_width(), 30.0),
                    egui::Button::new(RichText::new(theme_label).size(12.0).color(p.text_secondary))
                        .fill(p.bg_card)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .rounding(Rounding::same(8.0)),
                )
                .clicked()
            {
                self.theme_mode = match self.theme_mode {
                    ThemeMode::Light => ThemeMode::Dark,
                    ThemeMode::Dark => ThemeMode::Light,
                };
            }

            ui.add_space(8.0);

            egui::Frame::none()
                .fill(p.bg_card)
                .stroke(Stroke::new(1.0_f32, p.border))
                .rounding(Rounding::same(9.0))
                .inner_margin(egui::Margin::symmetric(10.0, 9.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let dot_color = if online_peers > 0 {
                            p.success
                        } else {
                            p.accent
                        };
                        let (dot_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
                        ui.painter().circle_filled(dot_rect.center(), 4.0_f32, dot_color);
                        ui.label(
                            RichText::new(&snap.local_device.name)
                                .size(12.0)
                                .strong()
                                .color(p.text_primary),
                        );
                    });
                    ui.add_space(3.0);
                    ui.label(
                        RichText::new(format!(
                            "{} · TCP :{} · {} 台在线",
                            snap.local_device.os.label(),
                            snap.local_device.tcp_port,
                            online_peers
                        ))
                        .size(10.5)
                        .color(p.text_secondary),
                    );
                });
        });
    }

    fn show_header_bar(&mut self, ui: &mut egui::Ui, snap: &UiSnapshot, p: &Palette) {
        let (title, subtitle) = self.active_nav.header();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(title).size(20.0).strong().color(p.text_primary));
                ui.label(RichText::new(subtitle).size(12.0).color(p.text_secondary));
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if snap.active_device_id != snap.local_device.id {
                    if primary_button(ui, "归还控制权", p).clicked() {
                        self.engine.send(EngineCommand::ReturnControlLocal);
                    }
                }

                if secondary_button(ui, "全体锁屏", p)
                    .on_hover_text("向所有已连接设备发送锁屏指令")
                    .clicked()
                {
                    self.engine.send(EngineCommand::BroadcastLockScreen);
                }

                let lock_text = if snap.config.locked_to_local_screen {
                    "已锁定本机"
                } else {
                    "锁定本机"
                };
                let lock_btn = if snap.config.locked_to_local_screen {
                    egui::Button::new(RichText::new(lock_text).size(12.5).strong().color(p.warning))
                        .fill(p.warning_soft)
                        .stroke(Stroke::new(1.0_f32, p.warning))
                        .rounding(Rounding::same(7.0))
                } else {
                    egui::Button::new(RichText::new(lock_text).size(12.5).color(p.text_primary))
                        .fill(p.bg_card)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .rounding(Rounding::same(7.0))
                };
                if ui
                    .add(lock_btn)
                    .on_hover_text("快捷键：Ctrl + Alt + L")
                    .clicked()
                {
                    self.engine.send(EngineCommand::ToggleScreenLock);
                }

                if snap.config.encryption_enabled {
                    status_pill(ui, "AES-256-GCM", p.success, p.success_soft);
                } else {
                    status_pill(ui, "未加密", p.warning, p.warning_soft);
                }
            });
        });
    }

    fn show_permission_banner(&self, ui: &mut egui::Ui, p: &Palette) {
        egui::Frame::none()
            .fill(p.warning_soft)
            .stroke(Stroke::new(1.0_f32, p.warning))
            .rounding(Rounding::same(9.0))
            .inner_margin(egui::Margin::symmetric(14.0, 9.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("⚠ 需要辅助功能权限：请在「系统设置 → 隐私与安全性 → 辅助功能」中允许 ShareMouse-RS 控制电脑，以启用边缘自动跨屏与键鼠同步。")
                            .size(12.0)
                            .color(p.warning),
                    );
                });
            });
    }

    fn show_monitors_page(&mut self, ui: &mut egui::Ui, snap: &UiSnapshot, p: &Palette) {
        self.canvas
            .show(ui, snap, &self.engine, p, self.theme_mode);

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("局域网设备列表")
                    .size(13.0)
                    .strong()
                    .color(p.text_secondary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if secondary_button(ui, "居中画布", p).clicked() {
                    self.canvas.reset_view();
                }
            });
        });
        ui.add_space(6.0);

        egui::ScrollArea::vertical().show(ui, |ui| {
            let remotes: Vec<_> = snap.nodes.iter().filter(|n| !n.is_local).collect();
            if remotes.is_empty() {
                card(ui, p, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new("正在自动扫描局域网中的其他设备...")
                                .size(13.5)
                                .strong()
                                .color(p.text_primary),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("在另一台 macOS 或 Windows 电脑启动 ShareMouse-RS，并保持相同的配对密码即可自动互联")
                                .size(12.0)
                                .color(p.text_secondary),
                        );
                        ui.add_space(10.0);
                    });
                });
            } else {
                for peer in remotes {
                    let is_active = peer.device_id == snap.active_device_id;
                    card(ui, p, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (dot, _) =
                                ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                            let dot_color = if !peer.password_matched {
                                p.danger
                            } else if peer.connected {
                                p.success
                            } else {
                                p.warning
                            };
                            ui.painter().circle_filled(dot.center(), 4.5_f32, dot_color);

                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(&peer.name)
                                            .size(13.5)
                                            .strong()
                                            .color(p.text_primary),
                                    );
                                    status_pill(
                                        ui,
                                        peer.os.label(),
                                        p.text_secondary,
                                        p.bg_window,
                                    );
                                    if is_active {
                                        status_pill(ui, "当前焦点", p.accent, p.accent_soft);
                                    }
                                });
                                let state_desc = if !peer.password_matched {
                                    "配对密码不匹配，请在「网络与安全」中核对密码"
                                } else if peer.connected {
                                    "AES-256-GCM 加密通道已就绪"
                                } else {
                                    "正在建立连接..."
                                };
                                ui.label(
                                    RichText::new(format!(
                                        "{} × {}  ·  {}",
                                        peer.virtual_bounds.width(),
                                        peer.virtual_bounds.height(),
                                        state_desc
                                    ))
                                    .size(11.5)
                                    .color(p.text_secondary),
                                );
                            });

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.add_enabled_ui(peer.connected, |ui| {
                                        if secondary_button(ui, "发送文件...", p).clicked() {
                                            if let Some(path) = rfd::FileDialog::new().pick_file() {
                                                self.engine.send(EngineCommand::SendFile {
                                                    peer_id: peer.device_id,
                                                    path,
                                                });
                                            }
                                        }
                                        if primary_button(ui, "接管控制", p).clicked() {
                                            self.engine.send(EngineCommand::SwitchToDevice(
                                                peer.device_id,
                                            ));
                                        }
                                    });
                                },
                            );
                        });
                    });
                    ui.add_space(6.0);
                }
            }
        });
    }

    fn show_network_security_page(&mut self, ui: &mut egui::Ui, snap: &UiSnapshot, p: &Palette) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            section_title(ui, "设备标识与配对密码", p);
            card(ui, p, |ui| {
                ui.set_width(ui.available_width());
                setting_row(
                    ui,
                    p,
                    "本机显示名称",
                    "将在其他电脑的显示器拓扑画布中展示",
                    |ui| {
                        let resp = ui.add_sized(
                            Vec2::new(220.0, 28.0),
                            egui::TextEdit::singleline(&mut self.draft_config.device_name),
                        );
                        if resp.changed() {
                            self.text_dirty = true;
                        }
                    },
                );

                card_divider(ui, p);

                setting_row(
                    ui,
                    p,
                    "共享配对密码",
                    "所有需要互联的电脑必须设置一致的密码（通过 PBKDF2 派生密钥）",
                    |ui| {
                        ui.checkbox(&mut self.show_password, "显示");
                        let edit = egui::TextEdit::singleline(&mut self.draft_config.shared_password)
                            .password(!self.show_password);
                        if ui.add_sized(Vec2::new(190.0, 28.0), edit).changed() {
                            self.text_dirty = true;
                        }
                    },
                );

                card_divider(ui, p);

                setting_row(
                    ui,
                    p,
                    "启用 AES-256-GCM 端到端加密",
                    "对所有键鼠事件、剪贴板与文件数据分帧加密并校验完整性",
                    |ui| {
                        if toggle_switch(ui, &mut self.draft_config.encryption_enabled, p).changed()
                        {
                            self.apply_config_now();
                        }
                    },
                );
            });

            if self.text_dirty {
                ui.add_space(10.0);
                egui::Frame::none()
                    .fill(p.accent_soft)
                    .stroke(Stroke::new(1.0_f32, p.accent))
                    .rounding(Rounding::same(9.0))
                    .inner_margin(egui::Margin::symmetric(14.0, 10.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("设备名称或配对密码已修改，点击保存立即热生效")
                                    .size(12.5)
                                    .color(p.accent),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if primary_button(ui, "保存并生效", p).clicked() {
                                        self.apply_config_now();
                                    }
                                    if secondary_button(ui, "放弃更改", p).clicked() {
                                        self.draft_config = snap.config.clone();
                                        self.text_dirty = false;
                                    }
                                },
                            );
                        });
                    });
            }

            ui.add_space(10.0);
            section_title(ui, "网络端口信息", p);
            card(ui, p, |ui| {
                ui.set_width(ui.available_width());
                setting_row(ui, p, "加密数据通道 (TCP)", "低延迟 TCP_NODELAY 长连接端口", |ui| {
                    status_pill(
                        ui,
                        &format!("TCP {}", snap.local_device.tcp_port),
                        p.text_primary,
                        p.bg_window,
                    );
                });
                card_divider(ui, p);
                setting_row(ui, p, "局域网自动发现 (UDP)", "同网段 UDP 广播信标端口", |ui| {
                    status_pill(
                        ui,
                        &format!("UDP {}", snap.config.discovery_port),
                        p.text_primary,
                        p.bg_window,
                    );
                });
            });
        });
    }

    fn show_switching_page(&mut self, ui: &mut egui::Ui, p: &Palette) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            section_title(ui, "防误触与边界策略", p);
            card(ui, p, |ui| {
                ui.set_width(ui.available_width());
                setting_row(
                    ui,
                    p,
                    "边界阻力停留时间",
                    "光标顶住屏幕边缘超过设定时长后才会切往相邻电脑（0 ms 为立即切换）",
                    |ui| {
                        let resp = ui.add(
                            egui::Slider::new(
                                &mut self.draft_config.edge_switch_resistance_ms,
                                0..=500,
                            )
                            .suffix(" ms"),
                        );
                        if resp.drag_stopped() || resp.lost_focus() || resp.changed() {
                            self.apply_config_now();
                        }
                    },
                );

                card_divider(ui, p);

                setting_row(
                    ui,
                    p,
                    "屏幕四角防误触死区",
                    "屏蔽屏幕四个角落的边缘切换，避免点击关闭按钮或触发热角时误切",
                    |ui| {
                        let resp = ui.add(
                            egui::Slider::new(
                                &mut self.draft_config.edge_switch_corner_deadzone_px,
                                0..=100,
                            )
                            .suffix(" px"),
                        );
                        if resp.drag_stopped() || resp.lost_focus() || resp.changed() {
                            self.apply_config_now();
                        }
                    },
                );

                card_divider(ui, p);

                setting_row(
                    ui,
                    p,
                    "需要按住修饰键才允许跨屏",
                    "开启后仅在按住 Ctrl / Alt / Command 并将光标移至边缘时触发切换",
                    |ui| {
                        if toggle_switch(
                            ui,
                            &mut self.draft_config.require_modifier_to_switch,
                            p,
                        )
                        .changed()
                        {
                            self.apply_config_now();
                        }
                    },
                );

                card_divider(ui, p);

                setting_row(
                    ui,
                    p,
                    "锁定焦点在本机屏幕",
                    "临时禁止光标离开当前屏幕（也可随时按全局快捷键 Ctrl + Alt + L 切换）",
                    |ui| {
                        if toggle_switch(ui, &mut self.draft_config.locked_to_local_screen, p)
                            .changed()
                        {
                            self.apply_config_now();
                        }
                    },
                );
            });
        });
    }

    fn show_input_clipboard_page(&mut self, ui: &mut egui::Ui, p: &Palette) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            section_title(ui, "跨平台键鼠映射（macOS ↔ Windows）", p);
            card(ui, p, |ui| {
                ui.set_width(ui.available_width());
                setting_row(
                    ui,
                    p,
                    "自动互换 Command 与 Control",
                    "跨系统控制时自动保持复制/粘贴/撤销等常用快捷键肌肉记忆一致",
                    |ui| {
                        if toggle_switch(ui, &mut self.draft_config.swap_cmd_ctrl, p).changed() {
                            self.apply_config_now();
                        }
                    },
                );

                card_divider(ui, p);

                setting_row(
                    ui,
                    p,
                    "跨平台滚轮方向自适应",
                    "在 macOS 自然滚动与 Windows 经典滚动之间自动翻转垂直滚轮方向",
                    |ui| {
                        if toggle_switch(ui, &mut self.draft_config.natural_scroll_adapt, p)
                            .changed()
                        {
                            self.apply_config_now();
                        }
                    },
                );

                card_divider(ui, p);

                setting_row(
                    ui,
                    p,
                    "远程鼠标灵敏度",
                    "调节控制远程设备时的光标移动速度倍率",
                    |ui| {
                        let resp = ui.add(
                            egui::Slider::new(&mut self.draft_config.mouse_sensitivity, 0.25..=2.5)
                                .fixed_decimals(2)
                                .suffix("×"),
                        );
                        if resp.changed() {
                            self.apply_config_now();
                        }
                    },
                );
            });

            ui.add_space(10.0);
            section_title(ui, "跨设备剪贴板同步", p);
            card(ui, p, |ui| {
                ui.set_width(ui.available_width());
                setting_row(
                    ui,
                    p,
                    "同步纯文本剪贴板",
                    "复制文字后自动加密推送到局域网内所有已连接设备",
                    |ui| {
                        if toggle_switch(ui, &mut self.draft_config.clipboard_sync_text, p)
                            .changed()
                        {
                            self.apply_config_now();
                        }
                    },
                );

                card_divider(ui, p);

                setting_row(
                    ui,
                    p,
                    "同步剪贴板图片（无损 PNG）",
                    "支持截图跨设备直接粘贴，内置内容哈希防止循环回传",
                    |ui| {
                        if toggle_switch(ui, &mut self.draft_config.clipboard_sync_image, p)
                            .changed()
                        {
                            self.apply_config_now();
                        }
                    },
                );
            });
        });
    }

    fn show_file_transfer_page(&mut self, ui: &mut egui::Ui, snap: &UiSnapshot, p: &Palette) {
        section_title(ui, "文件接收设置", p);
        card(ui, p, |ui| {
            ui.set_width(ui.available_width());
            setting_row(
                ui,
                p,
                "允许接收加密文件",
                &format!("默认保存目录：{}", snap.config.download_dir.display()),
                |ui| {
                    if toggle_switch(ui, &mut self.draft_config.file_transfer_enabled, p).changed() {
                        self.apply_config_now();
                    }
                },
            );
        });

        ui.add_space(10.0);
        section_title(ui, "传输任务记录（SHA-256 校验）", p);

        egui::ScrollArea::vertical().show(ui, |ui| {
            if snap.transfers.is_empty() {
                card(ui, p, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        ui.add_space(16.0);
                        ui.label(
                            RichText::new("暂无文件传输记录")
                                .size(13.5)
                                .strong()
                                .color(p.text_primary),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("在「显示器布局」页点击已连接设备旁的「发送文件...」即可开始高速加密传输")
                                .size(12.0)
                                .color(p.text_secondary),
                        );
                        ui.add_space(16.0);
                    });
                });
            } else {
                for rec in &snap.transfers {
                    card(ui, p, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let dir = match rec.direction {
                                TransferDirection::Sending => "⬆ 发送至",
                                TransferDirection::Receiving => "⬇ 接收自",
                            };
                            ui.label(
                                RichText::new(format!("{dir} {} · {}", rec.peer_name, rec.file_name))
                                    .size(13.0)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| match &rec.state {
                                    TransferState::InProgress => {
                                        status_pill(
                                            ui,
                                            &format!("{:.0}%", rec.progress() * 100.0),
                                            p.accent,
                                            p.accent_soft,
                                        );
                                    }
                                    TransferState::Completed => {
                                        status_pill(ui, "✔ 校验通过", p.success, p.success_soft);
                                    }
                                    TransferState::Failed(err) => {
                                        status_pill(
                                            ui,
                                            &format!("✕ 失败: {err}"),
                                            p.danger,
                                            p.danger_soft,
                                        );
                                    }
                                },
                            );
                        });
                        ui.add_space(6.0);
                        ui.add(
                            egui::ProgressBar::new(rec.progress())
                                .fill(p.accent)
                                .rounding(Rounding::same(5.0))
                                .desired_height(8.0),
                        );
                    });
                    ui.add_space(6.0);
                }
            }
        });
    }

    fn show_system_sync_page(&mut self, ui: &mut egui::Ui, snap: &UiSnapshot, p: &Palette) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            section_title(ui, "非活动屏幕变暗（Monitor Dimming）", p);
            card(ui, p, |ui| {
                ui.set_width(ui.available_width());
                setting_row(
                    ui,
                    p,
                    "控制远程电脑时自动调暗本机屏幕",
                    "通过系统 Gamma 曲线柔和压暗，一眼区分当前正在操作哪台电脑",
                    |ui| {
                        if toggle_switch(ui, &mut self.draft_config.dim_inactive_monitors, p)
                            .changed()
                        {
                            self.apply_config_now();
                        }
                    },
                );

                card_divider(ui, p);

                setting_row(
                    ui,
                    p,
                    "屏幕变暗强度",
                    "数值越大，非活动屏幕压暗效果越明显",
                    |ui| {
                        let resp = ui.add(
                            egui::Slider::new(&mut self.draft_config.dim_opacity, 0.05..=0.70)
                                .fixed_decimals(2),
                        );
                        if resp.changed() {
                            self.apply_config_now();
                        }
                    },
                );

                card_divider(ui, p);

                setting_row(
                    ui,
                    p,
                    "立即预览变暗效果",
                    "测试本机 Gamma 调节是否正常工作",
                    |ui| {
                        let label = if snap.is_dimmed {
                            "恢复正常亮度"
                        } else {
                            "预览变暗效果"
                        };
                        if secondary_button(ui, label, p).clicked() {
                            self.engine.send(EngineCommand::TestDimming(!snap.is_dimmed));
                        }
                    },
                );
            });

            ui.add_space(10.0);
            section_title(ui, "多机锁屏与休眠联动", p);
            card(ui, p, |ui| {
                ui.set_width(ui.available_width());
                setting_row(
                    ui,
                    p,
                    "响应远程同步锁屏",
                    "当任意一台已配对设备触发「全体锁屏」时，本机自动锁屏",
                    |ui| {
                        if toggle_switch(ui, &mut self.draft_config.sync_lock_screen, p).changed() {
                            self.apply_config_now();
                        }
                    },
                );

                card_divider(ui, p);

                setting_row(
                    ui,
                    p,
                    "响应远程同步休眠",
                    "当其他已配对设备发出休眠指令时，本机同步进入休眠",
                    |ui| {
                        if toggle_switch(ui, &mut self.draft_config.sync_sleep, p).changed() {
                            self.apply_config_now();
                        }
                    },
                );

                card_divider(ui, p);

                setting_row(
                    ui,
                    p,
                    "手动广播系统指令",
                    "立即向所有已连接设备发送锁屏或休眠命令",
                    |ui| {
                        if secondary_button(ui, "全体休眠", p).clicked() {
                            self.engine.send(EngineCommand::BroadcastSleep);
                        }
                        if secondary_button(ui, "全体锁屏", p).clicked() {
                            self.engine.send(EngineCommand::BroadcastLockScreen);
                        }
                    },
                );
            });
        });
    }

    fn show_logs_page(&self, ui: &mut egui::Ui, snap: &UiSnapshot, p: &Palette) {
        card(ui, p, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(ui.available_height() - 12.0);
            egui::ScrollArea::vertical()
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    if snap.logs.is_empty() {
                        ui.label(RichText::new("暂无日志记录").color(p.text_muted));
                    } else {
                        for line in &snap.logs {
                            ui.label(
                                RichText::new(line)
                                    .font(egui::FontId::monospace(11.5))
                                    .color(p.text_secondary),
                            );
                        }
                    }
                });
        });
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
