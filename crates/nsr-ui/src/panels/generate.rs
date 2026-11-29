//! Generate view — synthwave progression / clip helpers.

use egui::{RichText, Ui};
use nsr_core::{InstrumentId, Project};

use crate::theme::{BRAND_PURPLE_EGUI, NEON_CYAN, NEON_MAGENTA};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GeneratePreset {
    #[default]
    AmFCG,
    DmBbFC,
    EmCGD,
    NeonDrive,
}

impl GeneratePreset {
    fn label(self) -> &'static str {
        match self {
            Self::AmFCG => "Am → F → C → G",
            Self::DmBbFC => "Dm → Bb → F → C",
            Self::EmCGD => "Em → C → G → D",
            Self::NeonDrive => "Neon Drive (Fm–Db–Ab–Eb)",
        }
    }

    fn chords(self) -> [(&'static str, Vec<u8>); 4] {
        match self {
            Self::AmFCG => [
                ("Am", vec![45, 48, 52, 57, 52, 48, 45, 52]),
                ("F", vec![41, 45, 48, 53, 48, 45, 41, 48]),
                ("C", vec![48, 52, 55, 60, 55, 52, 48, 55]),
                ("G", vec![43, 47, 50, 55, 50, 47, 43, 50]),
            ],
            Self::DmBbFC => [
                ("Dm", vec![41, 45, 48, 53, 48, 45, 41, 48]),
                ("Bb", vec![46, 50, 53, 58, 53, 50, 46, 53]),
                ("F", vec![41, 45, 48, 53, 48, 45, 41, 48]),
                ("C", vec![48, 52, 55, 60, 55, 52, 48, 55]),
            ],
            Self::EmCGD => [
                ("Em", vec![40, 43, 47, 52, 47, 43, 40, 47]),
                ("C", vec![48, 52, 55, 60, 55, 52, 48, 55]),
                ("G", vec![43, 47, 50, 55, 50, 47, 43, 50]),
                ("D", vec![38, 42, 45, 50, 45, 42, 38, 45]),
            ],
            Self::NeonDrive => [
                ("Fm", vec![41, 44, 48, 53, 48, 44, 41, 48]),
                ("Db", vec![49, 53, 56, 61, 56, 53, 49, 56]),
                ("Ab", vec![44, 48, 51, 56, 51, 48, 44, 51]),
                ("Eb", vec![39, 43, 46, 51, 46, 43, 39, 46]),
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct GenerateAction {
    pub apply: bool,
}

pub fn draw_generate_view(
    ui: &mut Ui,
    project: &mut Project,
    track: usize,
    preset: &mut GeneratePreset,
) -> GenerateAction {
    let mut action = GenerateAction::default();

    ui.label(
        RichText::new("Generate")
            .heading()
            .color(NEON_CYAN),
    );
    ui.label(
        RichText::new("Drop a synthwave progression onto the selected track’s scenes.")
            .weak(),
    );
    ui.add_space(10.0);

    ui.label(RichText::new("Progression").strong().color(BRAND_PURPLE_EGUI));
    for p in [
        GeneratePreset::AmFCG,
        GeneratePreset::DmBbFC,
        GeneratePreset::EmCGD,
        GeneratePreset::NeonDrive,
    ] {
        ui.radio_value(preset, p, p.label());
    }

    ui.add_space(12.0);
    let track_name = project
        .tracks
        .get(track)
        .map(|t| t.name.as_str())
        .unwrap_or("?");
    ui.label(format!("Target track: {track_name} (#{})", track + 1));

    ui.add_space(8.0);
    if ui
        .add(
            egui::Button::new(RichText::new("✦ Generate onto track").color(NEON_MAGENTA))
                .min_size(egui::vec2(180.0, 32.0)),
        )
        .clicked()
    {
        action.apply = true;
    }

    ui.add_space(12.0);
    ui.label(
        RichText::new("Tip: switch to Teach to see the neon piano light up as you play.")
            .small()
            .weak(),
    );

    action
}

/// Write the chosen progression arps into `track` across up to 4 scenes.
pub fn apply_generate(
    project: &mut Project,
    track: usize,
    preset: GeneratePreset,
) -> Result<String, String> {
    if track >= project.tracks.len() {
        return Err("invalid track".into());
    }
    while project.scenes.len() < 4 {
        let i = project.scenes.len();
        project
            .scenes
            .push(nsr_core::Scene::new(format!("Scene {}", i + 1), i));
        for t in &mut project.tracks {
            t.clips.push(nsr_core::Clip::empty(format!("Slot {}", t.clips.len() + 1)));
        }
    }

    let instrument = project.tracks[track]
        .instrument
        .or_else(|| project.instruments.first().map(|i| i.id))
        .unwrap_or_else(InstrumentId::new);

    let chords = preset.chords();
    let colors: [[u8; 3]; 4] = [
        [0xb9, 0x67, 0xff],
        [0x00, 0xf0, 0xff],
        [0xff, 0x2b, 0xd6],
        [0xff, 0x8a, 0x5c],
    ];

    for (i, (name, notes)) in chords.iter().enumerate() {
        if let Some(scene) = project.scenes.get_mut(i) {
            scene.name = format!("{name} — Gen");
        }
        if let Some(clip) = project.tracks[track].clips.get_mut(i) {
            *clip = nsr_core::Clip::midi(
                format!("{name} Arp"),
                instrument,
                notes.clone(),
                colors[i],
            );
            clip.length_beats = 8.0;
        }
    }

    Ok(format!(
        "Generated {} on track {}",
        preset.label(),
        track + 1
    ))
}
