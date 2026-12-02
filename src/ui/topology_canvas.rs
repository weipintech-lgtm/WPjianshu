use crate::engine::{EngineCommand, EngineHandle, UiSnapshot};
use crate::topology::TopologyNode;
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Rounding, Sense, Stroke, Vec2};
use uuid::Uuid;

pub struct TopologyCanvasState {
    dragging_node: Option<Uuid>,
    drag_offset: Vec2,
    local_override: Option<(Uuid, f32, f32)>,
}

impl Default for TopologyCanvasState {
    fn default() -> Self {
        Self {
            dragging_node: None,
            drag_offset: Vec2::ZERO,
            local_override: None,
        }
    }
}

impl TopologyCanvasState {
    pub fn show(&mut self, ui: &mut egui::Ui, snap: &UiSnapshot, engine: &EngineHandle) {
        let available = ui.available_size();
        let canvas_height = (available.y * 0.56).clamp(240.0, 420.0);
        let (rect, response) = ui.allocate_exact_size(
            Vec2::new(available.x, canvas_height),
            Sense::click_and_drag(),
        );

        let painter = ui.painter_at(rect);

        // Background + subtle engineering grid
        painter.rect_filled(rect, Rounding::same(10.0), Color32::from_rgb(20, 24, 31));
        let grid_step = 24.0;
        let grid_color = Color32::from_rgba_unmultiplied(255, 255, 255, 10);
        let mut gx = rect.min.x;
        while gx < rect.max.x {
            painter.line_segment([Pos2::new(gx, rect.min.y), Pos2::new(gx, rect.max.y)], Stroke::new(1.0_f32, grid_color));
            gx += grid_step;
        }
        let mut gy = rect.min.y;
        while gy < rect.max.y {
            painter.line_segment([Pos2::new(rect.min.x, gy), Pos2::new(rect.max.x, gy)], Stroke::new(1.0_f32, grid_color));
            gy += grid_step;
        }

        // Origin in center-left of canvas so (0, 0) looks well balanced
        let origin = Pos2::new(rect.center().x - 160.0, rect.center().y - 60.0);

        let mut nodes = snap.nodes.clone();
        nodes.sort_by_key(|n| (!n.is_local, n.name.clone()));

        // Handle pointer interactions
        let pointer_pos = response.interact_pointer_pos();
        if response.drag_started() {
            if let Some(p) = pointer_pos {
                for node in nodes.iter().rev() {
                    let nrect = self.node_screen_rect(node, origin);
                    if nrect.contains(p) {
                        self.dragging_node = Some(node.device_id);
                        self.drag_offset = p - nrect.min;
                        self.local_override = Some((node.device_id, node.x, node.y));
                        break;
                    }
                }
            }
        }

        if response.dragged() {
            if let (Some(drag_id), Some(p)) = (self.dragging_node, pointer_pos) {
                let new_top_left = p - self.drag_offset;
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

        // Double click a node to immediately switch KVM focus to it
        if response.double_clicked() {
            if let Some(p) = pointer_pos {
                for node in &nodes {
                    if self.node_screen_rect(node, origin).contains(p) {
                        engine.send(EngineCommand::SwitchToDevice(node.device_id));
                        break;
                    }
                }
            }
        }

        // Draw monitor nodes
        for node in &nodes {
            let nrect = self.node_screen_rect(node, origin);
            let is_active = node.device_id == snap.active_device_id;

            let fill = if is_active {
                Color32::from_rgb(35, 92, 168)
            } else if node.connected {
                Color32::from_rgb(42, 49, 63)
            } else {
                Color32::from_rgb(56, 36, 40)
            };

            let border = if is_active {
                Stroke::new(2.5_f32, Color32::from_rgb(102, 187, 255))
            } else if node.connected {
                Stroke::new(1.5_f32, Color32::from_rgb(110, 125, 150))
            } else {
                Stroke::new(1.5_f32, Color32::from_rgb(220, 95, 95))
            };

            painter.rect_filled(nrect, Rounding::same(8.0), fill);
            painter.rect_stroke(nrect, Rounding::same(8.0), border);

            // Title & OS badge
            let badge = if node.is_local {
                format!("{} (本机)", node.name)
            } else {
                node.name.clone()
            };
            painter.text(
                Pos2::new(nrect.center().x, nrect.min.y + 22.0),
                egui::Align2::CENTER_CENTER,
                badge,
                FontId::proportional(14.0),
                Color32::WHITE,
            );

            let res_text = format!(
                "{}  {}×{}",
                node.os.label(),
                node.virtual_bounds.width(),
                node.virtual_bounds.height()
            );
            painter.text(
                Pos2::new(nrect.center().x, nrect.center().y + 4.0),
                egui::Align2::CENTER_CENTER,
                res_text,
                FontId::proportional(11.5),
                Color32::from_rgb(195, 210, 230),
            );

            let status_text = if is_active {
                "● 当前活跃焦点"
            } else if !node.password_matched {
                "✕ 配对密码不匹配"
            } else if node.connected {
                "● 已加密互联 (双击接管)"
            } else {
                "○ 正在握手..."
            };
            let status_color = if is_active {
                Color32::from_rgb(120, 235, 160)
            } else if !node.password_matched {
                Color32::from_rgb(255, 130, 130)
            } else {
                Color32::from_rgb(170, 185, 205)
            };
            painter.text(
                Pos2::new(nrect.center().x, nrect.max.y - 16.0),
                egui::Align2::CENTER_CENTER,
                status_text,
                FontId::proportional(11.0),
                status_color,
            );
        }

        // Canvas hint overlay
        painter.text(
            Pos2::new(rect.min.x + 12.0, rect.max.y - 12.0),
            egui::Align2::LEFT_BOTTOM,
            "提示：拖动任意设备屏幕调整物理摆放位置（自动磁吸对齐），双击节点可一键切换控制权",
            FontId::proportional(11.5),
            Color32::from_rgb(145, 158, 178),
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
