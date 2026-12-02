use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Unique instrument preset identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct InstrumentId(pub Uuid);

impl InstrumentId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for InstrumentId {
    fn default() -> Self {
        Self::new()
    }
}

/// Built-in instrument families / section engines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InstrumentKind {
    SineSynth,
    SawSynth,
    /// Procedural sine hit (fallback when SoundFont drums unavailable).
    SamplerStub,
    /// GM drum kit via FluidR3 channel 10 (`drum_program` selects the kit).
    DrumKit,
    /// Additive polyphonic grand piano (procedural).
    GrandPiano,
    /// Soft Rhodes-ish electric piano.
    ElectricPiano,
    /// Hammond-ish drawbar organ.
    Organ,
    /// Bright clavinet / pluck keys.
    Clav,
    /// Brass section (trumpet / horns ensemble).
    Brass,
    /// String section (pads / ensemble).
    Strings,
    /// Flute / open wind.
    WindFlute,
    /// Clarinet / reed wind.
    WindReed,
    /// Tuned percussion (timpani / tom-ish).
    PercussionTuned,
}

impl InstrumentKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::SineSynth => "Sine",
            Self::SawSynth => "Saw",
            Self::SamplerStub => "Drum Hit",
            Self::DrumKit => "Drum Kit",
            Self::GrandPiano => "Grand Piano",
            Self::ElectricPiano => "Electric Piano",
            Self::Organ => "Organ",
            Self::Clav => "Clav",
            Self::Brass => "Brass",
            Self::Strings => "Strings",
            Self::WindFlute => "Flute",
            Self::WindReed => "Reed",
            Self::PercussionTuned => "Tuned Perc",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Self::SineSynth => "sine",
            Self::SawSynth => "saw",
            Self::SamplerStub => "hit",
            Self::DrumKit => "kit",
            Self::GrandPiano => "piano",
            Self::ElectricPiano => "ep",
            Self::Organ => "org",
            Self::Clav => "clav",
            Self::Brass => "brass",
            Self::Strings => "str",
            Self::WindFlute => "flt",
            Self::WindReed => "reed",
            Self::PercussionTuned => "timp",
        }
    }

    pub fn is_drums(self) -> bool {
        matches!(self, Self::DrumKit | Self::SamplerStub)
    }
}

/// A browser-facing instrument preset.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstrumentPreset {
    pub id: InstrumentId,
    pub name: String,
    pub kind: InstrumentKind,
    pub category: String,
    /// Default gain 0.0–1.0.
    pub gain: f32,
    /// GM drum-kit program on channel 10 (FluidR3). Ignored for non-drum kinds.
    #[serde(default)]
    pub drum_program: u8,
    /// GM melodic program for SoundFont-backed instruments (strings, etc.).
    #[serde(default)]
    pub sf_program: u8,
}

impl InstrumentPreset {
    fn make(
        name: impl Into<String>,
        kind: InstrumentKind,
        category: impl Into<String>,
        gain: f32,
    ) -> Self {
        Self {
            id: InstrumentId::new(),
            name: name.into(),
            kind,
            category: category.into(),
            gain,
            drum_program: 0,
            sf_program: 0,
        }
    }

    pub fn sine(name: impl Into<String>) -> Self {
        Self::make(name, InstrumentKind::SineSynth, "Synths", 0.35)
    }

    pub fn saw(name: impl Into<String>) -> Self {
        Self::make(name, InstrumentKind::SawSynth, "Synths", 0.28)
    }

    pub fn sampler_stub(name: impl Into<String>) -> Self {
        Self::make(name, InstrumentKind::SamplerStub, "Percussion", 0.5)
    }

    pub fn drum_kit(name: impl Into<String>, program: u8) -> Self {
        let mut p = Self::make(name, InstrumentKind::DrumKit, "Drums", 0.72);
        p.drum_program = program;
        p
    }

    pub fn grand_piano(name: impl Into<String>) -> Self {
        Self::make(name, InstrumentKind::GrandPiano, "Keys", 0.85)
    }

    pub fn electric_piano(name: impl Into<String>) -> Self {
        Self::make(name, InstrumentKind::ElectricPiano, "Keys", 0.45)
    }

    pub fn organ(name: impl Into<String>) -> Self {
        Self::make(name, InstrumentKind::Organ, "Keys", 0.4)
    }

    pub fn clav(name: impl Into<String>) -> Self {
        Self::make(name, InstrumentKind::Clav, "Keys", 0.42)
    }

    pub fn brass(name: impl Into<String>) -> Self {
        Self::make(name, InstrumentKind::Brass, "Brass", 0.4)
    }

    pub fn strings(name: impl Into<String>) -> Self {
        Self::strings_sf(name, 48) // String Ensemble 1
    }

    /// Sampled FluidR3 strings / orchestra (GM melodic program).
    pub fn strings_sf(name: impl Into<String>, program: u8) -> Self {
        let mut p = Self::make(name, InstrumentKind::Strings, "Strings", 0.62);
        p.sf_program = program;
        p
    }

    pub fn flute(name: impl Into<String>) -> Self {
        Self::make(name, InstrumentKind::WindFlute, "Wind", 0.36)
    }

    pub fn reed(name: impl Into<String>) -> Self {
        Self::make(name, InstrumentKind::WindReed, "Wind", 0.38)
    }

    pub fn perc_tuned(name: impl Into<String>) -> Self {
        Self::make(name, InstrumentKind::PercussionTuned, "Percussion", 0.48)
    }

    /// Factory presets shipped with Neon Signal Records — grouped by section.
    pub fn factory_bank() -> Vec<Self> {
        vec![
            // Keys
            Self::grand_piano("Grand Piano"),
            Self::electric_piano("Neon Rhodes"),
            Self::organ("Signal Organ"),
            Self::clav("Clav Pulse"),
            // Brass
            Self::brass("Brass Section"),
            Self::brass("Neon Trumpet"),
            Self::brass("Warm Horns"),
            // Strings — FluidR3 GM sampled ensembles / solos
            Self::strings_sf("String Section", 48),     // Ensemble 1
            Self::strings_sf("Velvet Ensemble", 49),    // Ensemble 2
            Self::strings_sf("Cinema Strings", 44),     // Tremolo
            Self::strings_sf("Pizzicato Strings", 45),
            Self::strings_sf("Solo Violin", 40),
            Self::strings_sf("Solo Viola", 41),
            Self::strings_sf("Solo Cello", 42),
            Self::strings_sf("Contrabass", 43),
            // Wind
            Self::flute("Concert Flute"),
            Self::flute("Airy Wind"),
            Self::reed("Clarinet Soft"),
            Self::reed("Reed Ensemble"),
            // Drum kits (FluidR3 GM channel-10 programs)
            Self::drum_kit("Standard Kit", 0),
            Self::drum_kit("Room Kit", 8),
            Self::drum_kit("Power Kit", 16),
            Self::drum_kit("Electronic Kit", 24),
            Self::drum_kit("Analog 808 Kit", 25),
            Self::drum_kit("Jazz Kit", 32),
            Self::drum_kit("Brush Kit", 40),
            Self::drum_kit("Orchestra Kit", 48),
            // Tuned perc + legacy stubs
            Self::perc_tuned("Timpani"),
            Self::perc_tuned("Deep Tom"),
            Self::sampler_stub("Kick Stub"),
            Self::sampler_stub("Snare Stub"),
            Self::sampler_stub("Hat Stub"),
            // Synths (legacy / utility)
            Self::sine("Neon Pad"),
            Self::saw("Signal Lead"),
            Self::saw("Sunset Bass"),
            Self::sine("Glow Bell"),
        ]
    }
}
