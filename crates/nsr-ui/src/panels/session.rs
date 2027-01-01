use egui::{Color32, RichText, Sense, Stroke, Ui, Vec2};
use nsr_core::{Clip, ClipKind, Project};

use super::icons::{paint_icon, IconKind};
use crate::theme::{dimmed, rgb, BRAND_PURPLE_EGUI, NEON_CYAN, NEON_MAGENTA};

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
    /// Shift this track's playback octave by -1 or 1.
    Octave { track: usize, delta: i8 },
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
    project: &Project,
    selected_clip: Option<(usize, usize)>,
    selected_track: usize,
) -> Option<SessionAction> {
    let mut action: Option<SessionAction> = None;
    let tracks = project.tracks.len();
    let gap = 4.0;
    // Columns share the window; when they would get too thin the grid scrolls.
    let scene_w = if ui.available_width() < 620.0 { 92.0 } else { 132.0 };
    let room = ui.available_width() - scene_w - 14.0;
    let col_w = (room / tracks.max(1) as f32 - gap).clamp(76.0, 170.0);
    let row_h = 30.0;
    let head_h = 48.0;

    egui::ScrollArea::both()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(gap);
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(scene_w, head_h),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_width(scene_w);
                        ui.menu_button("Tracks", |ui| {
                            for (label, a) in [
                                ("Add track", SessionAction::AddTrack),
                                ("Add return track", SessionAction::AddReturn),
                                ("Remove selected track", SessionAction::RemoveTrack),
                            ] {
                                if ui.button(label).clicked() {
                                    action = Some(a);
                                    ui.close_menu();
                                }
                            }
                        });
                    },
                );
                for (t, track) in project.tracks.iter().enumerate() {
                    let focused = selected_track == t;
                    let text = RichText::new(&track.name)
                        .strong()
                        .color(if focused { NEON_CYAN } else { Color32::WHITE });
                    let fill = if focused {
                        Color32::from_rgb(0x2e, 0x22, 0x48)
                    } else {
                        Color32::from_rgb(0x22, 0x18, 0x30)
                    };
                    ui.allocate_ui_with_layout(
                        Vec2::new(col_w, head_h),
                        egui::Layout::top_down(egui::Align::Center),
                        |ui| {
                            ui.set_min_width(col_w);
                            let head = egui::Button::new(text).fill(fill).truncate();
                            if ui
                                .add_sized(Vec2::new(col_w, row_h), head)
                                .on_hover_text(&track.name)
                                .clicked()
                            {
                                action = Some(SessionAction::SelectTrack { track: t });
                            }
                            ui.horizontal(|ui| {
                                if ui.small_button("-").on_hover_text("Down one octave").clicked() {
                                    action = Some(SessionAction::Octave { track: t, delta: -1 });
                                }
                                let oct = track.octave.clamp(-3, 3);
                                let label = if oct > 0 {
                                    format!("+{oct}")
                                } else {
                                    oct.to_string()
                                };
                                ui.label(RichText::new(label).small().monospace())
                                    .on_hover_text("Playback octave for this track");
                                if ui.small_button("+").on_hover_text("Up one octave").clicked() {
                                    action = Some(SessionAction::Octave { track: t, delta: 1 });
                                }
                            });
                        },
                    );
                }
            });

            for s in 0..project.scenes.len() {
                ui.horizontal(|ui| {
                    let playing = project
                        .tracks
                        .iter()
                        .any(|t| t.clips.get(s).is_some_and(|c| c.is_playing));
                    let selected = selected_clip.map(|(_, s)| s) == Some(s);
                    if scene_button(ui, &project.scenes[s].name, Vec2::new(scene_w, row_h), playing, selected)
                        .clicked()
                    {
                        action = Some(SessionAction::Launch(SessionLaunch::Scene { scene: s }));
                    }
                    for (t, track) in project.tracks.iter().enumerate() {
                        let Some(clip) = track.clips.get(s) else {
                            continue;
                        };
                        let picked = selected_clip == Some((t, s));
                        let resp = clip_cell(ui, clip, Vec2::new(col_w, row_h), picked);
                        let empty = clip.kind == ClipKind::Empty;
                        if empty && resp.double_clicked() {
                            action = Some(SessionAction::CreateAndSelect { track: t, scene: s });
                        } else if resp.secondary_clicked() || (empty && resp.clicked()) {
                            action = Some(SessionAction::Select { track: t, scene: s });
                        } else if resp.clicked() {
                            action = Some(SessionAction::Launch(SessionLaunch::Clip {
                                track: t,
                                scene: s,
                            }));
                        }
                        resp.on_hover_text(if empty {
                            "Double-click to create a clip".to_string()
                        } else {
                            format!("{}\nClick to play, right-click to edit", clip.name)
                        });
                    }
                });
            }
        });
    action
}

fn scene_button(ui: &mut Ui, name: &str, size: Vec2, playing: bool, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let bg = if playing || resp.hovered() {
        Color32::from_rgb(0x3a, 0x28, 0x50)
    } else {
        Color32::from_rgb(0x2a, 0x1c, 0x38)
    };
    let accent = if playing {
        NEON_MAGENTA
    } else if selected {
        NEON_CYAN
    } else {
        BRAND_PURPLE_EGUI
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 4.0, bg);
    if playing || selected {
        painter.rect_stroke(rect, 4.0, Stroke::new(1.0_f32, accent));
    }
    let icon = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 14.0, rect.center().y),
        Vec2::splat(14.0),
    );
    paint_icon(painter, icon, IconKind::Play, accent);
    painter
        .with_clip_rect(rect.shrink(3.0).intersect(ui.clip_rect()))
        .text(
            egui::pos2(rect.left() + 27.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            name,
            egui::FontId::proportional(12.0),
            Color32::from_rgb(0xe8, 0xe0, 0xf0),
        );
    resp.on_hover_text(format!("Play every clip in {name}"))
}

fn clip_cell(ui: &mut Ui, clip: &Clip, size: Vec2, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter();
    let empty = clip.kind == ClipKind::Empty;
    let fill = if empty {
        Color32::from_rgb(0x1a, 0x14, 0x22)
    } else {
        let strength = match (clip.is_playing, resp.hovered()) {
            (true, _) => 1.0,
            (_, true) => 0.85,
            _ => 0.68,
        };
        dimmed(rgb(clip.color), strength)
    };
    painter.rect_filled(rect, 4.0, fill);
    if !empty {
        painter.with_clip_rect(rect.shrink(3.0).intersect(ui.clip_rect())).text(
            egui::pos2(rect.left() + 7.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            &clip.name,
            egui::FontId::proportional(12.0),
            Color32::from_rgb(0x12, 0x08, 0x1a),
        );
    }
    if selected {
        painter.rect_stroke(rect, 4.0, Stroke::new(2.0_f32, NEON_CYAN));
    } else if clip.is_playing {
        painter.rect_stroke(rect, 4.0, Stroke::new(2.0_f32, Color32::WHITE));
    }
    resp
}
