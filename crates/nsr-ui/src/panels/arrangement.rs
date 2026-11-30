//! Arrangement view — Ableton-style MIDI clip piano roll (step grid).

use egui::{Color32, Pos2, Rect, RichText, Sense, Ui, Vec2};
use nsr_core::{ClipKind, Project};

use crate::theme::{BRAND_PURPLE_EGUI, NEON_CYAN, NEON_MAGENTA, NEON_PINK, NEON_SUNSET};

const PITCH_LOW: u8 = 36; // C2
const PITCH_HIGH: u8 = 84; // C6
const CELL_W: f32 = 18.0;
const CELL_H: f32 = 12.0;

fn note_name(note: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let name = NAMES[(note % 12) as usize];
    let octave = (note as i32 / 12) - 1;
    format!("{name}{octave}")
}

fn is_black(note: u8) -> bool {
    matches!(note % 12, 1 | 3 | 6 | 8 | 10)
}

/// Draw arrangement: scene strip + piano-roll editor for the selected clip.
/// Returns true when notes/structure changed (caller may hot-reload audio).
pub fn draw_arrangement_view(
    ui: &mut Ui,
    project: &mut Project,
    selected_track: &mut usize,
    selected_clip: &mut Option<(usize, usize)>,
    playhead_step: Option<usize>,
) -> bool {
    let mut dirty = false;

    ui.label(
        RichText::new("Arrangement")
            .heading()
            .color(BRAND_PURPLE_EGUI),
    );
    ui.label(
        RichText::new("Edit MIDI like Ableton — click a cell to place a note, click again to clear.")
            .weak(),
    );
    ui.add_space(8.0);

    // Scene strip — pick scene for the selected track
    ui.label(RichText::new("Scenes").strong().color(NEON_CYAN));
    ui.horizontal_wrapped(|ui| {
        for (i, scene) in project.scenes.iter().enumerate() {
            let selected = selected_clip.map(|(_, s)| s == i).unwrap_or(false);
            let label = RichText::new(format!("{} · {}", i + 1, scene.name));
            if ui.selectable_label(selected, label).clicked() {
                let t = (*selected_track).min(project.tracks.len().saturating_sub(1));
                *selected_clip = Some((t, i));
                *selected_track = t;
            }
        }
    });

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Track").strong());
        for (i, track) in project.tracks.iter().enumerate() {
            if ui
                .selectable_label(*selected_track == i, &track.name)
                .clicked()
            {
                *selected_track = i;
                let scene = selected_clip.map(|(_, s)| s).unwrap_or(0);
                *selected_clip = Some((i, scene));
            }
        }
    });

    let (track, scene) = match *selected_clip {
        Some((t, s)) if t < project.tracks.len() && s < project.scenes.len() => (t, s),
        _ => {
            if !project.tracks.is_empty() && !project.scenes.is_empty() {
                *selected_clip = Some((*selected_track, 0));
                (*selected_track, 0)
            } else {
                ui.label(RichText::new("No tracks/scenes yet.").weak());
                return false;
            }
        }
    };
    *selected_track = track;
    *selected_clip = Some((track, scene));

    let track_name = project.tracks[track].name.clone();
    let scene_name = project.scenes[scene].name.clone();
    ui.label(
        RichText::new(format!("Clip · {track_name} · {scene_name}"))
            .small()
            .color(NEON_MAGENTA),
    );

    let is_empty = project.tracks[track].clips[scene].kind == ClipKind::Empty;
    if is_empty {
        if ui.button("Create MIDI clip").clicked() {
            let _ = project.ensure_midi_clip(track, scene, format!("{track_name} Clip"));
            dirty = true;
        }
        ui.label(RichText::new("Empty slot — create a clip to edit notes.").weak());
        return dirty;
    }

    // Name / length
    {
        let clip = &mut project.tracks[track].clips[scene];
        ui.horizontal(|ui| {
            ui.label("Name");
            if ui.text_edit_singleline(&mut clip.name).changed() {
                dirty = true;
            }
            ui.label("Beats");
            if ui
                .add(
                    egui::DragValue::new(&mut clip.length_beats)
                        .speed(0.25)
                        .range(0.25..=64.0),
                )
                .changed()
            {
                dirty = true;
            }
        });
    }

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui.button("+ Step").clicked() {
            project.tracks[track].clips[scene].push_step(0);
            dirty = true;
        }
        if ui.button("+ Note C3").clicked() {
            project.tracks[track].clips[scene].push_step(60);
            dirty = true;
        }
        if ui.button("− Last step").clicked() {
            let clip = &mut project.tracks[track].clips[scene];
            if !clip.notes.is_empty() {
                let last = clip.notes.len() - 1;
                clip.remove_step(last);
                dirty = true;
            }
        }
        if ui.button("Clear notes").clicked() {
            project.tracks[track].clips[scene].clear_notes();
            dirty = true;
        }
        if ui.button("Init 8-step").clicked() {
            project.tracks[track].clips[scene]
                .set_notes(vec![60, 0, 64, 0, 67, 0, 64, 0]);
            dirty = true;
        }
    });

    ui.add_space(6.0);
    dirty |= draw_piano_roll(ui, project, track, scene, playhead_step);

    ui.add_space(8.0);
    if project.arrangement_markers.is_empty() {
        ui.label(RichText::new("No arrangement markers.").small().weak());
    } else {
        ui.label(RichText::new("Markers").small().strong().color(BRAND_PURPLE_EGUI));
        for (i, m) in project.arrangement_markers.iter().enumerate() {
            ui.label(RichText::new(format!("▸ {i:02}  {m}")).small());
        }
    }

    dirty
}

fn draw_piano_roll(
    ui: &mut Ui,
    project: &mut Project,
    track: usize,
    scene: usize,
    playhead_step: Option<usize>,
) -> bool {
    let mut dirty = false;
    let notes = project.tracks[track].clips[scene].notes.clone();
    let steps = notes.len().max(1);
    let pitch_count = (PITCH_HIGH - PITCH_LOW + 1) as usize;
    let label_w = 36.0;
    let grid_w = CELL_W * steps as f32;
    let grid_h = CELL_H * pitch_count as f32;

    ui.label(
        RichText::new("Piano roll")
            .strong()
            .color(NEON_CYAN),
    );
    ui.label(
        RichText::new("Left-click: set / toggle note · Right-click: rest · Drag paint")
            .small()
            .weak(),
    );

    egui::ScrollArea::both()
        .auto_shrink([false, false])
        .max_height(360.0)
        .show(ui, |ui| {
            let (full, response) = ui.allocate_exact_size(
                Vec2::new(label_w + grid_w + 8.0, grid_h + 4.0),
                Sense::click_and_drag(),
            );
            let painter = ui.painter_at(full);
            let origin = Pos2::new(full.left() + label_w, full.top());

            // Background
            painter.rect_filled(
                Rect::from_min_size(origin, Vec2::new(grid_w, grid_h)),
                2.0,
                Color32::from_rgb(0x14, 0x0c, 0x1c),
            );

            // Pitch rows (high → low, Ableton-style)
            for row in 0..pitch_count {
                let pitch = PITCH_HIGH - row as u8;
                let y = origin.y + row as f32 * CELL_H;
                let row_rect =
                    Rect::from_min_size(Pos2::new(origin.x, y), Vec2::new(grid_w, CELL_H));

                let row_bg = if is_black(pitch) {
                    Color32::from_rgb(0x1a, 0x12, 0x24)
                } else if pitch % 12 == 0 {
                    Color32::from_rgb(0x22, 0x16, 0x30)
                } else {
                    Color32::from_rgb(0x18, 0x10, 0x22)
                };
                painter.rect_filled(row_rect, 0.0, row_bg);

                // Keyboard label
                let label_color = if pitch % 12 == 0 {
                    NEON_PINK
                } else if is_black(pitch) {
                    Color32::from_rgb(0x70, 0x60, 0x80)
                } else {
                    Color32::from_rgb(0xa0, 0x90, 0xb0)
                };
                painter.text(
                    Pos2::new(full.left() + 2.0, y + CELL_H * 0.5),
                    egui::Align2::LEFT_CENTER,
                    note_name(pitch),
                    egui::FontId::proportional(9.0),
                    label_color,
                );
            }

            // Vertical step lines + playhead
            for s in 0..=steps {
                let x = origin.x + s as f32 * CELL_W;
                let strong = s % 4 == 0;
                painter.line_segment(
                    [Pos2::new(x, origin.y), Pos2::new(x, origin.y + grid_h)],
                    egui::Stroke::new(
                        if strong { 1.2_f32 } else { 0.6_f32 },
                        if strong {
                            Color32::from_rgb(0x50, 0x38, 0x68)
                        } else {
                            Color32::from_rgb(0x30, 0x22, 0x40)
                        },
                    ),
                );
            }
            if let Some(ph) = playhead_step {
                if ph < steps {
                    let x = origin.x + ph as f32 * CELL_W;
                    painter.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(x, origin.y),
                            Vec2::new(CELL_W, grid_h),
                        ),
                        0.0,
                        Color32::from_rgba_unmultiplied(0x00, 0xf0, 0xff, 28),
                    );
                }
            }

            // Note blocks
            for (s, &n) in notes.iter().enumerate() {
                if n == 0 || n < PITCH_LOW || n > PITCH_HIGH {
                    continue;
                }
                let row = (PITCH_HIGH - n) as usize;
                let rect = Rect::from_min_size(
                    Pos2::new(origin.x + s as f32 * CELL_W + 1.0, origin.y + row as f32 * CELL_H + 1.0),
                    Vec2::new(CELL_W - 2.0, CELL_H - 2.0),
                );
                let color = match n % 5 {
                    0 => NEON_MAGENTA,
                    1 => NEON_CYAN,
                    2 => BRAND_PURPLE_EGUI,
                    3 => NEON_SUNSET,
                    _ => NEON_PINK,
                };
                painter.rect_filled(rect, 2.0, color);
                painter.rect_stroke(
                    rect,
                    2.0,
                    egui::Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 60)),
                );
            }

            // Interaction
            let pointer = response.interact_pointer_pos();
            let primary = response.clicked() || (response.dragged() && ui.input(|i| i.pointer.primary_down()));
            let secondary = response.secondary_clicked();

            if let Some(pos) = pointer {
                if pos.x >= origin.x
                    && pos.y >= origin.y
                    && pos.x < origin.x + grid_w
                    && pos.y < origin.y + grid_h
                {
                    let step = ((pos.x - origin.x) / CELL_W).floor() as usize;
                    let row = ((pos.y - origin.y) / CELL_H).floor() as usize;
                    if step < steps && row < pitch_count {
                        let pitch = PITCH_HIGH - row as u8;
                        let clip = &mut project.tracks[track].clips[scene];
                        if secondary {
                            if clip.notes.get(step).copied().unwrap_or(0) != 0 {
                                let _ = clip.set_note_at(step, 0);
                                dirty = true;
                            }
                        } else if primary {
                            let cur = clip.notes.get(step).copied().unwrap_or(0);
                            // Click same pitch → rest; otherwise set pitch
                            let next = if response.clicked() && cur == pitch {
                                0
                            } else {
                                pitch
                            };
                            if cur != next {
                                if step < clip.notes.len() {
                                    let _ = clip.set_note_at(step, next);
                                }
                                dirty = true;
                            }
                        }
                    }
                }
            }
        });

    dirty
}
