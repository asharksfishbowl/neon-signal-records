use egui::{Color32, Pos2, Rect, RichText, Sense, Ui, Vec2};
use nsr_midi::{PadCoord, PUSH_GRID_SIZE};

use crate::theme::{BRAND_PURPLE_EGUI, NEON_CYAN, NEON_MAGENTA, NEON_PINK, NEON_SUNSET};

fn lerp(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t.clamp(0.0, 1.0)).round() as u8
}

fn pad_glow_color(index: usize, intensity: f32) -> Color32 {
    let palette = [NEON_CYAN, NEON_MAGENTA, NEON_PINK, BRAND_PURPLE_EGUI, NEON_SUNSET];
    let base = palette[index % palette.len()];
    let t = intensity.clamp(0.0, 1.0);
    Color32::from_rgb(
        lerp(base.r(), 255, t * 0.45),
        lerp(base.g(), 255, t * 0.35),
        lerp(base.b(), 255, t * 0.55),
    )
}

/// Decay pad glows the same way as neon keys (held/playing stay lit via sync).
pub fn tick_pad_glow(glow: &mut [f32], playing: &[(usize, usize)], dt: f32) {
    let release = (-1.8 * dt).exp().clamp(0.88, 0.995);
    for (i, g) in glow.iter_mut().enumerate() {
        let row = i / PUSH_GRID_SIZE;
        let col = i % PUSH_GRID_SIZE;
        let lit = playing.iter().any(|&(t, s)| t == col && s == row);
        if lit {
            *g = 1.0;
        } else {
            *g *= release;
            if *g < 0.008 {
                *g = 0.0;
            }
        }
    }
}

pub fn pad_glow_on(glow: &mut [f32], coord: PadCoord) {
    let i = coord.row as usize * PUSH_GRID_SIZE + coord.col as usize;
    if let Some(g) = glow.get_mut(i) {
        *g = 1.0;
    }
}

/// Wide Push 8×8 under the keyboard — pads glow like neon keys when clips play / pressed.
pub fn draw_virtual_push(ui: &mut Ui, glow: &[f32]) -> Option<PadCoord> {
    let mut pressed = None;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Virtual Push")
                .strong()
                .color(BRAND_PURPLE_EGUI),
        );
        ui.label(
            RichText::new("row → scene · col → track · lights with clip play")
                .small()
                .weak(),
        );
    });
    ui.add_space(4.0);

    let cols = PUSH_GRID_SIZE as f32;
    let avail = ui.available_width().max(160.0);
    let gap = 3.0_f32;
    let pad = ((avail - gap * (cols + 1.0)) / cols).clamp(16.0, 36.0);
    let grid_w = cols * pad + gap * (cols + 1.0);
    let grid_h = cols * pad + gap * (cols + 1.0);
    let (full, _resp) = ui.allocate_exact_size(Vec2::new(avail, grid_h + 4.0), Sense::hover());
    let origin = Pos2::new(
        full.left() + ((avail - grid_w) * 0.5).max(0.0) + gap,
        full.top() + 2.0 + gap,
    );

    let painter = ui.painter_at(full);
    painter.rect_filled(
        full,
        6.0,
        Color32::from_rgba_unmultiplied(0x18, 0x08, 0x28, 200),
    );

    let primary = ui.input(|i| i.pointer.primary_clicked());
    let pointer = ui.input(|i| i.pointer.interact_pos());

    for row in (0..PUSH_GRID_SIZE).rev() {
        let visual_row = (PUSH_GRID_SIZE - 1 - row) as f32; // bottom = scene 0
        for col in 0..PUSH_GRID_SIZE {
            let idx = row * PUSH_GRID_SIZE + col;
            let g = glow.get(idx).copied().unwrap_or(0.0);
            let x = origin.x + col as f32 * (pad + gap);
            let y = origin.y + visual_row * (pad + gap);
            let rect = Rect::from_min_size(Pos2::new(x, y), Vec2::splat(pad));

            let dark = Color32::from_rgb(0x2a, 0x1c, 0x38);
            let fill = if g > 0.02 {
                let lit = pad_glow_color(idx, g);
                Color32::from_rgb(
                    lerp(dark.r(), lit.r(), g),
                    lerp(dark.g(), lit.g(), g),
                    lerp(dark.b(), lit.b(), g),
                )
            } else {
                dark
            };
            painter.rect_filled(rect, 4.0, fill);
            painter.rect_stroke(
                rect,
                4.0,
                egui::Stroke::new(1.0_f32, Color32::from_rgb(0x40, 0x30, 0x55)),
            );
            if g > 0.12 {
                let halo = rect.expand(1.5 + g * 3.0);
                let mut c = pad_glow_color(idx, g);
                c = Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (40.0 + g * 130.0) as u8);
                painter.rect_stroke(halo, 5.0, egui::Stroke::new(1.5_f32 + g * 2.0, c));
            }

            // Tiny scene/track hint when pads are large enough.
            if pad >= 24.0 {
                let label_color = if g > 0.35 {
                    Color32::from_rgb(0x12, 0x08, 0x1a)
                } else {
                    Color32::from_rgb(0x90, 0x78, 0xa8)
                };
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    format!("{}·{}", col + 1, row + 1),
                    egui::FontId::proportional(8.0),
                    label_color,
                );
            }

            if primary {
                if let Some(pos) = pointer {
                    if rect.contains(pos) {
                        pressed = Some(PadCoord::new(row as u8, col as u8));
                    }
                }
            }
        }
    }

    ui.label(
        RichText::new("▲ bottom row = scene 1")
            .small()
            .color(NEON_CYAN),
    );

    pressed
}
