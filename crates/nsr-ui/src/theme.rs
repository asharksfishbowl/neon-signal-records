use egui::{Color32, Stroke, Visuals};

/// Neon Signal Records purple `#b967ff`.
pub const BRAND_PURPLE: [u8; 3] = [0xb9, 0x67, 0xff];
pub const BRAND_PURPLE_EGUI: Color32 = Color32::from_rgb(0xb9, 0x67, 0xff);

/// Synthwave accent palette for piano glow / teach overlay.
pub const NEON_CYAN: Color32 = Color32::from_rgb(0x00, 0xf0, 0xff);
pub const NEON_MAGENTA: Color32 = Color32::from_rgb(0xff, 0x2b, 0xd6);
pub const NEON_PINK: Color32 = Color32::from_rgb(0xff, 0x6e, 0xc7);
#[allow(dead_code)]
pub const NEON_BLUE: Color32 = Color32::from_rgb(0x4d, 0x7c, 0xff);
pub const NEON_SUNSET: Color32 = Color32::from_rgb(0xff, 0x8a, 0x5c);

pub fn neon_visuals() -> Visuals {
    let mut v = Visuals::dark();
    v.override_text_color = Some(Color32::from_rgb(0xe8, 0xe0, 0xf0));
    v.widgets.inactive.bg_fill = Color32::from_rgb(0x22, 0x1a, 0x2e);
    v.widgets.hovered.bg_fill = Color32::from_rgb(0x3a, 0x28, 0x4e);
    v.widgets.active.bg_fill = Color32::from_rgb(0x4a, 0x30, 0x62);
    v.selection.bg_fill = BRAND_PURPLE_EGUI.linear_multiply(0.45);
    v.hyperlink_color = BRAND_PURPLE_EGUI;
    v.extreme_bg_color = Color32::from_rgb(0x0c, 0x08, 0x14);
    v.panel_fill = Color32::from_rgb(0x14, 0x0e, 0x1c);
    v.window_fill = Color32::from_rgb(0x18, 0x10, 0x22);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(0x3a, 0x2a, 0x4e));
    v
}

pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// Opaque mix of `color` over the dark panel background; `amount` 1 is the
/// plain color.
pub fn dimmed(color: Color32, amount: f32) -> Color32 {
    const BACKDROP: [f32; 3] = [18.0, 13.0, 26.0];
    let mix = |c: u8, b: f32| (b + (c as f32 - b) * amount.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgb(
        mix(color.r(), BACKDROP[0]),
        mix(color.g(), BACKDROP[1]),
        mix(color.b(), BACKDROP[2]),
    )
}
