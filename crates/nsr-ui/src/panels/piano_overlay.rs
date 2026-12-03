//! Synthwave piano overlay — keys glow with neon colors as notes play.

use egui::{Color32, Pos2, Rect, RichText, Sense, Ui, Vec2};

use crate::theme::{BRAND_PURPLE_EGUI, NEON_CYAN, NEON_MAGENTA, NEON_PINK, NEON_SUNSET};

/// Default two-octave window: C3–C5 (MiniLab-friendly).
pub const PIANO_DEFAULT_LOW: u8 = 48;
/// Inclusive span of the overlay (2 octaves = 24 semitones → C to C).
pub const PIANO_SPAN: u8 = 24;
const PIANO_LOW_MIN: u8 = 12; // C0
const PIANO_LOW_MAX: u8 = 96; // C8 (display ends at C10 if span applied — clamp carefully)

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

/// Snap a MIDI note down to the C of its octave.
pub fn c_of_octave(note: u8) -> u8 {
    (note / 12) * 12
}

/// Clamp the two-octave window’s low C into a playable range.
pub fn clamp_piano_low(low: u8) -> u8 {
    let low = c_of_octave(low);
    low.clamp(PIANO_LOW_MIN, PIANO_LOW_MAX)
}

/// Shift `piano_low` so `note` sits inside the visible two-octave window.
pub fn ensure_note_visible(piano_low: &mut u8, note: u8) {
    let low = *piano_low;
    let high = low.saturating_add(PIANO_SPAN);
    if note >= low && note <= high {
        return;
    }
    // Prefer centering the window around the played octave’s C.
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

/// Draw an interactive synthwave piano for `[piano_low, piano_low + 24]`.
pub fn draw_piano_overlay(
    ui: &mut Ui,
    glow: &[f32; 128],
    piano_low: u8,
    track_name: &str,
) -> PianoOverlayResult {
    let mut result = PianoOverlayResult::default();
    let piano_low = clamp_piano_low(piano_low);
    let piano_high = piano_low.saturating_add(PIANO_SPAN);
    let low_oct = (piano_low as i32 / 12) - 1;
    let high_oct = (piano_high as i32 / 12) - 1;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("NEON KEYS")
                .strong()
                .color(NEON_MAGENTA),
        );
        ui.label(
            RichText::new(format!(
                "{track_name} only · C{low_oct}–C{high_oct} · Z/X octave · MiniLab / A–K / click"
            ))
            .small()
            .weak(),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .small_button(RichText::new("Oct +").strong())
                .on_hover_text("Shift keyboard up one octave (X)")
                .clicked()
            {
                result.octave_delta = 1;
            }
            if ui
                .small_button(RichText::new("Oct −").strong())
                .on_hover_text("Shift keyboard down one octave (Z)")
                .clicked()
            {
                result.octave_delta = -1;
            }
            ui.label(
                RichText::new(format!("Oct {low_oct}"))
                    .small()
                    .color(NEON_CYAN),
            );
        });
    });
    ui.add_space(4.0);

    let height = 100.0_f32;
    let white_count = (piano_low..=piano_high)
        .filter(|n| !is_black(*n))
        .count()
        .max(1);
    let pad = 4.0_f32;
    let avail = ui.available_width().max(200.0);
    let inner_w = (avail - pad * 2.0).max(120.0);
    let white_w = (inner_w / white_count as f32).max(12.0);
    let total_w = avail;
    let (full_rect, _resp) =
        ui.allocate_exact_size(Vec2::new(total_w, height + 8.0), Sense::hover());

    let painter = ui.painter_at(full_rect);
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
    for note in piano_low..=piano_high {
        if is_black(note) {
            continue;
        }
        let x = origin.x + white_index as f32 * white_w;
        let rect = Rect::from_min_size(Pos2::new(x, origin.y), Vec2::new(white_w - 1.5, key_h));
        white_rects.push((note, rect));
        white_index += 1;
    }

    for &(note, rect) in &white_rects {
        let g = glow.get(note as usize).copied().unwrap_or(0.0);
        let base = Color32::from_rgb(0xe8, 0xe0, 0xf5);
        let fill = if g > 0.02 {
            // Mix lit color with base by intensity so fade tracks the glow.
            let lit = glow_color(note, g);
            Color32::from_rgb(
                lerp(base.r(), lit.r(), g),
                lerp(base.g(), lit.g(), g),
                lerp(base.b(), lit.b(), g),
            )
        } else {
            base
        };
        painter.rect_filled(rect, 2.0, fill);
        painter.rect_stroke(
            rect,
            2.0,
            egui::Stroke::new(1.0_f32, Color32::from_rgb(0x40, 0x30, 0x55)),
        );
        if g > 0.12 {
            let halo = rect.expand(2.0 + g * 4.0);
            let mut c = glow_color(note, g);
            c = Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (30.0 + g * 110.0) as u8);
            painter.rect_stroke(halo, 4.0, egui::Stroke::new(1.5_f32 + g * 2.0, c));
        }
        let label = if note % 12 == 0 {
            format!("{}{}", note_name(note), (note as i32 / 12) - 1)
        } else {
            note_name(note).to_string()
        };
        let label_color = if g > 0.25 {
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
    for note in piano_low..=piano_high {
        if !is_black(note) {
            white_index += 1;
            continue;
        }
        let x = origin.x + (white_index as f32) * white_w - white_w * 0.35;
        let bw = white_w * 0.65;
        let rect = Rect::from_min_size(Pos2::new(x, origin.y), Vec2::new(bw, key_h * 0.62));
        black_rects.push((note, rect));
    }

    for &(note, rect) in &black_rects {
        let g = glow.get(note as usize).copied().unwrap_or(0.0);
        let dark = Color32::from_rgb(0x12, 0x0c, 0x1c);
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
        painter.rect_filled(rect, 2.0, fill);
        painter.rect_stroke(
            rect,
            2.0,
            egui::Stroke::new(1.0_f32, Color32::from_rgb(0x30, 0x20, 0x40)),
        );
        if g > 0.12 {
            let halo = rect.expand(1.5 + g * 3.0);
            let mut c = glow_color(note, g);
            c = Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (40.0 + g * 120.0) as u8);
            painter.rect_stroke(halo, 3.0, egui::Stroke::new(1.5_f32 + g, c));
        }
        if rect.width() >= 14.0 {
            let label_color = if g > 0.25 {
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
/// Held notes stay fully lit; released notes fade with the sound.
pub fn tick_note_glow(glow: &mut [f32; 128], held: &[bool; 128], dt: f32) {
    // ~0.55s exponential release — tracks piano/string tails better than a hard cut.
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
    // Leave intensity alone — tick_note_glow fades it once `held` clears.
    let _ = (glow, note);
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
