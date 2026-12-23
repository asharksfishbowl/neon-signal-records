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

    // ───────────── Clip editor operations ─────────────

    /// Length of one step in beats.
    pub fn step_beats(&self) -> f32 {
        self.length_beats.max(0.25) / self.notes.len().max(1) as f32
    }

    /// Pad every per-step lane to the same length so edits stay aligned.
    fn align_lanes(&mut self) {
        let n = self.notes.len();
        self.poly.resize(n, Vec::new());
        self.velocities.resize(n, 0);
        self.holds.resize(n, 1);
    }

    fn set_hits(&mut self, step: usize, mut hits: Vec<u8>) {
        hits.sort_unstable();
        hits.dedup();
        let mut hits = hits.into_iter().filter(|&n| n != 0);
        self.notes[step] = hits.next().unwrap_or(0);
        self.poly[step] = hits.collect();
    }

    /// Add `note` at `step`. A step that already has notes keeps its own length
    /// and velocity, because notes that start together share them.
    pub fn add_note(&mut self, step: usize, note: u8, hold: u8) -> bool {
        if step >= self.notes.len() || note == 0 || note > 127 {
            return false;
        }
        self.align_lanes();
        let mut hits = self.hits_at(step);
        if hits.contains(&note) {
            return false;
        }
        if hits.is_empty() {
            self.holds[step] = hold.max(1);
            self.velocities[step] = 100;
        }
        hits.push(note);
        self.set_hits(step, hits);
        true
    }

    pub fn delete_note(&mut self, step: usize, note: u8) -> bool {
        let mut hits = self.hits_at(step);
        let before = hits.len();
        hits.retain(|&n| n != note);
        if hits.len() == before {
            return false;
        }
        self.align_lanes();
        if hits.is_empty() {
            self.holds[step] = 1;
            self.velocities[step] = 0;
        }
        self.set_hits(step, hits);
        true
    }

    /// Move notes by a number of steps and semitones, keeping their length and
    /// velocity. The whole move is limited so no note leaves the clip. Returns
    /// where the notes ended up.
    pub fn move_notes(
        &mut self,
        picked: &[(usize, u8)],
        d_step: i32,
        d_pitch: i32,
    ) -> Vec<(usize, u8)> {
        let present: Vec<(usize, u8)> = picked
            .iter()
            .copied()
            .filter(|&(s, n)| self.hits_at(s).contains(&n))
            .collect();
        if present.is_empty() {
            return Vec::new();
        }
        let steps = self.notes.len() as i32;
        let lo_s = present.iter().map(|p| p.0 as i32).min().unwrap();
        let hi_s = present.iter().map(|p| p.0 as i32).max().unwrap();
        let lo_n = present.iter().map(|p| p.1 as i32).min().unwrap();
        let hi_n = present.iter().map(|p| p.1 as i32).max().unwrap();
        let ds = d_step.clamp(-lo_s, steps - 1 - hi_s);
        let dn = d_pitch.clamp(1 - lo_n, 127 - hi_n);
        if ds == 0 && dn == 0 {
            return present;
        }
        let feel: Vec<(u8, u8)> = present
            .iter()
            .map(|&(s, _)| (self.hold_at(s), self.velocity_at(s)))
            .collect();
        for &(s, n) in &present {
            self.delete_note(s, n);
        }
        let mut out = Vec::with_capacity(present.len());
        for (&(s, n), &(hold, vel)) in present.iter().zip(&feel) {
            let (s2, n2) = ((s as i32 + ds) as usize, (n as i32 + dn) as u8);
            let fresh = self.hits_at(s2).is_empty();
            self.add_note(s2, n2, hold);
            if fresh {
                self.velocities[s2] = vel;
            }
            out.push((s2, n2));
        }
        out
    }

    /// Set the length, in steps, of the notes that start on `step`.
    pub fn set_hold(&mut self, step: usize, hold: usize) {
        if step < self.notes.len() {
            self.align_lanes();
            let max = (self.notes.len() - step).min(u8::MAX as usize);
            self.holds[step] = hold.clamp(1, max.max(1)) as u8;
        }
    }

    pub fn set_velocity(&mut self, step: usize, velocity: u8) {
        if step < self.notes.len() && !self.hits_at(step).is_empty() {
            self.align_lanes();
            self.velocities[step] = velocity.clamp(1, 127);
        }
    }

    /// Change the loop length without changing the speed: extra time is empty,
    /// removed time is cut.
    pub fn set_loop_length(&mut self, beats: f32) {
        let step = self.step_beats();
        let steps = ((beats / step).round() as usize).clamp(1, MAX_CLIP_STEPS);
        if self.notes.is_empty() {
            self.length_beats = beats.max(0.25);
            return;
        }
        self.align_lanes();
        self.notes.resize(steps, 0);
        self.align_lanes();
        for i in 0..steps {
            let max = (steps - i).min(u8::MAX as usize) as u8;
            self.holds[i] = self.holds[i].clamp(1, max.max(1));
        }
        self.length_beats = steps as f32 * step;
    }

    /// Stretch the clip: the same notes over `factor` times the length.
    pub fn stretch(&mut self, factor: f32) -> bool {
        let len = self.length_beats * factor;
        if !(0.25..=MAX_CLIP_BEATS).contains(&len) {
            return false;
        }
        self.length_beats = len;
        true
    }

    /// Double the loop and repeat its content (Ableton's Duplicate Loop).
    pub fn duplicate_loop(&mut self) -> bool {
        let n = self.notes.len();
        if n == 0 || n * 2 > MAX_CLIP_STEPS || self.length_beats * 2.0 > MAX_CLIP_BEATS {
            return false;
        }
        self.align_lanes();
        self.notes.extend_from_within(..);
        self.poly.extend_from_within(..);
        self.velocities.extend_from_within(..);
        self.holds.extend_from_within(..);
        self.length_beats *= 2.0;
        true
    }

    /// Split every step in two, so notes can sit on a finer grid.
    pub fn refine_grid(&mut self) -> bool {
        let n = self.notes.len();
        if n == 0 || n * 2 > MAX_CLIP_STEPS {
            return false;
        }
        self.align_lanes();
        let (mut notes, mut poly) = (vec![0; n * 2], vec![Vec::new(); n * 2]);
        let (mut vels, mut holds) = (vec![0; n * 2], vec![1; n * 2]);
        for i in 0..n {
            notes[i * 2] = self.notes[i];
            poly[i * 2] = std::mem::take(&mut self.poly[i]);
            vels[i * 2] = self.velocities[i];
            holds[i * 2] = self.holds[i].max(1).saturating_mul(2);
        }
        self.notes = notes;
        self.poly = poly;
        self.velocities = vels;
        self.holds = holds;
        self.swing_unit = self.swing_unit.max(1).saturating_mul(2);
        true
    }

    /// Shift every note by `semitones`. Refused if any note would leave 1–127.
    pub fn transpose(&mut self, semitones: i32) -> bool {
        let shift = |n: u8| -> Option<u8> {
            if n == 0 {
                return Some(0);
            }
            let v = n as i32 + semitones;
            (1..=127).contains(&v).then_some(v as u8)
        };
        let notes: Option<Vec<u8>> = self.notes.iter().map(|&n| shift(n)).collect();
        let poly: Option<Vec<Vec<u8>>> = self
            .poly
            .iter()
            .map(|p| p.iter().map(|&n| shift(n)).collect())
            .collect();
        match (notes, poly) {
            (Some(n), Some(p)) => {
                self.notes = n;
                self.poly = p;
                true
            }
            _ => false,
        }
    }
}

/// Editor limits: 64 bars of 4/4 at 1/16.
pub const MAX_CLIP_BEATS: f32 = 256.0;
pub const MAX_CLIP_STEPS: usize = 4096;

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

#[cfg(test)]
mod tests {
    use super::*;

    fn clip() -> Clip {
        let mut c = Clip::midi("t", InstrumentId::new(), vec![60, 0, 0, 0, 64, 0, 67, 0], [0; 3]);
        c.set_feel(vec![90, 0, 0, 0, 80, 0, 70, 0], vec![4, 1, 1, 1, 2, 1, 2, 1], 0.0);
        c
    }

    #[test]
    fn chords_can_be_built_and_taken_apart() {
        let mut c = clip();
        assert!(c.add_note(0, 64, 1));
        assert!(!c.add_note(0, 64, 1), "no duplicate notes");
        assert_eq!(c.hits_at(0), vec![60, 64]);
        assert_eq!(c.hold_at(0), 4, "a chord shares one length");
        assert!(c.delete_note(0, 60));
        assert_eq!(c.hits_at(0), vec![64]);
        assert!(c.delete_note(0, 64));
        assert!(c.hits_at(0).is_empty());
    }

    #[test]
    fn moved_notes_keep_length_and_velocity() {
        let mut c = clip();
        let out = c.move_notes(&[(0, 60), (4, 64)], 1, 2);
        assert_eq!(out, vec![(1, 62), (5, 66)]);
        assert_eq!((c.hold_at(1), c.velocity_at(1)), (4, 90));
        assert_eq!((c.hold_at(5), c.velocity_at(5)), (2, 80));
        assert!(c.hits_at(0).is_empty() && c.hits_at(4).is_empty());
        // A group that hits the edge stops together instead of collapsing.
        let out = c.move_notes(&out, 99, 0);
        assert_eq!(out, vec![(3, 62), (7, 66)]);
    }

    #[test]
    fn loop_length_and_stretch_are_different_edits() {
        let mut c = clip();
        c.set_loop_length(8.0);
        assert_eq!((c.notes.len(), c.length_beats, c.step_beats()), (16, 8.0, 0.5));
        c.set_loop_length(2.0);
        assert_eq!((c.notes.len(), c.length_beats), (4, 2.0));
        let mut c = clip();
        assert!(c.stretch(2.0));
        assert_eq!((c.notes.len(), c.length_beats, c.step_beats()), (8, 8.0, 1.0));
    }

    #[test]
    fn duplicate_and_refine_keep_the_music() {
        let mut c = clip();
        assert!(c.duplicate_loop());
        assert_eq!(c.hits_at(12), vec![64]);
        assert_eq!(c.length_beats, 8.0);
        assert!(c.refine_grid());
        assert_eq!(c.hits_at(8), vec![64]);
        assert_eq!(c.hold_at(8), 4);
        assert_eq!(c.length_beats, 8.0);
    }

    #[test]
    fn transpose_refuses_to_lose_notes() {
        let mut c = clip();
        assert!(c.transpose(12));
        assert_eq!(c.hits_at(0), vec![72]);
        assert!(!c.transpose(100));
        assert_eq!(c.hits_at(0), vec![72]);
    }
}
