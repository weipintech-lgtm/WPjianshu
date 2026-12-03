use crate::engine::{EngineCommand, EngineHandle, UiSnapshot};
use crate::protocol::OsKind;
use crate::topology::TopologyNode;
use crate::ui::theme::{Palette, ThemeMode};
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Rounding, Sense, Stroke, Vec2};
use uuid::Uuid;

pub struct TopologyCanvasState {
    dragging_node: Option<Uuid>,
    drag_offset: Vec2,
    local_override: Option<(Uuid, f32, f32)>,
    pub selected_node: Option<Uuid>,
    pan_offset: Vec2,
}

impl Default for TopologyCanvasState {
    fn default() -> Self {
        Self {
            dragging_node: None,
            drag_offset: Vec2::ZERO,
            local_override: None,
            selected_node: None,
            pan_offset: Vec2::ZERO,
        }
    }
}

impl TopologyCanvasState {
    pub fn reset_view(&mut self) {
        self.pan_offset = Vec2::ZERO;
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        snap: &UiSnapshot,
        engine: &EngineHandle,
        p: &Palette,
        mode: ThemeMode,
    ) {
        let available = ui.available_size();
        let canvas_height = (available.y * 0.54).clamp(260.0, 420.0);
        let (rect, response) = ui.allocate_exact_size(
            Vec2::new(available.x, canvas_height),
            Sense::click_and_drag(),
        );

        let painter = ui.painter_at(rect);

        // 1. Canvas container & subtle dot grid (ShareMouse Monitor Manager aesthetic)
        painter.rect_filled(rect, Rounding::same(12.0), p.bg_canvas);
        painter.rect_stroke(rect, Rounding::same(12.0), Stroke::new(1.0_f32, p.border));

        let dot_step = 20.0_f32;
        let mut gx = rect.min.x + 14.0;
        while gx < rect.max.x - 8.0 {
            let mut gy = rect.min.y + 14.0;
            while gy < rect.max.y - 8.0 {
                painter.circle_filled(Pos2::new(gx, gy), 1.0_f32, p.canvas_dot);
                gy += dot_step;
            }
            gx += dot_step;
        }

        let mut nodes = snap.nodes.clone();
        nodes.sort_by_key(|n| (!n.is_local, n.name.clone()));

        // Auto-center bounding box of all monitors inside the canvas
        let origin = self.compute_origin(rect, &nodes);

        // 2. Pointer interactions (drag monitor, select, double-click to take control)
        let pointer_pos = response.interact_pointer_pos();
        let hovered_id = pointer_pos.and_then(|pt| {
            nodes
                .iter()
                .rev()
                .find(|n| self.node_screen_rect(n, origin).contains(pt))
                .map(|n| n.device_id)
        });

        if hovered_id.is_some() {
            ui.ctx().set_cursor_icon(if self.dragging_node.is_some() {
                egui::CursorIcon::Grabbing
            } else {
                egui::CursorIcon::Grab
            });
        }

        if response.clicked() {
            self.selected_node = hovered_id;
        }

        if response.drag_started() {
            if let Some(pt) = pointer_pos {
                for node in nodes.iter().rev() {
                    let nrect = self.node_screen_rect(node, origin);
                    if nrect.contains(pt) {
                        self.dragging_node = Some(node.device_id);
                        self.selected_node = Some(node.device_id);
                        self.drag_offset = pt - nrect.min;
                        self.local_override = Some((node.device_id, node.x, node.y));
                        break;
                    }
                }
            }
        }

        if response.dragged() {
            if let (Some(drag_id), Some(pt)) = (self.dragging_node, pointer_pos) {
                let new_top_left = pt - self.drag_offset;
                let logical_x = new_top_left.x - origin.x;
                let logical_y = new_top_left.y - origin.y;
                self.local_override = Some((drag_id, logical_x, logical_y));
            }
        }

        if response.drag_stopped() {
            if let Some((id, lx, ly)) = self.local_override.take() {
                engine.send(EngineCommand::SaveNodePosition {
                    device_id: id,
                    x: lx,
                    y: ly,
                });
            }
            self.dragging_node = None;
        }

        if response.double_clicked() {
            if let Some(pt) = pointer_pos {
                for node in nodes.iter().rev() {
                    if self.node_screen_rect(node, origin).contains(pt) {
                        engine.send(EngineCommand::SwitchToDevice(node.device_id));
                        break;
                    }
                }
            }
        }

        // 3. Draw magnetic edge bridges between adjacent monitors
        self.draw_edge_bridges(&painter, &nodes, origin, p);

        // 4. Draw each monitor with realistic bezel, stand, badges and status
        for (idx, node) in nodes.iter().enumerate() {
            let nrect = self.node_screen_rect(node, origin);
            let is_active = node.device_id == snap.active_device_id;
            let is_selected = self.selected_node == Some(node.device_id);
            let is_hovered = hovered_id == Some(node.device_id);
            let is_dragging = self.dragging_node == Some(node.device_id);

            self.draw_monitor_card(
                &painter,
                nrect,
                node,
                idx + 1,
                is_active,
                is_selected,
                is_hovered,
                is_dragging,
                p,
                mode,
            );
        }

        // 5. Floating overlay legend & hint at bottom of canvas
        let hint_bg = match mode {
            ThemeMode::Light => Color32::from_rgba_unmultiplied(255, 255, 255, 215),
            ThemeMode::Dark => Color32::from_rgba_unmultiplied(28, 33, 42, 220),
        };
        let hint_rect = Rect::from_min_max(
            Pos2::new(rect.min.x + 12.0, rect.max.y - 32.0),
            Pos2::new(rect.max.x - 12.0, rect.max.y - 10.0),
        );
        painter.rect_filled(hint_rect, Rounding::same(6.0), hint_bg);
        painter.text(
            Pos2::new(hint_rect.min.x + 10.0, hint_rect.center().y),
            egui::Align2::LEFT_CENTER,
            "拖动显示器可自由排版并自动磁吸对齐 · 蓝色光条表示跨屏通道 · 双击屏幕可立即接管控制",
            FontId::proportional(11.0),
            p.text_secondary,
        );
    }

    fn compute_origin(&self, rect: Rect, nodes: &[TopologyNode]) -> Pos2 {
        if nodes.is_empty() {
            return Pos2::new(rect.center().x - 100.0, rect.center().y - 60.0) + self.pan_offset;
        }
        let mut min_x = f32::MAX;
        let mut min_y = f32::MAX;
        let mut max_x = f32::MIN;
        let mut max_y = f32::MIN;
        for n in nodes {
            min_x = min_x.min(n.x);
            min_y = min_y.min(n.y);
            max_x = max_x.max(n.x + n.width());
            max_y = max_y.max(n.y + n.height());
        }
        let group_center = Vec2::new((min_x + max_x) * 0.5, (min_y + max_y) * 0.5);
        // Shift slightly upward to leave room for monitor stands and bottom hint bar
        let canvas_center = Pos2::new(rect.center().x, rect.center().y - 14.0);
        canvas_center - group_center + self.pan_offset
    }

    fn draw_edge_bridges(
        &self,
        painter: &egui::Painter,
        nodes: &[TopologyNode],
        origin: Pos2,
        p: &Palette,
    ) {
        let gap_limit = 22.0_f32;
        for i in 0..nodes.len() {
            for j in (i + 1)..nodes.len() {
                let a = self.node_screen_rect(&nodes[i], origin);
                let b = self.node_screen_rect(&nodes[j], origin);

                // Horizontal adjacency (Left <-> Right)
                let y_start = a.min.y.max(b.min.y) + 10.0;
                let y_end = a.max.y.min(b.max.y) - 10.0;
                if y_end > y_start {
                    if (a.max.x - b.min.x).abs() <= gap_limit {
                        let x = (a.max.x + b.min.x) * 0.5;
                        self.paint_bridge_bar(
                            painter,
                            Pos2::new(x, y_start),
                            Pos2::new(x, y_end),
                            p,
                        );
                    } else if (b.max.x - a.min.x).abs() <= gap_limit {
                        let x = (b.max.x + a.min.x) * 0.5;
                        self.paint_bridge_bar(
                            painter,
                            Pos2::new(x, y_start),
                            Pos2::new(x, y_end),
                            p,
                        );
                    }
                }

                // Vertical adjacency (Top <-> Bottom)
                let x_start = a.min.x.max(b.min.x) + 12.0;
                let x_end = a.max.x.min(b.max.x) - 12.0;
                if x_end > x_start {
                    if (a.max.y - b.min.y).abs() <= gap_limit {
                        let y = (a.max.y + b.min.y) * 0.5;
                        self.paint_bridge_bar(
                            painter,
                            Pos2::new(x_start, y),
                            Pos2::new(x_end, y),
                            p,
                        );
                    } else if (b.max.y - a.min.y).abs() <= gap_limit {
                        let y = (b.max.y + a.min.y) * 0.5;
                        self.paint_bridge_bar(
                            painter,
                            Pos2::new(x_start, y),
                            Pos2::new(x_end, y),
                            p,
                        );
                    }
                }
            }
        }
    }

    fn paint_bridge_bar(&self, painter: &egui::Painter, from: Pos2, to: Pos2, p: &Palette) {
        let glow = Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 65);
        painter.line_segment([from, to], Stroke::new(7.0_f32, glow));
        painter.line_segment([from, to], Stroke::new(2.5_f32, p.accent));
        let mid = Pos2::new((from.x + to.x) * 0.5, (from.y + to.y) * 0.5);
        painter.circle_filled(mid, 4.0_f32, p.accent);
        painter.circle_filled(mid, 1.8_f32, Color32::WHITE);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_monitor_card(
        &self,
        painter: &egui::Painter,
        nrect: Rect,
        node: &TopologyNode,
        index: usize,
        is_active: bool,
        is_selected: bool,
        is_hovered: bool,
        is_dragging: bool,
        p: &Palette,
        mode: ThemeMode,
    ) {
        // 1. Monitor stand (neck + base) under the screen bezel
        let stand_color = match mode {
            ThemeMode::Light => Color32::from_rgb(176, 184, 198),
            ThemeMode::Dark => Color32::from_rgb(76, 84, 98),
        };
        let stand_highlight = match mode {
            ThemeMode::Light => Color32::from_rgb(154, 163, 178),
            ThemeMode::Dark => Color32::from_rgb(98, 108, 125),
        };
        let neck_w = (nrect.width() * 0.14).clamp(16.0, 28.0);
        let neck_h = 11.0_f32;
        let neck_rect = Rect::from_min_size(
            Pos2::new(nrect.center().x - neck_w * 0.5, nrect.max.y - 1.0),
            Vec2::new(neck_w, neck_h),
        );
        painter.rect_filled(neck_rect, Rounding::same(2.0), stand_color);

        let base_w = (nrect.width() * 0.36).clamp(44.0, 76.0);
        let base_rect = Rect::from_min_size(
            Pos2::new(nrect.center().x - base_w * 0.5, neck_rect.max.y - 1.0),
            Vec2::new(base_w, 4.5),
        );
        painter.rect_filled(base_rect, Rounding::same(2.5), stand_highlight);

        // 2. Soft drop shadow behind bezel
        let shadow_offset = if is_dragging { Vec2::new(0.0, 8.0) } else { Vec2::new(0.0, 4.0) };
        let shadow_alpha = if is_dragging { 55 } else { 28 };
        painter.rect_filled(
            nrect.translate(shadow_offset),
            Rounding::same(10.0),
            Color32::from_rgba_unmultiplied(0, 0, 0, shadow_alpha),
        );

        // Active outer glow
        if is_active {
            let glow_color =
                Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 42);
            painter.rect_filled(nrect.expand(3.5), Rounding::same(12.5), glow_color);
        }

        // 3. Outer bezel
        let bezel_fill = match mode {
            ThemeMode::Light => Color32::from_rgb(36, 41, 51),
            ThemeMode::Dark => Color32::from_rgb(48, 55, 68),
        };
        let bezel_stroke = if !node.password_matched {
            Stroke::new(2.0_f32, p.danger)
        } else if is_active {
            Stroke::new(2.2_f32, p.accent)
        } else if is_selected || is_hovered {
            Stroke::new(1.8_f32, Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 180))
        } else {
            Stroke::new(1.2_f32, Color32::from_rgb(82, 92, 108))
        };

        painter.rect_filled(nrect, Rounding::same(9.0), bezel_fill);
        painter.rect_stroke(nrect, Rounding::same(9.0), bezel_stroke);

        // 4. Inner display screen area
        let screen = nrect.shrink(4.5);
        let screen_bg = if !node.password_matched {
            Color32::from_rgb(82, 36, 42)
        } else if is_active {
            Color32::from_rgb(24, 96, 196)
        } else if node.connected {
            match mode {
                ThemeMode::Light => Color32::from_rgb(56, 74, 102),
                ThemeMode::Dark => Color32::from_rgb(34, 46, 66),
            }
        } else {
            Color32::from_rgb(54, 58, 68)
        };
        painter.rect_filled(screen, Rounding::same(5.5), screen_bg);

        // Subtle glass top sheen
        let sheen = Rect::from_min_max(
            screen.min,
            Pos2::new(screen.max.x, screen.min.y + screen.height() * 0.32),
        );
        painter.rect_filled(
            sheen,
            Rounding {
                nw: 5.5,
                ne: 5.5,
                sw: 0.0,
                se: 0.0,
            },
            Color32::from_rgba_unmultiplied(255, 255, 255, 16),
        );

        // 5. Top-left index badge + OS tag
        let idx_center = Pos2::new(screen.min.x + 14.0, screen.min.y + 13.0);
        painter.circle_filled(
            idx_center,
            8.5_f32,
            Color32::from_rgba_unmultiplied(255, 255, 255, 42),
        );
        painter.text(
            idx_center,
            egui::Align2::CENTER_CENTER,
            format!("{index}"),
            FontId::proportional(10.5),
            Color32::WHITE,
        );

        let os_label = match node.os {
            OsKind::MacOS => "macOS",
            OsKind::Windows => "Windows",
            OsKind::Linux => "Linux",
        };
        painter.text(
            Pos2::new(screen.max.x - 8.0, screen.min.y + 13.0),
            egui::Align2::RIGHT_CENTER,
            os_label,
            FontId::proportional(10.0),
            Color32::from_rgba_unmultiplied(255, 255, 255, 190),
        );

        // 6. Center device name & resolution
        let title = if node.is_local {
            format!("{} (本机)", node.name)
        } else {
            node.name.clone()
        };
        painter.text(
            Pos2::new(screen.center().x, screen.center().y - 4.0),
            egui::Align2::CENTER_CENTER,
            title,
            FontId::proportional(13.0),
            Color32::WHITE,
        );

        let res = format!(
            "{} × {}",
            node.virtual_bounds.width(),
            node.virtual_bounds.height()
        );
        painter.text(
            Pos2::new(screen.center().x, screen.center().y + 12.0),
            egui::Align2::CENTER_CENTER,
            res,
            FontId::proportional(10.5),
            Color32::from_rgba_unmultiplied(220, 232, 250, 210),
        );

        // 7. Bottom status dot + label inside screen
        let (dot_color, status_text) = if is_active {
            (Color32::from_rgb(122, 248, 170), "当前焦点")
        } else if !node.password_matched {
            (Color32::from_rgb(255, 128, 134), "密码不匹配")
        } else if node.connected {
            (Color32::from_rgb(122, 248, 170), "已加密互联")
        } else {
            (Color32::from_rgb(250, 206, 98), "正在连接...")
        };
        let status_y = screen.max.y - 10.0;
        painter.circle_filled(Pos2::new(screen.center().x - 28.0, status_y), 3.2_f32, dot_color);
        painter.text(
            Pos2::new(screen.center().x - 21.0, status_y),
            egui::Align2::LEFT_CENTER,
            status_text,
            FontId::proportional(10.0),
            Color32::from_rgba_unmultiplied(240, 246, 255, 225),
        );
    }

    fn node_screen_rect(&self, node: &TopologyNode, origin: Pos2) -> Rect {
        let (lx, ly) = match self.local_override {
            Some((id, ox, oy)) if id == node.device_id => (ox, oy),
            _ => (node.x, node.y),
        };
        let min = Pos2::new(origin.x + lx, origin.y + ly);
        Rect::from_min_size(min, Vec2::new(node.width(), node.height()))
    }
}
