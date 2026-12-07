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
    /// Additive polyphonic grand piano (procedural) / SF Acoustic Grand.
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
    /// General MIDI melodic SoundFont (leads, pads, bass, guitars, choir…).
    MelodicSf,
    /// Sampled electric bass (FreePats Yamaha RBX) with modeled fallback.
    ElectricBass,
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
            Self::MelodicSf => "GM Melodic",
            Self::ElectricBass => "Electric Bass",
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
            Self::MelodicSf => "gm",
            Self::ElectricBass => "bass",
        }
    }

    pub fn is_drums(self) -> bool {
        matches!(self, Self::DrumKit | Self::SamplerStub)
    }

    /// Plays through the shared FluidR3 melodic bus when the SoundFont is ready.
    pub fn uses_sf_melodic(self) -> bool {
        matches!(
            self,
            Self::GrandPiano
                | Self::ElectricPiano
                | Self::Strings
                | Self::MelodicSf
                | Self::Brass
                | Self::WindFlute
                | Self::WindReed
                | Self::Organ
                | Self::Clav
        )
    }

    /// Default GM program when a preset does not set `sf_program`.
    pub fn default_sf_program(self) -> u8 {
        match self {
            Self::GrandPiano => 0,
            Self::ElectricPiano => 4,
            Self::Organ => 16,
            Self::Clav => 7,
            Self::Brass => 61,
            Self::Strings => 48,
            Self::WindFlute => 73,
            Self::WindReed => 71,
            Self::MelodicSf => 80,
            Self::ElectricBass => 33, // Fingered Bass (SF fallback program)
            _ => 0,
        }
    }
}

/// A browser-facing instrument preset.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstrumentPreset {
    pub id: InstrumentId,
    pub name: String,
    pub kind: InstrumentKind,
    pub category: String,
    /// Default gain 0.0–1.0 (normalized so faders dominate loudness).
    pub gain: f32,
    /// GM drum-kit program on channel 10 (FluidR3). Ignored for non-drum kinds.
    #[serde(default)]
    pub drum_program: u8,
    /// GM melodic program for SoundFont-backed instruments.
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
            sf_program: kind.default_sf_program(),
        }
    }

    pub fn sine(name: impl Into<String>) -> Self {
        Self::make(name, InstrumentKind::SineSynth, "Synths", 0.55)
    }

    pub fn saw(name: impl Into<String>) -> Self {
        Self::make(name, InstrumentKind::SawSynth, "Synths", 0.52)
    }

    pub fn sampler_stub(name: impl Into<String>) -> Self {
        Self::make(name, InstrumentKind::SamplerStub, "Percussion", 0.58)
    }

    pub fn drum_kit(name: impl Into<String>, program: u8) -> Self {
        let mut p = Self::make(name, InstrumentKind::DrumKit, "Drums", 0.62);
        p.drum_program = program;
        p
    }

    pub fn grand_piano(name: impl Into<String>) -> Self {
        Self::make(name, InstrumentKind::GrandPiano, "Keys", 0.65)
    }

    pub fn electric_piano(name: impl Into<String>) -> Self {
        Self::make(name, InstrumentKind::ElectricPiano, "Keys", 0.62)
    }

    pub fn organ(name: impl Into<String>) -> Self {
        Self::make(name, InstrumentKind::Organ, "Keys", 0.60)
    }

    pub fn clav(name: impl Into<String>) -> Self {
        Self::make(name, InstrumentKind::Clav, "Keys", 0.60)
    }

    pub fn brass(name: impl Into<String>) -> Self {
        Self::make(name, InstrumentKind::Brass, "Brass", 0.60)
    }

    pub fn strings(name: impl Into<String>) -> Self {
        Self::strings_sf(name, 48)
    }

    /// Sampled FluidR3 strings / orchestra (GM melodic program).
    pub fn strings_sf(name: impl Into<String>, program: u8) -> Self {
        let mut p = Self::make(name, InstrumentKind::Strings, "Strings", 0.60);
        p.sf_program = program;
        p
    }

    pub fn flute(name: impl Into<String>) -> Self {
        Self::make(name, InstrumentKind::WindFlute, "Wind", 0.58)
    }

    pub fn reed(name: impl Into<String>) -> Self {
        Self::make(name, InstrumentKind::WindReed, "Wind", 0.58)
    }

    pub fn perc_tuned(name: impl Into<String>) -> Self {
        Self::make(name, InstrumentKind::PercussionTuned, "Percussion", 0.58)
    }

    /// General-MIDI melodic SoundFont preset (leads, pads, bass, guitars…).
    pub fn melodic_sf(
        name: impl Into<String>,
        category: impl Into<String>,
        program: u8,
        gain: f32,
    ) -> Self {
        let mut p = Self::make(name, InstrumentKind::MelodicSf, category, gain);
        p.sf_program = program;
        p
    }

    /// Sampled electric / finger bass (FreePats Yamaha RBX WAVs).
    pub fn electric_bass(name: impl Into<String>) -> Self {
        Self::electric_bass_prog(name, 33)
    }

    /// Electric bass; `program` picks finger (32/33/35) vs pick (34) articulation.
    pub fn electric_bass_prog(name: impl Into<String>, program: u8) -> Self {
        let mut p = Self::make(name, InstrumentKind::ElectricBass, "Bass", 0.68);
        p.sf_program = program;
        p
    }

    /// Resolved GM program for SoundFont playback.
    pub fn resolved_sf_program(&self) -> u8 {
        if self.sf_program != 0 || matches!(self.kind, InstrumentKind::GrandPiano) {
            self.sf_program
        } else {
            self.kind.default_sf_program()
        }
    }

    /// Factory presets shipped with Neon Signal Records — grouped by section.
    pub fn factory_bank() -> Vec<Self> {
        vec![
            // ── Keys ──────────────────────────────────────────────
            Self::grand_piano("Grand Piano"),
            Self::electric_piano("Neon Rhodes"),
            Self::melodic_sf("Bright EP", "Keys", 5, 0.58),
            Self::melodic_sf("Harpsichord", "Keys", 6, 0.58),
            Self::melodic_sf("Celesta", "Keys", 8, 0.58),
            Self::melodic_sf("Glockenspiel", "Keys", 9, 0.58),
            Self::melodic_sf("Music Box", "Keys", 10, 0.58),
            Self::melodic_sf("Vibraphone", "Keys", 11, 0.58),
            Self::melodic_sf("Marimba", "Keys", 12, 0.58),
            Self::melodic_sf("Xylophone", "Keys", 13, 0.58),
            Self::melodic_sf("Tubular Bells", "Keys", 14, 0.58),
            Self::melodic_sf("Dulcimer", "Keys", 15, 0.58),
            Self::melodic_sf("Drawbar Organ", "Keys", 16, 0.58),
            Self::melodic_sf("Percussive Organ", "Keys", 17, 0.58),
            Self::melodic_sf("Rock Organ", "Keys", 18, 0.58),
            Self::melodic_sf("Church Organ", "Keys", 19, 0.58),
            Self::melodic_sf("Reed Organ", "Keys", 20, 0.58),
            Self::melodic_sf("Accordion", "Keys", 21, 0.58),
            Self::melodic_sf("Harmonica", "Keys", 22, 0.58),
            Self::clav("Clav Pulse"),
            // ── Leads (melody) ────────────────────────────────────
            Self::melodic_sf("Square Lead", "Leads", 80, 0.58),
            Self::melodic_sf("Saw Lead", "Leads", 81, 0.58),
            Self::melodic_sf("Calliope Lead", "Leads", 82, 0.58),
            Self::melodic_sf("Chiff Lead", "Leads", 83, 0.58),
            Self::melodic_sf("Charang Lead", "Leads", 84, 0.58),
            Self::melodic_sf("Voice Lead", "Leads", 85, 0.58),
            Self::melodic_sf("Fifths Lead", "Leads", 86, 0.58),
            Self::melodic_sf("Bass + Lead", "Leads", 87, 0.58),
            Self::melodic_sf("Neon Solo", "Leads", 81, 0.58),
            Self::melodic_sf("Wire Lead", "Leads", 80, 0.58),
            Self::saw("Signal Lead"),
            // ── Pads / harmony ────────────────────────────────────
            Self::melodic_sf("New Age Pad", "Pads", 88, 0.58),
            Self::melodic_sf("Warm Pad", "Pads", 89, 0.58),
            Self::melodic_sf("Poly Synth Pad", "Pads", 90, 0.58),
            Self::melodic_sf("Choir Pad", "Pads", 91, 0.58),
            Self::melodic_sf("Bowed Pad", "Pads", 92, 0.58),
            Self::melodic_sf("Metallic Pad", "Pads", 93, 0.58),
            Self::melodic_sf("Halo Pad", "Pads", 94, 0.58),
            Self::melodic_sf("Sweep Pad", "Pads", 95, 0.58),
            Self::melodic_sf("Glass Pad", "Pads", 88, 0.58),
            Self::sine("Neon Pad"),
            // ── Bass (SF samples preferred; modeled finger bass as fallback) ──
            Self::electric_bass_prog("Neon Finger Bass", 33),
            Self::electric_bass_prog("Round Jazz Bass", 32),
            Self::electric_bass_prog("Sunset Bass", 34),
            Self::electric_bass_prog("Fretless Glow", 35),
            Self::melodic_sf("Acoustic Bass", "Bass", 32, 0.64),
            Self::melodic_sf("Finger Bass", "Bass", 33, 0.64),
            Self::melodic_sf("Pick Bass", "Bass", 34, 0.64),
            Self::melodic_sf("Fretless Bass", "Bass", 35, 0.62),
            Self::melodic_sf("Slap Bass 1", "Bass", 36, 0.62),
            Self::melodic_sf("Slap Bass 2", "Bass", 37, 0.62),
            Self::melodic_sf("Synth Bass 1", "Bass", 38, 0.55),
            Self::melodic_sf("Synth Bass 2", "Bass", 39, 0.55),
            // ── Guitars ───────────────────────────────────────────
            Self::melodic_sf("Nylon Guitar", "Guitars", 24, 0.58),
            Self::melodic_sf("Steel Guitar", "Guitars", 25, 0.58),
            Self::melodic_sf("Jazz Guitar", "Guitars", 26, 0.58),
            Self::melodic_sf("Clean Electric", "Guitars", 27, 0.58),
            Self::melodic_sf("Muted Guitar", "Guitars", 28, 0.58),
            Self::melodic_sf("Overdriven Guitar", "Guitars", 29, 0.58),
            Self::melodic_sf("Distortion Guitar", "Guitars", 30, 0.58),
            Self::melodic_sf("Guitar Harmonics", "Guitars", 31, 0.58),
            // ── Brass ─────────────────────────────────────────────
            Self::melodic_sf("Trumpet", "Brass", 56, 0.58),
            Self::melodic_sf("Trombone", "Brass", 57, 0.58),
            Self::melodic_sf("Tuba", "Brass", 58, 0.58),
            Self::melodic_sf("Muted Trumpet", "Brass", 59, 0.58),
            Self::melodic_sf("French Horn", "Brass", 60, 0.58),
            Self::melodic_sf("Brass Section", "Brass", 61, 0.58),
            Self::melodic_sf("Synth Brass 1", "Brass", 62, 0.58),
            Self::melodic_sf("Synth Brass 2", "Brass", 63, 0.58),
            Self::brass("Warm Horns"),
            // ── Wind / reeds ──────────────────────────────────────
            Self::melodic_sf("Soprano Sax", "Wind", 64, 0.58),
            Self::melodic_sf("Alto Sax", "Wind", 65, 0.58),
            Self::melodic_sf("Tenor Sax", "Wind", 66, 0.58),
            Self::melodic_sf("Baritone Sax", "Wind", 67, 0.58),
            Self::melodic_sf("Oboe", "Wind", 68, 0.58),
            Self::melodic_sf("English Horn", "Wind", 69, 0.58),
            Self::melodic_sf("Bassoon", "Wind", 70, 0.58),
            Self::melodic_sf("Clarinet", "Wind", 71, 0.58),
            Self::melodic_sf("Piccolo", "Wind", 72, 0.58),
            Self::melodic_sf("Concert Flute", "Wind", 73, 0.58),
            Self::melodic_sf("Recorder", "Wind", 74, 0.58),
            Self::melodic_sf("Pan Flute", "Wind", 75, 0.58),
            Self::melodic_sf("Blown Bottle", "Wind", 76, 0.58),
            Self::melodic_sf("Shakuhachi", "Wind", 77, 0.58),
            Self::melodic_sf("Whistle", "Wind", 78, 0.58),
            Self::melodic_sf("Ocarina", "Wind", 79, 0.58),
            Self::flute("Airy Wind"),
            Self::reed("Reed Ensemble"),
            // ── Strings / orchestra ───────────────────────────────
            Self::strings_sf("String Section", 48),
            Self::strings_sf("Velvet Ensemble", 49),
            Self::strings_sf("Cinema Strings", 44),
            Self::strings_sf("Pizzicato Strings", 45),
            Self::strings_sf("Harp", 46),
            Self::strings_sf("Timpani Orch", 47),
            Self::strings_sf("Solo Violin", 40),
            Self::strings_sf("Solo Viola", 41),
            Self::strings_sf("Solo Cello", 42),
            Self::strings_sf("Contrabass", 43),
            // ── Choir / voice ─────────────────────────────────────
            Self::melodic_sf("Choir Aahs", "Choir", 52, 0.58),
            Self::melodic_sf("Voice Oohs", "Choir", 53, 0.58),
            Self::melodic_sf("Synth Voice", "Choir", 54, 0.58),
            Self::melodic_sf("Orchestra Hit", "Choir", 55, 0.58),
            // ── Ethnic / world ────────────────────────────────────
            Self::melodic_sf("Sitar", "World", 104, 0.58),
            Self::melodic_sf("Banjo", "World", 105, 0.58),
            Self::melodic_sf("Shamisen", "World", 106, 0.58),
            Self::melodic_sf("Koto", "World", 107, 0.58),
            Self::melodic_sf("Kalimba", "World", 108, 0.58),
            Self::melodic_sf("Bagpipe", "World", 109, 0.58),
            Self::melodic_sf("Fiddle", "World", 110, 0.58),
            Self::melodic_sf("Shanai", "World", 111, 0.58),
            // ── FX / atmosphere ───────────────────────────────────
            Self::melodic_sf("Rain FX", "FX", 96, 0.58),
            Self::melodic_sf("Soundtrack", "FX", 97, 0.58),
            Self::melodic_sf("Crystal", "FX", 98, 0.58),
            Self::melodic_sf("Atmosphere", "FX", 99, 0.58),
            Self::melodic_sf("Brightness", "FX", 100, 0.58),
            Self::melodic_sf("Goblins", "FX", 101, 0.58),
            Self::melodic_sf("Echoes", "FX", 102, 0.58),
            Self::melodic_sf("Sci-Fi", "FX", 103, 0.58),
            // ── Synths (utility) ──────────────────────────────────
            Self::sine("Glow Bell"),
            Self::melodic_sf("Ice Rain", "Synths", 96, 0.58),
            Self::melodic_sf("Poly Synth", "Synths", 90, 0.58),
            // ── Drums ─────────────────────────────────────────────
            Self::drum_kit("Standard Kit", 0),
            Self::drum_kit("Room Kit", 8),
            Self::drum_kit("Power Kit", 16),
            Self::drum_kit("Electronic Kit", 24),
            Self::drum_kit("Analog 808 Kit", 25),
            Self::drum_kit("Jazz Kit", 32),
            Self::drum_kit("Brush Kit", 40),
            Self::drum_kit("Orchestra Kit", 48),
            // Tuned perc + stubs
            Self::perc_tuned("Timpani"),
            Self::perc_tuned("Deep Tom"),
            Self::sampler_stub("Kick Stub"),
            Self::sampler_stub("Snare Stub"),
            Self::sampler_stub("Hat Stub"),
        ]
    }
}
