use egui::{RichText, Ui};
use nsr_core::{ClipKind, Project};

use crate::theme::BRAND_PURPLE_EGUI;

/// MIDI step editor for the selected session clip.
/// Returns true if notes changed (caller may want to re-launch audio).
pub fn draw_midi_editor(
    ui: &mut Ui,
    project: &mut Project,
    track: usize,
    scene: usize,
) -> bool {
    let mut dirty = false;

    ui.label(
        RichText::new("MIDI Clip")
            .strong()
            .color(BRAND_PURPLE_EGUI),
    );

    if track >= project.tracks.len() || scene >= project.scenes.len() {
        ui.label(RichText::new("Select a clip in Session View.").weak());
        return false;
    }

    let track_name = project.tracks[track].name.clone();
    let scene_name = project.scenes[scene].name.clone();
    ui.label(
        RichText::new(format!("{track_name} · {scene_name}"))
            .small()
            .weak(),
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

    // Edit name / length without holding long borrows across UI
    {
        let clip = &mut project.tracks[track].clips[scene];
        ui.horizontal(|ui| {
            ui.label("Name");
            if ui.text_edit_singleline(&mut clip.name).changed() {
                dirty = true;
            }
        });
        ui.horizontal(|ui| {
            ui.label("Length (beats)");
            if ui
                .add(egui::DragValue::new(&mut clip.length_beats).speed(0.25).range(0.25..=64.0))
                .changed()
            {
                dirty = true;
            }
        });
    }

    ui.add_space(6.0);
    ui.label(RichText::new("Steps (0 = rest)").small().strong());
    ui.label(
        RichText::new("Each step is one equal slice of the clip length.")
            .small()
            .weak(),
    );

    let note_count = project.tracks[track].clips[scene].notes.len();
    let mut remove_idx: Option<usize> = None;
    let mut add_note: Option<u8> = None;

    egui::ScrollArea::vertical()
        .max_height(220.0)
        .show(ui, |ui| {
            for i in 0..note_count {
                ui.horizontal(|ui| {
                    ui.label(format!("{i:02}"));
                    let note = &mut project.tracks[track].clips[scene].notes[i];
                    let mut n = *note as i32;
                    if ui
                        .add(egui::DragValue::new(&mut n).speed(0.4).range(0..=127))
                        .changed()
                    {
                        *note = n.clamp(0, 127) as u8;
                        dirty = true;
                    }
                    // Quick picks — keys + GM drums
                    if ui.small_button("C3").clicked() {
                        *note = 60;
                        dirty = true;
                    }
                    if ui.small_button("Kick").clicked() {
                        *note = 36;
                        dirty = true;
                    }
                    if ui.small_button("Snare").clicked() {
                        *note = 38;
                        dirty = true;
                    }
                    if ui.small_button("Hat").clicked() {
                        *note = 42;
                        dirty = true;
                    }
                    if ui.small_button("Rest").clicked() {
                        *note = 0;
                        dirty = true;
                    }
                    if ui.small_button("×").clicked() {
                        remove_idx = Some(i);
                    }
                    let label = if *note == 0 {
                        "rest".into()
                    } else {
                        midi_note_name(*note)
                    };
                    ui.label(RichText::new(label).small().weak());
                });
            }
        });

    ui.horizontal(|ui| {
        if ui.button("+ Step").clicked() {
            add_note = Some(60);
        }
        if ui.button("+ Rest").clicked() {
            add_note = Some(0);
        }
        if ui.button("Clear").clicked() {
            project.tracks[track].clips[scene].clear_notes();
            dirty = true;
        }
        if ui.button("Init 4-step").clicked() {
            project.tracks[track].clips[scene].set_notes(vec![60, 0, 64, 0]);
            dirty = true;
        }
    });

    // Simple piano row for adding/setting last focused — add C major notes
    ui.add_space(4.0);
    ui.label(RichText::new("Add note").small().strong());
    ui.horizontal_wrapped(|ui| {
        for (label, n) in [
            ("C3", 60u8),
            ("D3", 62),
            ("E3", 64),
            ("F3", 65),
            ("G3", 67),
            ("A3", 69),
            ("B3", 71),
            ("C4", 72),
        ] {
            if ui.small_button(label).clicked() {
                add_note = Some(n);
            }
        }
    });

    if let Some(i) = remove_idx {
        project.tracks[track].clips[scene].remove_step(i);
        dirty = true;
    }
    if let Some(n) = add_note {
        project.tracks[track].clips[scene].push_step(n);
        dirty = true;
    }

    dirty
}

fn midi_note_name(note: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let name = NAMES[(note % 12) as usize];
    let octave = (note as i32 / 12) - 1;
    format!("{name}{octave}")
}
