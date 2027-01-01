//! Mixer levels — per-track faders + master + animated green→red meters.

use egui::{Color32, Pos2, Rect, RichText, Sense, Ui, Vec2};
use nsr_audio::MeterLevels;
use nsr_core::Project;

use super::dial::{dial_beside_gauge, format_pan};
use crate::theme::BRAND_PURPLE_EGUI;

/// Octave buttons shared by the mixer and the device rack.
pub fn draw_octave(ui: &mut Ui, octave: &mut i8) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Octave").small());
        if ui.small_button("-").on_hover_text("Down one octave").clicked() {
            *octave = (*octave - 1).clamp(-3, 3);
        }
        let text = if *octave > 0 {
            format!("+{octave}")
        } else {
            octave.to_string()
        };
        ui.label(RichText::new(text).monospace());
        if ui.small_button("+").on_hover_text("Up one octave").clicked() {
            *octave = (*octave + 1).clamp(-3, 3);
        }
    })
    .response
    .on_hover_text("Moves every note on this track. Drum kits stay put.");
}

/// Draw the Levels mixer with animated peak gauges.
/// Returns a newly selected track index, if any.
pub fn draw_levels(
    ui: &mut Ui,
    project: &mut Project,
    selected_track: usize,
    meters: &MeterLevels,
) -> Option<usize> {
    let mut select = None;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;

        for i in 0..project.tracks.len() {
            let name = project.tracks[i].name.clone();
            let selected = selected_track == i;
            let peak = meters.tracks.get(i).copied().unwrap_or(0.0);
            ui.vertical(|ui| {
                ui.set_min_width(96.0);
                let header = if selected {
                    RichText::new(&name).strong().color(egui::Color32::WHITE)
                } else {
                    RichText::new(&name).small()
                };
                if ui.selectable_label(selected, header).clicked() {
                    select = Some(i);
                }

                ui.horizontal(|ui| {
                    draw_level_gauge(ui, peak, 14.0, 110.0);
                    let track = &mut project.tracks[i];
                    dial_beside_gauge(
                        ui,
                        "L/R",
                        &mut track.controls.pan,
                        -1.0..=1.0,
                        0.0,
                        format_pan,
                        BRAND_PURPLE_EGUI,
                    );
                    ui.add(
                        egui::Slider::new(&mut track.volume, 0.0..=1.0)
                            .vertical()
                            .min_decimals(2)
                            .show_value(false),
                    );
                });

                let mut exclusive_solo = false;
                {
                    let track = &mut project.tracks[i];
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut track.muted, "M");
                        if ui
                            .checkbox(&mut track.solo, "S")
                            .on_hover_text("Solo — mutes non-solo tracks")
                            .changed()
                            && track.solo
                        {
                            exclusive_solo = true;
                        }
                        ui.checkbox(&mut track.armed, "R");
                    });
                    let pct = (track.volume * 100.0).round() as i32;
                    ui.label(RichText::new(format!("{pct}%")).small().weak());
                    draw_octave(ui, &mut track.octave);
                }
                if exclusive_solo {
                    for (j, other) in project.tracks.iter_mut().enumerate() {
                        if j != i {
                            other.solo = false;
                        }
                    }
                }

                // Send knobs toward each Return track.
                let returns = project.return_track_indices();
                if !returns.is_empty()
                    && project.tracks[i].kind != nsr_core::TrackKind::Return
                    && project.tracks[i].kind != nsr_core::TrackKind::Group
                {
                    project.sync_send_slots();
                    let ret_names: Vec<String> = returns
                        .iter()
                        .filter_map(|&ri| project.tracks.get(ri).map(|t| t.name.clone()))
                        .collect();
                    let track = &mut project.tracks[i];
                    for (si, name) in ret_names.iter().enumerate() {
                        if let Some(send) = track.sends.get_mut(si) {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("to {name}")).small().weak());
                                ui.add(
                                    egui::DragValue::new(send)
                                        .speed(0.01)
                                        .range(0.0..=1.0)
                                        .fixed_decimals(2),
                                );
                            });
                        }
                    }
                }
            });
            ui.separator();
        }

        ui.vertical(|ui| {
            ui.set_min_width(64.0);
            ui.label(RichText::new("Master").strong().color(BRAND_PURPLE_EGUI));
            ui.horizontal(|ui| {
                draw_level_gauge(ui, meters.master, 16.0, 110.0);
                ui.add(
                    egui::Slider::new(&mut project.master_volume, 0.0..=1.0)
                        .vertical()
                        .min_decimals(2)
                        .show_value(false),
                );
            });
            let pct = (project.master_volume * 100.0).round() as i32;
            ui.label(RichText::new(format!("{pct}%")).small().weak());
            if ui.small_button("Reset").clicked() {
                project.master_volume = 0.75;
                for t in &mut project.tracks {
                    t.volume = 0.8;
                    t.muted = false;
                    t.solo = false;
                    t.controls.pan = 0.0;
                }
            }
            if ui.small_button("Solo Off").clicked() {
                for t in &mut project.tracks {
                    t.solo = false;
                }
            }
        });
    });

    select
}

/// Vertical animated meter: fills bottom→top, color green→yellow→red.
fn draw_level_gauge(ui: &mut Ui, level: f32, width: f32, height: f32) {
    let (rect, _resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let painter = ui.painter_at(rect);

    // Track background
    painter.rect_filled(rect, 3.0, Color32::from_rgb(0x18, 0x12, 0x22));
    painter.rect_stroke(
        rect,
        3.0,
        egui::Stroke::new(1.0_f32, Color32::from_rgb(0x3a, 0x2a, 0x4e)),
    );

    // Visual boost so soft SF piano still paints the strip.
    let n = (level * 1.35).clamp(0.0, 1.25);
    let fill_h = (rect.height() - 4.0) * (n / 1.05).min(1.0);
    if fill_h > 0.5 {
        let top = rect.bottom() - 2.0 - fill_h;
        let fill = Rect::from_min_max(
            Pos2::new(rect.left() + 2.0, top),
            Pos2::new(rect.right() - 2.0, rect.bottom() - 2.0),
        );

        // Segmented look: paint in bands with green→red gradient.
        let segments = 16;
        let seg_h = fill.height() / segments as f32;
        for s in 0..segments {
            let y1 = fill.bottom() - (s as f32 + 1.0) * seg_h;
            let y0 = fill.bottom() - s as f32 * seg_h;
            let mid = ((s as f32 + 0.5) / segments as f32).clamp(0.0, 1.0);
            // Map segment height position to absolute level color.
            let abs_level = mid * (n / 1.05).min(1.0);
            let color = level_to_color(abs_level);
            let seg = Rect::from_min_max(
                Pos2::new(fill.left(), y1 + 0.5),
                Pos2::new(fill.right(), y0 - 0.5),
            );
            if seg.height() > 0.5 {
                painter.rect_filled(seg, 1.0, color);
            }
        }

        // Clip warning tip
        if n > 0.95 {
            let tip = Rect::from_min_max(
                Pos2::new(rect.left() + 2.0, rect.top() + 2.0),
                Pos2::new(rect.right() - 2.0, rect.top() + 6.0),
            );
            painter.rect_filled(tip, 1.0, Color32::from_rgb(0xff, 0x33, 0x44));
        }
    }

    // Scale ticks
    for t in [0.25f32, 0.5, 0.75] {
        let y = rect.bottom() - 2.0 - (rect.height() - 4.0) * t;
        painter.line_segment(
            [Pos2::new(rect.left() + 1.0, y), Pos2::new(rect.left() + 4.0, y)],
            egui::Stroke::new(1.0_f32, Color32::from_rgb(0x55, 0x44, 0x66)),
        );
    }
}

fn level_to_color(n: f32) -> Color32 {
    let n = n.clamp(0.0, 1.0);
    // green → yellow → red
    let (r, g, b) = if n < 0.55 {
        let t = n / 0.55;
        (
            lerp(0x2e, 0xf0, t),
            lerp(0xc2, 0xd0, t),
            lerp(0x5a, 0x2a, t),
        )
    } else if n < 0.82 {
        let t = (n - 0.55) / 0.27;
        (
            lerp(0xf0, 0xff, t),
            lerp(0xd0, 0x88, t),
            lerp(0x2a, 0x22, t),
        )
    } else {
        let t = (n - 0.82) / 0.18;
        (
            lerp(0xff, 0xff, t),
            lerp(0x88, 0x2a, t),
            lerp(0x22, 0x33, t),
        )
    };
    Color32::from_rgb(r, g, b)
}

fn lerp(a: u8, b: u8, t: f32) -> u8 {
    let t = t.clamp(0.0, 1.0);
    (a as f32 + (b as f32 - a as f32) * t).round() as u8
}
