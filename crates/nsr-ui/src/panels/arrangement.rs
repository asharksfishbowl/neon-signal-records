//! Arrangement view — linear timeline + Ableton-style MIDI clip piano roll.

use egui::{Color32, Pos2, Rect, RichText, Sense, Ui, Vec2};
use nsr_core::{ClipKind, FollowAction, Project};

use crate::theme::{BRAND_PURPLE_EGUI, NEON_CYAN, NEON_MAGENTA, NEON_PINK, NEON_SUNSET};

const PITCH_LOW: u8 = 36; // C2
const PITCH_HIGH: u8 = 84; // C6
const CELL_H: f32 = 20.0;
const LABEL_W: f32 = 52.0;
const MIN_CELL_W: f32 = 28.0;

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

/// Result of drawing Arrangement for one frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ArrangementAction {
    #[default]
    None,
    /// Notes / structure changed — caller may hot-reload audio.
    Dirty,
    AddTrack,
    RemoveTrack,
    AddReturn,
}

/// Draw arrangement: scene strip + piano-roll editor for the selected clip.
pub fn draw_arrangement_view(
    ui: &mut Ui,
    project: &mut Project,
    selected_track: &mut usize,
    selected_clip: &mut Option<(usize, usize)>,
    playhead_step: Option<usize>,
    selected_region: &mut Option<usize>,
) -> ArrangementAction {
    let mut dirty = false;
    let mut action = ArrangementAction::None;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Arrangement")
                .heading()
                .color(BRAND_PURPLE_EGUI),
        );
        ui.label(
            RichText::new(
                "Enable Arr Play on transport to follow the timeline. Drag-edit regions below.",
            )
            .weak(),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .small_button(RichText::new("− Track").color(NEON_MAGENTA))
                .on_hover_text("Remove selected track")
                .clicked()
            {
                action = ArrangementAction::RemoveTrack;
            }
            if ui
                .small_button("+ Return")
                .on_hover_text("Add a Return track for sends")
                .clicked()
            {
                action = ArrangementAction::AddReturn;
            }
            if ui
                .button(RichText::new("+ Track").strong().color(NEON_CYAN))
                .on_hover_text("Add a MIDI track")
                .clicked()
            {
                action = ArrangementAction::AddTrack;
            }
        });
    });
    ui.add_space(6.0);

    dirty |= draw_timeline(ui, project, selected_region);
    ui.add_space(10.0);
    ui.separator();
    ui.add_space(6.0);

    if project.tracks.is_empty() || project.scenes.is_empty() {
        ui.label(RichText::new("No tracks/scenes yet.").weak());
        return action;
    }

    // Keep selection inside the live project (Generate / − Track can shrink lists).
    *selected_track = (*selected_track).min(project.tracks.len() - 1);
    if let Some((t, s)) = *selected_clip {
        let t = t.min(project.tracks.len() - 1);
        let s = s.min(project.scenes.len() - 1);
        *selected_clip = Some((t, s));
        *selected_track = t;
    }

    // Scene strip — pick scene for the selected track
    ui.label(RichText::new("Scenes").strong().color(NEON_CYAN));
    ui.horizontal_wrapped(|ui| {
        for (i, scene) in project.scenes.iter().enumerate() {
            let selected = selected_clip.map(|(_, s)| s == i).unwrap_or(false);
            let label = RichText::new(format!("{} · {}", i + 1, scene.name));
            if ui.selectable_label(selected, label).clicked() {
                *selected_clip = Some((*selected_track, i));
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
                let scene = selected_clip
                    .map(|(_, s)| s.min(project.scenes.len() - 1))
                    .unwrap_or(0);
                *selected_clip = Some((i, scene));
            }
        }
    });

    let (track, scene) = match *selected_clip {
        Some((t, s)) if t < project.tracks.len() && s < project.scenes.len() => (t, s),
        _ => {
            let t = *selected_track;
            *selected_clip = Some((t, 0));
            (t, 0)
        }
    };
    *selected_track = track;
    *selected_clip = Some((track, scene));

    // Scenes can outnumber a track's clip slots after Generate / load.
    while project.tracks[track].clips.len() < project.scenes.len() {
        let n = project.tracks[track].clips.len() + 1;
        project.tracks[track]
            .clips
            .push(nsr_core::Clip::empty(format!("Slot {n}")));
        dirty = true;
    }
    let scene = scene.min(project.tracks[track].clips.len().saturating_sub(1));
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
        ui.horizontal(|ui| {
            if ui.button("Create MIDI clip").clicked() {
                let _ = project.ensure_midi_clip(track, scene, format!("{track_name} Clip"));
                dirty = true;
            }
            if ui
                .button("Create Audio clip…")
                .on_hover_text("Paste a 16-bit WAV path into the clip after creating")
                .clicked()
            {
                let clip = &mut project.tracks[track].clips[scene];
                clip.become_audio(format!("{track_name} Audio"), "");
                dirty = true;
            }
        });
        ui.label(RichText::new("Empty slot — create a MIDI or Audio clip.").weak());
        return if action != ArrangementAction::None {
            action
        } else if dirty {
            ArrangementAction::Dirty
        } else {
            ArrangementAction::None
        };
    }

    if project.tracks[track].clips[scene].kind == ClipKind::Audio {
        let clip = &mut project.tracks[track].clips[scene];
        ui.horizontal(|ui| {
            ui.label("WAV path");
            let mut path = clip.audio_path.clone().unwrap_or_default();
            if ui.text_edit_singleline(&mut path).changed() {
                clip.audio_path = Some(path);
                dirty = true;
            }
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut clip.warp_enabled, "Warp");
            ui.label("Warp BPM");
            if ui
                .add(
                    egui::DragValue::new(&mut clip.warp_bpm)
                        .speed(0.5)
                        .range(40.0..=300.0),
                )
                .changed()
            {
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
        ui.label(
            RichText::new("Audio clips play via Arrangement/Session launch with tempo warp.")
                .small()
                .weak(),
        );
        return if action != ArrangementAction::None {
            action
        } else if dirty {
            ArrangementAction::Dirty
        } else {
            ArrangementAction::None
        };
    }

    // Name / length / follow action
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
        ui.horizontal(|ui| {
            ui.label(RichText::new("Follow").small());
            let label = match clip.follow_action {
                FollowAction::None => "None",
                FollowAction::Next => "Next",
                FollowAction::Prev => "Prev",
                FollowAction::Stop => "Stop",
                FollowAction::Random => "Random",
            };
            egui::ComboBox::from_id_salt(("follow", track, scene))
                .selected_text(label)
                .width(80.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut clip.follow_action, FollowAction::None, "None");
                    ui.selectable_value(&mut clip.follow_action, FollowAction::Next, "Next");
                    ui.selectable_value(&mut clip.follow_action, FollowAction::Prev, "Prev");
                    ui.selectable_value(&mut clip.follow_action, FollowAction::Stop, "Stop");
                    ui.selectable_value(&mut clip.follow_action, FollowAction::Random, "Random");
                });
            ui.label(RichText::new("after").small().weak());
            if ui
                .add(
                    egui::DragValue::new(&mut clip.follow_time_beats)
                        .speed(0.25)
                        .range(0.0..=64.0)
                        .suffix(" beats"),
                )
                .on_hover_text("0 = one full clip length")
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
            ui.label(RichText::new(format!("- {i:02}  {m}")).small());
        }
    }

    if action != ArrangementAction::None {
        action
    } else if dirty {
        ArrangementAction::Dirty
    } else {
        ArrangementAction::None
    }
}

fn draw_timeline(
    ui: &mut Ui,
    project: &mut Project,
    selected_region: &mut Option<usize>,
) -> bool {
    let mut dirty = false;
    ui.label(
        RichText::new("Timeline")
            .strong()
            .color(NEON_CYAN),
    );

    ui.horizontal(|ui| {
        if ui
            .button("Capture playing → timeline")
            .on_hover_text("Drop currently playing Session clips onto the Arrangement")
            .clicked()
        {
            let beat = project.arrangement.playhead_beats.max(0.0) as f32;
            for (t, track) in project.tracks.iter().enumerate() {
                if let Some((s, clip)) = track
                    .clips
                    .iter()
                    .enumerate()
                    .find(|(_, c)| c.is_playing)
                {
                    project.arrangement.add_region(nsr_core::ArrangementRegion {
                        track: t,
                        scene: s,
                        start_beats: beat,
                        length_beats: clip.length_beats.max(0.25),
                        name: clip.name.clone(),
                        color: clip.color,
                    });
                    dirty = true;
                }
            }
            if dirty {
                project.arrangement_markers.push(format!(
                    "Capture @ {:.1} beats",
                    project.arrangement.playhead_beats
                ));
            }
        }
        if ui.button("Clear timeline").clicked() {
            project.arrangement.clear();
            *selected_region = None;
            dirty = true;
        }
        ui.checkbox(&mut project.arrangement_play, "Arr Play");
        ui.label(
            RichText::new(format!(
                "{} regions · {:.0} beats",
                project.arrangement.regions.len(),
                project.arrangement.length_beats
            ))
            .small()
            .weak(),
        );
    });

    if let Some(idx) = *selected_region {
        if idx < project.arrangement.regions.len() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Region {idx}")).strong());
                if ui.small_button("←1").clicked() {
                    project.arrangement.nudge_region(idx, -1.0);
                    dirty = true;
                }
                if ui.small_button("→1").clicked() {
                    project.arrangement.nudge_region(idx, 1.0);
                    dirty = true;
                }
                let mut len = project.arrangement.regions[idx].length_beats;
                if ui
                    .add(egui::DragValue::new(&mut len).speed(0.25).range(0.25..=64.0).prefix("len "))
                    .changed()
                {
                    project.arrangement.set_region_length(idx, len);
                    dirty = true;
                }
                if ui.small_button("Delete").clicked() {
                    project.arrangement.remove_region(idx);
                    *selected_region = None;
                    dirty = true;
                }
            });
        } else {
            *selected_region = None;
        }
    }

    let tracks = project.tracks.len().max(1);
    let length = project.arrangement.length_beats.max(16.0);
    let lane_h = 22.0;
    let label_w = 88.0;
    let avail_w = ui.available_width().max(280.0);
    let ruler_h = 18.0;
    let height = ruler_h + lane_h * tracks as f32 + 8.0;
    let (full, resp) = ui.allocate_exact_size(Vec2::new(avail_w, height), Sense::click());
    let painter = ui.painter_at(full);
    let origin = Pos2::new(full.left() + label_w, full.top() + ruler_h);
    let grid_w = (full.width() - label_w - 4.0).max(64.0);
    let px_per_beat = grid_w / length;

    painter.rect_filled(
        Rect::from_min_size(
            Pos2::new(origin.x, full.top()),
            Vec2::new(grid_w, height - 4.0),
        ),
        3.0,
        Color32::from_rgb(0x12, 0x0a, 0x18),
    );

    // Beat ruler
    let step = if length > 64.0 { 4.0 } else { 1.0 };
    let mut b = 0.0;
    while b <= length {
        let x = origin.x + b * px_per_beat;
        let strong = (b as i32) % 4 == 0;
        painter.line_segment(
            [
                Pos2::new(x, full.top() + 2.0),
                Pos2::new(x, full.bottom() - 2.0),
            ],
            egui::Stroke::new(
                if strong { 1.2_f32 } else { 0.6_f32 },
                if strong {
                    Color32::from_rgb(0x50, 0x38, 0x68)
                } else {
                    Color32::from_rgb(0x2a, 0x1c, 0x38)
                },
            ),
        );
        if strong {
            painter.text(
                Pos2::new(x + 3.0, full.top() + 8.0),
                egui::Align2::LEFT_CENTER,
                format!("{b:.0}"),
                egui::FontId::proportional(10.0),
                Color32::from_rgb(0x90, 0x80, 0xa8),
            );
        }
        b += step;
    }

    // Playhead
    let ph = project.arrangement.playhead_beats.clamp(0.0, length as f64) as f32;
    let ph_x = origin.x + ph * px_per_beat;
    painter.line_segment(
        [
            Pos2::new(ph_x, full.top()),
            Pos2::new(ph_x, full.bottom()),
        ],
        egui::Stroke::new(1.5_f32, NEON_CYAN),
    );

    for (t, track) in project.tracks.iter().enumerate() {
        let y = origin.y + t as f32 * lane_h;
        painter.text(
            Pos2::new(full.left() + 4.0, y + lane_h * 0.5),
            egui::Align2::LEFT_CENTER,
            &track.name,
            egui::FontId::proportional(11.0),
            Color32::from_rgb(0xc8, 0xb8, 0xd8),
        );
        painter.line_segment(
            [
                Pos2::new(origin.x, y + lane_h),
                Pos2::new(origin.x + grid_w, y + lane_h),
            ],
            egui::Stroke::new(0.5_f32, Color32::from_rgb(0x28, 0x1c, 0x36)),
        );
    }

    for (ri, region) in project.arrangement.regions.iter().enumerate() {
        if region.track >= tracks {
            continue;
        }
        let x = origin.x + region.start_beats * px_per_beat;
        let w = (region.length_beats * px_per_beat).max(6.0);
        let y = origin.y + region.track as f32 * lane_h + 2.0;
        let rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, lane_h - 4.0));
        let [r, g, b] = region.color;
        painter.rect_filled(rect, 3.0, Color32::from_rgb(r, g, b));
        if *selected_region == Some(ri) {
            painter.rect_stroke(
                rect,
                3.0,
                egui::Stroke::new(1.5_f32, NEON_CYAN),
            );
        }
        painter.text(
            rect.left_center() + Vec2::new(4.0, 0.0),
            egui::Align2::LEFT_CENTER,
            &region.name,
            egui::FontId::proportional(10.0),
            Color32::from_rgb(0x12, 0x08, 0x1a),
        );
    }

    if resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let mut hit = None;
            for (ri, region) in project.arrangement.regions.iter().enumerate() {
                if region.track >= tracks {
                    continue;
                }
                let x = origin.x + region.start_beats * px_per_beat;
                let w = (region.length_beats * px_per_beat).max(6.0);
                let y = origin.y + region.track as f32 * lane_h + 2.0;
                let rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, lane_h - 4.0));
                if rect.contains(pos) {
                    hit = Some(ri);
                    break;
                }
            }
            *selected_region = hit;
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
    let header_h = 22.0;
    let grid_h = CELL_H * pitch_count as f32;

    ui.label(
        RichText::new("Piano roll")
            .strong()
            .color(NEON_CYAN),
    );
    ui.label(
        RichText::new("Left-click: set / toggle · Right-click: rest · Drag to paint")
            .small()
            .weak(),
    );

    let avail_w = ui.available_width().max(240.0);
    let avail_h = ui.available_height().max(280.0).min(640.0);
    // Stretch step columns across the full panel width.
    let cell_w = ((avail_w - LABEL_W - 8.0) / steps as f32).max(MIN_CELL_W);
    let grid_w = cell_w * steps as f32;

    egui::ScrollArea::both()
        .id_salt(("piano_roll", track, scene))
        .auto_shrink([false, false])
        .max_height(avail_h)
        .show(ui, |ui| {
            let (full, response) = ui.allocate_exact_size(
                Vec2::new(LABEL_W + grid_w + 4.0, header_h + grid_h + 4.0),
                Sense::click_and_drag(),
            );
            let painter = ui.painter_at(full);
            let origin = Pos2::new(full.left() + LABEL_W, full.top() + header_h);

            // Step number header
            for s in 0..steps {
                let x = origin.x + s as f32 * cell_w + cell_w * 0.5;
                let strong = s % 4 == 0;
                painter.text(
                    Pos2::new(x, full.top() + 10.0),
                    egui::Align2::CENTER_CENTER,
                    format!("{}", s + 1),
                    egui::FontId::proportional(if strong { 12.0 } else { 11.0 }),
                    if strong {
                        NEON_CYAN
                    } else {
                        Color32::from_rgb(0x90, 0x80, 0xa8)
                    },
                );
            }

            // Background
            painter.rect_filled(
                Rect::from_min_size(origin, Vec2::new(grid_w, grid_h)),
                3.0,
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
                    Color32::from_rgb(0x28, 0x18, 0x38)
                } else {
                    Color32::from_rgb(0x18, 0x10, 0x22)
                };
                painter.rect_filled(row_rect, 0.0, row_bg);

                // Keyboard lane + label
                let key_rect = Rect::from_min_size(
                    Pos2::new(full.left() + 2.0, y + 1.0),
                    Vec2::new(LABEL_W - 6.0, CELL_H - 2.0),
                );
                let key_fill = if is_black(pitch) {
                    Color32::from_rgb(0x1c, 0x14, 0x28)
                } else {
                    Color32::from_rgb(0xe4, 0xdc, 0xf0)
                };
                painter.rect_filled(key_rect, 2.0, key_fill);
                let label_color = if is_black(pitch) {
                    Color32::from_rgb(0xc8, 0xb8, 0xd8)
                } else if pitch % 12 == 0 {
                    Color32::from_rgb(0x60, 0x20, 0x80)
                } else {
                    Color32::from_rgb(0x40, 0x30, 0x55)
                };
                painter.text(
                    key_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    note_name(pitch),
                    egui::FontId::proportional(11.0),
                    label_color,
                );
            }

            // Vertical step lines + playhead
            for s in 0..=steps {
                let x = origin.x + s as f32 * cell_w;
                let strong = s % 4 == 0;
                painter.line_segment(
                    [Pos2::new(x, origin.y), Pos2::new(x, origin.y + grid_h)],
                    egui::Stroke::new(
                        if strong { 1.6_f32 } else { 0.8_f32 },
                        if strong {
                            Color32::from_rgb(0x60, 0x44, 0x78)
                        } else {
                            Color32::from_rgb(0x34, 0x26, 0x44)
                        },
                    ),
                );
            }
            if let Some(ph) = playhead_step {
                if ph < steps {
                    let x = origin.x + ph as f32 * cell_w;
                    painter.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(x, origin.y),
                            Vec2::new(cell_w, grid_h),
                        ),
                        0.0,
                        Color32::from_rgba_unmultiplied(0x00, 0xf0, 0xff, 36),
                    );
                }
            }

            // Note blocks with readable labels
            for (s, &n) in notes.iter().enumerate() {
                if n == 0 || n < PITCH_LOW || n > PITCH_HIGH {
                    continue;
                }
                let row = (PITCH_HIGH - n) as usize;
                let rect = Rect::from_min_size(
                    Pos2::new(
                        origin.x + s as f32 * cell_w + 2.0,
                        origin.y + row as f32 * CELL_H + 2.0,
                    ),
                    Vec2::new(cell_w - 4.0, CELL_H - 4.0),
                );
                let color = match n % 5 {
                    0 => NEON_MAGENTA,
                    1 => NEON_CYAN,
                    2 => BRAND_PURPLE_EGUI,
                    3 => NEON_SUNSET,
                    _ => NEON_PINK,
                };
                painter.rect_filled(rect, 4.0, color);
                painter.rect_stroke(
                    rect,
                    4.0,
                    egui::Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 90)),
                );
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    note_name(n),
                    egui::FontId::proportional(11.0),
                    Color32::from_rgb(0x12, 0x08, 0x1a),
                );
            }

            // Interaction
            let pointer = response.interact_pointer_pos();
            let primary =
                response.clicked() || (response.dragged() && ui.input(|i| i.pointer.primary_down()));
            let secondary = response.secondary_clicked();

            if let Some(pos) = pointer {
                if pos.x >= origin.x
                    && pos.y >= origin.y
                    && pos.x < origin.x + grid_w
                    && pos.y < origin.y + grid_h
                {
                    let step = ((pos.x - origin.x) / cell_w).floor() as usize;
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
