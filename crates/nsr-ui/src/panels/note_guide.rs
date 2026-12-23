//! Inline “what to play” guide — lives under Session / Arrangement, not a separate tab.

use egui::{RichText, Ui};
use nsr_core::Project;

use super::piano_overlay::clip_step_at;
use crate::theme::{BRAND_PURPLE_EGUI, NEON_CYAN, NEON_SUNSET};

fn note_label(note: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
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

/// Notes shown at once; longer clips scroll along with the playhead.
const WINDOW: usize = 16;

/// Draw the note-to-play strip above the neon piano. `play_beat` is the position
/// inside the clip while it sounds.
pub fn draw_note_guide(
    ui: &mut Ui,
    project: &Project,
    selected_track: usize,
    selected_clip: Option<(usize, usize)>,
    play_beat: Option<f32>,
) {
    let Some((t, s, notes, len, track_name, scene_name)) =
        guide_clip(project, selected_track, selected_clip)
    else {
        ui.label(
            RichText::new("Select or play a clip to see which notes to play.")
                .small()
                .weak(),
        );
        return;
    };
    let playhead = play_beat.and_then(|b| clip_step_at(b as f64, len, notes.len()));
    let clip = &project.tracks[t].clips[s];
    // Only steps with notes, from the one sounding now.
    let starts: Vec<usize> = (0..notes.len())
        .filter(|&i| !clip.hits_at(i).is_empty())
        .collect();
    let now = playhead.and_then(|p| starts.iter().rposition(|&i| i <= p));

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{track_name} · {scene_name}"))
                .small()
                .color(NEON_CYAN),
        );
        ui.separator();
        let from = now.unwrap_or(0);
        for k in 0..WINDOW.min(starts.len()) {
            let i = (from + k) % starts.len();
            let label = clip
                .hits_at(starts[i])
                .into_iter()
                .map(note_label)
                .collect::<Vec<_>>()
                .join("+");
            let text = if now == Some(i) {
                RichText::new(label).strong().color(NEON_SUNSET)
            } else {
                RichText::new(label).color(BRAND_PURPLE_EGUI)
            };
            if ui.available_width() < 60.0 {
                break;
            }
            ui.label(text);
        }
    });
}
