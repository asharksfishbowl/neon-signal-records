use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    Clip, InstrumentId, InstrumentPreset, Scene, Track, TrackId, DEFAULT_TEMPO_BPM,
};

#[derive(Debug, Error)]
pub enum ProjectError {
    #[error("track not found: {0:?}")]
    TrackNotFound(TrackId),
    #[error("scene index out of range: {0}")]
    SceneOutOfRange(usize),
    #[error("cannot remove the last track")]
    LastTrack,
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransportState {
    Stopped,
    Playing,
    Recording,
}

/// Top-level Neon Signal project (session + arrangement stub metadata).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    pub tempo_bpm: f32,
    pub transport: TransportState,
    pub scenes: Vec<Scene>,
    pub tracks: Vec<Track>,
    pub instruments: Vec<InstrumentPreset>,
    /// Arrangement view stub — ordered clip launch history / timeline markers.
    pub arrangement_markers: Vec<String>,
}

impl Default for Project {
    fn default() -> Self {
        Self::demo()
    }
}

impl Project {
    /// Starter session with synthwave-flavored demo clips.
    pub fn demo() -> Self {
        let instruments = InstrumentPreset::factory_bank();
        let pad = instruments[0].id;
        let lead = instruments[1].id;
        let bass = instruments[2].id;
        let kick = instruments[4].id;

        let scene_names = ["Intro Glow", "Drive Pulse", "Chorus Rise", "Breakdown"];
        let scenes: Vec<Scene> = scene_names
            .iter()
            .enumerate()
            .map(|(i, n)| Scene::new(*n, i))
            .collect();
        let n = scenes.len();

        let mut tracks = vec![
            Track::midi("Pads", n),
            Track::midi("Lead", n),
            Track::midi("Bass", n),
            Track::midi("Drums", n),
        ];

        tracks[0].instrument = Some(pad);
        tracks[1].instrument = Some(lead);
        tracks[2].instrument = Some(bass);
        tracks[3].instrument = Some(kick);

        // Seed a few launchable MIDI clips
        fill_clip(&mut tracks[0], 0, "Pad A", pad, vec![48, 55, 60], [0xb9, 0x67, 0xff]);
        fill_clip(&mut tracks[0], 1, "Pad B", pad, vec![50, 57, 62], [0x9a, 0x4d, 0xe8]);
        fill_clip(&mut tracks[1], 1, "Lead Hook", lead, vec![72, 74, 76, 79], [0xff, 0x6b, 0xc9]);
        fill_clip(&mut tracks[1], 2, "Lead Rise", lead, vec![76, 79, 81, 84], [0xff, 0x8a, 0xd8]);
        fill_clip(&mut tracks[2], 0, "Bass Root", bass, vec![36, 36, 43, 36], [0x67, 0xb9, 0xff]);
        fill_clip(&mut tracks[2], 1, "Bass Drive", bass, vec![38, 38, 45, 38], [0x4d, 0x9a, 0xe8]);
        fill_clip(&mut tracks[3], 0, "Kick Pulse", kick, vec![36, 0, 36, 0], [0xff, 0xb9, 0x67]);
        fill_clip(&mut tracks[3], 2, "Full Kit", kick, vec![36, 42, 38, 42], [0xe8, 0x9a, 0x4d]);

        Self {
            name: "Neon Signal Demo".into(),
            tempo_bpm: DEFAULT_TEMPO_BPM,
            transport: TransportState::Stopped,
            scenes,
            tracks,
            instruments,
            arrangement_markers: vec!["Intro".into(), "Drop".into(), "Outro".into()],
        }
    }

    pub fn play(&mut self) {
        self.transport = TransportState::Playing;
    }

    pub fn stop(&mut self) {
        self.transport = TransportState::Stopped;
        for track in &mut self.tracks {
            for clip in &mut track.clips {
                clip.is_playing = false;
            }
        }
    }

    pub fn record(&mut self) {
        self.transport = TransportState::Recording;
    }

    pub fn launch_clip(&mut self, track_index: usize, scene_index: usize) -> Result<(), ProjectError> {
        let track = self
            .tracks
            .get_mut(track_index)
            .ok_or(ProjectError::SceneOutOfRange(track_index))?;
        // Stop other clips on same track
        for clip in &mut track.clips {
            clip.is_playing = false;
        }
        let clip = track
            .clip_mut(scene_index)
            .ok_or(ProjectError::SceneOutOfRange(scene_index))?;
        if clip.kind != crate::ClipKind::Empty {
            clip.is_playing = true;
            if self.transport == TransportState::Stopped {
                self.transport = TransportState::Playing;
            }
        }
        Ok(())
    }

    pub fn launch_scene(&mut self, scene_index: usize) -> Result<(), ProjectError> {
        if scene_index >= self.scenes.len() {
            return Err(ProjectError::SceneOutOfRange(scene_index));
        }
        for t in 0..self.tracks.len() {
            let _ = self.launch_clip(t, scene_index);
        }
        Ok(())
    }

    pub fn set_tempo(&mut self, bpm: f32) {
        self.tempo_bpm = bpm.clamp(40.0, 300.0);
    }

    pub fn to_json(&self) -> Result<String, ProjectError> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    pub fn from_json(s: &str) -> Result<Self, ProjectError> {
        Ok(serde_json::from_str(s)?)
    }

    pub fn instrument(&self, id: InstrumentId) -> Option<&InstrumentPreset> {
        self.instruments.iter().find(|i| i.id == id)
    }

    /// Append a MIDI track with empty clips for every scene.
    pub fn add_midi_track(&mut self, name: impl Into<String>) -> usize {
        let scenes = self.scenes.len().max(1);
        let mut track = Track::midi(name, scenes);
        // Align clip count if scenes were expanded later
        while track.clips.len() < self.scenes.len() {
            let i = track.clips.len();
            track.clips.push(Clip::empty(format!("Slot {}", i + 1)));
        }
        self.tracks.push(track);
        self.tracks.len() - 1
    }

    pub fn remove_track(&mut self, index: usize) -> Result<(), ProjectError> {
        if index >= self.tracks.len() {
            return Err(ProjectError::SceneOutOfRange(index));
        }
        if self.tracks.len() <= 1 {
            return Err(ProjectError::LastTrack);
        }
        self.tracks.remove(index);
        Ok(())
    }

    /// Create a user instrument and return its index in `instruments`.
    pub fn add_instrument(
        &mut self,
        name: impl Into<String>,
        kind: crate::InstrumentKind,
    ) -> usize {
        use crate::{InstrumentKind, InstrumentPreset};
        let preset = match kind {
            InstrumentKind::SineSynth => InstrumentPreset::sine(name),
            InstrumentKind::SawSynth => InstrumentPreset::saw(name),
            InstrumentKind::SamplerStub => InstrumentPreset::sampler_stub(name),
        };
        self.instruments.push(preset);
        self.instruments.len() - 1
    }

    pub fn assign_instrument(
        &mut self,
        track_index: usize,
        instrument_id: InstrumentId,
    ) -> Result<(), ProjectError> {
        let track = self
            .tracks
            .get_mut(track_index)
            .ok_or(ProjectError::SceneOutOfRange(track_index))?;
        track.instrument = Some(instrument_id);
        // Propagate to MIDI clips that have no instrument yet
        for clip in &mut track.clips {
            if clip.kind == crate::ClipKind::Midi && clip.instrument.is_none() {
                clip.instrument = Some(instrument_id);
            }
        }
        Ok(())
    }

    /// Ensure a clip slot is a MIDI clip (creates one from empty if needed).
    pub fn ensure_midi_clip(
        &mut self,
        track_index: usize,
        scene_index: usize,
        name: impl Into<String>,
    ) -> Result<(), ProjectError> {
        let instrument = self
            .tracks
            .get(track_index)
            .and_then(|t| t.instrument)
            .or_else(|| self.instruments.first().map(|i| i.id))
            .ok_or(ProjectError::SceneOutOfRange(track_index))?;
        let track = self
            .tracks
            .get_mut(track_index)
            .ok_or(ProjectError::SceneOutOfRange(track_index))?;
        let clip = track
            .clip_mut(scene_index)
            .ok_or(ProjectError::SceneOutOfRange(scene_index))?;
        if clip.kind == crate::ClipKind::Empty {
            clip.become_midi(
                name,
                instrument,
                vec![60, 0, 64, 0],
                crate::BRAND_PURPLE,
            );
        }
        Ok(())
    }
}

fn fill_clip(
    track: &mut Track,
    scene: usize,
    name: &str,
    instrument: InstrumentId,
    notes: Vec<u8>,
    color: [u8; 3],
) {
    if let Some(slot) = track.clips.get_mut(scene) {
        *slot = Clip::midi(name, instrument, notes, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_roundtrips_json() {
        let p = Project::demo();
        let json = p.to_json().unwrap();
        let back = Project::from_json(&json).unwrap();
        assert_eq!(back.name, p.name);
        assert_eq!(back.tracks.len(), 4);
        assert_eq!(back.scenes.len(), 4);
    }

    #[test]
    fn launch_scene_starts_transport() {
        let mut p = Project::demo();
        p.launch_scene(0).unwrap();
        assert_eq!(p.transport, TransportState::Playing);
        assert!(p.tracks[0].clips[0].is_playing);
    }

    #[test]
    fn add_track_and_instrument_and_edit_notes() {
        use crate::InstrumentKind;
        let mut p = Project::demo();
        let n = p.tracks.len();
        let idx = p.add_midi_track("Keys");
        assert_eq!(idx, n);
        assert_eq!(p.tracks[idx].clips.len(), p.scenes.len());

        let inst_i = p.add_instrument("Glass Keys", InstrumentKind::SineSynth);
        let id = p.instruments[inst_i].id;
        p.assign_instrument(idx, id).unwrap();
        assert_eq!(p.tracks[idx].instrument, Some(id));

        p.ensure_midi_clip(idx, 0, "Keys Loop").unwrap();
        let clip = p.tracks[idx].clips[0].clone();
        assert_eq!(clip.kind, crate::ClipKind::Midi);
        p.tracks[idx].clips[0].set_note_at(0, 72);
        assert_eq!(p.tracks[idx].clips[0].notes[0], 72);
        p.tracks[idx].clips[0].push_step(74);
        assert!(p.tracks[idx].clips[0].notes.len() >= 5);
    }
}
