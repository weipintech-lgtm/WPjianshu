use eframe::egui::{self, Color32, FontId, Pos2, Rect, Rounding, Sense, Stroke, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg_window: Color32,
    pub bg_sidebar: Color32,
    pub bg_card: Color32,
    pub bg_card_hover: Color32,
    pub bg_input: Color32,
    pub bg_canvas: Color32,
    pub canvas_dot: Color32,

    pub border: Color32,
    pub border_subtle: Color32,

    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,

    pub accent: Color32,
    pub accent_soft: Color32,
    pub accent_text: Color32,

    pub success: Color32,
    pub success_soft: Color32,
    pub warning: Color32,
    pub warning_soft: Color32,
    pub danger: Color32,
    pub danger_soft: Color32,

    pub nav_active_bg: Color32,
    pub nav_hover_bg: Color32,
    pub switch_off_bg: Color32,
    pub switch_knob: Color32,
}

impl Palette {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self {
                bg_window: Color32::from_rgb(244, 246, 249),
                bg_sidebar: Color32::from_rgb(235, 238, 244),
                bg_card: Color32::from_rgb(255, 255, 255),
                bg_card_hover: Color32::from_rgb(248, 250, 253),
                bg_input: Color32::from_rgb(245, 247, 250),
                bg_canvas: Color32::from_rgb(238, 242, 248),
                canvas_dot: Color32::from_rgb(206, 214, 226),

                border: Color32::from_rgb(218, 223, 232),
                border_subtle: Color32::from_rgb(232, 236, 242),

                text_primary: Color32::from_rgb(26, 31, 42),
                text_secondary: Color32::from_rgb(92, 102, 118),
                text_muted: Color32::from_rgb(138, 148, 164),

                accent: Color32::from_rgb(0, 122, 255),
                accent_soft: Color32::from_rgba_unmultiplied(0, 122, 255, 26),
                accent_text: Color32::WHITE,

                success: Color32::from_rgb(34, 168, 86),
                success_soft: Color32::from_rgba_unmultiplied(34, 168, 86, 28),
                warning: Color32::from_rgb(204, 126, 16),
                warning_soft: Color32::from_rgb(255, 246, 229),
                danger: Color32::from_rgb(220, 56, 66),
                danger_soft: Color32::from_rgba_unmultiplied(220, 56, 66, 26),

                nav_active_bg: Color32::from_rgb(0, 122, 255),
                nav_hover_bg: Color32::from_rgba_unmultiplied(0, 0, 0, 12),
                switch_off_bg: Color32::from_rgb(202, 208, 218),
                switch_knob: Color32::WHITE,
            },
            ThemeMode::Dark => Self {
                bg_window: Color32::from_rgb(24, 27, 34),
                bg_sidebar: Color32::from_rgb(30, 34, 42),
                bg_card: Color32::from_rgb(36, 41, 51),
                bg_card_hover: Color32::from_rgb(43, 49, 61),
                bg_input: Color32::from_rgb(27, 31, 39),
                bg_canvas: Color32::from_rgb(19, 22, 28),
                canvas_dot: Color32::from_rgb(54, 62, 76),

                border: Color32::from_rgb(56, 63, 77),
                border_subtle: Color32::from_rgb(46, 52, 64),

                text_primary: Color32::from_rgb(238, 242, 248),
                text_secondary: Color32::from_rgb(162, 173, 190),
                text_muted: Color32::from_rgb(116, 127, 145),

                accent: Color32::from_rgb(46, 144, 255),
                accent_soft: Color32::from_rgba_unmultiplied(46, 144, 255, 38),
                accent_text: Color32::WHITE,

                success: Color32::from_rgb(64, 208, 122),
                success_soft: Color32::from_rgba_unmultiplied(64, 208, 122, 34),
                warning: Color32::from_rgb(245, 178, 66),
                warning_soft: Color32::from_rgb(58, 45, 24),
                danger: Color32::from_rgb(242, 92, 102),
                danger_soft: Color32::from_rgba_unmultiplied(242, 92, 102, 34),

                nav_active_bg: Color32::from_rgb(46, 144, 255),
                nav_hover_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 14),
                switch_off_bg: Color32::from_rgb(70, 78, 94),
                switch_knob: Color32::WHITE,
            },
        }
    }
}

/// Applies refined macOS / ShareMouse-inspired visuals and spacing to the egui context.
pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode) -> Palette {
    let p = Palette::for_mode(mode);
    let mut visuals = match mode {
        ThemeMode::Light => egui::Visuals::light(),
        ThemeMode::Dark => egui::Visuals::dark(),
    };

    visuals.window_fill = p.bg_window;
    visuals.panel_fill = p.bg_window;
    visuals.faint_bg_color = p.bg_card_hover;
    visuals.extreme_bg_color = p.bg_input;
    visuals.override_text_color = Some(p.text_primary);
    visuals.selection.bg_fill = p.accent;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.accent);

    visuals.widgets.noninteractive.bg_fill = p.bg_card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border_subtle);
    visuals.widgets.noninteractive.rounding = Rounding::same(8.0);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);

    visuals.widgets.inactive.bg_fill = p.bg_card;
    visuals.widgets.inactive.weak_bg_fill = p.bg_card;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.inactive.rounding = Rounding::same(7.0);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);

    visuals.widgets.hovered.bg_fill = p.bg_card_hover;
    visuals.widgets.hovered.weak_bg_fill = p.bg_card_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.hovered.rounding = Rounding::same(7.0);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_primary);

    visuals.widgets.active.bg_fill = p.accent;
    visuals.widgets.active.weak_bg_fill = p.accent;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.active.rounding = Rounding::same(7.0);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.accent_text);

    visuals.window_rounding = Rounding::same(12.0);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(10.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
    style.spacing.slider_width = 170.0;
    style.spacing.scroll.bar_width = 6.0;
    ctx.set_style(style);

    p
}

/// Draws a clean macOS-style pill toggle switch.
pub fn toggle_switch(ui: &mut egui::Ui, on: &mut bool, p: &Palette) -> egui::Response {
    let desired_size = Vec2::new(40.0, 22.0);
    let (rect, mut response) = ui.allocate_exact_size(desired_size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }

    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool_responsive(response.id, *on);
        let radius = rect.height() * 0.5;
        let bg = lerp_color(p.switch_off_bg, p.accent, how_on);

        ui.painter().rect_filled(rect, Rounding::same(radius), bg);

        let knob_margin = 2.5;
        let knob_r = radius - knob_margin;
        let cx = egui::lerp((rect.min.x + radius)..=(rect.max.x - radius), how_on);
        let center = Pos2::new(cx, rect.center().y);

        // Subtle drop shadow under knob
        ui.painter().circle_filled(
            Pos2::new(center.x, center.y + 0.8),
            knob_r,
            Color32::from_rgba_unmultiplied(0, 0, 0, 28),
        );
        ui.painter().circle_filled(center, knob_r, p.switch_knob);
    }

    response
}

/// Renders a rounded white/dark settings card with subtle border and comfortable padding.
pub fn card<R>(ui: &mut egui::Ui, p: &Palette, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::none()
        .fill(p.bg_card)
        .stroke(Stroke::new(1.0_f32, p.border))
        .rounding(Rounding::same(10.0))
        .inner_margin(egui::Margin::symmetric(16.0, 12.0))
        .show(ui, add_contents)
        .inner
}

/// Renders a horizontal divider line inside a card.
pub fn card_divider(ui: &mut egui::Ui, p: &Palette) {
    ui.add_space(4.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [Pos2::new(rect.min.x, rect.center().y), Pos2::new(rect.max.x, rect.center().y)],
        Stroke::new(1.0_f32, p.border_subtle),
    );
    ui.add_space(4.0);
}

/// Renders a ShareMouse / macOS Settings-style row: title + subtitle on the left, control on the right.
pub fn setting_row(
    ui: &mut egui::Ui,
    p: &Palette,
    title: &str,
    subtitle: &str,
    control: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(
                egui::RichText::new(title)
                    .size(13.5)
                    .strong()
                    .color(p.text_primary),
            );
            if !subtitle.is_empty() {
                ui.label(
                    egui::RichText::new(subtitle)
                        .size(11.5)
                        .color(p.text_secondary),
                );
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), control);
    });
}

/// Draws a small rounded status pill badge.
pub fn status_pill(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) {
    egui::Frame::none()
        .fill(bg)
        .rounding(Rounding::same(99.0))
        .inner_margin(egui::Margin::symmetric(9.0, 3.0))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(11.5).strong().color(fg));
        });
}

/// Draws a primary accent button.
pub fn primary_button(ui: &mut egui::Ui, label: &str, p: &Palette) -> egui::Response {
    let btn = egui::Button::new(
        egui::RichText::new(label)
            .size(13.0)
            .strong()
            .color(p.accent_text),
    )
    .fill(p.accent)
    .stroke(Stroke::NONE)
    .rounding(Rounding::same(7.0));
    ui.add(btn)
}

/// Draws a secondary subtle button.
pub fn secondary_button(ui: &mut egui::Ui, label: &str, p: &Palette) -> egui::Response {
    let btn = egui::Button::new(egui::RichText::new(label).size(12.5).color(p.text_primary))
        .fill(p.bg_card)
        .stroke(Stroke::new(1.0_f32, p.border))
        .rounding(Rounding::same(7.0));
    ui.add(btn)
}

/// Draws the ShareMouse-RS custom vector app icon (two linked displays + cursor arrow).
pub fn draw_brand_icon(ui: &mut egui::Ui, size: f32, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let painter = ui.painter();

    // Rounded squircle background
    painter.rect_filled(rect, Rounding::same(size * 0.24), p.accent);

    // Two mini monitors side by side
    let w = size * 0.34;
    let h = size * 0.28;
    let y = rect.center().y - h * 0.56;
    let left_m = Rect::from_min_size(Pos2::new(rect.min.x + size * 0.12, y), Vec2::new(w, h));
    let right_m = Rect::from_min_size(Pos2::new(rect.max.x - size * 0.12 - w, y), Vec2::new(w, h));

    let white = Color32::WHITE;
    let soft = Color32::from_rgba_unmultiplied(255, 255, 255, 195);
    painter.rect_stroke(left_m, Rounding::same(2.5), Stroke::new(1.6_f32, white));
    painter.rect_filled(right_m, Rounding::same(2.5), soft);

    // Stands
    let stand_y = y + h + 2.0;
    painter.line_segment(
        [
            Pos2::new(left_m.center().x - 3.5, stand_y),
            Pos2::new(left_m.center().x + 3.5, stand_y),
        ],
        Stroke::new(1.5_f32, white),
    );
    painter.line_segment(
        [
            Pos2::new(right_m.center().x - 3.5, stand_y),
            Pos2::new(right_m.center().x + 3.5, stand_y),
        ],
        Stroke::new(1.5_f32, soft),
    );

    // Bridge dot between screens
    painter.circle_filled(
        Pos2::new(rect.center().x, y + h * 0.5),
        2.0,
        Color32::from_rgb(130, 245, 180),
    );
}

/// Renders a section heading above a card.
pub fn section_title(ui: &mut egui::Ui, title: &str, p: &Palette) {
    ui.add_space(6.0);
    ui.label(
        egui::RichText::new(title)
            .size(12.0)
            .strong()
            .color(p.text_secondary),
    );
    ui.add_space(4.0);
}

/// Renders a sidebar navigation item with icon badge and active pill highlight.
pub fn sidebar_item(
    ui: &mut egui::Ui,
    icon: &str,
    label: &str,
    selected: bool,
    badge: Option<&str>,
    p: &Palette,
) -> egui::Response {
    let desired = Vec2::new(ui.available_width(), 34.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());

    if ui.is_rect_visible(rect) {
        let bg = if selected {
            p.nav_active_bg
        } else if response.hovered() {
            p.nav_hover_bg
        } else {
            Color32::TRANSPARENT
        };

        if bg != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, Rounding::same(8.0), bg);
        }

        let fg = if selected {
            p.accent_text
        } else {
            p.text_primary
        };
        let icon_color = if selected {
            p.accent_text
        } else {
            p.text_secondary
        };

        ui.painter().text(
            Pos2::new(rect.min.x + 14.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            icon,
            FontId::proportional(14.0),
            icon_color,
        );
        ui.painter().text(
            Pos2::new(rect.min.x + 36.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            FontId::proportional(13.0),
            fg,
        );

        if let Some(b) = badge {
            let badge_bg = if selected {
                Color32::from_rgba_unmultiplied(255, 255, 255, 50)
            } else {
                p.accent_soft
            };
            let badge_fg = if selected { p.accent_text } else { p.accent };
            let b_rect = Rect::from_center_size(
                Pos2::new(rect.max.x - 18.0, rect.center().y),
                Vec2::new(22.0, 17.0),
            );
            ui.painter()
                .rect_filled(b_rect, Rounding::same(8.5), badge_bg);
            ui.painter().text(
                b_rect.center(),
                egui::Align2::CENTER_CENTER,
                b,
                FontId::proportional(10.5),
                badge_fg,
            );
        }
    }

    response
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}
