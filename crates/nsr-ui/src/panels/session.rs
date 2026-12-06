use egui::{Color32, RichText, Sense, Stroke, Ui, Vec2};
use nsr_core::{ClipKind, Project};

use super::icons::{paint_icon, IconKind};
use crate::theme::{rgb, BRAND_PURPLE_EGUI, NEON_CYAN, NEON_MAGENTA};

/// What the user launched or selected from Session View.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionLaunch {
    Clip { track: usize, scene: usize },
    Scene { scene: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionAction {
    Launch(SessionLaunch),
    /// Select clip for MIDI editing (does not launch).
    Select { track: usize, scene: usize },
    /// Focus a track (Device Rack / guide) without launching.
    SelectTrack { track: usize },
    /// Create MIDI clip in empty slot and select it.
    CreateAndSelect { track: usize, scene: usize },
    /// Append a MIDI track.
    AddTrack,
    /// Remove the focused track.
    RemoveTrack,
    /// Append a Return track.
    AddReturn,
}

/// Session grid: scenes (rows) × tracks (columns) with launchable clips.
pub fn draw_session_view(
    ui: &mut Ui,
    project: &mut Project,
    selected_clip: Option<(usize, usize)>,
    selected_track: usize,
) -> Option<SessionAction> {
    let mut action: Option<SessionAction> = None;
    let mut track_action: Option<SessionAction> = None;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Session View")
                .strong()
                .color(BRAND_PURPLE_EGUI),
        );
        ui.label(
            RichText::new(
                "Click launch · Right-click select · Empty: double-click create",
            )
            .small()
            .weak(),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .small_button(RichText::new("− Track").color(NEON_MAGENTA))
                .on_hover_text("Remove selected track")
                .clicked()
            {
                track_action = Some(SessionAction::RemoveTrack);
            }
            if ui
                .small_button("+ Return")
                .on_hover_text("Add a Return track for sends")
                .clicked()
            {
                track_action = Some(SessionAction::AddReturn);
            }
            if ui
                .button(RichText::new("+ Track").strong().color(NEON_CYAN))
                .on_hover_text("Add a MIDI track")
                .clicked()
            {
                track_action = Some(SessionAction::AddTrack);
            }
        });
    });
    ui.add_space(4.0);

    egui::ScrollArea::both()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Grid::new("session_grid")
                .spacing([6.0, 6.0])
                .min_col_width(96.0)
                .show(ui, |ui| {
                    ui.label("");
                    for (track_idx, track) in project.tracks.iter().enumerate() {
                        let focused = selected_track == track_idx;
                        let fill = if focused {
                            Color32::from_rgb(0x2e, 0x22, 0x48)
                        } else {
                            Color32::from_rgb(0x22, 0x18, 0x30)
                        };
                        let mut btn = egui::Button::new(
                            RichText::new(&track.name)
                                .strong()
                                .color(if focused { NEON_CYAN } else { Color32::WHITE }),
                        )
                        .fill(fill)
                        .min_size(Vec2::new(110.0, 28.0));
                        if focused {
                            btn = btn.stroke(Stroke::new(1.5_f32, NEON_CYAN));
                        }
                        if ui
                            .add(btn)
                            .on_hover_text("Select track → Device Rack")
                            .clicked()
                        {
                            action = Some(SessionAction::SelectTrack { track: track_idx });
                        }
                    }
                    ui.label(RichText::new("Scene").weak());
                    ui.end_row();

                    let scene_count = project.scenes.len();
                    let track_count = project.tracks.len();

                    for scene_idx in 0..scene_count {
                        let scene_name = project.scenes[scene_idx].name.clone();
                        let row_playing = (0..track_count).any(|t| {
                            project.tracks[t]
                                .clips
                                .get(scene_idx)
                                .map(|c| c.is_playing)
                                .unwrap_or(false)
                        });
                        let row_selected = selected_clip.map(|(_, s)| s) == Some(scene_idx);

                        {
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::new(28.0, 48.0), Sense::click());
                            let bg = if row_playing {
                                Color32::from_rgb(0x3a, 0x28, 0x50)
                            } else {
                                Color32::from_rgb(0x2a, 0x1c, 0x38)
                            };
                            ui.painter().rect_filled(rect, 4.0, bg);
                            let icon_color = if row_playing {
                                NEON_MAGENTA
                            } else if row_selected {
                                NEON_CYAN
                            } else {
                                BRAND_PURPLE_EGUI
                            };
                            paint_icon(
                                ui.painter(),
                                rect.shrink2(Vec2::new(6.0, 14.0)),
                                IconKind::Play,
                                icon_color,
                            );
                            if row_selected || row_playing {
                                ui.painter().rect_stroke(
                                    rect,
                                    4.0,
                                    Stroke::new(
                                        1.6_f32,
                                        if row_playing {
                                            NEON_MAGENTA
                                        } else {
                                            NEON_CYAN
                                        },
                                    ),
                                );
                            }
                            if resp
                                .on_hover_text(format!("Launch scene: {scene_name}"))
                                .clicked()
                            {
                                action = Some(SessionAction::Launch(SessionLaunch::Scene {
                                    scene: scene_idx,
                                }));
                            }
                        }

                        for track_idx in 0..track_count {
                            let (name, color, playing, empty) = {
                                let clip = &project.tracks[track_idx].clips[scene_idx];
                                (
                                    clip.name.clone(),
                                    clip.color,
                                    clip.is_playing,
                                    clip.kind == ClipKind::Empty,
                                )
                            };
                            let selected =
                                selected_clip == Some((track_idx, scene_idx));

                            let base = if empty {
                                Color32::from_rgb(0x1a, 0x14, 0x22)
                            } else {
                                rgb(color).linear_multiply(if playing { 0.95 } else { 0.72 })
                            };

                            // Selected = neon glow outline (not opaque purple fill).
                            // Playing = brighter clip color + magenta edge.
                            let fill = if empty {
                                base
                            } else if playing {
                                Color32::from_rgb(
                                    base.r().saturating_add(28),
                                    base.g().saturating_add(18),
                                    base.b().saturating_add(32),
                                )
                            } else {
                                base
                            };

                            let label = if empty {
                                RichText::new("·").color(Color32::DARK_GRAY)
                            } else {
                                RichText::new(&name).color(Color32::WHITE)
                            };

                            let mut button = egui::Button::new(label)
                                .fill(fill)
                                .sense(Sense::click());
                            if selected {
                                button = button.stroke(Stroke::new(2.0_f32, NEON_CYAN));
                            } else if playing {
                                button = button.stroke(Stroke::new(1.5_f32, NEON_MAGENTA));
                            }

                            let response = ui.add_sized(Vec2::new(110.0, 48.0), button);

                            // Soft outer glow for selection / playing.
                            if selected || playing {
                                let glow = if selected {
                                    Color32::from_rgba_unmultiplied(0x00, 0xf0, 0xff, 90)
                                } else {
                                    Color32::from_rgba_unmultiplied(0xff, 0x2b, 0xd6, 70)
                                };
                                ui.painter().rect_stroke(
                                    response.rect.expand(2.0),
                                    6.0,
                                    Stroke::new(2.5_f32, glow),
                                );
                            }

                            if response.clicked() && !empty {
                                action = Some(SessionAction::Launch(SessionLaunch::Clip {
                                    track: track_idx,
                                    scene: scene_idx,
                                }));
                            }
                            if response.secondary_clicked() {
                                action = Some(SessionAction::Select {
                                    track: track_idx,
                                    scene: scene_idx,
                                });
                            }
                            if empty && response.double_clicked() {
                                action = Some(SessionAction::CreateAndSelect {
                                    track: track_idx,
                                    scene: scene_idx,
                                });
                            }
                            if !empty {
                                response.on_hover_text("Launch · right-click to select / edit");
                            } else {
                                response.on_hover_text("Double-click to create MIDI clip");
                            }
                        }

                        ui.label(RichText::new(&scene_name).small());
                        ui.end_row();
                    }
                });
        });

    ui.add_space(8.0);
    ui.collapsing("Arrangement capture", |ui| {
        ui.label(
            RichText::new(
                "Enable Arr on the transport to append Session launches to the timeline. Switch to Arrangement view for the ruler.",
            )
            .small()
            .weak(),
        );
        ui.checkbox(&mut project.record_to_arrangement, "Record launches to Arrangement");
        ui.label(
            RichText::new(format!(
                "{} timeline regions · {} markers",
                project.arrangement.regions.len(),
                project.arrangement_markers.len()
            ))
            .small(),
        );
        for m in &project.arrangement_markers {
            ui.label(RichText::new(format!("- {m}")).small());
        }
    });

    track_action.or(action)
}
