//! Session clip sequencer — steps MIDI note patterns in sync with the transport clock.

use nsr_core::InstrumentKind;
use std::f32::consts::TAU;
use std::sync::Arc;

use crate::bass::BassPoly;
use crate::instruments::{SawVoice, SineVoice, Voice};
use crate::piano::PianoVoice;
use crate::sampled_bass::{BassArticulation, SampledBass};
use crate::section::SectionVoice;
use crate::sf_piano::SampledPiano;

fn is_section(kind: InstrumentKind) -> bool {
    matches!(
        kind,
        InstrumentKind::Organ
            | InstrumentKind::Clav
            | InstrumentKind::Brass
            | InstrumentKind::Strings
            | InstrumentKind::WindFlute
            | InstrumentKind::WindReed
            | InstrumentKind::PercussionTuned
    )
}

fn resolve_sf_program(_kind: InstrumentKind, sf_program: u8) -> u8 {
    // Program 0 is Acoustic Grand, not "unset". Factory presets store the
    // program they play, including Grand Piano and Acoustic Grand.
    sf_program
}

/// Groove for a launched clip: per-step dynamics, note lengths and swing.
#[derive(Debug, Clone, Default)]
pub struct ClipFeel {
    /// Per-step velocity 1–127 (missing / 0 = 100).
    pub velocities: Vec<u8>,
    /// Per-step gate length in steps (missing / 0 = 1). Rests inside a gate sustain.
    pub holds: Vec<u8>,
    /// Swing percent for odd steps (50 = straight, 66 ≈ triplet; 0 = straight).
    pub swing: f32,
    /// Steps per swung unit: 1 = 16ths, 2 = 8ths (0 treated as 1).
    pub swing_unit: u8,
}

impl ClipFeel {
    /// Feel stored on a session clip.
    pub fn from_clip(clip: &nsr_core::Clip) -> Self {
        Self {
            velocities: clip.velocities.clone(),
            holds: clip.holds.clone(),
            swing: clip.swing,
            swing_unit: clip.swing_unit,
        }
    }

    fn velocity_scale(&self, step: usize) -> f32 {
        match self.velocities.get(step).copied() {
            Some(v) if v > 0 => v.min(127) as f32 / 100.0,
            _ => 1.0,
        }
    }

    fn hold(&self, step: usize) -> u32 {
        self.holds.get(step).copied().unwrap_or(1).max(1) as u32
    }

    /// Step index at `local` beats into the clip. Within each pair of swing units,
    /// the second unit starts late (at `swing`% of the pair) and is compressed.
    pub fn step_at(&self, local: f64, len: f64, n: usize) -> usize {
        let d = len / n as f64;
        let pos = local / d;
        let sw = if self.swing > 0.0 {
            (self.swing as f64 / 100.0).clamp(0.5, 0.75)
        } else {
            0.5
        };
        let u = self.swing_unit.max(1) as f64;
        let pair_len = 2.0 * u;
        let pair = (pos / pair_len).floor();
        let within = pos - pair * pair_len;
        let split = pair_len * sw;
        let offset = if within < split {
            (within / split * u).floor()
        } else {
            u + ((within - split) / (pair_len - split) * u).floor()
        };
        let step = (pair * pair_len + offset.min(pair_len - 1.0)) as usize;
        step.min(n - 1)
    }
}

/// The notes and sound of one clip, shared between the UI and audio threads.
#[derive(Debug, Clone)]
pub struct ClipPattern {
    pub notes: Vec<u8>,
    /// Extra simultaneous hits per step (chords, layered drums).
    pub poly: Vec<Vec<u8>>,
    pub length_beats: f32,
    pub kind: InstrumentKind,
    pub gain: f32,
    /// GM drum kit program when `kind` is DrumKit.
    pub drum_program: u8,
    /// GM melodic program for SoundFont instruments.
    pub sf_program: u8,
    pub feel: ClipFeel,
}

impl Default for ClipPattern {
    fn default() -> Self {
        Self {
            notes: Vec::new(),
            poly: Vec::new(),
            length_beats: 4.0,
            kind: InstrumentKind::SineSynth,
            gain: 0.35,
            drum_program: 0,
            sf_program: 48,
            feel: ClipFeel::default(),
        }
    }
}

/// A launched clip pattern playing on one track.
#[derive(Debug)]
pub struct TrackClipPlayer {
    pattern: Arc<ClipPattern>,
    /// Timeline beat where step 0 falls. None = global grid.
    anchor: Option<f64>,
    pub active: bool,
    /// Notes from the previous pattern still need releasing.
    fresh: bool,
    step: usize,
    voice_sine: SineVoice,
    voice_saw: SawVoice,
    voice_piano: PianoVoice,
    voice_section: SectionVoice,
    voice_bass: BassPoly,
    /// Transient envelope for drum stubs (samples remaining).
    drum_samples_left: u32,
    drum_amp: f32,
    drum_phase: f32,
    sample_rate: f32,
    /// Sounding SoundFont melodic notes and the steps each has left.
    sf_held: Vec<(u8, u32)>,
    /// Active SoundFont drum notes this step (for note-offs).
    sf_drum_notes: Vec<u8>,
    /// Active sampled-bass notes this step.
    bass_notes: Vec<u8>,
    /// Velocity scale for the step being triggered.
    step_vel: f32,
    /// Steps left before the current notes are released on a rest.
    gate_left: u32,
}

impl TrackClipPlayer {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            pattern: Arc::new(ClipPattern::default()),
            anchor: None,
            active: false,
            fresh: false,
            step: usize::MAX,
            voice_sine: SineVoice::new(sample_rate),
            voice_saw: SawVoice::new(sample_rate),
            voice_piano: PianoVoice::new(sample_rate),
            voice_section: SectionVoice::new(sample_rate),
            voice_bass: BassPoly::new(sample_rate),
            drum_samples_left: 0,
            drum_amp: 0.0,
            drum_phase: 0.0,
            sample_rate,
            sf_held: Vec::new(),
            sf_drum_notes: Vec::new(),
            bass_notes: Vec::new(),
            step_vel: 1.0,
            gate_left: 0,
        }
    }

    pub fn launch(&mut self, pattern: Arc<ClipPattern>, anchor: Option<f64>) {
        self.active = !pattern.notes.is_empty();
        self.pattern = pattern;
        self.anchor = anchor;
        self.gate_left = 0;
        self.step = usize::MAX;
        self.fresh = true;
        self.voice_sine.note_off();
        self.voice_saw.note_off();
        self.voice_piano.force_off();
        self.voice_section.force_off();
        self.voice_bass.all_notes_off();
        self.drum_samples_left = 0;
    }

    /// Replace the pattern without restarting it, so edits made while playing
    /// and back-to-back regions of one clip don't cut sounding notes.
    pub fn swap(&mut self, pattern: Arc<ClipPattern>, anchor: Option<f64>) {
        self.active = !pattern.notes.is_empty();
        self.pattern = pattern;
        self.anchor = anchor;
        if !self.active {
            self.step = usize::MAX;
            self.fresh = true;
        }
    }

    pub fn stop(&mut self, track: usize, sampled: &mut SampledPiano, bass: &mut SampledBass) {
        self.active = false;
        self.release_sf(track, sampled);
        self.release_bass(track, bass);
        self.voice_sine.note_off();
        self.voice_saw.note_off();
        self.voice_piano.force_off();
        self.voice_section.force_off();
        self.voice_bass.all_notes_off();
        self.drum_samples_left = 0;
        self.step = usize::MAX;
    }

    fn hits_at(&self, step: usize) -> Vec<u8> {
        let mut out = Vec::new();
        if let Some(&n) = self.pattern.notes.get(step) {
            if n != 0 {
                out.push(n);
            }
        }
        if let Some(extra) = self.pattern.poly.get(step) {
            for &n in extra {
                if n != 0 && !out.contains(&n) {
                    out.push(n);
                }
            }
        }
        out
    }

    fn release_sf(&mut self, track: usize, sampled: &mut SampledPiano) {
        for (n, _) in self.sf_held.drain(..) {
            sampled.note_off_melodic(track, n);
        }
        self.release_drums(sampled);
    }

    fn release_drums(&mut self, sampled: &mut SampledPiano) {
        for n in self.sf_drum_notes.drain(..) {
            sampled.note_off_drum(n);
        }
    }

    /// One step has passed: release the melodic notes whose length is up. Each
    /// note rings for its own length, even if others start in the meantime.
    fn tick_held(&mut self, track: usize, sampled: &mut SampledPiano) {
        self.sf_held.retain_mut(|(n, left)| {
            *left = left.saturating_sub(1);
            if *left == 0 {
                sampled.note_off_melodic(track, *n);
            }
            *left > 0
        });
    }

    fn release_bass(&mut self, track: usize, bass: &mut SampledBass) {
        for n in self.bass_notes.drain(..) {
            bass.note_off(track, n);
        }
    }

    fn trigger_bass_hits(&mut self, track: usize, hits: &[u8], bass: &mut SampledBass) {
        self.release_bass(track, bass);
        if hits.is_empty() || !bass.is_ready() {
            return;
        }
        // Preset gain must scale velocity linearly (no floor) so calibration works.
        let vel = (self.gain() * 1.05 * self.step_vel).clamp(0.01, 1.0);
        let art = BassArticulation::from_sf_program(self.pattern.sf_program);
        for &note in hits {
            bass.note_on(track, note, vel, art);
            self.bass_notes.push(note);
        }
    }

    fn trigger_sf_hits(
        &mut self,
        track: usize,
        hits: &[u8],
        hold: u32,
        sampled: &mut SampledPiano,
    ) {
        self.release_drums(sampled);
        if hits.is_empty() || !sampled.is_ready() {
            return;
        }
        // Preset gain is the instrument base; track fader is applied in the mixer.
        let mut vel = (self.gain() * 1.15 * self.step_vel).clamp(0.03, 1.0);
        match self.pattern.kind {
            InstrumentKind::DrumKit => {
                sampled.set_drum_program(self.pattern.drum_program);
                for &note in hits {
                    sampled.note_on_drum(track, note, vel);
                    self.sf_drum_notes.push(note);
                }
            }
            k if k.uses_sf_melodic() => {
                let prog = resolve_sf_program(k, self.pattern.sf_program);
                // Real bass samples handle 32–35 elsewhere.
                if (32..=35).contains(&prog) {
                    return;
                }
                if (36..=39).contains(&prog) {
                    vel = (vel * 1.12).clamp(0.05, 1.0);
                }
                for &note in hits {
                    if let Some(i) = self.sf_held.iter().position(|h| h.0 == note) {
                        self.sf_held.swap_remove(i);
                        sampled.note_off_melodic(track, note);
                    }
                    sampled.note_on_melodic(track, prog, note, vel);
                    self.sf_held.push((note, hold));
                }
            }
            _ => {}
        }
    }

    fn gain(&self) -> f32 {
        self.pattern.gain.clamp(0.0, 1.5)
    }

    fn trigger_step(&mut self, note: u8) {
        let gain = (self.gain() * self.step_vel).clamp(0.0, 1.5);
        match self.pattern.kind {
            InstrumentKind::SineSynth | InstrumentKind::MelodicSf => {
                self.voice_saw.note_off();
                self.voice_piano.force_off();
                self.voice_section.force_off();
                if note == 0 {
                    self.voice_sine.note_off();
                } else {
                    self.voice_sine.note_on(note, gain);
                }
            }
            InstrumentKind::SawSynth => {
                self.voice_sine.note_off();
                self.voice_piano.force_off();
                self.voice_section.force_off();
                if note == 0 {
                    self.voice_saw.note_off();
                } else {
                    self.voice_saw.note_on(note, gain);
                }
            }
            InstrumentKind::GrandPiano | InstrumentKind::ElectricPiano => {
                self.voice_sine.note_off();
                self.voice_saw.note_off();
                self.voice_section.force_off();
                self.voice_bass.all_notes_off();
                if note == 0 {
                    self.voice_piano.note_off();
                } else {
                    self.voice_piano.note_on(note, gain);
                }
            }
            InstrumentKind::ElectricBass => {
                self.voice_sine.note_off();
                self.voice_saw.note_off();
                self.voice_piano.force_off();
                self.voice_section.force_off();
                if note == 0 {
                    self.voice_bass.all_notes_off();
                } else {
                    self.voice_bass.note_on(note, gain);
                }
            }
            k if is_section(k) => {
                self.voice_sine.note_off();
                self.voice_saw.note_off();
                self.voice_piano.force_off();
                self.voice_bass.all_notes_off();
                if note == 0 {
                    self.voice_section.note_off();
                } else {
                    self.voice_section.note_on(k, note, gain);
                }
            }
            InstrumentKind::SamplerStub | InstrumentKind::DrumKit => {
                self.voice_sine.note_off();
                self.voice_saw.note_off();
                self.voice_piano.force_off();
                self.voice_section.force_off();
                self.voice_bass.all_notes_off();
                if note == 0 {
                    self.drum_samples_left = 0;
                } else {
                    let hz = 440.0 * 2f32.powf((note as f32 - 69.0) / 12.0);
                    self.drum_phase = 0.0;
                    self.drum_amp = gain * 0.9;
                    let ms = (90.0 * (60.0 / hz.max(40.0))).clamp(40.0, 160.0);
                    self.drum_samples_left = (self.sample_rate * ms / 1000.0) as u32;
                    self.voice_sine.note_on(note, gain);
                }
            }
            _ => {}
        }
    }

    /// Advance pattern to the step for `beat_position` and render one sample.
    pub fn process(
        &mut self,
        track: usize,
        beat_position: f64,
        sampled: &mut SampledPiano,
        bass: &mut SampledBass,
    ) -> f32 {
        if self.fresh {
            self.fresh = false;
            self.release_sf(track, sampled);
            self.release_bass(track, bass);
        }
        if !self.active {
            return 0.0;
        }

        let len = self.pattern.length_beats.max(0.25) as f64;
        let origin = self.anchor.unwrap_or(0.0);
        let local = (beat_position - origin).rem_euclid(len);
        let step = self.pattern.feel.step_at(local, len, self.pattern.notes.len());

        if step != self.step {
            self.step = step;
            self.tick_held(track, sampled);
            let hits = self.hits_at(step);
            if hits.is_empty() && self.gate_left > 1 {
                // Inside a held note: let it ring through this rest.
                self.gate_left -= 1;
                return self.render_voices(sampled, bass);
            }
            let hold = self.pattern.feel.hold(step);
            self.gate_left = if hits.is_empty() { 0 } else { hold };
            self.step_vel = self.pattern.feel.velocity_scale(step);
            let kind = self.pattern.kind;
            let prog = resolve_sf_program(kind, self.pattern.sf_program);
            let use_real_bass = bass.is_ready()
                && (matches!(kind, InstrumentKind::ElectricBass)
                    || (matches!(kind, InstrumentKind::MelodicSf) && (32..=35).contains(&prog)));
            let use_sf = sampled.is_ready()
                && !use_real_bass
                && (kind.uses_sf_melodic() || matches!(kind, InstrumentKind::DrumKit));
            if use_real_bass {
                self.release_sf(track, sampled);
                self.trigger_bass_hits(track, &hits, bass);
            } else if use_sf {
                self.release_bass(track, bass);
                self.trigger_sf_hits(track, &hits, hold, sampled);
            } else {
                self.trigger_step(hits.first().copied().unwrap_or(0));
            }
        }

        self.render_voices(sampled, bass)
    }

    fn render_voices(&mut self, sampled: &SampledPiano, bass: &SampledBass) -> f32 {
        match self.pattern.kind {
            InstrumentKind::SineSynth => self.voice_sine.process(),
            InstrumentKind::SawSynth => self.voice_saw.process(),
            InstrumentKind::ElectricBass => {
                if bass.is_ready() {
                    0.0
                } else {
                    self.voice_bass.process()
                }
            }
            InstrumentKind::MelodicSf => {
                let prog = resolve_sf_program(self.pattern.kind, self.pattern.sf_program);
                if bass.is_ready() && (32..=35).contains(&prog) {
                    0.0
                } else if sampled.is_ready() {
                    0.0
                } else {
                    self.voice_sine.process()
                }
            }
            k if k.uses_sf_melodic() || matches!(k, InstrumentKind::DrumKit) => {
                if sampled.is_ready() {
                    0.0
                } else if matches!(k, InstrumentKind::DrumKit) {
                    self.process_stub_drum()
                } else if is_section(k) {
                    self.voice_section.process()
                } else {
                    self.voice_piano.process()
                }
            }
            k if is_section(k) => self.voice_section.process(),
            InstrumentKind::SamplerStub => self.process_stub_drum(),
            _ => 0.0,
        }
    }

    fn process_stub_drum(&mut self) -> f32 {
        if self.drum_samples_left == 0 {
            return 0.0;
        }
        self.drum_samples_left -= 1;
        let note = self.pattern.notes.get(self.step).copied().unwrap_or(36);
        let hz = 440.0 * 2f32.powf((note as f32 - 69.0) / 12.0);
        let env = self.drum_samples_left as f32 / (self.sample_rate * 0.09).max(1.0);
        let env = env.clamp(0.0, 1.0);
        let s = self.drum_phase.sin() * self.drum_amp * env;
        self.drum_phase = (self.drum_phase + TAU * hz / self.sample_rate) % TAU;
        let _ = self.voice_sine.process();
        s
    }
}

/// One region of the Arrangement, ready for the audio thread.
#[derive(Debug, Clone)]
pub struct TimelineClip {
    pub track: usize,
    pub scene: usize,
    pub start: f64,
    pub end: f64,
    /// Beat where the clip's step 0 falls; may be before `start`.
    pub anchor: f64,
    pub pattern: Arc<ClipPattern>,
}

#[derive(Debug, Clone, Copy)]
struct Playing {
    scene: usize,
    anchor: f64,
    length: f64,
}

#[derive(Debug, Clone, Copy)]
struct TimelineCursor {
    playing: Option<Playing>,
    /// Beat at which this track has to be looked at again.
    until: f64,
}

const IDLE: TimelineCursor = TimelineCursor {
    playing: None,
    until: f64::NEG_INFINITY,
};

/// The Arrangement as the audio thread plays it: regions start and stop on the
/// exact sample, whatever the UI is doing. Loops at `length`.
#[derive(Debug, Default)]
pub struct Timeline {
    tracks: Vec<Vec<TimelineClip>>,
    length: f64,
    cursors: Vec<TimelineCursor>,
    last_beat: f64,
}

impl Timeline {
    pub fn new(tracks: usize, clips: Vec<TimelineClip>, length: f64) -> Self {
        let mut lanes: Vec<Vec<TimelineClip>> = (0..tracks).map(|_| Vec::new()).collect();
        for c in clips {
            if let Some(lane) = lanes.get_mut(c.track) {
                lane.push(c);
            }
        }
        for lane in &mut lanes {
            lane.sort_by(|a, b| a.start.total_cmp(&b.start));
        }
        Self {
            tracks: lanes,
            length: length.max(1.0),
            cursors: vec![IDLE; tracks],
            last_beat: 0.0,
        }
    }

    fn reset(&mut self) {
        self.cursors.fill(IDLE);
    }

    fn advance(
        &mut self,
        beat: f64,
        players: &mut [TrackClipPlayer],
        sampled: &mut SampledPiano,
        bass: &mut SampledBass,
    ) {
        if beat < self.last_beat || beat > self.last_beat + 1.0 {
            for (t, c) in self.cursors.iter_mut().enumerate() {
                if c.playing.is_some() {
                    players[t].stop(t, sampled, bass);
                }
                *c = IDLE;
            }
        }
        self.last_beat = beat;
        for (t, cursor) in self.cursors.iter_mut().enumerate() {
            if beat < cursor.until {
                continue;
            }
            let cycle = ((beat + 1e-6) / self.length).floor() * self.length;
            let song = beat - cycle + 1e-6;
            let lane = &self.tracks[t];
            // The latest start wins where recorded regions overlap.
            let now = lane.iter().rev().find(|c| c.start <= song && song < c.end);
            let next_start = lane
                .iter()
                .map(|c| c.start)
                .find(|&s| s > song)
                .unwrap_or(self.length);
            let until = now.map_or(next_start, |c| c.end.min(next_start));
            cursor.until = cycle + until.min(self.length);

            let Some(clip) = now else {
                if cursor.playing.take().is_some() {
                    players[t].stop(t, sampled, bass);
                }
                continue;
            };
            let next = Playing {
                scene: clip.scene,
                anchor: cycle + clip.anchor,
                length: clip.pattern.length_beats.max(0.25) as f64,
            };
            let continues = cursor.playing.is_some_and(|p| {
                let shift = (next.anchor - p.anchor).rem_euclid(next.length);
                p.scene == next.scene
                    && p.length == next.length
                    && shift.min(next.length - shift) < 1e-3
            });
            if continues {
                players[t].swap(clip.pattern.clone(), Some(next.anchor));
            } else {
                players[t].launch(clip.pattern.clone(), Some(next.anchor));
            }
            cursor.playing = Some(next);
        }
    }
}

/// Multi-track session sequencer shared with the audio callback.
#[derive(Debug)]
pub struct SessionSequencer {
    pub tracks: Vec<TrackClipPlayer>,
    timeline: Option<Timeline>,
}

impl SessionSequencer {
    pub fn new(track_count: usize, sample_rate: f32) -> Self {
        Self {
            tracks: (0..track_count)
                .map(|_| TrackClipPlayer::new(sample_rate))
                .collect(),
            timeline: None,
        }
    }

    /// Play this arrangement (or go back to session clips with `None`). What is
    /// already sounding carries on if the new timeline has it in the same place.
    pub fn set_timeline(&mut self, timeline: Option<Timeline>, sample_rate: f32) {
        let old = std::mem::replace(&mut self.timeline, timeline);
        if let Some(new) = &mut self.timeline {
            while self.tracks.len() < new.tracks.len() {
                self.tracks.push(TrackClipPlayer::new(sample_rate));
            }
            if let Some(old) = old {
                new.last_beat = old.last_beat;
                for (n, o) in new.cursors.iter_mut().zip(&old.cursors) {
                    n.playing = o.playing;
                }
            }
        }
    }

    /// Start and stop the regions due at `beat`. Call once per sample while the
    /// transport runs, before `process_tracks`.
    pub fn advance_timeline(
        &mut self,
        beat: f64,
        sampled: &mut SampledPiano,
        bass: &mut SampledBass,
    ) {
        if let Some(t) = &mut self.timeline {
            t.advance(beat, &mut self.tracks, sampled, bass);
        }
    }

    pub fn ensure_tracks(&mut self, n: usize, sample_rate: f32) {
        while self.tracks.len() < n {
            self.tracks.push(TrackClipPlayer::new(sample_rate));
        }
    }

    pub fn launch_track(&mut self, track: usize, pattern: Arc<ClipPattern>, anchor: Option<f64>) {
        if let Some(t) = self.tracks.get_mut(track) {
            t.launch(pattern, anchor);
        }
    }

    pub fn stop_track(
        &mut self,
        track: usize,
        sampled: &mut SampledPiano,
        bass: &mut SampledBass,
    ) {
        if let Some(t) = self.tracks.get_mut(track) {
            t.stop(track, sampled, bass);
        }
    }

    pub fn stop_all(&mut self, sampled: &mut SampledPiano, bass: &mut SampledBass) {
        for (i, t) in self.tracks.iter_mut().enumerate() {
            t.stop(i, sampled, bass);
        }
        if let Some(t) = &mut self.timeline {
            t.reset();
        }
    }

    /// Render one mono frame of all active clip players (pre-mixer).
    pub fn process_tracks(
        &mut self,
        beat_position: f64,
        out: &mut [f32],
        sampled: &mut SampledPiano,
        bass: &mut SampledBass,
    ) {
        for (i, track) in self.tracks.iter_mut().enumerate() {
            if let Some(slot) = out.get_mut(i) {
                *slot = track.process(i, beat_position, sampled, bass);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launches_and_steps_notes() {
        let mut seq = SessionSequencer::new(1, 48_000.0);
        let mut sf = SampledPiano::try_load(48_000.0);
        let mut bass = SampledBass::try_load(48_000.0);
        seq.launch_track(
            0,
            Arc::new(ClipPattern {
                notes: vec![60, 0, 64, 0],
                length_beats: 4.0,
                kind: InstrumentKind::SineSynth,
                gain: 0.4,
                feel: ClipFeel::default(),
                ..ClipPattern::default()
            }),
            None,
        );
        assert!(seq.tracks[0].active);
        let mut buf = [0.0f32; 1];
        seq.process_tracks(0.0, &mut buf, &mut sf, &mut bass);
        let mut energy = 0.0f32;
        for i in 0..2000 {
            let beat = i as f64 * (120.0 / 60.0) / 48_000.0;
            seq.process_tracks(beat, &mut buf, &mut sf, &mut bass);
            energy += buf[0].abs();
        }
        assert!(energy > 0.0, "expected audible energy from sine clip");
    }

    #[test]
    fn stop_silences_track() {
        let mut seq = SessionSequencer::new(1, 48_000.0);
        let mut sf = SampledPiano::try_load(48_000.0);
        let mut bass = SampledBass::try_load(48_000.0);
        seq.launch_track(
            0,
            Arc::new(ClipPattern {
                notes: vec![60],
                length_beats: 4.0,
                kind: InstrumentKind::SawSynth,
                gain: 0.5,
                feel: ClipFeel::default(),
                ..ClipPattern::default()
            }),
            None,
        );
        seq.stop_track(0, &mut sf, &mut bass);
        let mut buf = [0.0f32; 1];
        seq.process_tracks(0.1, &mut buf, &mut sf, &mut bass);
        assert_eq!(buf[0], 0.0);
    }

    #[test]
    fn swing_delays_odd_steps() {
        let straight = ClipFeel::default();
        let swung = ClipFeel {
            swing: 66.0,
            ..ClipFeel::default()
        };
        // 16 steps over 4 beats: step 1 starts at 0.25 straight, ~0.33 swung.
        assert_eq!(straight.step_at(0.26, 4.0, 16), 1);
        assert_eq!(swung.step_at(0.26, 4.0, 16), 0);
        assert_eq!(swung.step_at(0.34, 4.0, 16), 1);
        assert_eq!(swung.step_at(0.5, 4.0, 16), 2);
        // 8th swing: step 2 (the "and") moves from 0.5 to ~0.66 beats.
        let shuffle = ClipFeel {
            swing: 66.0,
            swing_unit: 2,
            ..ClipFeel::default()
        };
        assert_eq!(shuffle.step_at(0.55, 4.0, 16), 1);
        assert_eq!(shuffle.step_at(0.67, 4.0, 16), 2);
        assert_eq!(shuffle.step_at(1.0, 4.0, 16), 4);
        assert_eq!(straight.step_at(3.99, 4.0, 16), 15);
    }

    #[test]
    fn hold_sustains_through_rests() {
        let mut seq = SessionSequencer::new(1, 48_000.0);
        let mut sf = SampledPiano::try_load(48_000.0);
        let mut bass = SampledBass::try_load(48_000.0);
        seq.launch_track(
            0,
            Arc::new(ClipPattern {
                notes: vec![60, 0, 0, 0],
                length_beats: 4.0,
                kind: InstrumentKind::SineSynth,
                gain: 0.5,
                feel: ClipFeel {
                holds: vec![4],
                ..ClipFeel::default()
            },
                ..ClipPattern::default()
            }),
            None,
        );
        let mut buf = [0.0f32; 1];
        let mut late = 0.0f32;
        let sr = 48_000.0f64;
        for i in 0..(sr as usize * 2) {
            let beat = i as f64 * 2.0 / sr;
            seq.process_tracks(beat, &mut buf, &mut sf, &mut bass);
            if beat > 2.5 && beat < 3.5 {
                late += buf[0].abs();
            }
        }
        assert!(late > 1.0, "held note should still sound on step 3, got {late}");
    }

    /// Notes started on each track, sampled a few times per step.
    fn play(tl: Timeline, tracks: usize, beats: f64) -> Vec<Vec<(f64, u8)>> {
        let mut seq = SessionSequencer::new(tracks, 1_000.0);
        let mut sf = SampledPiano::try_load(1_000.0);
        let mut bass = SampledBass::try_load(1_000.0);
        seq.set_timeline(Some(tl), 1_000.0);
        let mut out = vec![Vec::new(); tracks];
        let mut buf = vec![0.0; tracks];
        let mut last = vec![(usize::MAX, false); tracks];
        for i in 0..(beats * 100.0) as usize {
            let beat = i as f64 / 100.0;
            seq.advance_timeline(beat, &mut sf, &mut bass);
            seq.process_tracks(beat, &mut buf, &mut sf, &mut bass);
            for (t, p) in seq.tracks.iter().enumerate() {
                let now = (p.step, p.active);
                if p.active && now != last[t] {
                    if let Some(&n) = p.hits_at(p.step).first() {
                        out[t].push((beat, n));
                    }
                }
                last[t] = now;
            }
        }
        out
    }

    fn region(track: usize, start: f64, end: f64, anchor: f64, len: f32) -> TimelineClip {
        TimelineClip {
            track,
            scene: 0,
            start,
            end,
            anchor,
            pattern: Arc::new(ClipPattern {
                notes: vec![60, 62, 64, 65],
                length_beats: len,
                ..ClipPattern::default()
            }),
        }
    }

    #[test]
    fn timeline_starts_trims_and_stops_on_the_beat() {
        let tl = Timeline::new(
            1,
            // Trimmed to the clip's second half, then silence, then half speed.
            vec![region(0, 1.0, 3.0, -1.0, 4.0), region(0, 4.0, 8.0, 4.0, 8.0)],
            8.0,
        );
        assert_eq!(
            play(tl, 1, 8.0)[0],
            vec![(1.0, 64), (2.0, 65), (4.0, 60), (6.0, 62)]
        );
    }

    #[test]
    fn timeline_loops_and_split_clips_play_through() {
        let whole = Timeline::new(1, vec![region(0, 0.0, 4.0, 0.0, 4.0)], 4.0);
        let split = Timeline::new(
            1,
            vec![region(0, 0.0, 1.5, 0.0, 4.0), region(0, 1.5, 4.0, 0.0, 4.0)],
            4.0,
        );
        let a = play(whole, 1, 8.0);
        assert_eq!(a[0].len(), 8, "second pass plays too: {:?}", a[0]);
        assert_eq!(a, play(split, 1, 8.0));
    }

    #[test]
    fn notes_ring_for_their_own_length() {
        let mut p = TrackClipPlayer::new(1_000.0);
        let mut sf = SampledPiano::try_load(1_000.0);
        p.sf_held = vec![(48, 3), (60, 1)];
        p.tick_held(0, &mut sf);
        assert_eq!(p.sf_held, vec![(48, 2)]);
        p.tick_held(0, &mut sf);
        p.tick_held(0, &mut sf);
        assert!(p.sf_held.is_empty());
    }
}
