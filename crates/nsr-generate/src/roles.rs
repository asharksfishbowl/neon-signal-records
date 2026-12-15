//! Shared Generate roles / scale kinds (desktop UI + WASM).

use serde::{Deserialize, Serialize};

/// What a band track should play in the arrangement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TrackRole {
    #[default]
    Melody,
    Harmony,
    Bass,
    Drums,
}

impl TrackRole {
    pub fn label(self) -> &'static str {
        match self {
            Self::Melody => "Melody",
            Self::Harmony => "Harmony",
            Self::Bass => "Bass",
            Self::Drums => "Drums",
        }
    }

    pub fn all() -> [Self; 4] {
        [Self::Melody, Self::Harmony, Self::Bass, Self::Drums]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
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
    pub fn label(self) -> &'static str {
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

    pub fn is_minor(self) -> bool {
        matches!(
            self,
            Self::Minor | Self::Dorian | Self::Phrygian | Self::HarmonicMinor
        )
    }
}

use crate::styles::GenerateStyle;

/// Song-facing slice of desktop `GenerateState` (seed / style / key).
#[derive(Debug, Clone)]
pub struct SongState {
    pub seed: u32,
    pub style: GenerateStyle,
    pub root: u8,
    pub scale: ScaleKind,
}

impl Default for SongState {
    fn default() -> Self {
        Self {
            seed: 1,
            style: GenerateStyle::default(),
            root: 9,
            scale: ScaleKind::Minor,
        }
    }
}

/// Wire format for the mobile WASM entry point.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SongGenerateInput {
    pub seed: u32,
    pub style_label: String,
    pub root: u8,
    pub scale: ScaleKind,
    pub surprise: bool,
}
