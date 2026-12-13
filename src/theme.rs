use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Frame, Margin, RichText, Stroke, TextStyle,
    Vec2,
};

pub const BG: Color32 = Color32::from_rgb(17, 19, 23);
pub const PANEL: Color32 = Color32::from_rgb(23, 26, 31);
pub const CARD: Color32 = Color32::from_rgb(29, 33, 40);
pub const INPUT: Color32 = Color32::from_rgb(21, 24, 29);
pub const BORDER: Color32 = Color32::from_rgb(47, 53, 63);
pub const TEXT: Color32 = Color32::from_rgb(232, 236, 243);
pub const MUTED: Color32 = Color32::from_rgb(150, 160, 175);
pub const ACCENT: Color32 = Color32::from_rgb(94, 234, 212);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(45, 212, 191);
pub const OK: Color32 = Color32::from_rgb(74, 222, 128);
pub const WARN: Color32 = Color32::from_rgb(251, 191, 36);
pub const DANGER: Color32 = Color32::from_rgb(248, 113, 113);

pub fn install(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::Dark);
    let mut style = (*ctx.style_of(egui::Theme::Dark)).clone();
    let mut visuals = egui::Visuals::dark();

    visuals.panel_fill = BG;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = INPUT;
    visuals.text_edit_bg_color = Some(INPUT);
    visuals.faint_bg_color = CARD;
    visuals.override_text_color = Some(TEXT);
    visuals.weak_text_color = Some(MUTED);
    visuals.hyperlink_color = ACCENT;
    visuals.warn_fg_color = WARN;
    visuals.error_fg_color = DANGER;
    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.menu_corner_radius = CornerRadius::same(10);
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.selection.bg_fill = ACCENT.gamma_multiply(0.22);
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);
    visuals.slider_trailing_fill = true;

    visuals.widgets.noninteractive.bg_fill = CARD;
    visuals.widgets.noninteractive.weak_bg_fill = CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);

    visuals.widgets.inactive.bg_fill = INPUT;
    visuals.widgets.inactive.weak_bg_fill = INPUT;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(7);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(35, 40, 48);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(35, 40, 48);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT_DIM);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.5, Color32::WHITE);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(7);

    visuals.widgets.active.bg_fill = Color32::from_rgb(42, 49, 58);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(42, 49, 58);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(7);

    visuals.widgets.open.bg_fill = INPUT;
    visuals.widgets.open.weak_bg_fill = INPUT;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, ACCENT_DIM);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, TEXT);

    style.visuals = visuals;
    style.animation_time = 0.06;
    style.spacing.item_spacing = Vec2::new(10.0, 9.0);
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
    style.spacing.interact_size = Vec2::new(40.0, 30.0);
    style.spacing.slider_width = 300.0;
    style.spacing.combo_width = 210.0;
    style.spacing.window_margin = Margin::same(16);
    style.spacing.menu_margin = Margin::same(8);
    style.spacing.indent = 18.0;

    style.text_styles.insert(
        TextStyle::Heading,
        FontId::new(24.0, FontFamily::Proportional),
    );
    style
        .text_styles
        .insert(TextStyle::Body, FontId::new(14.0, FontFamily::Proportional));
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(14.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Small,
        FontId::new(12.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Monospace,
        FontId::new(12.5, FontFamily::Monospace),
    );

    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style);
}

pub fn header_frame() -> Frame {
    Frame::new()
        .fill(PANEL)
        .inner_margin(Margin::symmetric(22, 16))
        .stroke(Stroke::new(1.0, BORDER))
}

pub fn footer_frame() -> Frame {
    Frame::new()
        .fill(PANEL)
        .inner_margin(Margin::symmetric(20, 10))
        .stroke(Stroke::new(1.0, BORDER))
}

pub fn card_frame() -> Frame {
    Frame::new()
        .fill(CARD)
        .inner_margin(Margin::symmetric(18, 16))
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(12))
}

pub fn banner_frame(color: Color32) -> Frame {
    Frame::new()
        .fill(color.gamma_multiply(0.08))
        .inner_margin(Margin::symmetric(14, 10))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.35)))
        .corner_radius(CornerRadius::same(9))
}

pub fn divider(ui: &mut egui::Ui) {
    ui.add_space(4.0);
    ui.separator();
    ui.add_space(4.0);
}

pub fn section_label(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(11.5).color(MUTED).strong());
}

pub fn muted(text: impl Into<String>) -> RichText {
    RichText::new(text.into()).size(12.0).color(MUTED)
}

pub fn badge(ui: &mut egui::Ui, text: &str, color: Color32) -> egui::Response {
    Frame::new()
        .fill(color.gamma_multiply(0.12))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.38)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(9, 4))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.5).color(color).strong());
        })
        .response
}

pub fn accent_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(
        RichText::new(text)
            .strong()
            .color(Color32::from_rgb(9, 24, 22)),
    )
    .fill(ACCENT)
    .corner_radius(CornerRadius::same(8))
    .min_size(Vec2::new(104.0, 34.0))
}

pub fn secondary_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).color(TEXT))
        .fill(INPUT)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(92.0, 34.0))
}

/// Icono de la ventana, dibujado en memoria para no depender de assets externos.
pub fn app_icon() -> std::sync::Arc<egui::IconData> {
    const SIZE: usize = 64;
    const SAMPLES: u32 = 2;
    let mut rgba = Vec::with_capacity(SIZE * SIZE * 4);

    for y in 0..SIZE {
        for x in 0..SIZE {
            let mut r = 0u32;
            let mut g = 0u32;
            let mut b = 0u32;
            let mut covered = 0u32;

            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let px = x as f32 + (sx as f32 + 0.5) / SAMPLES as f32;
                    let py = y as f32 + (sy as f32 + 0.5) / SAMPLES as f32;
                    if let Some(color) = icon_color(px, py) {
                        r += color.r() as u32;
                        g += color.g() as u32;
                        b += color.b() as u32;
                        covered += 1;
                    }
                }
            }

            let total = SAMPLES * SAMPLES;
            if covered == 0 {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                rgba.push((r / covered) as u8);
                rgba.push((g / covered) as u8);
                rgba.push((b / covered) as u8);
                rgba.push(((covered * 255) / total) as u8);
            }
        }
    }

    std::sync::Arc::new(egui::IconData {
        rgba,
        width: SIZE as u32,
        height: SIZE as u32,
    })
}

fn icon_color(x: f32, y: f32) -> Option<Color32> {
    let dark = Color32::from_rgb(15, 23, 28);
    let body = ACCENT;
    let edge = ACCENT_DIM;

    let inside_body = rounded_rect(x, y, 17.0, 5.0, 47.0, 59.0, 15.0);
    if !inside_body {
        return None;
    }

    // Borde interior más oscuro.
    let inside_inner = rounded_rect(x, y, 19.5, 7.5, 44.5, 56.5, 12.5);
    if !inside_inner {
        return Some(edge);
    }

    // Rueda.
    if rounded_rect(x, y, 28.5, 12.0, 35.5, 25.0, 3.5) {
        return Some(dark);
    }

    // Línea central inferior.
    if (31.2..=32.8).contains(&x) && (29.0..=51.0).contains(&y) {
        return Some(dark);
    }

    Some(body)
}

fn rounded_rect(x: f32, y: f32, left: f32, top: f32, right: f32, bottom: f32, radius: f32) -> bool {
    if x < left || x > right || y < top || y > bottom {
        return false;
    }
    let cx = x.clamp(left + radius, right - radius);
    let cy = y.clamp(top + radius, bottom - radius);
    let dx = x - cx;
    let dy = y - cy;
    dx * dx + dy * dy <= radius * radius
}
