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

/// Built-in instrument families for the starter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InstrumentKind {
    SineSynth,
    SawSynth,
    SamplerStub,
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
}

impl InstrumentPreset {
    pub fn sine(name: impl Into<String>) -> Self {
        Self {
            id: InstrumentId::new(),
            name: name.into(),
            kind: InstrumentKind::SineSynth,
            category: "Synths".into(),
            gain: 0.35,
        }
    }

    pub fn saw(name: impl Into<String>) -> Self {
        Self {
            id: InstrumentId::new(),
            name: name.into(),
            kind: InstrumentKind::SawSynth,
            category: "Synths".into(),
            gain: 0.28,
        }
    }

    pub fn sampler_stub(name: impl Into<String>) -> Self {
        Self {
            id: InstrumentId::new(),
            name: name.into(),
            kind: InstrumentKind::SamplerStub,
            category: "Drums".into(),
            gain: 0.5,
        }
    }

    /// Factory presets shipped with Neon Signal Records.
    pub fn factory_bank() -> Vec<Self> {
        vec![
            Self::sine("Neon Pad"),
            Self::saw("Signal Lead"),
            Self::saw("Sunset Bass"),
            Self::sine("Glow Bell"),
            Self::sampler_stub("Kick Stub"),
            Self::sampler_stub("Snare Stub"),
        ]
    }
}
