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
        Self::make(
            name,
            InstrumentKind::SineSynth,
            "Synths",
            crate::instrument_gains::GAIN_SINE,
        )
    }

    pub fn saw(name: impl Into<String>) -> Self {
        Self::make(
            name,
            InstrumentKind::SawSynth,
            "Synths",
            crate::instrument_gains::GAIN_SAW,
        )
    }

    pub fn sampler_stub(name: impl Into<String>) -> Self {
        Self::make(
            name,
            InstrumentKind::SamplerStub,
            "Percussion",
            crate::instrument_gains::GAIN_SAMPLER_STUB,
        )
    }

    pub fn drum_kit(name: impl Into<String>, program: u8) -> Self {
        let mut p = Self::make(
            name,
            InstrumentKind::DrumKit,
            "Drums",
            crate::instrument_gains::drum_kit(program),
        );
        p.drum_program = program;
        p
    }

    pub fn grand_piano(name: impl Into<String>) -> Self {
        Self::make(
            name,
            InstrumentKind::GrandPiano,
            "Keys",
            crate::instrument_gains::GAIN_GRAND_PIANO,
        )
    }

    pub fn electric_piano(name: impl Into<String>) -> Self {
        Self::make(
            name,
            InstrumentKind::ElectricPiano,
            "Keys",
            crate::instrument_gains::GAIN_ELECTRIC_PIANO,
        )
    }

    pub fn organ(name: impl Into<String>) -> Self {
        Self::make(
            name,
            InstrumentKind::Organ,
            "Keys",
            crate::instrument_gains::GAIN_ORGAN,
        )
    }

    pub fn clav(name: impl Into<String>) -> Self {
        Self::make(
            name,
            InstrumentKind::Clav,
            "Keys",
            crate::instrument_gains::GAIN_CLAV,
        )
    }

    pub fn brass(name: impl Into<String>) -> Self {
        Self::make(
            name,
            InstrumentKind::Brass,
            "Brass",
            crate::instrument_gains::GAIN_BRASS,
        )
    }

    pub fn strings(name: impl Into<String>) -> Self {
        Self::strings_sf(name, 48)
    }

    /// Sampled FluidR3 strings / orchestra (GM melodic program).
    pub fn strings_sf(name: impl Into<String>, program: u8) -> Self {
        let mut p = Self::make(
            name,
            InstrumentKind::Strings,
            "Strings",
            crate::instrument_gains::melodic_sf(program),
        );
        p.sf_program = program;
        p
    }

    pub fn flute(name: impl Into<String>) -> Self {
        Self::make(
            name,
            InstrumentKind::WindFlute,
            "Wind",
            crate::instrument_gains::GAIN_FLUTE,
        )
    }

    pub fn reed(name: impl Into<String>) -> Self {
        Self::make(
            name,
            InstrumentKind::WindReed,
            "Wind",
            crate::instrument_gains::GAIN_REED,
        )
    }

    pub fn perc_tuned(name: impl Into<String>) -> Self {
        Self::make(
            name,
            InstrumentKind::PercussionTuned,
            "Percussion",
            crate::instrument_gains::GAIN_PERC_TUNED,
        )
    }

    /// General-MIDI melodic SoundFont preset (leads, pads, bass, guitars…).
    ///
    /// `gain` is kept for call-site compatibility but calibrated table wins
    /// so FluidR3 programs share a smooth base level.
    pub fn melodic_sf(
        name: impl Into<String>,
        category: impl Into<String>,
        program: u8,
        _gain: f32,
    ) -> Self {
        let mut p = Self::make(
            name,
            InstrumentKind::MelodicSf,
            category,
            crate::instrument_gains::melodic_sf(program),
        );
        p.sf_program = program;
        p
    }

    /// Sampled electric / finger bass (FreePats Yamaha RBX WAVs).
    pub fn electric_bass(name: impl Into<String>) -> Self {
        Self::electric_bass_prog(name, 33)
    }

    /// Electric bass; `program` picks finger (32/33/35) vs pick (34) articulation.
    pub fn electric_bass_prog(name: impl Into<String>, program: u8) -> Self {
        let mut p = Self::make(
            name,
            InstrumentKind::ElectricBass,
            "Bass",
            crate::instrument_gains::GAIN_ELECTRIC_BASS,
        );
        p.sf_program = program;
        p
    }

    /// Resolved GM program for SoundFont playback.
    ///
    /// Program 0 is Acoustic Grand Piano. Treating 0 as missing sent that
    /// preset to the MelodicSf default (square lead) and left the real piano quiet.
    pub fn resolved_sf_program(&self) -> u8 {
        self.sf_program
    }

    /// Factory presets — full GM melodic set + sampled bass/drums + aliases.
    pub fn factory_bank() -> Vec<Self> {
        let mut out = Vec::with_capacity(160);
        // ── Keys / procedural ─────────────────────────────
        out.push(Self::grand_piano("Grand Piano"));
        out.push(Self::electric_piano("Neon Rhodes"));
        out.push(Self::organ("Drawbar Organ Live"));
        out.push(Self::clav("Clav Pulse"));
        out.push(Self::brass("Warm Horns"));
        out.push(Self::flute("Airy Wind"));
        out.push(Self::reed("Reed Ensemble"));
        out.push(Self::sine("Neon Pad"));
        out.push(Self::sine("Glow Bell"));
        out.push(Self::saw("Signal Lead"));
        // ── Sampled electric bass (FreePats) ─────────────
        out.push(Self::electric_bass_prog("Neon Finger Bass", 33));
        out.push(Self::electric_bass_prog("Round Jazz Bass", 32));
        out.push(Self::electric_bass_prog("Sunset Bass", 34));
        out.push(Self::electric_bass_prog("Fretless Glow", 35));
        // ── Full General MIDI melodic bank (FluidR3) ─────
        out.push(Self::melodic_sf("Acoustic Grand Piano", "Keys", 0, 0.58));
        out.push(Self::melodic_sf("Bright Acoustic Piano", "Keys", 1, 0.58));
        out.push(Self::melodic_sf("Electric Grand Piano", "Keys", 2, 0.58));
        out.push(Self::melodic_sf("Honky-Tonk Piano", "Keys", 3, 0.58));
        out.push(Self::melodic_sf("Electric Piano 1", "Keys", 4, 0.58));
        out.push(Self::melodic_sf("Electric Piano 2", "Keys", 5, 0.58));
        out.push(Self::melodic_sf("Harpsichord", "Keys", 6, 0.58));
        out.push(Self::melodic_sf("Clavinet", "Keys", 7, 0.58));
        out.push(Self::melodic_sf("Celesta", "Mallets", 8, 0.58));
        out.push(Self::melodic_sf("Glockenspiel", "Mallets", 9, 0.58));
        out.push(Self::melodic_sf("Music Box", "Mallets", 10, 0.58));
        out.push(Self::melodic_sf("Vibraphone", "Mallets", 11, 0.58));
        out.push(Self::melodic_sf("Marimba", "Mallets", 12, 0.58));
        out.push(Self::melodic_sf("Xylophone", "Mallets", 13, 0.58));
        out.push(Self::melodic_sf("Tubular Bells", "Mallets", 14, 0.58));
        out.push(Self::melodic_sf("Dulcimer", "Mallets", 15, 0.58));
        out.push(Self::melodic_sf("Drawbar Organ", "Keys", 16, 0.58));
        out.push(Self::melodic_sf("Percussive Organ", "Keys", 17, 0.58));
        out.push(Self::melodic_sf("Rock Organ", "Keys", 18, 0.58));
        out.push(Self::melodic_sf("Church Organ", "Keys", 19, 0.58));
        out.push(Self::melodic_sf("Reed Organ", "Keys", 20, 0.58));
        out.push(Self::melodic_sf("Accordion", "Keys", 21, 0.58));
        out.push(Self::melodic_sf("Harmonica", "Keys", 22, 0.58));
        out.push(Self::melodic_sf("Tango Accordion", "Keys", 23, 0.58));
        out.push(Self::melodic_sf("Nylon Guitar", "Guitars", 24, 0.58));
        out.push(Self::melodic_sf("Steel Guitar", "Guitars", 25, 0.58));
        out.push(Self::melodic_sf("Jazz Guitar", "Guitars", 26, 0.58));
        out.push(Self::melodic_sf("Clean Electric Guitar", "Guitars", 27, 0.58));
        out.push(Self::melodic_sf("Muted Guitar", "Guitars", 28, 0.58));
        out.push(Self::melodic_sf("Overdriven Guitar", "Guitars", 29, 0.58));
        out.push(Self::melodic_sf("Distortion Guitar", "Guitars", 30, 0.58));
        out.push(Self::melodic_sf("High-Gain Guitar", "Guitars", 30, 0.58));
        out.push(Self::melodic_sf("Guitar Harmonics", "Guitars", 31, 0.58));
        out.push(Self::melodic_sf("Acoustic Bass", "Bass", 32, 0.64));
        out.push(Self::melodic_sf("Finger Bass", "Bass", 33, 0.64));
        out.push(Self::melodic_sf("Pick Bass", "Bass", 34, 0.64));
        out.push(Self::melodic_sf("Fretless Bass", "Bass", 35, 0.64));
        out.push(Self::melodic_sf("Slap Bass 1", "Bass", 36, 0.64));
        out.push(Self::melodic_sf("Slap Bass 2", "Bass", 37, 0.64));
        out.push(Self::melodic_sf("Synth Bass 1", "Bass", 38, 0.64));
        out.push(Self::melodic_sf("Synth Bass 2", "Bass", 39, 0.64));
        out.push(Self::melodic_sf("Solo Violin", "Strings", 40, 0.58));
        out.push(Self::melodic_sf("Solo Viola", "Strings", 41, 0.58));
        out.push(Self::melodic_sf("Solo Cello", "Strings", 42, 0.58));
        out.push(Self::melodic_sf("Contrabass", "Strings", 43, 0.58));
        out.push(Self::melodic_sf("Tremolo Strings", "Strings", 44, 0.58));
        out.push(Self::melodic_sf("Pizzicato Strings", "Strings", 45, 0.58));
        out.push(Self::melodic_sf("Orchestral Harp", "Strings", 46, 0.58));
        // GM places program 47 after harp, but timpani is tuned percussion.
        out.push(Self::melodic_sf("Timpani Orch", "Percussion", 47, 0.58));
        out.push(Self::melodic_sf("String Ensemble 1", "Strings", 48, 0.58));
        out.push(Self::melodic_sf("String Ensemble 2", "Strings", 49, 0.58));
        out.push(Self::melodic_sf("Synth Strings 1", "Strings", 50, 0.58));
        out.push(Self::melodic_sf("Synth Strings 2", "Strings", 51, 0.58));
        out.push(Self::melodic_sf("Choir Aahs", "Choir", 52, 0.58));
        out.push(Self::melodic_sf("Voice Oohs", "Choir", 53, 0.58));
        out.push(Self::melodic_sf("Synth Voice", "Choir", 54, 0.58));
        out.push(Self::melodic_sf("Orchestra Hit", "Choir", 55, 0.58));
        out.push(Self::melodic_sf("Trumpet", "Brass", 56, 0.58));
        out.push(Self::melodic_sf("Trombone", "Brass", 57, 0.58));
        out.push(Self::melodic_sf("Tuba", "Brass", 58, 0.58));
        out.push(Self::melodic_sf("Muted Trumpet", "Brass", 59, 0.58));
        out.push(Self::melodic_sf("French Horn", "Brass", 60, 0.58));
        out.push(Self::melodic_sf("Brass Section", "Brass", 61, 0.58));
        out.push(Self::melodic_sf("Synth Brass 1", "Brass", 62, 0.58));
        out.push(Self::melodic_sf("Synth Brass 2", "Brass", 63, 0.58));
        out.push(Self::melodic_sf("Soprano Sax", "Wind", 64, 0.58));
        out.push(Self::melodic_sf("Alto Sax", "Wind", 65, 0.58));
        out.push(Self::melodic_sf("Tenor Sax", "Wind", 66, 0.58));
        out.push(Self::melodic_sf("Baritone Sax", "Wind", 67, 0.58));
        out.push(Self::melodic_sf("Oboe", "Wind", 68, 0.58));
        out.push(Self::melodic_sf("English Horn", "Wind", 69, 0.58));
        out.push(Self::melodic_sf("Bassoon", "Wind", 70, 0.58));
        out.push(Self::melodic_sf("Clarinet", "Wind", 71, 0.58));
        out.push(Self::melodic_sf("Piccolo", "Wind", 72, 0.58));
        out.push(Self::melodic_sf("Concert Flute", "Wind", 73, 0.58));
        out.push(Self::melodic_sf("Recorder", "Wind", 74, 0.58));
        out.push(Self::melodic_sf("Pan Flute", "Wind", 75, 0.58));
        out.push(Self::melodic_sf("Blown Bottle", "Wind", 76, 0.58));
        out.push(Self::melodic_sf("Shakuhachi", "Wind", 77, 0.58));
        out.push(Self::melodic_sf("Whistle", "Wind", 78, 0.58));
        out.push(Self::melodic_sf("Ocarina", "Wind", 79, 0.58));
        out.push(Self::melodic_sf("Square Lead", "Leads", 80, 0.58));
        out.push(Self::melodic_sf("Saw Lead", "Leads", 81, 0.58));
        out.push(Self::melodic_sf("Calliope Lead", "Leads", 82, 0.58));
        out.push(Self::melodic_sf("Chiff Lead", "Leads", 83, 0.58));
        out.push(Self::melodic_sf("Charang Lead", "Leads", 84, 0.58));
        out.push(Self::melodic_sf("Voice Lead", "Leads", 85, 0.58));
        out.push(Self::melodic_sf("Fifths Lead", "Leads", 86, 0.58));
        out.push(Self::melodic_sf("Bass + Lead", "Leads", 87, 0.58));
        out.push(Self::melodic_sf("New Age Pad", "Pads", 88, 0.58));
        out.push(Self::melodic_sf("Warm Pad", "Pads", 89, 0.58));
        out.push(Self::melodic_sf("Poly Synth Pad", "Pads", 90, 0.58));
        out.push(Self::melodic_sf("Choir Pad", "Pads", 91, 0.58));
        out.push(Self::melodic_sf("Bowed Pad", "Pads", 92, 0.58));
        out.push(Self::melodic_sf("Metallic Pad", "Pads", 93, 0.58));
        out.push(Self::melodic_sf("Halo Pad", "Pads", 94, 0.58));
        out.push(Self::melodic_sf("Sweep Pad", "Pads", 95, 0.58));
        out.push(Self::melodic_sf("Rain FX", "FX", 96, 0.58));
        out.push(Self::melodic_sf("Soundtrack", "FX", 97, 0.58));
        out.push(Self::melodic_sf("Crystal", "FX", 98, 0.58));
        out.push(Self::melodic_sf("Atmosphere", "FX", 99, 0.58));
        out.push(Self::melodic_sf("Brightness", "FX", 100, 0.58));
        out.push(Self::melodic_sf("Goblins", "FX", 101, 0.58));
        out.push(Self::melodic_sf("Echoes", "FX", 102, 0.58));
        out.push(Self::melodic_sf("Sci-Fi", "FX", 103, 0.58));
        out.push(Self::melodic_sf("Sitar", "World", 104, 0.58));
        out.push(Self::melodic_sf("Banjo", "World", 105, 0.58));
        out.push(Self::melodic_sf("Shamisen", "World", 106, 0.58));
        out.push(Self::melodic_sf("Koto", "World", 107, 0.58));
        out.push(Self::melodic_sf("Kalimba", "World", 108, 0.58));
        out.push(Self::melodic_sf("Bagpipe", "World", 109, 0.58));
        out.push(Self::melodic_sf("Fiddle", "World", 110, 0.58));
        out.push(Self::melodic_sf("Shanai", "World", 111, 0.58));
        out.push(Self::melodic_sf("Tinkle Bell", "Percussion", 112, 0.58));
        out.push(Self::melodic_sf("Agogo", "Percussion", 113, 0.58));
        out.push(Self::melodic_sf("Steel Drums", "Percussion", 114, 0.58));
        out.push(Self::melodic_sf("Woodblock", "Percussion", 115, 0.58));
        out.push(Self::melodic_sf("Taiko Drum", "Percussion", 116, 0.58));
        out.push(Self::melodic_sf("Melodic Tom", "Percussion", 117, 0.58));
        out.push(Self::melodic_sf("Synth Drum", "Percussion", 118, 0.58));
        out.push(Self::melodic_sf("Reverse Cymbal", "Percussion", 119, 0.58));
        out.push(Self::melodic_sf("Guitar Fret Noise", "FX", 120, 0.58));
        out.push(Self::melodic_sf("Breath Noise", "FX", 121, 0.58));
        out.push(Self::melodic_sf("Seashore", "FX", 122, 0.58));
        out.push(Self::melodic_sf("Bird Tweet", "FX", 123, 0.58));
        out.push(Self::melodic_sf("Telephone Ring", "FX", 124, 0.58));
        out.push(Self::melodic_sf("Helicopter", "FX", 125, 0.58));
        out.push(Self::melodic_sf("Applause", "FX", 126, 0.58));
        out.push(Self::melodic_sf("Gunshot", "FX", 127, 0.58));
        out.push(Self::melodic_sf("Bright EP", "Keys", 5, 0.58));
        out.push(Self::melodic_sf("Hammond Rock", "Keys", 18, 0.58));
        out.push(Self::melodic_sf("Classical Guitar", "Guitars", 24, 0.58));
        out.push(Self::melodic_sf("Folk Acoustic", "Guitars", 25, 0.58));
        out.push(Self::melodic_sf("Clean Electric", "Guitars", 27, 0.58));
        out.push(Self::melodic_sf("Crunch Guitar", "Guitars", 29, 0.58));
        out.push(Self::melodic_sf("Metal Guitar", "Guitars", 30, 0.58));
        out.push(Self::melodic_sf("Fingered Bass GM", "Bass", 33, 0.64));
        out.push(Self::melodic_sf("Concert Violin", "Strings", 40, 0.58));
        out.push(Self::melodic_sf("Concert Cello", "Strings", 42, 0.58));
        out.push(Self::melodic_sf("Harp", "Strings", 46, 0.58));
        out.push(Self::melodic_sf("String Section", "Strings", 48, 0.58));
        out.push(Self::melodic_sf("Velvet Ensemble", "Strings", 49, 0.58));
        out.push(Self::melodic_sf("Cinema Strings", "Strings", 48, 0.58));
        out.push(Self::melodic_sf("Tremolo Cinema", "Strings", 44, 0.58));
        out.push(Self::melodic_sf("Solo Trumpet", "Brass", 56, 0.58));
        out.push(Self::melodic_sf("Warm Horns SF", "Brass", 61, 0.58));
        out.push(Self::melodic_sf("Jazz Alto Sax", "Wind", 65, 0.58));
        out.push(Self::melodic_sf("Jazz Tenor Sax", "Wind", 66, 0.58));
        out.push(Self::melodic_sf("Airy Flute", "Wind", 73, 0.58));
        out.push(Self::melodic_sf("Neon Solo", "Leads", 81, 0.58));
        out.push(Self::melodic_sf("Wire Lead", "Leads", 80, 0.58));
        out.push(Self::melodic_sf("Glass Pad", "Pads", 89, 0.58));
        // ── String-section kind (shared SF bus) ──────────
        out.push(Self::strings_sf("String Section Live", 48));
        out.push(Self::strings_sf("Velvet Ensemble Live", 49));
        out.push(Self::strings_sf("Cinema Strings Live", 48));
        out.push(Self::strings_sf("Pizzicato Live", 45));
        out.push(Self::strings_sf("Harp Live", 46));
        {
            out.push(Self::melodic_sf("Timpani Orch Live", "Percussion", 47, 0.58));
        }
        out.push(Self::strings_sf("Solo Violin Live", 40));
        out.push(Self::strings_sf("Solo Viola Live", 41));
        out.push(Self::strings_sf("Solo Cello Live", 42));
        out.push(Self::strings_sf("Contrabass Live", 43));
        // ── Drum kits (channel 10) — GM banks + style aliases ─
        out.push(Self::drum_kit("Standard Kit", 0));
        out.push(Self::drum_kit("Pop Kit", 0));
        out.push(Self::drum_kit("Boom-Bap Kit", 0));
        out.push(Self::drum_kit("Funk Kit", 0));
        out.push(Self::drum_kit("Tight Studio Kit", 0));
        out.push(Self::drum_kit("Room Kit", 8));
        out.push(Self::drum_kit("Live Room Kit", 8));
        out.push(Self::drum_kit("Latin Kit", 8));
        out.push(Self::drum_kit("Reggae Kit", 8));
        out.push(Self::drum_kit("Power Kit", 16));
        out.push(Self::drum_kit("Rock Kit", 16));
        out.push(Self::drum_kit("Metal Kit", 16));
        out.push(Self::drum_kit("Arena Kit", 16));
        out.push(Self::drum_kit("Breakbeat Kit", 16));
        out.push(Self::drum_kit("Electronic Kit", 24));
        out.push(Self::drum_kit("House Kit", 24));
        out.push(Self::drum_kit("Techno Kit", 24));
        out.push(Self::drum_kit("DnB Kit", 24));
        out.push(Self::drum_kit("Amapiano Kit", 24));
        out.push(Self::drum_kit("Analog 808 Kit", 25));
        out.push(Self::drum_kit("Trap Kit", 25));
        out.push(Self::drum_kit("Phonk Kit", 25));
        out.push(Self::drum_kit("Drill Kit", 25));
        out.push(Self::drum_kit("Dancehall Kit", 25));
        out.push(Self::drum_kit("Jazz Kit", 32));
        out.push(Self::drum_kit("Vintage Jazz Kit", 32));
        out.push(Self::drum_kit("Brush Kit", 40));
        out.push(Self::drum_kit("Brush Jazz Kit", 40));
        out.push(Self::drum_kit("Lo-Fi Kit", 40));
        out.push(Self::drum_kit("Orchestra Kit", 48));
        out.push(Self::drum_kit("Concert Perc Kit", 48));
        out.push(Self::drum_kit("Cinema Perc Kit", 48));
        out.push(Self::drum_kit("Marching Kit", 48));
        out.push(Self::drum_kit("SFX Kit", 56));
        out.push(Self::drum_kit("World Perc Kit", 56));
        out.push(Self::drum_kit("Cinematic Hits Kit", 56));
        // Tuned / stub hits (also under Drums)
        // GM program 47 so desktop playback uses the FluidR3 timpani, not the procedural mallet.
        out.push(Self::melodic_sf("Timpani", "Percussion", 47, 0.58));
        let mut tom = Self::perc_tuned("Deep Tom");
        tom.category = "Drums".into();
        out.push(tom);
        let mut kick = Self::sampler_stub("Kick Stub");
        kick.category = "Drums".into();
        out.push(kick);
        let mut snare = Self::sampler_stub("Snare Stub");
        snare.category = "Drums".into();
        out.push(snare);
        let mut hat = Self::sampler_stub("Hat Stub");
        hat.category = "Drums".into();
        out.push(hat);
        // Melodic percussion that reads as drums in the rack
        out.push(Self::melodic_sf("Steel Pan Kit", "Drums", 114, 0.58));
        out.push(Self::melodic_sf("Taiko Ensemble", "Drums", 116, 0.58));
        out.push(Self::melodic_sf("Melodic Toms", "Drums", 117, 0.58));
        out.push(Self::melodic_sf("Synth Perc", "Drums", 118, 0.58));
        out.push(Self::melodic_sf("Agogo Bells", "Drums", 113, 0.58));
        out.push(Self::melodic_sf("Woodblock Hits", "Drums", 115, 0.58));
        // Metal Kit shares Power-kit samples; a named gain bump makes generated metal hit harder.
        for preset in &mut out {
            if preset.name == "Metal Kit" {
                preset.gain = (preset.gain * 1.42).min(0.40);
            } else if preset.name == "High-Gain Guitar" {
                preset.gain = (preset.gain * 1.10).min(0.46);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acoustic_grand_keeps_program_zero() {
        let preset = InstrumentPreset::melodic_sf("Acoustic Grand Piano", "Keys", 0, 0.58);
        assert_eq!(preset.sf_program, 0);
        assert_eq!(preset.resolved_sf_program(), 0);
        let grand = InstrumentPreset::grand_piano("Grand Piano");
        assert_eq!(grand.resolved_sf_program(), 0);
    }
}
