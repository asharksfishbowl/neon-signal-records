//! Synthwave piano overlay — keys glow with neon colors as notes play.

use egui::{Color32, Pos2, Rect, RichText, Sense, Ui, Vec2};

use crate::theme::{BRAND_PURPLE_EGUI, NEON_CYAN, NEON_MAGENTA, NEON_PINK, NEON_SUNSET};

/// Two-octave display starting at C3 (MIDI 48) by default — good for MiniLab + teaching.
pub const PIANO_LOW: u8 = 48;
pub const PIANO_HIGH: u8 = 72; // inclusive C5

fn is_black(note: u8) -> bool {
    matches!(note % 12, 1 | 3 | 6 | 8 | 10)
}

fn note_name(note: u8) -> &'static str {
    ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"][(note % 12) as usize]
}

fn glow_color(note: u8, intensity: f32) -> Color32 {
    let palette = [NEON_CYAN, NEON_MAGENTA, NEON_PINK, BRAND_PURPLE_EGUI, NEON_SUNSET];
    let base = palette[(note as usize / 3) % palette.len()];
    let t = intensity.clamp(0.0, 1.0);
    // Mix toward white as intensity rises for that “hot key” flash.
    Color32::from_rgb(
        lerp(base.r(), 255, t * 0.45),
        lerp(base.g(), 255, t * 0.35),
        lerp(base.b(), 255, t * 0.55),
    )
}

fn lerp(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t.clamp(0.0, 1.0)).round() as u8
}

/// Draw an interactive synthwave piano.
/// Returns the MIDI note under the pointer while the primary button is held.
/// `glow[note]` is 0..1 intensity for lighting.
pub fn draw_piano_overlay(ui: &mut Ui, glow: &[f32; 128]) -> Option<u8> {
    let mut held = None;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("NEON KEYS")
                .strong()
                .color(NEON_MAGENTA),
        );
        ui.label(
            RichText::new("all notes labeled · glow only while playing — MiniLab / A–K / click")
                .small()
                .weak(),
        );
    });
    ui.add_space(4.0);

    let height = 100.0_f32;
    let white_count = (PIANO_LOW..=PIANO_HIGH).filter(|n| !is_black(*n)).count().max(1);
    let pad = 4.0_f32;
    let avail = ui.available_width().max(200.0);
    // Stretch white keys across the full panel width.
    let inner_w = (avail - pad * 2.0).max(120.0);
    let white_w = (inner_w / white_count as f32).max(12.0);
    let total_w = avail;
    let (full_rect, _resp) =
        ui.allocate_exact_size(Vec2::new(total_w, height + 8.0), Sense::hover());

    let painter = ui.painter_at(full_rect);
    // Soft backdrop glow
    painter.rect_filled(
        full_rect,
        6.0,
        Color32::from_rgba_unmultiplied(0x18, 0x08, 0x28, 220),
    );

    let origin = Pos2::new(full_rect.left() + pad, full_rect.top() + 4.0);
    let key_h = height - 4.0;

    // Pass 1 — white keys
    let mut white_index = 0usize;
    let mut white_rects: Vec<(u8, Rect)> = Vec::new();
    for note in PIANO_LOW..=PIANO_HIGH {
        if is_black(note) {
            continue;
        }
        let x = origin.x + white_index as f32 * white_w;
        let rect = Rect::from_min_size(Pos2::new(x, origin.y), Vec2::new(white_w - 1.5, key_h));
        white_rects.push((note, rect));
        white_index += 1;
    }

    for &(note, rect) in &white_rects {
        let g = glow[note as usize];
        let base = Color32::from_rgb(0xe8, 0xe0, 0xf5);
        let fill = if g > 0.05 {
            glow_color(note, g)
        } else {
            base
        };
        painter.rect_filled(rect, 2.0, fill);
        painter.rect_stroke(
            rect,
            2.0,
            egui::Stroke::new(1.0_f32, Color32::from_rgb(0x40, 0x30, 0x55)),
        );
        if g > 0.15 {
            let halo = rect.expand(2.0 + g * 4.0);
            let mut c = glow_color(note, g);
            c = Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (40.0 + g * 100.0) as u8);
            painter.rect_stroke(halo, 4.0, egui::Stroke::new(2.0_f32 + g * 2.0, c));
        }
        // Label every white key (C gets octave number).
        let label = if note % 12 == 0 {
            format!("{}{}", note_name(note), (note as i32 / 12) - 1)
        } else {
            note_name(note).to_string()
        };
        let label_color = if g > 0.2 {
            Color32::from_rgb(0x12, 0x08, 0x1a)
        } else if note % 12 == 0 {
            Color32::from_rgb(0x60, 0x20, 0x80)
        } else {
            Color32::from_rgb(0x70, 0x58, 0x88)
        };
        let font_size = if white_w >= 28.0 { 11.0 } else { 9.0 };
        painter.text(
            Pos2::new(rect.center().x, rect.bottom() - 12.0),
            egui::Align2::CENTER_BOTTOM,
            label,
            egui::FontId::proportional(font_size),
            label_color,
        );
    }

    // Pass 2 — black keys
    white_index = 0;
    let mut black_rects: Vec<(u8, Rect)> = Vec::new();
    for note in PIANO_LOW..=PIANO_HIGH {
        if !is_black(note) {
            white_index += 1;
            continue;
        }
        // Sit between previous white and next — approximate with white_index (whites before this black)
        let x = origin.x + (white_index as f32) * white_w - white_w * 0.35;
        let bw = white_w * 0.65;
        let rect = Rect::from_min_size(Pos2::new(x, origin.y), Vec2::new(bw, key_h * 0.62));
        black_rects.push((note, rect));
    }

    for &(note, rect) in &black_rects {
        let g = glow[note as usize];
        let fill = if g > 0.05 {
            glow_color(note, g)
        } else {
            Color32::from_rgb(0x12, 0x0c, 0x1c)
        };
        painter.rect_filled(rect, 2.0, fill);
        painter.rect_stroke(
            rect,
            2.0,
            egui::Stroke::new(1.0_f32, Color32::from_rgb(0x30, 0x20, 0x40)),
        );
        if g > 0.15 {
            let halo = rect.expand(1.5 + g * 3.0);
            let mut c = glow_color(note, g);
            c = Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (50.0 + g * 120.0) as u8);
            painter.rect_stroke(halo, 3.0, egui::Stroke::new(2.0_f32 + g, c));
        }
        if rect.width() >= 14.0 {
            let label_color = if g > 0.2 {
                Color32::from_rgb(0x12, 0x08, 0x1a)
            } else {
                Color32::from_rgb(0xc8, 0xb8, 0xd8)
            };
            painter.text(
                Pos2::new(rect.center().x, rect.bottom() - 6.0),
                egui::Align2::CENTER_BOTTOM,
                note_name(note),
                egui::FontId::proportional(8.0),
                label_color,
            );
        }
    }

    // Hit testing while primary is down — black keys first (on top)
    let primary_down = ui.input(|i| i.pointer.primary_down());
    if primary_down {
        if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
            for &(note, rect) in black_rects.iter().rev() {
                if rect.contains(pos) {
                    held = Some(note);
                    break;
                }
            }
            if held.is_none() {
                for &(note, rect) in &white_rects {
                    if rect.contains(pos) {
                        held = Some(note);
                        break;
                    }
                }
            }
        }
    }

    held
}

/// Decay / boost glow buffer each frame.
pub fn tick_note_glow(glow: &mut [f32; 128], dt: f32) {
    let release = (1.0 - 3.5 * dt).clamp(0.85, 0.98);
    for g in glow.iter_mut() {
        *g *= release;
        if *g < 0.01 {
            *g = 0.0;
        }
    }
}

pub fn note_glow_on(glow: &mut [f32; 128], note: u8) {
    if let Some(g) = glow.get_mut(note as usize) {
        *g = 1.0;
    }
}

pub fn note_glow_off(glow: &mut [f32; 128], note: u8) {
    // Start a soft release rather than hard cut — looks more neon.
    if let Some(g) = glow.get_mut(note as usize) {
        *g = (*g * 0.55).max(0.35);
    }
}

/// Current step index for a playing clip (matches sequencer math).
pub fn clip_step_at(beat_position: f64, length_beats: f32, step_count: usize) -> Option<usize> {
    if step_count == 0 || length_beats <= 0.0 {
        return None;
    }
    let len = length_beats as f64;
    let local = beat_position.rem_euclid(len);
    Some(((local / len) * step_count as f64).floor() as usize % step_count)
}

/// Light keys for notes currently sounding from playing session clips.
pub fn glow_from_clip_notes(
    glow: &mut [f32; 128],
    beat_position: f64,
    clips: impl Iterator<Item = (f32, Vec<u8>, Vec<Vec<u8>>)>,
) {
    for (length_beats, notes, poly) in clips {
        let Some(step) = clip_step_at(beat_position, length_beats, notes.len()) else {
            continue;
        };
        if let Some(&note) = notes.get(step) {
            if note != 0 {
                note_glow_on(glow, note);
            }
        }
        if let Some(extra) = poly.get(step) {
            for &note in extra {
                if note != 0 {
                    note_glow_on(glow, note);
                }
            }
        }
    }
}
