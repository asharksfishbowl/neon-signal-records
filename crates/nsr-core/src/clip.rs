use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::InstrumentId;

/// Unique clip identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ClipId(pub Uuid);

impl ClipId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for ClipId {
    fn default() -> Self {
        Self::new()
    }
}

/// What a session clip contains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClipKind {
    Midi,
    Audio,
    Empty,
}

/// A launchable session clip (one cell in the scenes × tracks grid).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Clip {
    pub id: ClipId,
    pub name: String,
    pub kind: ClipKind,
    /// Length in beats (session loop length).
    pub length_beats: f32,
    /// Optional instrument binding for MIDI clips.
    pub instrument: Option<InstrumentId>,
    /// Color tag as RGB (defaults to brand purple tint).
    pub color: [u8; 3],
    /// Whether this clip is currently armed / playing in the session.
    pub is_playing: bool,
    /// Simple note pattern stub (MIDI note numbers) for demo launch.
    pub notes: Vec<u8>,
}

impl Clip {
    pub fn empty(name: impl Into<String>) -> Self {
        Self {
            id: ClipId::new(),
            name: name.into(),
            kind: ClipKind::Empty,
            length_beats: 4.0,
            instrument: None,
            color: [0x40, 0x40, 0x48],
            is_playing: false,
            notes: Vec::new(),
        }
    }

    pub fn midi(
        name: impl Into<String>,
        instrument: InstrumentId,
        notes: Vec<u8>,
        color: [u8; 3],
    ) -> Self {
        Self {
            id: ClipId::new(),
            name: name.into(),
            kind: ClipKind::Midi,
            length_beats: 4.0,
            instrument: Some(instrument),
            color,
            is_playing: false,
            notes,
        }
    }

    pub fn is_empty(&self) -> bool {
        matches!(self.kind, ClipKind::Empty) || self.notes.is_empty() && self.kind != ClipKind::Audio
    }
}
