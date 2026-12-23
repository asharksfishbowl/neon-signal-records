use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    Arrangement, Clip, InstrumentId, InstrumentPreset, Scene, Track, TrackId, DEFAULT_TEMPO_BPM,
};

/// Global Session launch quantization (Ableton-style).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LaunchQuantize {
    None,
    #[default]
    Beat,
    Bar,
    TwoBars,
}

impl LaunchQuantize {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Beat => "1 Beat",
            Self::Bar => "1 Bar",
            Self::TwoBars => "2 Bars",
        }
    }

    pub fn beats(self) -> f64 {
        match self {
            Self::None => 0.0,
            Self::Beat => 1.0,
            Self::Bar => 4.0,
            Self::TwoBars => 8.0,
        }
    }

    pub fn all() -> [Self; 4] {
        [Self::None, Self::Beat, Self::Bar, Self::TwoBars]
    }
}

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
    /// Master output level 0.0–1.0 (applied in the audio mixer).
    #[serde(default = "default_master_volume")]
    pub master_volume: f32,
    /// Arrangement view stub — ordered clip launch history / timeline markers.
    pub arrangement_markers: Vec<String>,
    /// Linear Arrangement timeline (Session clips placed on a ruler).
    #[serde(default)]
    pub arrangement: Arrangement,
    /// Global Session launch quantization.
    #[serde(default)]
    pub launch_quantize: LaunchQuantize,
    /// When true, Session launches are also appended to the Arrangement.
    #[serde(default)]
    pub record_to_arrangement: bool,
    /// Bars of count-in before Session MIDI record accepts notes (0 = immediate).
    #[serde(default = "default_count_in")]
    pub count_in_bars: u8,
    /// When true, Play follows Arrangement timeline regions instead of Session grid.
    #[serde(default)]
    pub arrangement_play: bool,
    /// Length of a bar in quarter notes: 4 for 4/4, 3 for 3/4, 1.5 for 3/8.
    /// Drives the ruler and grid; the audio engine works in beats.
    #[serde(default = "default_beats_per_bar")]
    pub beats_per_bar: f32,
}

fn default_beats_per_bar() -> f32 {
    4.0
}

fn default_count_in() -> u8 {
    1
}

fn default_master_volume() -> f32 {
    0.75
}

impl Default for Project {
    fn default() -> Self {
        Self::blank()
    }
}

impl Project {
    /// Empty session — factory instruments loaded, no demo clips.
    pub fn blank() -> Self {
        let instruments = InstrumentPreset::factory_bank();
        let piano = instruments
            .iter()
            .find(|i| i.name == "Grand Piano")
            .map(|i| i.id);
        let bass = instruments
            .iter()
            .find(|i| i.name == "Neon Finger Bass")
            .map(|i| i.id);
        let kit = instruments
            .iter()
            .find(|i| i.name == "Standard Kit")
            .map(|i| i.id);

        let scenes = vec![
            Scene::new("Scene 1", 0),
            Scene::new("Scene 2", 1),
            Scene::new("Scene 3", 2),
            Scene::new("Scene 4", 3),
        ];
        let n = scenes.len();

        let mut tracks = vec![
            Track::midi("Track 1", n),
            Track::midi("Bass", n),
            Track::midi("Track 3", n),
            Track::midi("Drums", n),
        ];
        tracks[0].instrument = piano;
        tracks[0].armed = true;
        tracks[1].instrument = bass;
        tracks[3].instrument = kit;

        let mut out = Self {
            name: "Untitled".into(),
            tempo_bpm: DEFAULT_TEMPO_BPM,
            transport: TransportState::Stopped,
            scenes,
            tracks,
            instruments,
            master_volume: crate::DEFAULT_MASTER_LEVEL,
            arrangement_markers: Vec::new(),
            arrangement: Arrangement::default(),
            launch_quantize: LaunchQuantize::Beat,
            record_to_arrangement: false,
            count_in_bars: 1,
            arrangement_play: false,
            beats_per_bar: 4.0,
        };
        out.sync_send_slots();
        out
    }

    /// Starter session with synthwave-flavored demo clips (tests / offline render).
    pub fn demo() -> Self {
        let instruments = InstrumentPreset::factory_bank();
        let by_name = |name: &str| {
            instruments
                .iter()
                .find(|i| i.name == name)
                .map(|i| i.id)
                .expect(name)
        };
        let piano = by_name("Grand Piano");
        let pad = by_name("String Section");
        let lead = by_name("Signal Lead");
        let bass = by_name("Sunset Bass");
        let bell = by_name("Glow Bell");
        let kit = by_name("Standard Kit");

        // Four scenes = one full Am → F → C → G progression (vi–IV–I–V in C).
        let scene_names = ["Am — Intro", "F — Drive", "C — Chorus", "G — Breakdown"];
        let scenes: Vec<Scene> = scene_names
            .iter()
            .enumerate()
            .map(|(i, n)| Scene::new(*n, i))
            .collect();
        let n = scenes.len();

        let mut tracks = vec![
            Track::midi("Piano", n),
            Track::midi("Pads", n),
            Track::midi("Lead", n),
            Track::midi("Bass", n),
            Track::midi("Drums", n),
        ];

        // Live MIDI targets the armed Piano track by default.
        tracks[0].instrument = Some(piano);
        tracks[0].armed = true;
        tracks[1].instrument = Some(pad);
        tracks[2].instrument = Some(lead);
        tracks[3].instrument = Some(bass);
        tracks[4].instrument = Some(kit);

        // Progression track: 8-step arpeggios for Am → F → C → G across all scenes.
        // MIDI: Am(A2 C3 E3 A3), F(F2 A2 C3 F3), C(C3 E3 G3 C4), G(G2 B2 D3 G3)
        fill_clip_len(
            &mut tracks[0],
            0,
            "Am Arp",
            bell,
            vec![45, 48, 52, 57, 52, 48, 45, 52],
            [0xb9, 0x67, 0xff],
            8.0,
        );
        fill_clip_len(
            &mut tracks[0],
            1,
            "F Arp",
            bell,
            vec![41, 45, 48, 53, 48, 45, 41, 48],
            [0xd4, 0x7a, 0xff],
            8.0,
        );
        fill_clip_len(
            &mut tracks[0],
            2,
            "C Arp",
            bell,
            vec![48, 52, 55, 60, 55, 52, 48, 55],
            [0xff, 0x8a, 0xd8],
            8.0,
        );
        fill_clip_len(
            &mut tracks[0],
            3,
            "G Arp",
            bell,
            vec![43, 47, 50, 55, 50, 47, 43, 50],
            [0x9a, 0x4d, 0xe8],
            8.0,
        );

        // Pads: held string-section triads (simultaneous SF voices).
        fill_clip_poly(
            &mut tracks[1],
            0,
            "Pad Am",
            pad,
            vec![vec![45, 52, 57], vec![45, 52, 57], vec![45, 52, 57], vec![45, 52, 57]],
            [0xb9, 0x67, 0xff],
        );
        fill_clip_poly(
            &mut tracks[1],
            1,
            "Pad F",
            pad,
            vec![vec![41, 48, 53], vec![41, 48, 53], vec![41, 48, 53], vec![41, 48, 53]],
            [0x9a, 0x4d, 0xe8],
        );
        fill_clip_poly(
            &mut tracks[1],
            2,
            "Pad C",
            pad,
            vec![vec![48, 55, 60], vec![48, 55, 60], vec![48, 55, 60], vec![48, 55, 60]],
            [0xc9, 0x7a, 0xff],
        );
        fill_clip_poly(
            &mut tracks[1],
            3,
            "Pad G",
            pad,
            vec![vec![43, 50, 55], vec![43, 50, 55], vec![43, 50, 55], vec![43, 50, 55]],
            [0x88, 0x55, 0xd0],
        );

        // Lead hooks that outline each chord of the progression.
        fill_clip(
            &mut tracks[2],
            0,
            "Lead Am",
            lead,
            vec![69, 72, 76, 72],
            [0xff, 0x6b, 0xc9],
        );
        fill_clip(
            &mut tracks[2],
            1,
            "Lead F",
            lead,
            vec![72, 73, 77, 72],
            [0xff, 0x7a, 0xd0],
        );
        fill_clip(
            &mut tracks[2],
            2,
            "Lead C",
            lead,
            vec![72, 76, 79, 84],
            [0xff, 0x8a, 0xd8],
        );
        fill_clip(
            &mut tracks[2],
            3,
            "Lead G",
            lead,
            vec![71, 74, 79, 74],
            [0xff, 0x55, 0xb0],
        );

        // Bass roots for each chord (A → F → C → G).
        fill_clip(&mut tracks[3], 0, "Bass A", bass, vec![33, 33, 40, 33], [0x67, 0xb9, 0xff]);
        fill_clip(&mut tracks[3], 1, "Bass F", bass, vec![29, 29, 36, 29], [0x4d, 0x9a, 0xe8]);
        fill_clip(&mut tracks[3], 2, "Bass C", bass, vec![36, 36, 43, 36], [0x55, 0xaa, 0xff]);
        fill_clip(&mut tracks[3], 3, "Bass G", bass, vec![31, 31, 38, 31], [0x3d, 0x88, 0xd0]);

        // Drums: layered GM kit beats (kick + hats + snare can hit together).
        fill_clip_poly(
            &mut tracks[4],
            0,
            "Kick Soft",
            kit,
            vec![vec![36, 42], vec![42], vec![36, 42], vec![42]],
            [0xff, 0xb9, 0x67],
        );
        fill_clip_poly(
            &mut tracks[4],
            1,
            "Kick Pulse",
            kit,
            vec![
                vec![36, 42],
                vec![42],
                vec![36, 38, 42],
                vec![42],
                vec![36, 42],
                vec![42],
                vec![36, 38, 46],
                vec![42],
            ],
            [0xff, 0xaa, 0x55],
        );
        fill_clip_poly(
            &mut tracks[4],
            2,
            "Full Kit",
            kit,
            vec![
                vec![36, 42, 49],
                vec![42],
                vec![38, 42],
                vec![42],
                vec![36, 42],
                vec![42, 45],
                vec![38, 46],
                vec![42],
            ],
            [0xe8, 0x9a, 0x4d],
        );
        fill_clip_poly(
            &mut tracks[4],
            3,
            "Half-time",
            kit,
            vec![vec![36, 42], vec![], vec![38, 42], vec![46]],
            [0xd0, 0x88, 0x40],
        );

        let mut out = Self {
            name: "Neon Signal Demo".into(),
            tempo_bpm: DEFAULT_TEMPO_BPM,
            transport: TransportState::Stopped,
            scenes,
            tracks,
            instruments,
            master_volume: crate::DEFAULT_MASTER_LEVEL,
            arrangement_markers: vec![
                "Am Intro".into(),
                "F Drive".into(),
                "C Chorus".into(),
                "G Breakdown".into(),
            ],
            arrangement: Arrangement::default(),
            launch_quantize: LaunchQuantize::Beat,
            record_to_arrangement: false,
            count_in_bars: 1,
            arrangement_play: false,
            beats_per_bar: 4.0,
        };
        out.sync_send_slots();
        out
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
        if track_index >= self.tracks.len() {
            return Err(ProjectError::SceneOutOfRange(track_index));
        }
        if scene_index
            >= self
                .tracks
                .get(track_index)
                .map(|t| t.clips.len())
                .unwrap_or(0)
        {
            return Err(ProjectError::SceneOutOfRange(scene_index));
        }

        // Row exclusivity — launching a clip stops every other scene (Ableton-style session row).
        for track in &mut self.tracks {
            for (si, clip) in track.clips.iter_mut().enumerate() {
                if si != scene_index {
                    clip.is_playing = false;
                }
            }
        }

        let track = self
            .tracks
            .get_mut(track_index)
            .ok_or(ProjectError::SceneOutOfRange(track_index))?;
        // Only one clip per track.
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

    /// Launch every non-empty clip in a scene row (stops other rows).
    pub fn launch_scene(&mut self, scene_index: usize) -> Result<(), ProjectError> {
        if scene_index >= self.scenes.len() {
            return Err(ProjectError::SceneOutOfRange(scene_index));
        }
        // Clear every other row first, then start this row's clips.
        for track in &mut self.tracks {
            for (si, clip) in track.clips.iter_mut().enumerate() {
                clip.is_playing = si == scene_index
                    && clip.kind != crate::ClipKind::Empty
                    && !clip.notes.is_empty();
            }
        }
        if self.tracks.iter().any(|t| t.clips.iter().any(|c| c.is_playing)) {
            self.transport = TransportState::Playing;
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
        let mut p: Self = serde_json::from_str(s)?;
        p.merge_factory_instruments();
        Ok(p)
    }

    /// Append missing factory presets and refresh factory loudness / programs.
    ///
    /// Preset gain is the calibrated base level. Existing projects keep their
    /// instrument IDs so clip assignments stay put, but a factory name picks up
    /// the current gain table and GM program.
    pub fn merge_factory_instruments(&mut self) {
        let factory = InstrumentPreset::factory_bank();
        for preset in &factory {
            if let Some(existing) = self.instruments.iter_mut().find(|i| i.name == preset.name) {
                existing.gain = preset.gain;
                existing.kind = preset.kind;
                existing.category = preset.category.clone();
                existing.sf_program = preset.sf_program;
                existing.drum_program = preset.drum_program;
            }
        }
        let have: std::collections::HashSet<String> =
            self.instruments.iter().map(|i| i.name.clone()).collect();
        for preset in factory {
            if !have.contains(&preset.name) {
                self.instruments.push(preset);
            }
        }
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
        self.sync_send_slots();
        self.tracks.len() - 1
    }

    /// Add a Return track for send-style routing.
    pub fn add_return_track(&mut self, name: impl Into<String>) -> usize {
        let scenes = self.scenes.len().max(1);
        let mut track = Track::return_track(name, scenes);
        while track.clips.len() < self.scenes.len() {
            let i = track.clips.len();
            track.clips.push(Clip::empty(format!("Slot {}", i + 1)));
        }
        self.tracks.push(track);
        self.sync_send_slots();
        self.tracks.len() - 1
    }

    pub fn add_group_track(&mut self, name: impl Into<String>, children: &[usize]) -> usize {
        let scenes = self.scenes.len().max(1);
        let mut track = Track::group(name, scenes);
        track.child_indices = children.to_vec();
        self.tracks.push(track);
        let g = self.tracks.len() - 1;
        for &c in children {
            if let Some(t) = self.tracks.get_mut(c) {
                t.group_parent = Some(g);
            }
        }
        g
    }

    pub fn add_audio_track(&mut self, name: impl Into<String>) -> usize {
        let scenes = self.scenes.len().max(1);
        let mut track = Track::audio_track(name, scenes);
        while track.clips.len() < self.scenes.len() {
            let i = track.clips.len();
            track.clips.push(Clip::empty(format!("Slot {}", i + 1)));
        }
        self.tracks.push(track);
        self.sync_send_slots();
        self.tracks.len() - 1
    }

    /// Keep every non-return track's `sends` length = number of return tracks.
    pub fn sync_send_slots(&mut self) {
        let n_returns = self
            .tracks
            .iter()
            .filter(|t| t.kind == crate::TrackKind::Return)
            .count();
        for t in &mut self.tracks {
            if t.kind == crate::TrackKind::Return || t.kind == crate::TrackKind::Group {
                t.sends.clear();
                continue;
            }
            while t.sends.len() < n_returns {
                t.sends.push(0.0);
            }
            t.sends.truncate(n_returns);
        }
    }

    /// Indices of Return tracks in order (send slot 0 → first return, …).
    pub fn return_track_indices(&self) -> Vec<usize> {
        self.tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.kind == crate::TrackKind::Return)
            .map(|(i, _)| i)
            .collect()
    }

    /// Effective mute including group parent mute + solo logic.
    pub fn effective_mute(&self, track: usize) -> bool {
        let Some(t) = self.tracks.get(track) else {
            return true;
        };
        if t.muted {
            return true;
        }
        if let Some(g) = t.group_parent {
            if self.tracks.get(g).map(|p| p.muted).unwrap_or(false) {
                return true;
            }
        }
        let any_solo = self.tracks.iter().any(|x| x.solo);
        if any_solo && !t.solo {
            // Solo on a group solos its children.
            if let Some(g) = t.group_parent {
                if self.tracks.get(g).map(|p| p.solo).unwrap_or(false) {
                    return false;
                }
            }
            return true;
        }
        false
    }

    pub fn remove_track(&mut self, index: usize) -> Result<(), ProjectError> {
        if index >= self.tracks.len() {
            return Err(ProjectError::SceneOutOfRange(index));
        }
        if self.tracks.len() <= 1 {
            return Err(ProjectError::LastTrack);
        }
        self.tracks.remove(index);
        // Regions point at tracks by index, so later ones shift down.
        self.arrangement.regions.retain(|r| r.track != index);
        for r in &mut self.arrangement.regions {
            if r.track > index {
                r.track -= 1;
            }
        }
        Ok(())
    }

    /// First empty clip slot on a track, adding a scene if they are all taken.
    pub fn free_clip_slot(&mut self, track: usize) -> Option<usize> {
        let slot = self.tracks.get(track)?.clips.iter().position(|c| c.is_empty());
        let slot = slot.filter(|&s| s < self.scenes.len()).unwrap_or_else(|| {
            let n = self.scenes.len();
            self.scenes.push(Scene::new(format!("Scene {}", n + 1), n));
            n
        });
        let scenes = self.scenes.len();
        for t in &mut self.tracks {
            while t.clips.len() < scenes {
                let n = t.clips.len() + 1;
                t.clips.push(crate::Clip::empty(format!("Slot {n}")));
            }
        }
        Some(slot)
    }

    /// How many arrangement regions play a clip.
    pub fn region_uses(&self, track: usize, scene: usize) -> usize {
        self.arrangement
            .regions
            .iter()
            .filter(|r| r.track == track && r.scene == scene)
            .count()
    }

    /// Give a region its own copy of its clip, so edits no longer reach the
    /// other regions that play it. Returns the new clip's scene.
    pub fn make_region_unique(&mut self, region: usize) -> Option<usize> {
        let (track, scene) = {
            let r = self.arrangement.regions.get(region)?;
            (r.track, r.scene)
        };
        if self.region_uses(track, scene) < 2 {
            return Some(scene);
        }
        let mut copy = self.tracks.get(track)?.clips.get(scene)?.clone();
        copy.id = crate::ClipId::new();
        copy.is_playing = false;
        copy.name = format!("{} copy", copy.name);
        let slot = self.free_clip_slot(track)?;
        let r = &mut self.arrangement.regions[region];
        r.scene = slot;
        r.name = copy.name.clone();
        self.tracks[track].clips[slot] = copy;
        Some(slot)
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
            InstrumentKind::DrumKit => InstrumentPreset::drum_kit(name, 0),
            InstrumentKind::GrandPiano => InstrumentPreset::grand_piano(name),
            InstrumentKind::ElectricPiano => InstrumentPreset::electric_piano(name),
            InstrumentKind::Organ => InstrumentPreset::organ(name),
            InstrumentKind::Clav => InstrumentPreset::clav(name),
            InstrumentKind::Brass => InstrumentPreset::brass(name),
            InstrumentKind::Strings => InstrumentPreset::strings(name),
            InstrumentKind::WindFlute => InstrumentPreset::flute(name),
            InstrumentKind::WindReed => InstrumentPreset::reed(name),
            InstrumentKind::PercussionTuned => InstrumentPreset::perc_tuned(name),
            InstrumentKind::MelodicSf => {
                InstrumentPreset::melodic_sf(name, "Leads", 80, 0.36)
            }
            InstrumentKind::ElectricBass => InstrumentPreset::electric_bass(name),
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
        // Track rack is source of truth — update every MIDI clip on this track.
        for clip in &mut track.clips {
            if clip.kind == crate::ClipKind::Midi {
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
    fill_clip_len(track, scene, name, instrument, notes, color, 4.0);
}

fn fill_clip_len(
    track: &mut Track,
    scene: usize,
    name: &str,
    instrument: InstrumentId,
    notes: Vec<u8>,
    color: [u8; 3],
    length_beats: f32,
) {
    if let Some(slot) = track.clips.get_mut(scene) {
        *slot = Clip::midi(name, instrument, notes, color);
        slot.length_beats = length_beats;
    }
}

fn fill_clip_poly(
    track: &mut Track,
    scene: usize,
    name: &str,
    instrument: InstrumentId,
    steps: Vec<Vec<u8>>,
    color: [u8; 3],
) {
    if let Some(slot) = track.clips.get_mut(scene) {
        *slot = Clip::midi_poly(name, instrument, steps, color);
        slot.length_beats = 4.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unique_region_gets_its_own_clip() {
        let mut p = Project::blank();
        let inst = p.tracks[0].instrument.unwrap();
        for s in 0..p.scenes.len() {
            p.tracks[0].clips[s] = crate::Clip::midi("riff", inst, vec![60; 4], [0; 3]);
        }
        let scenes = p.scenes.len();
        for i in 0..2 {
            let r = crate::ArrangementRegion::new(0, 0, i as f32 * 4.0, 4.0, "riff", [0; 3]);
            p.arrangement.add_region(r);
        }
        let slot = p.make_region_unique(1).unwrap();
        assert_eq!(slot, scenes, "all slots were taken, so a scene is added");
        assert!(p.tracks.iter().all(|t| t.clips.len() == scenes + 1));
        p.tracks[0].clips[slot].set_note_at(0, 72);
        assert_eq!(p.tracks[0].clips[0].notes[0], 60);
        assert_eq!(p.make_region_unique(1), Some(slot), "already unique");
    }

    #[test]
    fn removing_a_track_keeps_regions_on_their_tracks() {
        let mut p = Project::blank();
        for t in 0..2 {
            let r = crate::ArrangementRegion::new(t, 0, 0.0, 4.0, format!("{t}"), [0; 3]);
            p.arrangement.add_region(r);
        }
        p.remove_track(0).unwrap();
        assert_eq!(p.arrangement.regions.len(), 1);
        assert_eq!((p.arrangement.regions[0].track, &*p.arrangement.regions[0].name), (0, "1"));
    }

    #[test]
    fn demo_roundtrips_json() {
        let p = Project::demo();
        let json = p.to_json().unwrap();
        let back = Project::from_json(&json).unwrap();
        assert_eq!(back.name, p.name);
        assert_eq!(back.tracks.len(), 5);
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
    fn progression_track_covers_full_am_f_c_g() {
        let p = Project::demo();
        let prog = &p.tracks[0];
        assert_eq!(prog.name, "Piano");
        assert_eq!(prog.clips.len(), 4);

        let expected = [
            ("Am Arp", vec![45u8, 48, 52, 57, 52, 48, 45, 52]),
            ("F Arp", vec![41, 45, 48, 53, 48, 45, 41, 48]),
            ("C Arp", vec![48, 52, 55, 60, 55, 52, 48, 55]),
            ("G Arp", vec![43, 47, 50, 55, 50, 47, 43, 50]),
        ];
        for (i, (name, notes)) in expected.iter().enumerate() {
            let clip = &prog.clips[i];
            assert_eq!(clip.name, *name);
            assert_eq!(clip.kind, crate::ClipKind::Midi);
            assert_eq!(clip.notes, *notes);
            assert_eq!(clip.length_beats, 8.0);
        }

        // Every scene of the arrangement has supporting clips too.
        for track in &p.tracks {
            for clip in &track.clips {
                assert_eq!(clip.kind, crate::ClipKind::Midi);
                assert!(!clip.notes.is_empty());
            }
        }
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
