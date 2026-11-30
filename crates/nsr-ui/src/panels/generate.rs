//! Generate view — key-based progressions, presets, and random arps.

use egui::{RichText, Ui};
use nsr_core::{InstrumentId, Project};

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
            Self::AmFCG => "Am → F → C → G",
            Self::DmBbFC => "Dm → Bb → F → C",
            Self::EmCGD => "Em → C → G → D",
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
}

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
        }
    }

    /// Scale degrees in semitones from root.
    fn intervals(self) -> [u8; 7] {
        match self {
            Self::Major | Self::Lydian | Self::Mixolydian => match self {
                Self::Lydian => [0, 2, 4, 6, 7, 9, 11],
                Self::Mixolydian => [0, 2, 4, 5, 7, 9, 10],
                _ => [0, 2, 4, 5, 7, 9, 11],
            },
            Self::Minor | Self::Dorian | Self::Phrygian | Self::HarmonicMinor => match self {
                Self::Dorian => [0, 2, 3, 5, 7, 9, 10],
                Self::Phrygian => [0, 1, 3, 5, 7, 8, 10],
                Self::HarmonicMinor => [0, 2, 3, 5, 7, 8, 11],
                _ => [0, 2, 3, 5, 7, 8, 10],
            },
        }
    }

    fn diatonic_qualities(self) -> [Quality; 7] {
        match self {
            Self::Major | Self::Lydian => [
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
            Self::Minor | Self::Dorian | Self::Phrygian | Self::HarmonicMinor => [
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
    Alberti,
    Broken,
    RandomWalk,
    Chaos,
    Mix,
}

impl ArpPattern {
    fn label(self) -> &'static str {
        match self {
            Self::Up => "Arp up",
            Self::Down => "Arp down",
            Self::UpDown => "Arp up-down",
            Self::Alberti => "Alberti",
            Self::Broken => "Broken chord",
            Self::RandomWalk => "Random walk",
            Self::Chaos => "Chaos",
            Self::Mix => "Mix (per chord)",
        }
    }

    fn all() -> [Self; 8] {
        [
            Self::Up,
            Self::Down,
            Self::UpDown,
            Self::Alberti,
            Self::Broken,
            Self::RandomWalk,
            Self::Chaos,
            Self::Mix,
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
}

impl RhythmFeel {
    fn label(self) -> &'static str {
        match self {
            Self::Straight => "Straight",
            Self::Syncopated => "Syncopated",
            Self::Sparse => "Sparse",
            Self::Dense => "Dense",
        }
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
        let deg = (self.degree as usize) % 7;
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
}

impl Default for GenerateState {
    fn default() -> Self {
        Self {
            mode: GenerateMode::Random,
            preset: GeneratePreset::AmFCG,
            root: 9, // A
            scale: ScaleKind::Minor,
            chord_count: 4,
            steps_per_chord: 8,
            length_beats: 8.0,
            pattern: ArpPattern::Mix,
            rhythm: RhythmFeel::Syncopated,
            octave: 3,
            include_sevenths: false,
            borrow_chords: true,
            wildness: 0.72,
            seed: fresh_seed(),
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
    pub reshuffle: bool,
}

pub fn draw_generate_view(
    ui: &mut Ui,
    project: &mut Project,
    track: usize,
    state: &mut GenerateState,
) -> GenerateAction {
    let mut action = GenerateAction::default();

    ui.label(RichText::new("Generate").heading().color(NEON_CYAN));
    ui.label(
        RichText::new("Build progressions from a key — presets or fully random diatonic sets.")
            .weak(),
    );
    ui.add_space(8.0);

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
        for s in [
            ScaleKind::Minor,
            ScaleKind::Major,
            ScaleKind::Dorian,
            ScaleKind::Mixolydian,
            ScaleKind::Phrygian,
            ScaleKind::Lydian,
            ScaleKind::HarmonicMinor,
        ] {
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
                ui.selectable_value(&mut state.chord_count, 4, "4");
                ui.selectable_value(&mut state.chord_count, 6, "6");
                ui.selectable_value(&mut state.chord_count, 8, "8");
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
                if ui.button("↻ Reshuffle").clicked() {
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
        for r in [
            RhythmFeel::Straight,
            RhythmFeel::Syncopated,
            RhythmFeel::Sparse,
            RhythmFeel::Dense,
        ] {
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
            ui.label(RichText::new("→").small().weak());
        }
    });

    ui.add_space(8.0);
    if ui
        .add(
            egui::Button::new(RichText::new("✦ Generate onto track").color(NEON_MAGENTA))
                .min_size(egui::vec2(200.0, 34.0)),
        )
        .clicked()
    {
        // New seed every Generate click so repeats never feel stuck.
        if state.mode == GenerateMode::Random {
            state.seed = fresh_seed();
        }
        action.apply = true;
    }

    ui.add_space(8.0);
    ui.label(
        RichText::new("Tip: open Teach after generating — clip notes light the neon keys as they play.")
            .small()
            .weak(),
    );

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
            let name = format!(
                "{}{}",
                NOTE_NAMES[((state.root as usize)
                    + state.scale.intervals()[d as usize % 7] as usize)
                    % 12],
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
            let opts = [
                ArpPattern::Up,
                ArpPattern::Down,
                ArpPattern::UpDown,
                ArpPattern::Alberti,
                ArpPattern::Broken,
                ArpPattern::RandomWalk,
                ArpPattern::Chaos,
            ];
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
        ArpPattern::Alberti => {
            let low = tones[0];
            let mid = tones[1 % n];
            let high = tones[n - 1];
            let pat = [low, high, mid, high];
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
                    // Occasional octave jump of the walked tone.
                    let mut note = tones[idx];
                    if rng_f32(seed) < wild * 0.25 {
                        note = note.saturating_add(12).min(108);
                    }
                    note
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
            RhythmFeel::Dense => true,
            RhythmFeel::Sparse => i % 2 == 0,
            RhythmFeel::Syncopated => i % 4 != 0,
        };
        // Wildness punches irregular holes / fills.
        if rng_f32(seed) < wild * 0.22 {
            gate = !gate;
        }
        if rhythm == RhythmFeel::Dense && rng_f32(seed) < 0.2 + wild * 0.3 {
            seq.push(tones[rng_usize(seed, n)]);
        } else {
            seq.push(if gate { note } else { 0 });
        }
    }
    seq
}

/// Write progression arps into `track` across N scenes.
pub fn apply_generate(project: &mut Project, track: usize, state: &GenerateState) -> Result<String, String> {
    if track >= project.tracks.len() {
        return Err("invalid track".into());
    }

    let progression = build_progression(state);
    let chord_count = progression.len().max(1);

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

    let instrument = project.tracks[track]
        .instrument
        .or_else(|| project.instruments.first().map(|i| i.id))
        .unwrap_or_else(InstrumentId::new);

    let octave_base = (state.octave + 1) * 12; // octave 3 → MIDI 48 (C3)
    let colors: [[u8; 3]; 8] = [
        [0xb9, 0x67, 0xff],
        [0x00, 0xf0, 0xff],
        [0xff, 0x2b, 0xd6],
        [0xff, 0x8a, 0x5c],
        [0x4d, 0x7c, 0xff],
        [0xff, 0x6e, 0xc7],
        [0x7c, 0xff, 0xb2],
        [0xff, 0xd1, 0x6e],
    ];

    let mut seed = state.seed;
    let wild = state.wildness.clamp(0.0, 1.0);
    for (i, (name, spec)) in progression.iter().enumerate() {
        if let Some(scene) = project.scenes.get_mut(i) {
            scene.name = format!("{name} — Gen");
        }
        let root = spec.resolve_root(state.root, state.scale, octave_base);
        let mut quality = spec.quality;
        // Absolute triad presets: optionally promote to 7ths
        if state.include_sevenths && spec.abs_root.is_some() {
            quality = match quality {
                Quality::Maj => Quality::Maj7,
                Quality::Min => Quality::Min7,
                other => other,
            };
        }
        let inversion = if wild > 0.15 {
            rng_usize(&mut seed, 3)
        } else {
            0
        };
        let tones = chord_tones(root, quality, inversion, &mut seed, wild);
        // Per-chord rhythm jitter when wild.
        let rhythm = if wild > 0.55 && rng_f32(&mut seed) < wild {
            [
                RhythmFeel::Straight,
                RhythmFeel::Syncopated,
                RhythmFeel::Sparse,
                RhythmFeel::Dense,
            ][rng_usize(&mut seed, 4)]
        } else {
            state.rhythm
        };
        let notes = render_arp(
            &tones,
            state.steps_per_chord,
            state.pattern,
            rhythm,
            &mut seed,
            wild,
        );
        if let Some(clip) = project.tracks[track].clips.get_mut(i) {
            *clip = nsr_core::Clip::midi(
                format!("{name} Arp"),
                instrument,
                notes,
                colors[i % colors.len()],
            );
            clip.length_beats = state.length_beats;
        }
    }

    Ok(format!(
        "Generated {} {} ({} chords) on track {}",
        NOTE_NAMES[state.root as usize % 12],
        state.scale.label(),
        chord_count,
        track + 1
    ))
}
