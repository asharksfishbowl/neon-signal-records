use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{Clip, InstrumentId, PluginSlot, TrackAutomation};

/// Unique track identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TrackId(pub Uuid);

impl TrackId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for TrackId {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrackKind {
    Midi,
    Audio,
    Return,
    Master,
    /// Folder / group — mute & solo cascade to `child_indices`.
    Group,
}

/// Ableton-style instrument / mixer macros on a track.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackControls {
    /// Stereo pan −1 (L) … +1 (R).
    #[serde(default)]
    pub pan: f32,
    /// Extra instrument gain (0…1.5).
    #[serde(default = "default_tone_gain")]
    pub tone_gain: f32,
    /// Attack softness 0 (snappy) … 1 (slow).
    #[serde(default = "default_mid")]
    pub attack: f32,
    /// Hammer / pluck hardness 0 (soft) … 1 (hard/bright).
    #[serde(default = "default_mid")]
    pub hardness: f32,
    /// Timbre brightness 0 (dark) … 1 (bright).
    #[serde(default = "default_bright")]
    pub brightness: f32,
    /// Note release 0 (short) … 1 (long).
    #[serde(default = "default_mid")]
    pub release: f32,
    /// Filter / tone cutoff macro 0…1.
    #[serde(default = "default_bright")]
    pub cutoff: f32,
    /// Resonance macro 0…1.
    #[serde(default)]
    pub resonance: f32,
}

fn default_tone_gain() -> f32 {
    1.0
}
fn default_mid() -> f32 {
    0.45
}
fn default_bright() -> f32 {
    0.55
}

impl Default for TrackControls {
    fn default() -> Self {
        Self {
            pan: 0.0,
            tone_gain: 1.0,
            attack: 0.35,
            hardness: 0.45,
            brightness: 0.55,
            release: 0.45,
            cutoff: 0.65,
            resonance: 0.15,
        }
    }
}

/// A vertical column in the Session View.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub id: TrackId,
    pub name: String,
    pub kind: TrackKind,
    /// One clip per scene (aligned by scene index).
    pub clips: Vec<Clip>,
    pub instrument: Option<InstrumentId>,
    pub device_rack: Vec<PluginSlot>,
    pub volume: f32,
    pub muted: bool,
    pub solo: bool,
    pub armed: bool,
    /// Mixer + instrument dials (pan, attack, hardness, …).
    #[serde(default)]
    pub controls: TrackControls,
    /// Send amounts toward each Return track (indexed by return-slot order).
    #[serde(default)]
    pub sends: Vec<f32>,
    /// Volume / pan automation.
    #[serde(default)]
    pub automation: TrackAutomation,
    /// For Group tracks: indices of member tracks in the project.
    #[serde(default)]
    pub child_indices: Vec<usize>,
    /// Optional parent group track index.
    #[serde(default)]
    pub group_parent: Option<usize>,
    /// Playback octave, from -3 to 3. Clip notes stay as written.
    #[serde(default)]
    pub octave: i8,
}

impl Track {
    pub fn midi(name: impl Into<String>, scenes: usize) -> Self {
        let clips = (0..scenes)
            .map(|i| Clip::empty(format!("Slot {}", i + 1)))
            .collect();
        Self {
            id: TrackId::new(),
            name: name.into(),
            kind: TrackKind::Midi,
            clips,
            instrument: None,
            device_rack: Vec::new(),
            volume: 1.0,
            muted: false,
            solo: false,
            armed: false,
            controls: TrackControls::default(),
            sends: Vec::new(),
            automation: TrackAutomation::default(),
            child_indices: Vec::new(),
            group_parent: None,
            octave: 0,
        }
    }

    /// Shift a written note by this track's octave. `None` if it leaves MIDI range.
    /// Drum-kit notes are returned unchanged, because the note picks the drum.
    pub fn shift_note(&self, note: u8, drums: bool) -> Option<u8> {
        if note == 0 {
            return None;
        }
        if drums {
            return Some(note);
        }
        let shifted = note as i16 + self.octave.clamp(-3, 3) as i16 * 12;
        (1..=127).contains(&shifted).then_some(shifted as u8)
    }

    /// Return / send bus — receives sends from other tracks.
    pub fn return_track(name: impl Into<String>, scenes: usize) -> Self {
        let mut t = Self::midi(name, scenes);
        t.kind = TrackKind::Return;
        t.volume = 0.85;
        t
    }

    pub fn group(name: impl Into<String>, scenes: usize) -> Self {
        let mut t = Self::midi(name, scenes);
        t.kind = TrackKind::Group;
        t.volume = 1.0;
        t
    }

    pub fn audio_track(name: impl Into<String>, scenes: usize) -> Self {
        let mut t = Self::midi(name, scenes);
        t.kind = TrackKind::Audio;
        t
    }

    pub fn clip_mut(&mut self, scene_index: usize) -> Option<&mut Clip> {
        self.clips.get_mut(scene_index)
    }

    pub fn clip(&self, scene_index: usize) -> Option<&Clip> {
        self.clips.get(scene_index)
    }

    pub fn is_return(&self) -> bool {
        self.kind == TrackKind::Return
    }

    pub fn is_group(&self) -> bool {
        self.kind == TrackKind::Group
    }
}
