//! Synthwave piano overlay — full 88-key board with play-octave highlight.

use egui::{Color32, Pos2, Rect, RichText, Sense, Ui, Vec2};

use crate::theme::{BRAND_PURPLE_EGUI, NEON_CYAN, NEON_MAGENTA, NEON_PINK, NEON_SUNSET};

/// A0 — bottom of a standard 88-key piano.
pub const PIANO_MIDI_LOW: u8 = 21;
/// C8 — top of a standard 88-key piano.
pub const PIANO_MIDI_HIGH: u8 = 108;
/// Default computer-keyboard focus: C3 window low (A–K maps from C4).
pub const PIANO_DEFAULT_LOW: u8 = 48;
/// Computer-keyboard span still feels like two octaves of relative keys.
pub const PIANO_SPAN: u8 = 24;
const PIANO_LOW_MIN: u8 = 12;
const PIANO_LOW_MAX: u8 = 96;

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
    Color32::from_rgb(
        lerp(base.r(), 255, t * 0.45),
        lerp(base.g(), 255, t * 0.35),
        lerp(base.b(), 255, t * 0.55),
    )
}

fn lerp(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t.clamp(0.0, 1.0)).round() as u8
}

/// Snap a MIDI note down to the C of its octave.
pub fn c_of_octave(note: u8) -> u8 {
    (note / 12) * 12
}

/// Clamp the computer-keyboard focus low-C into a playable range.
pub fn clamp_piano_low(low: u8) -> u8 {
    let low = c_of_octave(low);
    low.clamp(PIANO_LOW_MIN, PIANO_LOW_MAX)
}

/// Computer A-key maps to this C (`piano_low + 12`).
pub fn play_octave_c(piano_low: u8) -> u8 {
    clamp_piano_low(piano_low).saturating_add(12).min(PIANO_MIDI_HIGH)
}

/// Shift focus so `note` sits in the computer-keyboard octave (highlight follows).
pub fn ensure_note_visible(piano_low: &mut u8, note: u8) {
    let low = *piano_low;
    let high = low.saturating_add(PIANO_SPAN);
    if note >= low && note <= high {
        return;
    }
    let target = if note < low {
        c_of_octave(note)
    } else {
        c_of_octave(note.saturating_sub(PIANO_SPAN))
    };
    *piano_low = clamp_piano_low(target);
}

/// Result of drawing the neon piano for one frame.
#[derive(Debug, Clone, Copy, Default)]
pub struct PianoOverlayResult {
    /// MIDI note under the pointer while primary is held.
    pub held: Option<u8>,
    /// Octave shift requested from UI buttons (−1 / +1).
    pub octave_delta: i8,
}

/// Draw a full 88-key interactive piano. `piano_low` marks the computer-keyboard focus window.
pub fn draw_piano_overlay(
    ui: &mut Ui,
    glow: &[f32; 128],
    piano_low: u8,
    track_name: &str,
) -> PianoOverlayResult {
    let mut result = PianoOverlayResult::default();
    let piano_low = clamp_piano_low(piano_low);
    let focus_c = play_octave_c(piano_low);
    let focus_hi = focus_c.saturating_add(12).min(PIANO_MIDI_HIGH);
    let focus_oct = (focus_c as i32 / 12) - 1;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("NEON KEYS")
                .strong()
                .color(NEON_MAGENTA),
        );
        ui.label(
            RichText::new(format!(
                "{track_name} · 88 keys A0–C8 · computer A–K → C{focus_oct} · Z/X octave"
            ))
            .small()
            .weak(),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .small_button(RichText::new("Oct +").strong())
                .on_hover_text("Shift computer keyboard up one octave (X)")
                .clicked()
            {
                result.octave_delta = 1;
            }
            if ui
                .small_button(RichText::new("Oct −").strong())
                .on_hover_text("Shift computer keyboard down one octave (Z)")
                .clicked()
            {
                result.octave_delta = -1;
            }
            ui.label(
                RichText::new(format!("▶ C{focus_oct}"))
                    .strong()
                    .color(NEON_CYAN),
            )
            .on_hover_text("Current computer-keyboard octave (highlighted on the board)");
        });
    });
    ui.add_space(2.0);

    let height = 92.0_f32;
    let white_count = (PIANO_MIDI_LOW..=PIANO_MIDI_HIGH)
        .filter(|n| !is_black(*n))
        .count()
        .max(1);
    let pad = 3.0_f32;
    let avail = ui.available_width().max(200.0);
    let inner_w = (avail - pad * 2.0).max(120.0);
    let white_w = (inner_w / white_count as f32).max(6.0);
    let (full_rect, _resp) =
        ui.allocate_exact_size(Vec2::new(avail, height + 6.0), Sense::hover());

    let painter = ui.painter_at(full_rect);
    painter.rect_filled(
        full_rect,
        6.0,
        Color32::from_rgba_unmultiplied(0x18, 0x08, 0x28, 220),
    );

    let origin = Pos2::new(full_rect.left() + pad, full_rect.top() + 3.0);
    let key_h = height - 4.0;

    // Pass 1 — white keys
    let mut white_index = 0usize;
    let mut white_rects: Vec<(u8, Rect)> = Vec::new();
    for note in PIANO_MIDI_LOW..=PIANO_MIDI_HIGH {
        if is_black(note) {
            continue;
        }
        let x = origin.x + white_index as f32 * white_w;
        let rect = Rect::from_min_size(Pos2::new(x, origin.y), Vec2::new(white_w - 1.0, key_h));
        white_rects.push((note, rect));
        white_index += 1;
    }

    // Focus octave band behind white keys
    if let (Some(&(_, left)), Some(&(_, right))) = (
        white_rects
            .iter()
            .find(|(n, _)| *n >= focus_c && !is_black(*n)),
        white_rects
            .iter()
            .rev()
            .find(|(n, _)| *n <= focus_hi && !is_black(*n)),
    ) {
        let band = Rect::from_min_max(
            Pos2::new(left.left(), full_rect.top() + 1.0),
            Pos2::new(right.right(), full_rect.bottom() - 1.0),
        );
        painter.rect_filled(
            band,
            3.0,
            Color32::from_rgba_unmultiplied(0x00, 0xf0, 0xff, 28),
        );
        painter.rect_stroke(
            band,
            3.0,
            egui::Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(0x00, 0xf0, 0xff, 120)),
        );
    }

    for &(note, rect) in &white_rects {
        let g = glow.get(note as usize).copied().unwrap_or(0.0);
        let in_focus = note >= focus_c && note <= focus_hi;
        let base = if in_focus {
            Color32::from_rgb(0xf2, 0xee, 0xff)
        } else {
            Color32::from_rgb(0xd0, 0xc8, 0xdc)
        };
        let fill = if g > 0.02 {
            let lit = glow_color(note, g);
            Color32::from_rgb(
                lerp(base.r(), lit.r(), g),
                lerp(base.g(), lit.g(), g),
                lerp(base.b(), lit.b(), g),
            )
        } else {
            base
        };
        painter.rect_filled(rect, 1.5, fill);
        painter.rect_stroke(
            rect,
            1.5,
            egui::Stroke::new(1.0_f32, Color32::from_rgb(0x40, 0x30, 0x55)),
        );
        if g > 0.12 {
            let halo = rect.expand(1.5 + g * 3.0);
            let mut c = glow_color(note, g);
            c = Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (30.0 + g * 110.0) as u8);
            painter.rect_stroke(halo, 3.0, egui::Stroke::new(1.2_f32 + g * 1.5, c));
        }
        // Label every white key (C's include octave).
        let oct = (note as i32 / 12) - 1;
        let label = if note % 12 == 0 {
            format!("C{oct}")
        } else {
            note_name(note).to_string()
        };
        let label_color = if note == focus_c {
            NEON_CYAN
        } else if g > 0.25 {
            Color32::from_rgb(0x12, 0x08, 0x1a)
        } else if note % 12 == 0 {
            Color32::from_rgb(0x60, 0x20, 0x80)
        } else {
            Color32::from_rgb(0x70, 0x58, 0x88)
        };
        let font_size = if white_w >= 18.0 {
            9.0
        } else if white_w >= 11.0 {
            7.5
        } else {
            6.0
        };
        painter.text(
            Pos2::new(rect.center().x, rect.bottom() - 7.0),
            egui::Align2::CENTER_BOTTOM,
            label,
            egui::FontId::proportional(font_size),
            label_color,
        );
    }

    // Pass 2 — black keys
    white_index = 0;
    let mut black_rects: Vec<(u8, Rect)> = Vec::new();
    for note in PIANO_MIDI_LOW..=PIANO_MIDI_HIGH {
        if !is_black(note) {
            white_index += 1;
            continue;
        }
        let x = origin.x + (white_index as f32) * white_w - white_w * 0.35;
        let bw = (white_w * 0.65).max(4.0);
        let rect = Rect::from_min_size(Pos2::new(x, origin.y), Vec2::new(bw, key_h * 0.58));
        black_rects.push((note, rect));
    }

    for &(note, rect) in &black_rects {
        let g = glow.get(note as usize).copied().unwrap_or(0.0);
        let in_focus = note >= focus_c && note <= focus_hi;
        let dark = if in_focus {
            Color32::from_rgb(0x1a, 0x12, 0x28)
        } else {
            Color32::from_rgb(0x12, 0x0c, 0x1c)
        };
        let fill = if g > 0.02 {
            let lit = glow_color(note, g);
            Color32::from_rgb(
                lerp(dark.r(), lit.r(), g),
                lerp(dark.g(), lit.g(), g),
                lerp(dark.b(), lit.b(), g),
            )
        } else {
            dark
        };
        painter.rect_filled(rect, 1.5, fill);
        painter.rect_stroke(
            rect,
            1.5,
            egui::Stroke::new(1.0_f32, Color32::from_rgb(0x30, 0x20, 0x40)),
        );
        if g > 0.12 {
            let halo = rect.expand(1.0 + g * 2.5);
            let mut c = glow_color(note, g);
            c = Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (40.0 + g * 120.0) as u8);
            painter.rect_stroke(halo, 2.0, egui::Stroke::new(1.2_f32 + g, c));
        }
        // Label every black key when there's room.
        if rect.width() >= 5.5 {
            let label_color = if g > 0.25 {
                Color32::from_rgb(0x12, 0x08, 0x1a)
            } else {
                Color32::from_rgb(0xc8, 0xb8, 0xd8)
            };
            let font_size = if rect.width() >= 10.0 { 7.0 } else { 5.5 };
            painter.text(
                Pos2::new(rect.center().x, rect.bottom() - 4.0),
                egui::Align2::CENTER_BOTTOM,
                note_name(note),
                egui::FontId::proportional(font_size),
                label_color,
            );
        }
    }

    let primary_down = ui.input(|i| i.pointer.primary_down());
    if primary_down {
        if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
            for &(note, rect) in black_rects.iter().rev() {
                if rect.contains(pos) {
                    result.held = Some(note);
                    break;
                }
            }
            if result.held.is_none() {
                for &(note, rect) in &white_rects {
                    if rect.contains(pos) {
                        result.held = Some(note);
                        break;
                    }
                }
            }
        }
    }

    result
}

/// Decay glow for notes that are not currently held.
pub fn tick_note_glow(glow: &mut [f32; 128], held: &[bool; 128], dt: f32) {
    let release = (-1.8 * dt).exp().clamp(0.88, 0.995);
    for (i, g) in glow.iter_mut().enumerate() {
        if held.get(i).copied().unwrap_or(false) {
            *g = 1.0;
            continue;
        }
        *g *= release;
        if *g < 0.008 {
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
    let _ = (glow, note);
}

pub fn clip_step_at(beat_position: f64, length_beats: f32, step_count: usize) -> Option<usize> {
    if step_count == 0 || length_beats <= 0.0 {
        return None;
    }
    let len = length_beats as f64;
    let local = beat_position.rem_euclid(len);
    Some(((local / len) * step_count as f64).floor() as usize % step_count)
}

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
