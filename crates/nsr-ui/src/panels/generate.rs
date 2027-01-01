//! Generate view — key-based progressions, presets, and random arps.

use egui::{RichText, Ui};
use nsr_core::{InstrumentId, Project};

use super::generate_styles::{GenerateStyle, GrooveFamily};
use super::icons::{icon_button, icon_only_button, IconKind};
use crate::theme::{BRAND_PURPLE_EGUI, NEON_CYAN, NEON_MAGENTA};

const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GenerateMode {
    #[default]
    Preset,
    Random,
}

/// What this track should play in the arrangement (shared with WASM / mobile).
pub use nsr_generate::TrackRole;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GeneratePreset {
    #[default]
    AmFCG,
    DmBbFC,
    EmCGD,
    NeonDrive,
    PopIVviIV,
    JazzTurnaround,
}

impl GeneratePreset {
    fn label(self) -> &'static str {
        match self {
            Self::AmFCG => "Am - F - C - G",
            Self::DmBbFC => "Dm - Bb - F - C",
            Self::EmCGD => "Em - C - G - D",
            Self::NeonDrive => "Neon Drive (Fm–Db–Ab–Eb)",
            Self::PopIVviIV => "Pop I–V–vi–IV",
            Self::JazzTurnaround => "Jazz ii–V–I–VI",
        }
    }

    /// Absolute MIDI roots for chord degrees (ignores key — classic presets).
    fn absolute_chords(self) -> Vec<(String, ChordSpec)> {
        match self {
            Self::AmFCG => vec![
                ("Am".into(), ChordSpec::triad(45, false)),
                ("F".into(), ChordSpec::triad(41, true)),
                ("C".into(), ChordSpec::triad(48, true)),
                ("G".into(), ChordSpec::triad(43, true)),
            ],
            Self::DmBbFC => vec![
                ("Dm".into(), ChordSpec::triad(41, false)),
                ("Bb".into(), ChordSpec::triad(46, true)),
                ("F".into(), ChordSpec::triad(41, true)),
                ("C".into(), ChordSpec::triad(48, true)),
            ],
            Self::EmCGD => vec![
                ("Em".into(), ChordSpec::triad(40, false)),
                ("C".into(), ChordSpec::triad(48, true)),
                ("G".into(), ChordSpec::triad(43, true)),
                ("D".into(), ChordSpec::triad(38, true)),
            ],
            Self::NeonDrive => vec![
                ("Fm".into(), ChordSpec::triad(41, false)),
                ("Db".into(), ChordSpec::triad(49, true)),
                ("Ab".into(), ChordSpec::triad(44, true)),
                ("Eb".into(), ChordSpec::triad(39, true)),
            ],
            Self::PopIVviIV => vec![
                ("I".into(), ChordSpec::degree(0, Quality::Maj)),
                ("V".into(), ChordSpec::degree(4, Quality::Maj)),
                ("vi".into(), ChordSpec::degree(5, Quality::Min)),
                ("IV".into(), ChordSpec::degree(3, Quality::Maj)),
            ],
            Self::JazzTurnaround => vec![
                ("ii".into(), ChordSpec::degree(1, Quality::Min7)),
                ("V".into(), ChordSpec::degree(4, Quality::Dom7)),
                ("I".into(), ChordSpec::degree(0, Quality::Maj7)),
                ("VI".into(), ChordSpec::degree(5, Quality::Dom7)),
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScaleKind {
    #[default]
    Minor,
    Major,
    Dorian,
    Mixolydian,
    Phrygian,
    Lydian,
    HarmonicMinor,
    MelodicMinor,
    Locrian,
    PhrygianDominant,
    Blues,
    MinorPentatonic,
    MajorPentatonic,
}

const ALL_SCALES: [ScaleKind; 13] = [
    ScaleKind::Minor,
    ScaleKind::Major,
    ScaleKind::Dorian,
    ScaleKind::Mixolydian,
    ScaleKind::Phrygian,
    ScaleKind::Lydian,
    ScaleKind::HarmonicMinor,
    ScaleKind::MelodicMinor,
    ScaleKind::Locrian,
    ScaleKind::PhrygianDominant,
    ScaleKind::Blues,
    ScaleKind::MinorPentatonic,
    ScaleKind::MajorPentatonic,
];

impl ScaleKind {
    fn label(self) -> &'static str {
        match self {
            Self::Minor => "Natural minor",
            Self::Major => "Major",
            Self::Dorian => "Dorian",
            Self::Mixolydian => "Mixolydian",
            Self::Phrygian => "Phrygian",
            Self::Lydian => "Lydian",
            Self::HarmonicMinor => "Harmonic minor",
            Self::MelodicMinor => "Melodic minor",
            Self::Locrian => "Locrian",
            Self::PhrygianDominant => "Phrygian dominant",
            Self::Blues => "Blues",
            Self::MinorPentatonic => "Minor pentatonic",
            Self::MajorPentatonic => "Major pentatonic",
        }
    }

    /// Scale degrees in semitones from root.
    fn intervals(self) -> &'static [u8] {
        match self {
            Self::Major => &[0, 2, 4, 5, 7, 9, 11],
            Self::Minor => &[0, 2, 3, 5, 7, 8, 10],
            Self::Dorian => &[0, 2, 3, 5, 7, 9, 10],
            Self::Mixolydian => &[0, 2, 4, 5, 7, 9, 10],
            Self::Phrygian => &[0, 1, 3, 5, 7, 8, 10],
            Self::Lydian => &[0, 2, 4, 6, 7, 9, 11],
            Self::HarmonicMinor => &[0, 2, 3, 5, 7, 8, 11],
            Self::MelodicMinor => &[0, 2, 3, 5, 7, 9, 11],
            Self::Locrian => &[0, 1, 3, 5, 6, 8, 10],
            Self::PhrygianDominant => &[0, 1, 4, 5, 7, 8, 10],
            Self::Blues => &[0, 3, 5, 6, 7, 10],
            Self::MinorPentatonic => &[0, 3, 5, 7, 10],
            Self::MajorPentatonic => &[0, 2, 4, 7, 9],
        }
    }

    #[allow(dead_code)]
    pub(crate) fn is_minor(self) -> bool {
        matches!(
            self,
            Self::Minor
                | Self::Dorian
                | Self::Phrygian
                | Self::HarmonicMinor
                | Self::MelodicMinor
                | Self::Locrian
                | Self::PhrygianDominant
                | Self::Blues
                | Self::MinorPentatonic
        )
    }

    fn diatonic_qualities(self) -> [Quality; 7] {
        match self {
            Self::Major | Self::Lydian | Self::MajorPentatonic => [
                Quality::Maj,
                Quality::Min,
                Quality::Min,
                Quality::Maj,
                Quality::Maj,
                Quality::Min,
                Quality::Dim,
            ],
            Self::Mixolydian => [
                Quality::Maj,
                Quality::Min,
                Quality::Dim,
                Quality::Maj,
                Quality::Min,
                Quality::Min,
                Quality::Maj,
            ],
            Self::Locrian => [
                Quality::Dim,
                Quality::Maj,
                Quality::Min,
                Quality::Min,
                Quality::Dim,
                Quality::Maj,
                Quality::Min,
            ],
            Self::PhrygianDominant => [
                Quality::Maj,
                Quality::Maj,
                Quality::Dim,
                Quality::Min,
                Quality::Dim,
                Quality::Maj,
                Quality::Min,
            ],
            Self::MelodicMinor => [
                Quality::Min,
                Quality::Min,
                Quality::Maj,
                Quality::Maj,
                Quality::Maj,
                Quality::Dim,
                Quality::Dim,
            ],
            Self::Minor
            | Self::Dorian
            | Self::Phrygian
            | Self::HarmonicMinor
            | Self::Blues
            | Self::MinorPentatonic => [
                Quality::Min,
                Quality::Dim,
                Quality::Maj,
                Quality::Min,
                Quality::Min,
                Quality::Maj,
                Quality::Maj,
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ArpPattern {
    #[default]
    Up,
    Down,
    UpDown,
    DownUp,
    Alberti,
    Broken,
    AsPlayed,
    Converge,
    Diverge,
    OctaveLeap,
    RandomWalk,
    Pendulum,
    Skip,
    Thumb,
    Cascade,
    Tremolo,
    PowerFifth,
    Bounce,
    InsideOut,
    Chaos,
    Mix,
}

impl ArpPattern {
    fn label(self) -> &'static str {
        match self {
            Self::Up => "Arp up",
            Self::Down => "Arp down",
            Self::UpDown => "Arp up-down",
            Self::DownUp => "Arp down-up",
            Self::Alberti => "Alberti",
            Self::Broken => "Broken chord",
            Self::AsPlayed => "As played",
            Self::Converge => "Converge",
            Self::Diverge => "Diverge",
            Self::OctaveLeap => "Octave leap",
            Self::RandomWalk => "Random walk",
            Self::Pendulum => "Pendulum",
            Self::Skip => "Skip tones",
            Self::Thumb => "Thumb bass",
            Self::Cascade => "Cascade",
            Self::Tremolo => "Tremolo",
            Self::PowerFifth => "Power fifths",
            Self::Bounce => "Bounce",
            Self::InsideOut => "Inside-out",
            Self::Chaos => "Chaos",
            Self::Mix => "Mix (per chord)",
        }
    }

    fn all() -> [Self; 21] {
        [
            Self::Up,
            Self::Down,
            Self::UpDown,
            Self::DownUp,
            Self::Alberti,
            Self::Broken,
            Self::AsPlayed,
            Self::Converge,
            Self::Diverge,
            Self::OctaveLeap,
            Self::RandomWalk,
            Self::Pendulum,
            Self::Skip,
            Self::Thumb,
            Self::Cascade,
            Self::Tremolo,
            Self::PowerFifth,
            Self::Bounce,
            Self::InsideOut,
            Self::Chaos,
            Self::Mix,
        ]
    }

    /// Patterns Mix can pick per chord (excludes Mix itself).
    fn mix_pool() -> [Self; 19] {
        [
            Self::Up,
            Self::Down,
            Self::UpDown,
            Self::DownUp,
            Self::Alberti,
            Self::Broken,
            Self::AsPlayed,
            Self::Converge,
            Self::Diverge,
            Self::OctaveLeap,
            Self::RandomWalk,
            Self::Pendulum,
            Self::Skip,
            Self::Thumb,
            Self::Cascade,
            Self::Tremolo,
            Self::PowerFifth,
            Self::Bounce,
            Self::InsideOut,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RhythmFeel {
    #[default]
    Straight,
    Syncopated,
    Sparse,
    Dense,
    Swing,
    Shuffle,
    Gallop,
    Offbeat,
    HalfTime,
    DoubleTime,
    Pulse,
    Clave,
    March,
    Triplet,
}

impl RhythmFeel {
    fn label(self) -> &'static str {
        match self {
            Self::Straight => "Straight",
            Self::Syncopated => "Syncopated",
            Self::Sparse => "Sparse",
            Self::Dense => "Dense",
            Self::Swing => "Swing",
            Self::Shuffle => "Shuffle",
            Self::Gallop => "Gallop",
            Self::Offbeat => "Offbeat",
            Self::HalfTime => "Half-time",
            Self::DoubleTime => "Double-time",
            Self::Pulse => "Pulse",
            Self::Clave => "Clave",
            Self::March => "March",
            Self::Triplet => "Triplet",
        }
    }

    fn all() -> [Self; 14] {
        [
            Self::Straight,
            Self::Syncopated,
            Self::Sparse,
            Self::Dense,
            Self::Swing,
            Self::Shuffle,
            Self::Gallop,
            Self::Offbeat,
            Self::HalfTime,
            Self::DoubleTime,
            Self::Pulse,
            Self::Clave,
            Self::March,
            Self::Triplet,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Quality {
    Maj,
    Min,
    Dim,
    Maj7,
    Min7,
    Dom7,
}

impl Quality {
    fn label_suffix(self) -> &'static str {
        match self {
            Self::Maj => "",
            Self::Min => "m",
            Self::Dim => "dim",
            Self::Maj7 => "maj7",
            Self::Min7 => "m7",
            Self::Dom7 => "7",
        }
    }

    fn intervals(self) -> &'static [u8] {
        match self {
            Self::Maj => &[0, 4, 7],
            Self::Min => &[0, 3, 7],
            Self::Dim => &[0, 3, 6],
            Self::Maj7 => &[0, 4, 7, 11],
            Self::Min7 => &[0, 3, 7, 10],
            Self::Dom7 => &[0, 4, 7, 10],
        }
    }
}

#[derive(Debug, Clone)]
struct ChordSpec {
    /// Absolute MIDI root if set; otherwise use `degree` + key.
    abs_root: Option<u8>,
    degree: u8,
    quality: Quality,
}

impl ChordSpec {
    fn triad(abs_root: u8, major: bool) -> Self {
        Self {
            abs_root: Some(abs_root),
            degree: 0,
            quality: if major { Quality::Maj } else { Quality::Min },
        }
    }

    fn degree(degree: u8, quality: Quality) -> Self {
        Self {
            abs_root: None,
            degree,
            quality,
        }
    }

    fn resolve_root(&self, key_root: u8, scale: ScaleKind, octave_base: u8) -> u8 {
        if let Some(r) = self.abs_root {
            return r;
        }
        let iv = scale.intervals();
        let deg = (self.degree as usize) % iv.len().max(1);
        let midi = octave_base as i16 + key_root as i16 + iv[deg] as i16;
        midi.clamp(24, 96) as u8
    }
}

#[derive(Debug, Clone)]
pub struct GenerateState {
    pub mode: GenerateMode,
    pub preset: GeneratePreset,
    pub root: u8,
    pub scale: ScaleKind,
    pub chord_count: usize,
    pub steps_per_chord: usize,
    pub length_beats: f32,
    pub pattern: ArpPattern,
    pub rhythm: RhythmFeel,
    pub octave: u8,
    pub include_sevenths: bool,
    pub borrow_chords: bool,
    /// 0 = tame diatonic · 1 = wild (surprise chords, rests, octave jumps).
    pub wildness: f32,
    pub seed: u32,
    /// Role for the focused track (melody / harmony / bass / drums).
    pub role: TrackRole,
    /// Groove / arrangement style (world + era catalog).
    pub style: GenerateStyle,
    /// Filter text for the style dropdown.
    pub style_filter: String,
    /// Random song also picks a random style and key.
    pub song_surprise: bool,
}

impl Default for GenerateState {
    fn default() -> Self {
        Self {
            mode: GenerateMode::Random,
            preset: GeneratePreset::AmFCG,
            root: 9, // A
            scale: ScaleKind::Minor,
            chord_count: 8,
            steps_per_chord: GenerateStyle::default().default_steps(),
            length_beats: GenerateStyle::default().default_length_beats(),
            pattern: ArpPattern::Mix,
            rhythm: RhythmFeel::Syncopated,
            octave: 3,
            include_sevenths: false,
            borrow_chords: true,
            wildness: 0.28,
            seed: fresh_seed(),
            role: TrackRole::Melody,
            style: GenerateStyle::default(),
            style_filter: String::new(),
            song_surprise: true,
        }
    }
}

fn fresh_seed() -> u32 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u32)
        .unwrap_or(0xA507_516E);
    nanos.wrapping_mul(0x9E37_79B9) ^ 0xC0FF_EE42
}

#[derive(Debug, Clone, Copy, Default)]
pub struct GenerateAction {
    pub apply: bool,
    /// Generate every track with auto roles (band arrangement).
    pub apply_all: bool,
    /// Generate a whole song (sections + arrangement) across all tracks.
    pub apply_song: bool,
    pub reshuffle: bool,
    /// Restore the project snapshot from before the last generate.
    pub undo: bool,
}

#[allow(dead_code)] // panel form; UI uses draw_generate_window
pub fn draw_generate_view(
    ui: &mut Ui,
    project: &mut Project,
    track: usize,
    state: &mut GenerateState,
) -> GenerateAction {
    let mut action = GenerateAction::default();

    ui.label(RichText::new("Generate").heading().color(NEON_CYAN));
    ui.label(
        RichText::new(
            "Roles + styles — drums, melodies, harmonies, bass. Random arrangements per track.",
        )
        .weak(),
    );
    ui.add_space(8.0);

    draw_role_style_row(ui, state);

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Mode").strong().color(BRAND_PURPLE_EGUI));
        ui.selectable_value(&mut state.mode, GenerateMode::Random, "Random in key");
        ui.selectable_value(&mut state.mode, GenerateMode::Preset, "Classic presets");
    });

    ui.add_space(8.0);

    // Key / scale — always available (presets that use degrees also transpose)
    ui.label(RichText::new("Key").strong().color(NEON_MAGENTA));
    ui.horizontal_wrapped(|ui| {
        for (i, name) in NOTE_NAMES.iter().enumerate() {
            ui.selectable_value(&mut state.root, i as u8, *name);
        }
    });

    ui.horizontal_wrapped(|ui| {
        ui.label("Scale");
        for s in ALL_SCALES {
            ui.selectable_value(&mut state.scale, s, s.label());
        }
    });

    ui.add_space(6.0);
    match state.mode {
        GenerateMode::Preset => {
            ui.label(RichText::new("Preset").strong().color(BRAND_PURPLE_EGUI));
            for p in [
                GeneratePreset::AmFCG,
                GeneratePreset::DmBbFC,
                GeneratePreset::EmCGD,
                GeneratePreset::NeonDrive,
                GeneratePreset::PopIVviIV,
                GeneratePreset::JazzTurnaround,
            ] {
                ui.radio_value(&mut state.preset, p, p.label());
            }
            ui.label(
                RichText::new(
                    "Pop / Jazz presets follow the selected key. Classic named presets keep absolute roots.",
                )
                .small()
                .weak(),
            );
        }
        GenerateMode::Random => {
            ui.label(
                RichText::new("Random options")
                    .strong()
                    .color(BRAND_PURPLE_EGUI),
            );
            ui.horizontal(|ui| {
                ui.label("Chords");
                for n in 4..=8 {
                    ui.selectable_value(&mut state.chord_count, n, n.to_string());
                }
            });
            ui.checkbox(&mut state.include_sevenths, "Seventh chords");
            ui.checkbox(
                &mut state.borrow_chords,
                "Borrow / secondary color (off-diatonic spice)",
            );
            ui.horizontal(|ui| {
                ui.label("Wildness");
                ui.add(
                    egui::Slider::new(&mut state.wildness, 0.0..=1.0)
                        .show_value(true)
                        .fixed_decimals(2),
                );
            });
            ui.horizontal(|ui| {
                ui.label("Seed");
                ui.add(egui::DragValue::new(&mut state.seed).speed(1.0));
                if icon_button(ui, IconKind::Refresh, "Reshuffle", NEON_CYAN).clicked() {
                    state.seed = fresh_seed();
                    action.reshuffle = true;
                }
            });
        }
    }

    ui.add_space(8.0);
    ui.label(RichText::new("Voicing & rhythm").strong().color(NEON_CYAN));
    ui.horizontal_wrapped(|ui| {
        ui.label("Pattern");
        for p in ArpPattern::all() {
            ui.selectable_value(&mut state.pattern, p, p.label());
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Feel");
        for r in RhythmFeel::all() {
            ui.selectable_value(&mut state.rhythm, r, r.label());
        }
    });
    ui.horizontal(|ui| {
        ui.label("Steps / chord");
        ui.selectable_value(&mut state.steps_per_chord, 4, "4");
        ui.selectable_value(&mut state.steps_per_chord, 8, "8");
        ui.selectable_value(&mut state.steps_per_chord, 16, "16");
        ui.label("Octave");
        ui.add(egui::DragValue::new(&mut state.octave).range(1..=5));
        ui.label("Beats");
        ui.add(
            egui::DragValue::new(&mut state.length_beats)
                .speed(0.5)
                .range(1.0..=32.0),
        );
    });

    ui.add_space(10.0);
    let track_name = project
        .tracks
        .get(track)
        .map(|t| t.name.as_str())
        .unwrap_or("?");
    ui.label(format!(
        "Target: {track_name} (#{}) · {} {}",
        track + 1,
        NOTE_NAMES[state.root as usize % 12],
        state.scale.label()
    ));

    // Preview chord names
    let preview = build_progression(state);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Preview").small().weak());
        for (name, _) in &preview {
            ui.label(RichText::new(name).small().color(NEON_MAGENTA));
            ui.label(RichText::new("to").small().weak());
        }
    });

    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if icon_button(
            ui,
            IconKind::Generate,
            &format!("Generate {} on track", state.role.label()),
            NEON_MAGENTA,
        )
        .clicked()
        {
            if state.mode == GenerateMode::Random {
                state.seed = fresh_seed();
            }
            action.apply = true;
        }
        if icon_button(ui, IconKind::Generate, "Random band", NEON_CYAN)
            .on_hover_text("Build a 4–20 track ensemble with mixed roles and fill every track")
            .clicked()
        {
            state.seed = fresh_seed();
            action.apply_all = true;
        }
        random_song_button(ui, state, &mut action);
    });

    ui.add_space(8.0);
    ui.label(
        RichText::new(
            "Tip: Random band / song sizes the ensemble and sets faders under unity so the mix has headroom — or Generate one track.",
        )
        .small()
        .weak(),
    );

    action
}

fn random_song_button(ui: &mut Ui, state: &mut GenerateState, action: &mut GenerateAction) {
    if icon_button(ui, IconKind::Generate, "Random song", NEON_MAGENTA)
        .on_hover_text(
            "Write a whole song: intro, verses, choruses, bridge and outro as scenes, \
             laid out on the Arrangement with grooves, swing and dynamics. \
             Overwrites the first scenes and the arrangement.",
        )
        .clicked()
    {
        state.seed = fresh_seed();
        action.apply_song = true;
    }
    ui.checkbox(&mut state.song_surprise, "Surprise")
        .on_hover_text("Random song also picks a random style and key");
}

fn draw_role_style_row(ui: &mut Ui, state: &mut GenerateState) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Role").strong().color(NEON_MAGENTA));
        for r in TrackRole::all() {
            ui.selectable_value(&mut state.role, r, r.label());
        }
    });
    draw_style_dropdown(ui, state);
}

fn apply_style_timing_defaults(state: &mut GenerateState) {
    state.steps_per_chord = state.style.default_steps();
    state.length_beats = state.style.default_length_beats();
    state.rhythm = match state.style.rhythm_label() {
        "Swing" => RhythmFeel::Swing,
        "Shuffle" => RhythmFeel::Shuffle,
        "Straight" => RhythmFeel::Straight,
        "Sparse" => RhythmFeel::Sparse,
        "Dense" => RhythmFeel::Dense,
        "Gallop" => RhythmFeel::Gallop,
        "Offbeat" => RhythmFeel::Offbeat,
        "Clave" => RhythmFeel::Clave,
        "March" => RhythmFeel::March,
        "Triplet" => RhythmFeel::Triplet,
        "Pulse" => RhythmFeel::Pulse,
        "Half-time" => RhythmFeel::HalfTime,
        "Double-time" => RhythmFeel::DoubleTime,
        _ => RhythmFeel::Syncopated,
    };
    // Two-bar clave / afrobeat need at least two scenes so bar 1 ≠ bar 2.
    if matches!(
        state.style.family(),
        GrooveFamily::Clave32 | GrooveFamily::Clave23 | GrooveFamily::Afrobeat | GrooveFamily::Powwow
    ) {
        state.chord_count = state.chord_count.max(2);
    }
}

fn draw_style_dropdown(ui: &mut Ui, state: &mut GenerateState) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Style").strong().color(NEON_CYAN));
        let selected = format!(
            "{} · {} · {:.0} BPM · {}st / {:.0}b",
            state.style.region(),
            state.style.label(),
            state.style.bpm(),
            state.steps_per_chord,
            state.length_beats
        );
        let mut filter_clicked = false;
        let list = egui::ComboBox::from_id_salt("gen_world_style")
            .selected_text(selected)
            .width(320.0)
            .show_ui(ui, |ui| {
                ui.set_min_width(320.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Filter").small());
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut state.style_filter)
                            .desired_width(180.0)
                            .hint_text("samba, chopin, trap…"),
                    );
                    field.request_focus();
                    filter_clicked = field.clicked();
                });
                ui.separator();
                let filter = state.style_filter.to_lowercase();
                let regions = GenerateStyle::regions();
                let mut picked = None;
                for region in regions {
                    let styles: Vec<GenerateStyle> = GenerateStyle::all()
                        .filter(|s| s.region() == region)
                        .filter(|s| {
                            filter.is_empty()
                                || s.label().to_lowercase().contains(&filter)
                                || s.region().to_lowercase().contains(&filter)
                        })
                        .collect();
                    if styles.is_empty() {
                        continue;
                    }
                    ui.label(
                        RichText::new(region)
                            .small()
                            .strong()
                            .color(BRAND_PURPLE_EGUI),
                    );
                    for s in styles {
                        let row = format!(
                            "{}  ({:.0} BPM · {}st / {:.0}b)",
                            s.label(),
                            s.bpm(),
                            s.default_steps(),
                            s.default_length_beats()
                        );
                        if ui
                            .selectable_label(state.style == s, row)
                            .on_hover_text(format!(
                                "{} · {} · steps {} · {:.0} beats",
                                s.region(),
                                s.kit(),
                                s.default_steps(),
                                s.default_length_beats()
                            ))
                            .clicked()
                        {
                            picked = Some(s);
                        }
                    }
                    ui.add_space(4.0);
                }
                if let Some(s) = picked {
                    state.style = s;
                    apply_style_timing_defaults(state);
                }
            });
        // The list closes on any click; one in the filter field should not count.
        if filter_clicked {
            ui.memory_mut(|m| m.open_popup(list.response.id.with("popup")));
        }
    });
    ui.label(
        RichText::new(format!(
            "{} styles — selecting one sets BPM defaults for steps & clip length (editable below)",
            GenerateStyle::all().count()
        ))
        .small()
        .weak(),
    );
}

/// Floating collapsible Generate window (available from Session / Arrangement).
pub fn draw_generate_window(
    ctx: &egui::Context,
    open: &mut bool,
    project: &Project,
    track: usize,
    state: &mut GenerateState,
    can_undo: bool,
) -> GenerateAction {
    let mut action = GenerateAction::default();
    if !*open {
        return action;
    }

    let mut still_open = *open;
    egui::Window::new("Generate")
        .id(egui::Id::new("nsr_generate"))
        .open(&mut still_open)
        .collapsible(true)
        .resizable(true)
        .default_width(360.0)
        .default_pos([420.0, 80.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                super::icons::paint_icon(ui.painter(), r, IconKind::Generate, NEON_CYAN);
                ui.label(
                    RichText::new("Roles, styles, random arrangements")
                        .small()
                        .weak(),
                );
            });
            ui.add_space(6.0);

            draw_role_style_row(ui, state);

            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label("Key");
                for (i, name) in NOTE_NAMES.iter().enumerate() {
                    ui.selectable_value(&mut state.root, i as u8, *name);
                }
            });
            ui.horizontal(|ui| {
                ui.label("Scale");
                egui::ComboBox::from_id_salt("gen_scale")
                    .selected_text(state.scale.label())
                    .width(168.0)
                    .show_ui(ui, |ui| {
                        for s in ALL_SCALES {
                            ui.selectable_value(&mut state.scale, s, s.label());
                        }
                    });
            });
            ui.horizontal(|ui| {
                ui.selectable_value(&mut state.mode, GenerateMode::Random, "Random");
                ui.selectable_value(&mut state.mode, GenerateMode::Preset, "Preset");
                ui.label("Wild");
                ui.add(egui::Slider::new(&mut state.wildness, 0.0..=1.0).show_value(false));
                if icon_only_button(ui, IconKind::Refresh, NEON_CYAN, "New seed").clicked() {
                    state.seed = fresh_seed();
                    action.reshuffle = true;
                }
            });

            if state.mode == GenerateMode::Preset {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("Chord preset");
                    egui::ComboBox::from_id_salt("gen_chord_preset")
                        .selected_text(state.preset.label())
                        .width(220.0)
                        .show_ui(ui, |ui| {
                            for p in [
                                GeneratePreset::AmFCG,
                                GeneratePreset::DmBbFC,
                                GeneratePreset::EmCGD,
                                GeneratePreset::NeonDrive,
                                GeneratePreset::PopIVviIV,
                                GeneratePreset::JazzTurnaround,
                            ] {
                                ui.selectable_value(&mut state.preset, p, p.label());
                            }
                        });
                });
            }

            let track_name = project
                .tracks
                .get(track)
                .map(|t| t.name.as_str())
                .unwrap_or("?");
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!(
                    "Target: {track_name} <- {} · {} · {}",
                    state.role.label(),
                    NOTE_NAMES[state.root as usize % 12],
                    state.style.label()
                ))
                .small()
                .color(NEON_MAGENTA),
            );

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if icon_button(
                    ui,
                    IconKind::Generate,
                    &format!("Generate {}", state.role.label()),
                    NEON_MAGENTA,
                )
                .on_hover_text("Write this track to the song already here, and keep its instrument")
                .clicked()
                {
                    if state.mode == GenerateMode::Random {
                        state.seed = fresh_seed();
                    }
                    action.apply = true;
                }
                if icon_button(ui, IconKind::Generate, "Random band", NEON_CYAN)
                    .on_hover_text("Fill all tracks with role-matched parts")

                    .clicked()
                {
                    state.seed = fresh_seed();
                    action.apply_all = true;
                }
                random_song_button(ui, state, &mut action);
            });
            ui.horizontal(|ui| {
                let undo = ui
                    .add_enabled(
                        can_undo,
                        egui::Button::new(RichText::new("Undo generate").color(NEON_CYAN)),
                    )
                    .on_hover_text("Restore the project from before the last generate (one step)");
                if undo.clicked() {
                    action.undo = true;
                }
            });

            ui.collapsing("Voicing & rhythm", |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Pattern");
                    for p in ArpPattern::all() {
                        ui.selectable_value(&mut state.pattern, p, p.label());
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Feel");
                    for r in RhythmFeel::all() {
                        ui.selectable_value(&mut state.rhythm, r, r.label());
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Steps");
                    ui.selectable_value(&mut state.steps_per_chord, 4, "4");
                    ui.selectable_value(&mut state.steps_per_chord, 8, "8");
                    ui.selectable_value(&mut state.steps_per_chord, 16, "16");
                    ui.label("Beats");
                    ui.add(
                        egui::DragValue::new(&mut state.length_beats)
                            .speed(0.5)
                            .range(1.0..=32.0),
                    );
                });
            });
        });
    *open = still_open;
    action
}

/// Tiny LCG — no extra crate needed.
fn rng_next(state: &mut u32) -> u32 {
    *state = state.wrapping_mul(1664525).wrapping_add(1013904223);
    *state
}

fn rng_usize(state: &mut u32, max: usize) -> usize {
    if max == 0 {
        return 0;
    }
    (rng_next(state) as usize) % max
}

fn build_progression(state: &GenerateState) -> Vec<(String, ChordSpec)> {
    match state.mode {
        GenerateMode::Preset => {
            let mut chords = state.preset.absolute_chords();
            // Degree-based presets already key-relative; absolute ones stay put.
            // For Pop/Jazz, bump quality to 7ths if requested.
            if state.include_sevenths {
                for (_, c) in &mut chords {
                    if c.abs_root.is_none() {
                        c.quality = match c.quality {
                            Quality::Maj => Quality::Maj7,
                            Quality::Min => Quality::Min7,
                            Quality::Dim => Quality::Dim,
                            other => other,
                        };
                    }
                }
            }
            chords
        }
        GenerateMode::Random => random_progression(state),
    }
}

fn random_progression(state: &GenerateState) -> Vec<(String, ChordSpec)> {
    let mut seed = state.seed;
    let quals = state.scale.diatonic_qualities();
    let count = state.chord_count.clamp(2, 8);
    let wild = state.wildness.clamp(0.0, 1.0);

    // Wide pool — less “always i–VI–III–VII” looping.
    let mut pool: Vec<u8> = vec![0, 1, 2, 3, 4, 5, 6];
    if wild > 0.25 {
        pool.extend([2, 3, 5, 6, 1, 4, 5, 3]);
    }
    if state.borrow_chords || wild > 0.45 {
        pool.extend([1, 6, 2, 4, 5, 6]);
    }

    // A long progression visits five to seven roots instead of circling three.
    let roots = if count >= 7 { 5 + rng_usize(&mut seed, 3) } else { count.min(5) };

    let mut degrees: Vec<u8> = Vec::with_capacity(count);
    // Often start off-tonic when wild.
    let start = if rng_f32(&mut seed) < 0.35 + wild * 0.45 {
        pool[rng_usize(&mut seed, pool.len())]
    } else {
        0
    };
    degrees.push(start);

    while degrees.len() < count {
        let mut next = pool[rng_usize(&mut seed, pool.len())];
        // Stronger anti-repeat / anti-ping-pong at higher wildness.
        let last = *degrees.last().unwrap();
        if next == last || (degrees.len() >= 2 && Some(&next) == degrees.get(degrees.len() - 2))
        {
            next = pool[rng_usize(&mut seed, pool.len())];
        }
        // Occasional leap by thirds/fifths in degree space.
        if rng_f32(&mut seed) < wild * 0.55 {
            next = (last + [2, 3, 4, 5][rng_usize(&mut seed, 4)]) % 7;
        }
        let mut fresh: Vec<u8> = (0..7).filter(|d| !degrees.contains(d)).collect();
        let missing = roots.saturating_sub(7 - fresh.len());
        if degrees.contains(&next) && missing > 0 && missing + degrees.len() + 1 >= count.min(7) {
            next = fresh.swap_remove(rng_usize(&mut seed, fresh.len()));
        }
        degrees.push(next);
    }

    // Cadence only when tame — wild sets skip forced endings.
    if wild < 0.4 && count >= 2 && rng_usize(&mut seed, 4) == 0 {
        *degrees.last_mut().unwrap() = 0;
        if count >= 3 && rng_usize(&mut seed, 2) == 0 {
            degrees[count - 2] = 4;
        }
    }

    degrees
        .into_iter()
        .map(|d| {
            let mut q = quals[d as usize % 7];
            if state.include_sevenths || rng_f32(&mut seed) < wild * 0.35 {
                q = match q {
                    Quality::Maj => {
                        if d == 4 || rng_f32(&mut seed) < 0.35 {
                            Quality::Dom7
                        } else {
                            Quality::Maj7
                        }
                    }
                    Quality::Min => Quality::Min7,
                    other => other,
                };
            }
            // Borrowed / surprise color.
            if (state.borrow_chords || wild > 0.5) && rng_f32(&mut seed) < 0.18 + wild * 0.35 {
                q = match rng_usize(&mut seed, 4) {
                    0 => Quality::Dom7,
                    1 => Quality::Maj7,
                    2 => Quality::Min7,
                    _ => Quality::Dim,
                };
            }
            let iv = state.scale.intervals();
            let name = format!(
                "{}{}",
                NOTE_NAMES[((state.root as usize) + iv[d as usize % iv.len()] as usize) % 12],
                q.label_suffix(),
            );
            (name, ChordSpec::degree(d, q))
        })
        .collect()
}

fn rng_f32(state: &mut u32) -> f32 {
    (rng_next(state) as f32) / (u32::MAX as f32)
}

fn chord_tones(root: u8, quality: Quality, inversion: usize, seed: &mut u32, wild: f32) -> Vec<u8> {
    let mut tones: Vec<u8> = quality
        .intervals()
        .iter()
        .map(|i| root.saturating_add(*i).min(127))
        .collect();
    if tones.is_empty() {
        return tones;
    }
    let inv = inversion % tones.len();
    for _ in 0..inv {
        let mut first = tones.remove(0);
        first = first.saturating_add(12).min(108);
        tones.push(first);
    }
    // Octave spice — lift / drop random chord tones.
    if wild > 0.2 {
        for t in &mut tones {
            let r = rng_f32(seed);
            if r < wild * 0.35 {
                *t = t.saturating_add(12).min(108);
            } else if r < wild * 0.55 {
                *t = t.saturating_sub(12).max(24);
            }
        }
    }
    tones.sort_unstable();
    tones.dedup();
    tones
}

fn pick_pattern(pattern: ArpPattern, seed: &mut u32) -> ArpPattern {
    match pattern {
        ArpPattern::Mix => {
            let opts = ArpPattern::mix_pool();
            opts[rng_usize(seed, opts.len())]
        }
        other => other,
    }
}

fn render_arp(
    tones: &[u8],
    steps: usize,
    pattern: ArpPattern,
    rhythm: RhythmFeel,
    seed: &mut u32,
    wild: f32,
) -> Vec<u8> {
    if tones.is_empty() || steps == 0 {
        return vec![0; steps];
    }
    let mut seq = Vec::with_capacity(steps);
    let n = tones.len();
    let pattern = pick_pattern(pattern, seed);
    let mid = n / 2;
    let fifth_idx = tones
        .iter()
        .position(|&t| t.saturating_sub(tones[0]) % 12 == 7)
        .unwrap_or((n.saturating_sub(1)).min(2));

    let sequence: Vec<u8> = match pattern {
        ArpPattern::Up => (0..steps).map(|i| tones[i % n]).collect(),
        ArpPattern::Down => (0..steps).map(|i| tones[n - 1 - (i % n)]).collect(),
        ArpPattern::UpDown => {
            let mut updown: Vec<u8> = tones.to_vec();
            if n > 1 {
                updown.extend(tones.iter().rev().skip(1).take(n.saturating_sub(2)).copied());
            }
            (0..steps).map(|i| updown[i % updown.len()]).collect()
        }
        ArpPattern::DownUp => {
            let mut downup: Vec<u8> = tones.iter().rev().copied().collect();
            if n > 1 {
                downup.extend(tones.iter().skip(1).take(n.saturating_sub(2)).copied());
            }
            (0..steps).map(|i| downup[i % downup.len()]).collect()
        }
        ArpPattern::Alberti => {
            let low = tones[0];
            let mid_t = tones[1 % n];
            let high = tones[n - 1];
            let pat = [low, high, mid_t, high];
            (0..steps).map(|i| pat[i % 4]).collect()
        }
        ArpPattern::Broken => (0..steps)
            .map(|i| match i % 4 {
                0 => tones[0],
                1 => tones[1 % n],
                2 => tones[n - 1],
                _ => tones[1 % n],
            })
            .collect(),
        ArpPattern::AsPlayed => (0..steps).map(|i| tones[i % n]).collect(),
        ArpPattern::Converge => {
            let mut lo = 0usize;
            let mut hi = n - 1;
            let mut toggle = false;
            (0..steps)
                .map(|_| {
                    let idx = if !toggle { lo } else { hi };
                    if toggle {
                        if hi > lo {
                            hi -= 1;
                        }
                    } else if lo < hi {
                        lo += 1;
                    }
                    if lo >= hi {
                        lo = 0;
                        hi = n - 1;
                    }
                    toggle = !toggle;
                    tones[idx]
                })
                .collect()
        }
        ArpPattern::Diverge => (0..steps)
            .map(|i| {
                let span = (i / 2) % (n.saturating_sub(mid).max(1) + 1);
                let idx = if i % 2 == 0 {
                    mid.saturating_sub(span)
                } else {
                    (mid + span).min(n - 1)
                };
                tones[idx]
            })
            .collect(),
        ArpPattern::OctaveLeap => (0..steps)
            .map(|i| {
                let mut note = tones[i % n];
                if i % 2 == 1 {
                    note = note.saturating_add(12).min(108);
                }
                note
            })
            .collect(),
        ArpPattern::RandomWalk => {
            let mut idx = rng_usize(seed, n);
            (0..steps)
                .map(|_| {
                    let step = rng_usize(seed, 5);
                    idx = match step {
                        0 | 1 => idx.saturating_sub(1),
                        2 => idx,
                        _ => (idx + 1).min(n - 1),
                    };
                    let mut note = tones[idx];
                    if rng_f32(seed) < wild * 0.25 {
                        note = note.saturating_add(12).min(108);
                    }
                    note
                })
                .collect()
        }
        ArpPattern::Pendulum => {
            let mut cycle: Vec<usize> = (0..n).collect();
            if n > 1 {
                cycle.extend((1..n - 1).rev());
            }
            (0..steps).map(|i| tones[cycle[i % cycle.len()]]).collect()
        }
        ArpPattern::Skip => {
            let odds: Vec<usize> = (0..n).filter(|i| i % 2 == 1).collect();
            let evens: Vec<usize> = (0..n).filter(|i| i % 2 == 0).collect();
            let mut cycle = evens;
            cycle.extend(odds);
            if cycle.is_empty() {
                cycle.push(0);
            }
            (0..steps).map(|i| tones[cycle[i % cycle.len()]]).collect()
        }
        ArpPattern::Thumb => (0..steps)
            .map(|i| {
                if i % 4 == 0 {
                    tones[0]
                } else {
                    tones[1 + (i / 2) % (n.saturating_sub(1)).max(1)]
                }
            })
            .collect(),
        ArpPattern::Cascade => {
            let mut hold = 0usize;
            let mut idx = n - 1;
            (0..steps)
                .map(|_| {
                    let note = tones[idx];
                    if hold == 0 {
                        idx = idx.saturating_sub(1);
                        if idx == 0 && n > 1 {
                            idx = n - 1;
                        }
                        hold = if rng_f32(seed) < 0.35 { 1 } else { 0 };
                    } else {
                        hold -= 1;
                    }
                    note
                })
                .collect()
        }
        ArpPattern::Tremolo => {
            let a = tones[0];
            let b = tones[n - 1];
            (0..steps)
                .map(|i| if i % 2 == 0 { a } else { b })
                .collect()
        }
        ArpPattern::PowerFifth => {
            let root = tones[0];
            let fifth = tones[fifth_idx];
            (0..steps)
                .map(|i| if i % 2 == 0 { root } else { fifth })
                .collect()
        }
        ArpPattern::Bounce => {
            let pat = [tones[0], tones[n - 1], tones[0], tones[mid]];
            (0..steps).map(|i| pat[i % 4]).collect()
        }
        ArpPattern::InsideOut => {
            let mut lo = mid;
            let mut hi = mid;
            let mut toggle = false;
            (0..steps)
                .map(|_| {
                    let idx = if !toggle { lo } else { hi };
                    if toggle {
                        hi = (hi + 1).min(n - 1);
                    } else {
                        lo = lo.saturating_sub(1);
                    }
                    if lo == 0 && hi == n - 1 {
                        lo = mid;
                        hi = mid;
                    }
                    toggle = !toggle;
                    tones[idx]
                })
                .collect()
        }
        ArpPattern::Chaos | ArpPattern::Mix => (0..steps)
            .map(|_| {
                if rng_f32(seed) < 0.12 + wild * 0.28 {
                    0
                } else {
                    let mut note = tones[rng_usize(seed, n)];
                    if rng_f32(seed) < wild * 0.4 {
                        note = if rng_usize(seed, 2) == 0 {
                            note.saturating_add(12).min(108)
                        } else {
                            note.saturating_sub(12).max(24)
                        };
                    }
                    note
                }
            })
            .collect(),
    };

    for (i, note) in sequence.into_iter().enumerate() {
        let mut gate = match rhythm {
            RhythmFeel::Straight => true,
            RhythmFeel::Dense | RhythmFeel::DoubleTime => true,
            RhythmFeel::Sparse => i % 2 == 0,
            RhythmFeel::Syncopated => i % 4 != 0,
            // Swung 8ths on a 16th grid: downbeat + delayed offbeat.
            RhythmFeel::Swing => i % 4 == 0 || i % 4 == 3,
            RhythmFeel::Shuffle => i % 4 == 0 || i % 4 == 3 || (i % 8 == 6),
            // Metal gallop: long-short-short → hit, rest, hit, hit.
            RhythmFeel::Gallop => matches!(i % 4, 0 | 2 | 3),
            RhythmFeel::Offbeat => i % 4 == 2,
            RhythmFeel::HalfTime => i % 8 == 0 || i % 8 == 4,
            RhythmFeel::Pulse => i % 4 == 0,
            // Son clave 3-2 accents on a 16-step cycle.
            RhythmFeel::Clave => matches!(i % 16, 0 | 3 | 6 | 8 | 10),
            RhythmFeel::March => i % 4 == 0 || i % 8 == 4,
            RhythmFeel::Triplet => i % 3 != 2,
        };
        // Wildness punches irregular holes / fills.
        if rng_f32(seed) < wild * 0.22 {
            gate = !gate;
        }
        let dense_fill = matches!(rhythm, RhythmFeel::Dense | RhythmFeel::DoubleTime)
            && rng_f32(seed) < 0.2 + wild * 0.3;
        if dense_fill {
            seq.push(tones[rng_usize(seed, n)]);
        } else {
            seq.push(if gate { note } else { 0 });
        }
    }
    seq
}

fn ensure_scenes(project: &mut Project, chord_count: usize) {
    while project.scenes.len() < chord_count {
        let i = project.scenes.len();
        project
            .scenes
            .push(nsr_core::Scene::new(format!("Scene {}", i + 1), i));
        for t in &mut project.tracks {
            t.clips
                .push(nsr_core::Clip::empty(format!("Slot {}", t.clips.len() + 1)));
        }
    }
}

fn gen_colors() -> [[u8; 3]; 8] {
    [
        [0xb9, 0x67, 0xff],
        [0x00, 0xf0, 0xff],
        [0xff, 0x2b, 0xd6],
        [0xff, 0x8a, 0x5c],
        [0x4d, 0x7c, 0xff],
        [0xff, 0x6e, 0xc7],
        [0x7c, 0xff, 0xb2],
        [0xff, 0xd1, 0x6e],
    ]
}

fn role_octave(role: TrackRole, base: u8) -> u8 {
    match role {
        TrackRole::Bass => 1,
        TrackRole::Harmony => base.saturating_sub(1).max(2),
        TrackRole::Melody => base.max(3),
        TrackRole::Drums => base,
    }
}

fn role_pattern(role: TrackRole, state: &GenerateState) -> ArpPattern {
    match role {
        TrackRole::Melody => state.pattern,
        TrackRole::Harmony => match state.style.family() {
            GrooveFamily::Ambient | GrooveFamily::JazzSwing | GrooveFamily::Bossa => {
                ArpPattern::Broken
            }
            _ => ArpPattern::Alberti,
        },
        TrackRole::Bass => ArpPattern::Broken,
        TrackRole::Drums => state.pattern,
    }
}

/// Infer a sensible role from the track's instrument / name.
pub fn auto_role_for_track(project: &Project, track: usize) -> TrackRole {
    let Some(t) = project.tracks.get(track) else {
        return TrackRole::Melody;
    };
    let name = t.name.to_lowercase();
    if name.contains("drum") || name.contains("beat") || name.contains("perc") {
        return TrackRole::Drums;
    }
    if name.contains("bass") {
        return TrackRole::Bass;
    }
    if name.contains("pad") || name.contains("chord") || name.contains("harm") {
        return TrackRole::Harmony;
    }
    if name.contains("lead") || name.contains("melod") || name.contains("arp") {
        return TrackRole::Melody;
    }
    let kind = t
        .instrument
        .and_then(|id| project.instrument(id))
        .map(|i| i.kind);
    match kind {
        Some(nsr_core::InstrumentKind::SamplerStub)
        | Some(nsr_core::InstrumentKind::DrumKit)
        | Some(nsr_core::InstrumentKind::PercussionTuned) => TrackRole::Drums,
        Some(nsr_core::InstrumentKind::ElectricBass)
        | Some(nsr_core::InstrumentKind::SawSynth) => TrackRole::Bass,
        Some(nsr_core::InstrumentKind::MelodicSf) => {
            // Rough role from GM program family.
            let prog = t
                .instrument
                .and_then(|id| project.instrument(id))
                .map(|i| i.sf_program)
                .unwrap_or(80);
            match prog {
                32..=39 => TrackRole::Bass,
                24..=30 | 88..=95 | 48..=55 | 16..=20 => TrackRole::Harmony,
                _ => TrackRole::Melody,
            }
        }
        Some(nsr_core::InstrumentKind::Strings)
        | Some(nsr_core::InstrumentKind::Brass)
        | Some(nsr_core::InstrumentKind::Organ) => TrackRole::Harmony,
        Some(nsr_core::InstrumentKind::GrandPiano)
        | Some(nsr_core::InstrumentKind::ElectricPiano) => {
            if track == 0 {
                TrackRole::Harmony
            } else {
                TrackRole::Melody
            }
        }
        _ => match track % 4 {
            0 => TrackRole::Harmony,
            1 => TrackRole::Melody,
            2 => TrackRole::Bass,
            _ => TrackRole::Drums,
        },
    }
}

pub(crate) fn prefer_drum_kit(project: &Project, style: GenerateStyle) -> Option<InstrumentId> {
    let want = style.kit();
    project
        .instruments
        .iter()
        .find(|i| i.name == want)
        .or_else(|| {
            project
                .instruments
                .iter()
                .find(|i| i.kind == nsr_core::InstrumentKind::DrumKit)
        })
        .map(|i| i.id)
}

fn render_harmony(
    tones: &[u8],
    steps: usize,
    style: GenerateStyle,
    seed: &mut u32,
    wild: f32,
) -> Vec<u8> {
    if tones.is_empty() {
        return vec![0; steps];
    }
    // Hold in 16th-note units (longer pads for ambient / jazz).
    let hold = match style.family() {
        GrooveFamily::Ambient | GrooveFamily::Waltz => 8,
        GrooveFamily::JazzSwing | GrooveFamily::Bossa | GrooveFamily::Blues => 4,
        GrooveFamily::Breakbeat | GrooveFamily::DnB | GrooveFamily::Trap => 2,
        _ => 4,
    };
    (0..steps)
        .map(|i| {
            if i % hold != 0 && rng_f32(seed) > wild * 0.35 {
                tones[(i / hold) % tones.len()]
            } else {
                let mut n = tones[rng_usize(seed, tones.len().min(3).max(1))];
                if rng_f32(seed) < wild * 0.2 {
                    n = n.saturating_add(12).min(96);
                }
                n
            }
        })
        .collect()
}

fn render_bass(
    tones: &[u8],
    steps: usize,
    style: GenerateStyle,
    seed: &mut u32,
    wild: f32,
) -> Vec<u8> {
    if tones.is_empty() {
        return vec![0; steps];
    }
    let root = tones[0];
    let fifth = tones.get(2).copied().unwrap_or(root.saturating_add(7));
    let family = style.family();
    // Map any step count onto a 16th-note bar: quarters = 0,4,8,12.
    (0..steps)
        .map(|i| {
            let s = if steps == 16 {
                i
            } else {
                ((i as f32 + 0.5) * 16.0 / steps as f32).floor() as usize % 16
            };
            let on_1 = s == 0;
            let on_2 = s == 4;
            let on_3 = s == 8;
            let on_4 = s == 12;
            let mut note = match family {
                GrooveFamily::FourOnFloor
                | GrooveFamily::Disco
                | GrooveFamily::Trance
                | GrooveFamily::Techno => {
                    if on_1 || on_3 {
                        root
                    } else if on_2 || on_4 {
                        if rng_f32(seed) < 0.4 {
                            fifth
                        } else {
                            root
                        }
                    } else {
                        0
                    }
                }
                GrooveFamily::BoomBap | GrooveFamily::Funk => {
                    if on_1 || on_3 {
                        root
                    } else if s == 10 || s == 14 {
                        fifth
                    } else {
                        0
                    }
                }
                GrooveFamily::Trap => {
                    if on_1 || s == 7 || on_4 {
                        root
                    } else if on_3 {
                        fifth
                    } else {
                        0
                    }
                }
                GrooveFamily::Rock | GrooveFamily::Metal | GrooveFamily::Country => {
                    if on_1 || on_2 || on_3 || on_4 {
                        root
                    } else {
                        0
                    }
                }
                GrooveFamily::Ambient => {
                    if on_1 {
                        root
                    } else {
                        0
                    }
                }
                GrooveFamily::JazzSwing | GrooveFamily::Bossa | GrooveFamily::Blues => {
                    if on_1 {
                        root
                    } else if on_3 {
                        fifth
                    } else if on_2 || on_4 {
                        if rng_f32(seed) < 0.45 {
                            tones[rng_usize(seed, tones.len())]
                        } else {
                            0
                        }
                    } else {
                        0
                    }
                }
                GrooveFamily::OneDrop => {
                    // Emphasize beat 3 with the drums.
                    if on_3 {
                        root
                    } else if on_1 {
                        0
                    } else if on_4 && rng_f32(seed) < 0.35 {
                        fifth
                    } else {
                        0
                    }
                }
                GrooveFamily::Ska => {
                    if on_1 || on_3 {
                        root
                    } else {
                        0
                    }
                }
                GrooveFamily::Clave32 | GrooveFamily::Clave23 | GrooveFamily::Afrobeat => {
                    if on_1 || s == 6 || on_3 {
                        root
                    } else if on_4 {
                        fifth
                    } else {
                        0
                    }
                }
                GrooveFamily::Breakbeat | GrooveFamily::DnB | GrooveFamily::Aksak7 => {
                    if matches!(s, 0 | 6 | 8 | 10 | 14) {
                        if rng_f32(seed) < 0.7 {
                            tones[rng_usize(seed, tones.len())]
                        } else {
                            0
                        }
                    } else {
                        0
                    }
                }
                _ => {
                    if on_1 || on_3 {
                        root
                    } else if on_2 || on_4 {
                        if rng_f32(seed) < 0.35 {
                            fifth
                        } else {
                            0
                        }
                    } else {
                        0
                    }
                }
            };
            if note != 0 && rng_f32(seed) < wild * 0.25 {
                note = note.saturating_add(12).min(60);
            }
            note
        })
        .collect()
}

fn shared_scale(scale: ScaleKind) -> nsr_generate::ScaleKind {
    match scale {
        ScaleKind::Minor => nsr_generate::ScaleKind::Minor,
        ScaleKind::Major => nsr_generate::ScaleKind::Major,
        ScaleKind::Dorian => nsr_generate::ScaleKind::Dorian,
        ScaleKind::Mixolydian => nsr_generate::ScaleKind::Mixolydian,
        ScaleKind::Phrygian => nsr_generate::ScaleKind::Phrygian,
        ScaleKind::Lydian => nsr_generate::ScaleKind::Lydian,
        ScaleKind::HarmonicMinor => nsr_generate::ScaleKind::HarmonicMinor,
        ScaleKind::MelodicMinor => nsr_generate::ScaleKind::MelodicMinor,
        ScaleKind::Locrian => nsr_generate::ScaleKind::Locrian,
        ScaleKind::PhrygianDominant => nsr_generate::ScaleKind::PhrygianDominant,
        ScaleKind::Blues => nsr_generate::ScaleKind::Blues,
        ScaleKind::MinorPentatonic => nsr_generate::ScaleKind::MinorPentatonic,
        ScaleKind::MajorPentatonic => nsr_generate::ScaleKind::MajorPentatonic,
    }
}

/// Write role-based parts into `track` across N scenes.
pub fn apply_generate(
    project: &mut Project,
    track: usize,
    state: &GenerateState,
) -> Result<String, String> {
    apply_generate_with_role(project, track, state, state.role)
}

fn apply_generate_with_role(
    project: &mut Project,
    track: usize,
    state: &GenerateState,
    role: TrackRole,
) -> Result<String, String> {
    if track >= project.tracks.len() {
        return Err("invalid track".into());
    }

    let song = nsr_generate::SongState {
        seed: state.seed,
        style: state.style,
        root: state.root,
        scale: shared_scale(state.scale),
    };
    if nsr_generate::song_has_chords(project, state.root) {
        return nsr_generate::apply_generate_part(project, track, role, &song);
    }

    let kept_instrument = project.tracks[track].instrument;
    let kept_tempo = project.tempo_bpm;
    let song_started = project.tracks.iter().any(|t| t.clips.iter().any(|c| !c.is_empty()));

    let progression = build_progression(state);
    let chord_count = progression.len().max(1);
    if !song_started {
        ensure_scenes(project, chord_count);
    }

    // A blank project can take the style tempo. A song already in progress keeps its tempo.
    if !song_started {
        let target_bpm = state.style.bpm();
        if (project.tempo_bpm - target_bpm).abs() > 0.5 {
            project.set_tempo(target_bpm);
        }
    }

    // Keep the instrument the user picked. Only a drum track with no kit gets one.
    if role == TrackRole::Drums && kept_instrument.is_none() {
        if let Some(kit) = prefer_drum_kit(project, state.style) {
            let _ = project.assign_instrument(track, kit);
        }
    }

    let instrument = project.tracks[track]
        .instrument
        .or_else(|| project.instruments.first().map(|i| i.id))
        .unwrap_or_else(InstrumentId::new);

    let octave = role_octave(role, state.octave);
    let octave_base = (octave + 1) * 12;
    let colors = gen_colors();
    let mut seed = state.seed ^ ((track as u32).wrapping_mul(0x85EB_CA6B));
    let wild = state.wildness.clamp(0.0, 1.0);
    let pattern = role_pattern(role, state);

    for (i, (name, spec)) in progression.iter().enumerate() {
        if !song_started {
            if role != TrackRole::Drums {
                if let Some(scene) = project.scenes.get_mut(i) {
                    if !scene.name.contains("— Gen") || track == 0 {
                        scene.name = format!("{name} — Gen");
                    }
                }
            } else if let Some(scene) = project.scenes.get_mut(i) {
                if scene.name.is_empty() || scene.name.starts_with("Scene") {
                    scene.name = format!("{name} — Gen");
                }
            }
        }

        let label = match role {
            TrackRole::Melody => format!("{name} Mel"),
            TrackRole::Harmony => format!("{name} Harm"),
            TrackRole::Bass => format!("{name} Bass"),
            TrackRole::Drums => format!("{} Beat", state.style.label()),
        };
        let color = colors[i % colors.len()];

        if let Some(clip) = project.tracks[track].clips.get_mut(i) {
            if role == TrackRole::Drums {
                let steps = super::generate_grooves::render_drums(
                    state.steps_per_chord,
                    state.style,
                    i,
                    &mut seed,
                    wild,
                );
                let vels = super::generate_theory::drum_velocities(&steps, seed);
                *clip = nsr_core::Clip::midi_poly(label, instrument, steps, color);
                clip.velocities = vels;
            } else {
                let root = spec.resolve_root(state.root, state.scale, octave_base);
                let mut quality = spec.quality;
                if state.include_sevenths && spec.abs_root.is_some() {
                    quality = match quality {
                        Quality::Maj => Quality::Maj7,
                        Quality::Min => Quality::Min7,
                        q => q,
                    };
                }
                let inversion = if wild > 0.15 {
                    rng_usize(&mut seed, 3)
                } else {
                    0
                };
                let tones = chord_tones(root, quality, inversion, &mut seed, wild);
                let rhythm = if wild > 0.55 && rng_f32(&mut seed) < wild {
                    let feels = RhythmFeel::all();
                    feels[rng_usize(&mut seed, feels.len())]
                } else {
                    state.rhythm
                };
                let notes = match role {
                    TrackRole::Melody => {
                        render_arp(&tones, state.steps_per_chord, pattern, rhythm, &mut seed, wild)
                    }
                    TrackRole::Harmony => {
                        render_harmony(&tones, state.steps_per_chord, state.style, &mut seed, wild)
                    }
                    TrackRole::Bass => {
                        render_bass(&tones, state.steps_per_chord, state.style, &mut seed, wild)
                    }
                    TrackRole::Drums => unreachable!(),
                };
                let steps_per_bar =
                    ((state.steps_per_chord as f32) * 4.0 / state.length_beats.max(1.0)).round() as usize;
                let vels = super::generate_theory::accent_velocities(&notes, steps_per_bar.max(1), seed);
                *clip = nsr_core::Clip::midi(label, instrument, notes, color);
                clip.velocities = vels;
            }
            clip.length_beats = state.length_beats;
            // Swing only lines up when the clip is a 16th-note grid.
            let sixteenths = (state.steps_per_chord as f32 / state.length_beats.max(0.25) - 4.0).abs() < 0.01;
            if sixteenths {
                let (swing, unit) = super::generate_theory::swing_for(state.style);
                clip.swing = swing;
                clip.swing_unit = unit;
            }
        }
    }

    if let Some(id) = kept_instrument {
        let _ = project.assign_instrument(track, id);
    }
    if song_started {
        project.set_tempo(kept_tempo);
    }

    nsr_generate::dress_generated_track(project, track, role, state.style);

    Ok(format!(
        "{} · {} {} · {} on “{}” ({} scenes)",
        role.label(),
        NOTE_NAMES[state.root as usize % 12],
        state.style.label(),
        state.scale.label(),
        project.tracks[track].name,
        chord_count
    ))
}


/// Mix up chord count and bars-per-chord so generates aren't stuck on 4-bar loops.
pub fn randomize_phrase_timing(
    state: &mut GenerateState,
    rng: &mut super::generate_theory::Rng,
    genre: super::generate_theory::Genre,
) {
    use super::generate_styles::GrooveFamily;
    use super::generate_theory::Genre;

    // Progression length (chords / scenes).
    let counts: &[usize] = match genre {
        Genre::Blues => &[4, 6, 8, 12],
        Genre::Jazz | Genre::Bossa => &[4, 6, 8, 8],
        Genre::Ambient | Genre::Minimalist => &[4, 6, 8, 8],
        Genre::Edm | Genre::Synthwave => &[4, 8, 8, 8],
        _ => &[4, 5, 6, 7, 8, 8, 8],
    };
    state.chord_count = *rng.pick(counts);

    let family = state.style.family();
    // Bars held on each chord — heavily bias away from always-1-bar.
    let bars_per: usize = match family {
        GrooveFamily::Waltz | GrooveFamily::Triplet68 => *rng.pick(&[1, 2, 2, 4]),
        GrooveFamily::Aksak7 => *rng.pick(&[1, 1, 2, 2]),
        GrooveFamily::Ambient => *rng.pick(&[2, 2, 4, 4, 8]),
        GrooveFamily::Clave32 | GrooveFamily::Clave23 => *rng.pick(&[2, 2, 2, 4]),
        _ => *rng.pick(&[1, 2, 2, 2, 4, 4]),
    };

    let beat_unit = match family {
        GrooveFamily::Waltz | GrooveFamily::Triplet68 => 3.0,
        GrooveFamily::Aksak7 => 7.0 / 2.0, // keep approximate
        _ => 4.0,
    };
    state.length_beats = match family {
        GrooveFamily::Aksak7 => 7.0 * bars_per as f32,
        GrooveFamily::Waltz | GrooveFamily::Triplet68 => 6.0 * bars_per as f32,
        _ => beat_unit * bars_per as f32,
    };

    // Keep the style's grid (4 / 8 / 16) as the base; only stretch for multi-bar holds
    // when the grid is already dense enough that doubling still reads cleanly.
    let grid = state.style.default_steps().clamp(4, 16);
    state.steps_per_chord = if grid <= 8 {
        // Sparse styles stay sparse even on longer clips.
        grid
    } else {
        (grid * bars_per).clamp(4, 64)
    };
}

/// Grow/shrink to a style-sized ensemble, then fill every MIDI track.
pub fn apply_generate_band(
    project: &mut Project,
    state: &mut GenerateState,
) -> Result<String, String> {
    use super::generate_song::{pick_ensemble_size, resize_ensemble_for_band};
    use super::generate_theory::{genre_for, Rng};

    project.merge_factory_instruments();
    let mut rng = Rng::new(state.seed ^ 0xB4_51_7E);
    let genre = genre_for(state.style);
    randomize_phrase_timing(state, &mut rng, genre);
    let target = pick_ensemble_size(&mut rng, genre);
    let roles = resize_ensemble_for_band(project, target, genre, state.style, &mut rng);

    let mut parts = Vec::new();
    for &(t, role) in &roles {
        let msg = apply_generate_with_role(project, t, state, role)?;
        parts.push(msg);
    }
    super::generate_song::ensure_play_along_track(project, state.style, state.seed);
    super::generate_song::balance_ensemble_levels(project, &roles);
    super::generate_song::apply_generate_headroom(project, genre);
    nsr_generate::dress_generated_ensemble(project, state.style);
    let play_voice = super::generate_song::play_along_instrument_name(project)
        .unwrap_or_else(|| "Piano".into());
    let bars = (state.length_beats / 4.0).max(0.5);
    Ok(format!(
        "Random band · {} tracks + Play Along ({}) · {} chords × {:.0} bars · {}st/{:.0}b · {} {}",
        roles.len(),
        play_voice,
        state.chord_count,
        bars,
        state.steps_per_chord,
        state.length_beats,
        NOTE_NAMES[state.root as usize % 12],
        state.style.label()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_random_progressions_visit_many_roots() {
        let mut wide = 0;
        for seed in 1..=100u32 {
            let state = GenerateState { seed: seed * 7919, chord_count: 8, ..GenerateState::default() };
            let mut roots: Vec<&str> = Vec::new();
            for (name, _) in random_progression(&state) {
                let root = NOTE_NAMES.iter().filter(|n| name.starts_with(**n)).max_by_key(|n| n.len()).unwrap();
                if !roots.contains(root) {
                    roots.push(root);
                }
            }
            wide += (roots.len() >= 5) as usize;
        }
        assert!(wide >= 90, "only {wide} of 100 have five roots");
    }
}
