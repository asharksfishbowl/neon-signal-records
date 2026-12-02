//! Inline “what to play” guide — lives under Session / Arrangement, not a separate tab.

use egui::{Color32, RichText, Ui};
use nsr_core::Project;

use super::piano_overlay::clip_step_at;
use crate::theme::{BRAND_PURPLE_EGUI, NEON_CYAN, NEON_MAGENTA, NEON_SUNSET};

fn note_label(note: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    if note == 0 {
        return "·".into();
    }
    let name = NAMES[(note % 12) as usize];
    let octave = (note as i32 / 12) - 1;
    format!("{name}{octave}")
}

/// Resolve which clip to teach from: playing clip on selected track, else selected clip.
pub fn guide_clip<'a>(
    project: &'a Project,
    selected_track: usize,
    selected_clip: Option<(usize, usize)>,
) -> Option<(usize, usize, &'a [u8], f32, &'a str, &'a str)> {
    if let Some(track) = project.tracks.get(selected_track) {
        if let Some((scene, clip)) = track
            .clips
            .iter()
            .enumerate()
            .find(|(_, c)| c.is_playing && !c.notes.is_empty())
        {
            let scene_name = project
                .scenes
                .get(scene)
                .map(|s| s.name.as_str())
                .unwrap_or("Scene");
            return Some((
                selected_track,
                scene,
                clip.notes.as_slice(),
                clip.length_beats,
                track.name.as_str(),
                scene_name,
            ));
        }
    }

    let (t, s) = selected_clip?;
    let track = project.tracks.get(t)?;
    let clip = track.clips.get(s)?;
    if clip.notes.is_empty() {
        return None;
    }
    let scene_name = project
        .scenes
        .get(s)
        .map(|sc| sc.name.as_str())
        .unwrap_or("Scene");
    Some((
        t,
        s,
        clip.notes.as_slice(),
        clip.length_beats,
        track.name.as_str(),
        scene_name,
    ))
}

/// Soft-glow every unique pitch in the pattern; brighten the playhead step.
pub fn apply_guide_glow(glow: &mut [f32; 128], notes: &[u8], playhead: Option<usize>) {
    for &n in notes {
        if n == 0 {
            continue;
        }
        if let Some(g) = glow.get_mut(n as usize) {
            *g = (*g).max(0.28);
        }
    }
    if let Some(step) = playhead {
        if let Some(&n) = notes.get(step) {
            if n != 0 {
                if let Some(g) = glow.get_mut(n as usize) {
                    *g = 1.0;
                }
            }
        }
    }
}

/// Draw the note-to-play strip above the neon piano.
pub fn draw_note_guide(
    ui: &mut Ui,
    project: &Project,
    selected_track: usize,
    selected_clip: Option<(usize, usize)>,
    beat: f64,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("PLAY").strong().color(NEON_MAGENTA));
        ui.label(
            RichText::new("notes from your clip — lit keys = what to hit")
                .small()
                .weak(),
        );
    });

    let Some((t, s, notes, len, track_name, scene_name)) =
        guide_clip(project, selected_track, selected_clip)
    else {
        ui.label(
            RichText::new("Select or launch a clip to see which notes to play.")
                .small()
                .weak(),
        );
        return;
    };

    let playing = project
        .tracks
        .get(t)
        .and_then(|tr| tr.clips.get(s))
        .map(|c| c.is_playing)
        .unwrap_or(false);
    let playhead = if playing {
        clip_step_at(beat, len, notes.len())
    } else {
        None
    };

    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(format!("{track_name} · {scene_name}"))
                .small()
                .color(NEON_CYAN),
        );
        ui.separator();
        for (i, &n) in notes.iter().enumerate() {
            let is_now = playhead == Some(i);
            let label = note_label(n);
            let text = if is_now {
                RichText::new(format!("[{label}]"))
                    .strong()
                    .color(NEON_SUNSET)
            } else if n == 0 {
                RichText::new(label).weak()
            } else {
                RichText::new(label).color(BRAND_PURPLE_EGUI)
            };
            ui.label(text);
            if i + 1 < notes.len() {
                ui.label(RichText::new("–").weak());
            }
        }
    });

    let mut unique: Vec<u8> = notes.iter().copied().filter(|&n| n != 0).collect();
    unique.sort_unstable();
    unique.dedup();
    if !unique.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Keys:").small().weak());
            for n in unique {
                ui.colored_label(
                    Color32::from_rgb(0x7a, 0xe0, 0xff),
                    RichText::new(note_label(n)).small().strong(),
                );
            }
            if playhead.is_none() {
                ui.label(
                    RichText::new("· launch clip to follow step-by-step")
                        .small()
                        .weak(),
                );
            }
        });
    }
}
