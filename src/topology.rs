use crate::protocol::{DeviceInfo, OsKind, ScreenEdge, VirtualBounds};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// Logical scale factor: 1920px physical screen maps to 192px in the topology editor canvas.
pub const CANVAS_SCALE: f32 = 0.1;
pub const SNAP_THRESHOLD: f32 = 18.0;

#[derive(Debug, Clone)]
pub struct TopologyNode {
    pub device_id: Uuid,
    pub name: String,
    pub os: OsKind,
    pub virtual_bounds: VirtualBounds,
    /// Top-left X in topology canvas logical coordinates
    pub x: f32,
    /// Top-left Y in topology canvas logical coordinates
    pub y: f32,
    pub is_local: bool,
    pub connected: bool,
    pub password_matched: bool,
}

impl TopologyNode {
    pub fn width(&self) -> f32 {
        (self.virtual_bounds.width() as f32 * CANVAS_SCALE).clamp(100.0, 420.0)
    }

    pub fn height(&self) -> f32 {
        (self.virtual_bounds.height() as f32 * CANVAS_SCALE).clamp(64.0, 260.0)
    }

    pub fn right(&self) -> f32 {
        self.x + self.width()
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height()
    }
}

#[derive(Debug, Clone)]
pub struct SwitchTarget {
    pub target_device_id: Uuid,
    pub entry_edge: ScreenEdge,
    pub normalized_pos: f32,
}

#[derive(Debug, Default)]
pub struct TopologyMap {
    pub nodes: HashMap<Uuid, TopologyNode>,
}

impl TopologyMap {
    pub fn upsert_device(
        &mut self,
        device: &DeviceInfo,
        is_local: bool,
        connected: bool,
        password_matched: bool,
        saved_positions: &HashMap<Uuid, (f32, f32)>,
    ) {
        if let Some(existing) = self.nodes.get_mut(&device.id) {
            existing.name = device.name.clone();
            existing.os = device.os;
            existing.virtual_bounds = device.virtual_bounds;
            existing.is_local = is_local;
            existing.connected = connected;
            existing.password_matched = password_matched;
            return;
        }

        let (x, y) = if let Some(&(sx, sy)) = saved_positions.get(&device.id) {
            (sx, sy)
        } else if is_local {
            (0.0, 0.0)
        } else {
            // Auto-place new peers to the right of the rightmost existing node
            let max_right = self
                .nodes
                .values()
                .map(|n| n.right())
                .fold(0.0_f32, f32::max);
            (max_right, 0.0)
        };

        self.nodes.insert(
            device.id,
            TopologyNode {
                device_id: device.id,
                name: device.name.clone(),
                os: device.os,
                virtual_bounds: device.virtual_bounds,
                x,
                y,
                is_local,
                connected,
                password_matched,
            },
        );
    }

    pub fn remove_missing_peers(&mut self, active_peer_ids: &[Uuid]) {
        self.nodes
            .retain(|id, node| node.is_local || active_peer_ids.contains(id));
    }

    /// Moves a node and magnetically snaps its edges to neighboring nodes.
    pub fn move_node_with_snap(&mut self, device_id: Uuid, mut new_x: f32, mut new_y: f32) {
        let Some(moving) = self.nodes.get(&device_id).cloned() else {
            return;
        };
        let w = moving.width();
        let h = moving.height();

        for (other_id, other) in &self.nodes {
            if *other_id == device_id {
                continue;
            }
            // Snap left edge to other's right edge
            if (new_x - other.right()).abs() < SNAP_THRESHOLD {
                new_x = other.right();
            }
            // Snap right edge to other's left edge
            if ((new_x + w) - other.x).abs() < SNAP_THRESHOLD {
                new_x = other.x - w;
            }
            // Snap top edge to other's bottom edge
            if (new_y - other.bottom()).abs() < SNAP_THRESHOLD {
                new_y = other.bottom();
            }
            // Snap bottom edge to other's top edge
            if ((new_y + h) - other.y).abs() < SNAP_THRESHOLD {
                new_y = other.y - h;
            }
            // Align top/left baselines when adjacent
            if (new_y - other.y).abs() < SNAP_THRESHOLD * 0.6 {
                new_y = other.y;
            }
            if (new_x - other.x).abs() < SNAP_THRESHOLD * 0.6 {
                new_x = other.x;
            }
        }

        if let Some(node) = self.nodes.get_mut(&device_id) {
            node.x = new_x;
            node.y = new_y;
        }
    }

    /// Finds the neighboring connected device across `exit_edge` given a normalized position `[0.0, 1.0]`.
    pub fn find_neighbor(
        &self,
        from_device: Uuid,
        exit_edge: ScreenEdge,
        normalized_pos: f32,
    ) -> Option<SwitchTarget> {
        let src = self.nodes.get(&from_device)?;
        let pos = normalized_pos.clamp(0.0, 1.0);
        let max_gap = 45.0; // Allow small visual gaps between adjacent monitors

        let mut best: Option<(f32, SwitchTarget)> = None;

        for (id, dst) in &self.nodes {
            if *id == from_device || !dst.connected {
                continue;
            }

            let candidate = match exit_edge {
                ScreenEdge::Right => {
                    let gap = dst.x - src.right();
                    if gap >= -SNAP_THRESHOLD && gap <= max_gap {
                        let cursor_canvas_y = src.y + pos * src.height();
                        if cursor_canvas_y >= dst.y - 10.0 && cursor_canvas_y <= dst.bottom() + 10.0
                        {
                            let dst_norm = ((cursor_canvas_y - dst.y) / dst.height()).clamp(0.0, 1.0);
                            Some((
                                gap.abs(),
                                SwitchTarget {
                                    target_device_id: *id,
                                    entry_edge: ScreenEdge::Left,
                                    normalized_pos: dst_norm,
                                },
                            ))
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                }
                ScreenEdge::Left => {
                    let gap = src.x - dst.right();
                    if gap >= -SNAP_THRESHOLD && gap <= max_gap {
                        let cursor_canvas_y = src.y + pos * src.height();
                        if cursor_canvas_y >= dst.y - 10.0 && cursor_canvas_y <= dst.bottom() + 10.0
                        {
                            let dst_norm = ((cursor_canvas_y - dst.y) / dst.height()).clamp(0.0, 1.0);
                            Some((
                                gap.abs(),
                                SwitchTarget {
                                    target_device_id: *id,
                                    entry_edge: ScreenEdge::Right,
                                    normalized_pos: dst_norm,
                                },
                            ))
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                }
                ScreenEdge::Bottom => {
                    let gap = dst.y - src.bottom();
                    if gap >= -SNAP_THRESHOLD && gap <= max_gap {
                        let cursor_canvas_x = src.x + pos * src.width();
                        if cursor_canvas_x >= dst.x - 10.0 && cursor_canvas_x <= dst.right() + 10.0
                        {
                            let dst_norm = ((cursor_canvas_x - dst.x) / dst.width()).clamp(0.0, 1.0);
                            Some((
                                gap.abs(),
                                SwitchTarget {
                                    target_device_id: *id,
                                    entry_edge: ScreenEdge::Top,
                                    normalized_pos: dst_norm,
                                },
                            ))
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                }
                ScreenEdge::Top => {
                    let gap = src.y - dst.bottom();
                    if gap >= -SNAP_THRESHOLD && gap <= max_gap {
                        let cursor_canvas_x = src.x + pos * src.width();
                        if cursor_canvas_x >= dst.x - 10.0 && cursor_canvas_x <= dst.right() + 10.0
                        {
                            let dst_norm = ((cursor_canvas_x - dst.x) / dst.width()).clamp(0.0, 1.0);
                            Some((
                                gap.abs(),
                                SwitchTarget {
                                    target_device_id: *id,
                                    entry_edge: ScreenEdge::Bottom,
                                    normalized_pos: dst_norm,
                                },
                            ))
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                }
            };

            if let Some((dist, target)) = candidate {
                if best.as_ref().map(|(d, _)| dist < *d).unwrap_or(true) {
                    best = Some((dist, target));
                }
            }
        }

        best.map(|(_, t)| t)
    }

    /// Maps an entry edge + normalized coordinate into physical screen coordinates on the destination device.
    pub fn entry_to_screen_coords(
        bounds: VirtualBounds,
        entry_edge: ScreenEdge,
        normalized_pos: f32,
    ) -> (i32, i32) {
        let p = normalized_pos.clamp(0.02, 0.98);
        let inset = 4;
        match entry_edge {
            ScreenEdge::Left => (
                bounds.min_x + inset,
                bounds.min_y + (p * bounds.height() as f32) as i32,
            ),
            ScreenEdge::Right => (
                bounds.max_x - inset,
                bounds.min_y + (p * bounds.height() as f32) as i32,
            ),
            ScreenEdge::Top => (
                bounds.min_x + (p * bounds.width() as f32) as i32,
                bounds.min_y + inset,
            ),
            ScreenEdge::Bottom => (
                bounds.min_x + (p * bounds.width() as f32) as i32,
                bounds.max_y - inset,
            ),
        }
    }
}

/// Anti-accidental-switch guard: enforces corner deadzones and edge dwell resistance.
#[derive(Debug, Default)]
pub struct EdgeSwitchGuard {
    pending_edge: Option<ScreenEdge>,
    entered_at: Option<Instant>,
}

impl EdgeSwitchGuard {
    pub fn reset(&mut self) {
        self.pending_edge = None;
        self.entered_at = None;
    }

    /// Evaluates whether the cursor at `(x, y)` inside `bounds` should trigger an edge switch.
    pub fn evaluate(
        &mut self,
        x: i32,
        y: i32,
        bounds: VirtualBounds,
        corner_deadzone_px: i32,
        resistance_ms: u64,
    ) -> Option<(ScreenEdge, f32)> {
        let margin = 2;
        let dz = corner_deadzone_px.max(0);

        let near_left = x <= bounds.min_x + margin;
        let near_right = x >= bounds.max_x - 1 - margin;
        let near_top = y <= bounds.min_y + margin;
        let near_bottom = y >= bounds.max_y - 1 - margin;

        let in_vertical_deadzone =
            y < bounds.min_y + dz || y > bounds.max_y - dz;
        let in_horizontal_deadzone =
            x < bounds.min_x + dz || x > bounds.max_x - dz;

        let detected = if near_left && !in_vertical_deadzone {
            let norm = (y - bounds.min_y) as f32 / bounds.height() as f32;
            Some((ScreenEdge::Left, norm))
        } else if near_right && !in_vertical_deadzone {
            let norm = (y - bounds.min_y) as f32 / bounds.height() as f32;
            Some((ScreenEdge::Right, norm))
        } else if near_top && !in_horizontal_deadzone {
            let norm = (x - bounds.min_x) as f32 / bounds.width() as f32;
            Some((ScreenEdge::Top, norm))
        } else if near_bottom && !in_horizontal_deadzone {
            let norm = (x - bounds.min_x) as f32 / bounds.width() as f32;
            Some((ScreenEdge::Bottom, norm))
        } else {
            None
        };

        let Some((edge, norm)) = detected else {
            self.reset();
            return None;
        };

        if resistance_ms == 0 {
            return Some((edge, norm));
        }

        let now = Instant::now();
        match (self.pending_edge, self.entered_at) {
            (Some(prev), Some(t)) if prev == edge => {
                if now.duration_since(t) >= Duration::from_millis(resistance_ms) {
                    self.reset();
                    Some((edge, norm))
                } else {
                    None
                }
            }
            _ => {
                self.pending_edge = Some(edge);
                self.entered_at = Some(now);
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::MonitorRect;

    fn make_dev(name: &str, w: u32, h: u32) -> DeviceInfo {
        let monitors = vec![MonitorRect {
            id: 1,
            x: 0,
            y: 0,
            width: w,
            height: h,
            scale_factor: 1.0,
            is_primary: true,
        }];
        DeviceInfo {
            id: Uuid::new_v4(),
            name: name.to_string(),
            os: OsKind::MacOS,
            tcp_port: 59880,
            virtual_bounds: VirtualBounds::from_monitors(&monitors),
            monitors,
        }
    }

    #[test]
    fn test_neighbor_resolution_and_snapping() {
        let mut map = TopologyMap::default();
        let mac = make_dev("MacBook", 2560, 1440);
        let win = make_dev("WinDesktop", 1920, 1080);

        let saved = HashMap::new();
        map.upsert_device(&mac, true, true, true, &saved);
        map.upsert_device(&win, false, true, true, &saved);

        let target = map
            .find_neighbor(mac.id, ScreenEdge::Right, 0.5)
            .expect("should find Windows on the right");
        assert_eq!(target.target_device_id, win.id);
        assert_eq!(target.entry_edge, ScreenEdge::Left);
        assert!(target.normalized_pos > 0.0 && target.normalized_pos <= 1.0);
    }

    #[test]
    fn test_corner_deadzone_prevents_accidental_switch() {
        let mut guard = EdgeSwitchGuard::default();
        let bounds = VirtualBounds {
            min_x: 0,
            min_y: 0,
            max_x: 1920,
            max_y: 1080,
        };
        // Top-right corner (close button area) should not trigger
        assert!(guard.evaluate(1919, 10, bounds, 32, 0).is_none());
        // Middle of right edge should trigger immediately when resistance = 0
        let hit = guard.evaluate(1919, 540, bounds, 32, 0);
        assert!(matches!(hit, Some((ScreenEdge::Right, _))));
    }
}
