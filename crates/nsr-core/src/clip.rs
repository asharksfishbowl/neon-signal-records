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

/// Ableton-style follow action after the clip plays for `follow_time_beats`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FollowAction {
    #[default]
    None,
    /// Launch the next scene on this track.
    Next,
    /// Launch the previous scene on this track.
    Prev,
    /// Stop this track.
    Stop,
    /// Random other non-empty clip on this track.
    Random,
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
    /// Primary note pattern (MIDI note numbers; 0 = rest) for the step sequencer.
    pub notes: Vec<u8>,
    /// Extra simultaneous hits per step (layered drums). Index-aligned with `notes`.
    #[serde(default)]
    pub poly: Vec<Vec<u8>>,
    #[serde(default)]
    pub follow_action: FollowAction,
    /// How long (beats) before follow action fires. 0 = one clip length.
    #[serde(default)]
    pub follow_time_beats: f32,
    /// Filesystem path for Audio clips (WAV).
    #[serde(default)]
    pub audio_path: Option<String>,
    /// Source tempo used for warping (Ableton-style).
    #[serde(default = "default_warp_bpm")]
    pub warp_bpm: f32,
    /// When true, playback rate tracks project tempo / warp_bpm.
    #[serde(default)]
    pub warp_enabled: bool,
    /// Per-step velocity (1–127). Missing or 0 = 100. Index-aligned with `notes`.
    #[serde(default)]
    pub velocities: Vec<u8>,
    /// Per-step gate length in steps (0/1 = one step). Following rests sustain.
    #[serde(default)]
    pub holds: Vec<u8>,
    /// MPC-style swing percent for odd steps (50 = straight, 66 = triplet). 0 = straight.
    #[serde(default)]
    pub swing: f32,
    /// Steps per swung unit: 1 = 16th swing, 2 = 8th swing (jazz / shuffle).
    #[serde(default)]
    pub swing_unit: u8,
}

fn default_warp_bpm() -> f32 {
    120.0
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
            poly: Vec::new(),
            follow_action: FollowAction::None,
            follow_time_beats: 0.0,
            audio_path: None,
            warp_bpm: 120.0,
            warp_enabled: false,
            velocities: Vec::new(),
            holds: Vec::new(),
            swing: 0.0,
            swing_unit: 1,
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
            poly: Vec::new(),
            follow_action: FollowAction::None,
            follow_time_beats: 0.0,
            audio_path: None,
            warp_bpm: 120.0,
            warp_enabled: false,
            velocities: Vec::new(),
            holds: Vec::new(),
            swing: 0.0,
            swing_unit: 1,
        }
    }

    /// MIDI clip with layered simultaneous hits (full drum beats).
    pub fn midi_poly(
        name: impl Into<String>,
        instrument: InstrumentId,
        steps: Vec<Vec<u8>>,
        color: [u8; 3],
    ) -> Self {
        let (notes, poly) = split_poly_steps(&steps);
        Self {
            id: ClipId::new(),
            name: name.into(),
            kind: ClipKind::Midi,
            length_beats: 4.0,
            instrument: Some(instrument),
            color,
            is_playing: false,
            notes,
            poly,
            follow_action: FollowAction::None,
            follow_time_beats: 0.0,
            audio_path: None,
            warp_bpm: 120.0,
            warp_enabled: false,
            velocities: Vec::new(),
            holds: Vec::new(),
            swing: 0.0,
            swing_unit: 1,
        }
    }

    pub fn audio(name: impl Into<String>, path: impl Into<String>, length_beats: f32) -> Self {
        Self {
            id: ClipId::new(),
            name: name.into(),
            kind: ClipKind::Audio,
            length_beats: length_beats.max(0.25),
            instrument: None,
            color: [0x4d, 0x7c, 0xff],
            is_playing: false,
            notes: Vec::new(),
            poly: Vec::new(),
            follow_action: FollowAction::None,
            follow_time_beats: 0.0,
            audio_path: Some(path.into()),
            warp_bpm: 120.0,
            warp_enabled: true,
            velocities: Vec::new(),
            holds: Vec::new(),
            swing: 0.0,
            swing_unit: 1,
        }
    }

    pub fn is_empty(&self) -> bool {
        match self.kind {
            ClipKind::Empty => true,
            ClipKind::Audio => self.audio_path.as_ref().map(|p| p.is_empty()).unwrap_or(true),
            ClipKind::Midi => self.notes.is_empty(),
        }
    }

    pub fn become_audio(&mut self, name: impl Into<String>, path: impl Into<String>) {
        self.name = name.into();
        self.kind = ClipKind::Audio;
        self.audio_path = Some(path.into());
        self.notes.clear();
        self.poly.clear();
        self.velocities.clear();
        self.holds.clear();
        self.instrument = None;
        self.color = [0x4d, 0x7c, 0xff];
        self.warp_enabled = true;
        if self.length_beats < 0.25 {
            self.length_beats = 4.0;
        }
    }

    /// All MIDI notes sounding on a step (primary + layered).
    pub fn hits_at(&self, step: usize) -> Vec<u8> {
        let mut out = Vec::new();
        if let Some(&n) = self.notes.get(step) {
            if n != 0 {
                out.push(n);
            }
        }
        if let Some(extra) = self.poly.get(step) {
            for &n in extra {
                if n != 0 && !out.contains(&n) {
                    out.push(n);
                }
            }
        }
        out
    }

    /// Turn an empty (or existing) slot into a MIDI clip with the given pattern.
    pub fn become_midi(
        &mut self,
        name: impl Into<String>,
        instrument: InstrumentId,
        notes: Vec<u8>,
        color: [u8; 3],
    ) {
        self.name = name.into();
        self.kind = ClipKind::Midi;
        self.instrument = Some(instrument);
        self.notes = notes;
        self.poly.clear();
        self.velocities.clear();
        self.holds.clear();
        self.color = color;
        if self.length_beats < 0.25 {
            self.length_beats = 4.0;
        }
    }

    /// Velocity for a step (1–127), defaulting to 100.
    pub fn velocity_at(&self, step: usize) -> u8 {
        match self.velocities.get(step).copied() {
            Some(v) if v > 0 => v.min(127),
            _ => 100,
        }
    }

    /// Gate length (steps) for a step, at least 1.
    pub fn hold_at(&self, step: usize) -> u8 {
        self.holds.get(step).copied().unwrap_or(1).max(1)
    }

    /// Set per-step feel (velocity, gate length) and swing for the current pattern.
    pub fn set_feel(&mut self, velocities: Vec<u8>, holds: Vec<u8>, swing: f32) {
        self.velocities = velocities;
        self.holds = holds;
        self.swing = swing;
    }

    /// Set a layered drum/melody pattern (each step = 0+ MIDI notes).
    pub fn set_poly_steps(&mut self, steps: Vec<Vec<u8>>) {
        let (notes, poly) = split_poly_steps(&steps);
        self.notes = notes;
        self.poly = poly;
        self.velocities.clear();
        self.holds.clear();
        if self.kind == ClipKind::Empty && !self.notes.is_empty() {
            self.kind = ClipKind::Midi;
        }
    }

    /// Set the full step pattern (0 = rest). Clears layered hits.
    pub fn set_notes(&mut self, notes: Vec<u8>) {
        self.notes = notes;
        self.poly.clear();
        self.velocities.clear();
        self.holds.clear();
        if self.kind == ClipKind::Empty && !self.notes.is_empty() {
            self.kind = ClipKind::Midi;
        }
    }

    pub fn set_note_at(&mut self, index: usize, note: u8) -> bool {
        if let Some(slot) = self.notes.get_mut(index) {
            *slot = note;
            if let Some(extra) = self.poly.get_mut(index) {
                extra.clear();
            }
            true
        } else {
            false
        }
    }

    pub fn insert_step(&mut self, index: usize, note: u8) {
        let i = index.min(self.notes.len());
        self.notes.insert(i, note);
        if i <= self.poly.len() {
            self.poly.insert(i.min(self.poly.len()), Vec::new());
        }
        if i < self.velocities.len() {
            self.velocities.insert(i, 0);
        }
        if i < self.holds.len() {
            self.holds.insert(i, 1);
        }
        if self.kind == ClipKind::Empty {
            self.kind = ClipKind::Midi;
        }
    }

    pub fn push_step(&mut self, note: u8) {
        self.notes.push(note);
        self.poly.push(Vec::new());
        if self.kind == ClipKind::Empty {
            self.kind = ClipKind::Midi;
        }
    }

    pub fn remove_step(&mut self, index: usize) -> Option<u8> {
        if index < self.notes.len() {
            if index < self.poly.len() {
                self.poly.remove(index);
            }
            if index < self.velocities.len() {
                self.velocities.remove(index);
            }
            if index < self.holds.len() {
                self.holds.remove(index);
            }
            Some(self.notes.remove(index))
        } else {
            None
        }
    }

    pub fn clear_notes(&mut self) {
        self.notes.clear();
        self.poly.clear();
        self.velocities.clear();
        self.holds.clear();
    }
}

/// Split layered steps into primary `notes` + remaining `poly`.
pub fn split_poly_steps(steps: &[Vec<u8>]) -> (Vec<u8>, Vec<Vec<u8>>) {
    let mut notes = Vec::with_capacity(steps.len());
    let mut poly = Vec::with_capacity(steps.len());
    for step in steps {
        let mut iter = step.iter().copied().filter(|&n| n != 0);
        let primary = iter.next().unwrap_or(0);
        notes.push(primary);
        poly.push(iter.collect());
    }
    (notes, poly)
}
