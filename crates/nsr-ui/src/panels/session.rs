use egui::{Color32, RichText, Sense, Ui, Vec2};
use nsr_core::{ClipKind, Project};

use super::icons::{paint_icon, IconKind};
use crate::theme::{rgb, BRAND_PURPLE_EGUI};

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
}

/// Session grid: scenes (rows) × tracks (columns) with launchable clips.
pub fn draw_session_view(ui: &mut Ui, project: &mut Project) -> Option<SessionAction> {
    let mut action: Option<SessionAction> = None;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Session View")
                .strong()
                .color(BRAND_PURPLE_EGUI),
        );
        ui.label(
            RichText::new("Click launch · Right-click edit · Empty: double-click create")
                .small()
                .weak(),
        );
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
                        if ui
                            .add(
                                egui::Button::new(RichText::new(&track.name).strong())
                                    .fill(Color32::from_rgb(0x22, 0x18, 0x30))
                                    .min_size(Vec2::new(110.0, 28.0)),
                            )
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

                        {
                            let (rect, resp) = ui.allocate_exact_size(
                                Vec2::new(28.0, 48.0),
                                Sense::click(),
                            );
                            ui.painter().rect_filled(
                                rect,
                                4.0,
                                Color32::from_rgb(0x2a, 0x1c, 0x38),
                            );
                            paint_icon(
                                ui.painter(),
                                rect.shrink2(Vec2::new(6.0, 14.0)),
                                IconKind::Play,
                                BRAND_PURPLE_EGUI,
                            );
                            if resp
                                .on_hover_text(format!("Launch scene: {scene_name}"))
                                .clicked()
                            {
                                let _ = project.launch_scene(scene_idx);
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

                            let fill = if empty {
                                Color32::from_rgb(0x1a, 0x14, 0x22)
                            } else if playing {
                                BRAND_PURPLE_EGUI
                            } else {
                                rgb(color).linear_multiply(0.75)
                            };

                            let label = if empty {
                                RichText::new("·").color(Color32::DARK_GRAY)
                            } else {
                                RichText::new(&name).color(Color32::WHITE)
                            };

                            let response = ui.add_sized(
                                Vec2::new(110.0, 48.0),
                                egui::Button::new(label).fill(fill).sense(Sense::click()),
                            );

                            if response.clicked() && !empty {
                                let _ = project.launch_clip(track_idx, scene_idx);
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
                                response.on_hover_text("Launch · right-click to edit MIDI");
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
    ui.collapsing("Arrangement (stub)", |ui| {
        ui.label("Timeline markers — full arrangement editor coming later.");
        for m in &project.arrangement_markers {
            ui.label(format!("- {m}"));
        }
    });

    action
}
