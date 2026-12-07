//! Live MIDI keyboard / controller voices — played outside the clip sequencer.

use nsr_core::InstrumentKind;
use std::f32::consts::TAU;

use crate::bass::BassPoly;
use crate::instruments::{SawVoice, SineVoice, Voice};
use crate::piano::{PianoPoly, PianoVoice};
use crate::section::SectionPoly;

fn is_piano(kind: InstrumentKind) -> bool {
    matches!(
        kind,
        InstrumentKind::GrandPiano | InstrumentKind::ElectricPiano
    )
}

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

/// Monophonic / polyphonic live voice for one track (controller → selected/armed track).
#[derive(Debug)]
pub struct LiveTrackVoice {
    kind: InstrumentKind,
    gain: f32,
    voice_sine: SineVoice,
    voice_saw: SawVoice,
    piano: PianoPoly,
    section: SectionPoly,
    bass: BassPoly,
    /// Kept for API compatibility / EP mono fallback path.
    _ep: PianoVoice,
    drum_samples_left: u32,
    drum_amp: f32,
    drum_phase: f32,
    drum_hz: f32,
    sample_rate: f32,
    held_note: Option<u8>,
}

impl LiveTrackVoice {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            kind: InstrumentKind::SineSynth,
            gain: 0.35,
            voice_sine: SineVoice::new(sample_rate),
            voice_saw: SawVoice::new(sample_rate),
            piano: PianoPoly::new(sample_rate),
            section: SectionPoly::new(sample_rate),
            bass: BassPoly::new(sample_rate),
            _ep: PianoVoice::new(sample_rate),
            drum_samples_left: 0,
            drum_amp: 0.0,
            drum_phase: 0.0,
            drum_hz: 60.0,
            sample_rate,
            held_note: None,
        }
    }

    pub fn configure(&mut self, kind: InstrumentKind, gain: f32) {
        self.kind = kind;
        self.gain = gain.clamp(0.0, 1.0);
    }

    fn silence_others(&mut self, keep_piano: bool, keep_section: bool, keep_bass: bool) {
        self.voice_sine.note_off();
        self.voice_saw.note_off();
        self.drum_samples_left = 0;
        if !keep_piano {
            self.piano.all_notes_off();
        }
        if !keep_section {
            self.section.all_notes_off();
        }
        if !keep_bass {
            self.bass.all_notes_off();
        }
    }

    pub fn note_on(&mut self, note: u8, velocity: f32) {
        let vel = (velocity * self.gain.clamp(0.2, 1.0)).clamp(0.12, 0.95);
        // Piano: don't over-boost — keeps the tone warm instead of brittle.
        let piano_vel = (velocity * self.gain.max(0.35)).clamp(0.12, 0.9);
        let bass_vel = (velocity * self.gain.max(0.4)).clamp(0.2, 0.95);
        self.held_note = Some(note);
        match self.kind {
            InstrumentKind::SineSynth => {
                self.silence_others(false, false, false);
                self.voice_sine.note_on(note, vel);
            }
            InstrumentKind::SawSynth => {
                self.silence_others(false, false, false);
                self.voice_saw.note_on(note, vel);
            }
            InstrumentKind::GrandPiano => {
                self.silence_others(true, false, false);
                self.piano.note_on(note, piano_vel);
            }
            InstrumentKind::ElectricPiano => {
                self.silence_others(true, false, false);
                self.piano.note_on(note, piano_vel * 0.9);
            }
            InstrumentKind::ElectricBass => {
                self.silence_others(false, false, true);
                self.bass.note_on(note, bass_vel);
            }
            k if is_section(k) => {
                self.silence_others(false, true, false);
                self.section.note_on(k, note, vel);
            }
            InstrumentKind::SamplerStub | InstrumentKind::DrumKit => {
                self.silence_others(false, false, false);
                self.drum_hz = 440.0 * 2f32.powf((note as f32 - 69.0) / 12.0);
                self.drum_phase = 0.0;
                self.drum_amp = vel;
                let ms = (90.0 * (60.0 / self.drum_hz.max(40.0))).clamp(40.0, 160.0);
                self.drum_samples_left = (self.sample_rate * ms / 1000.0) as u32;
            }
            _ => {}
        }
    }

    pub fn note_off(&mut self, note: u8) {
        match self.kind {
            k if is_piano(k) => self.piano.note_off(note),
            InstrumentKind::ElectricBass => self.bass.note_off(note),
            k if is_section(k) => self.section.note_off(note),
            InstrumentKind::SineSynth => {
                if self.held_note == Some(note) {
                    self.held_note = None;
                    self.voice_sine.note_off();
                }
            }
            InstrumentKind::SawSynth => {
                if self.held_note == Some(note) {
                    self.held_note = None;
                    self.voice_saw.note_off();
                }
            }
            InstrumentKind::SamplerStub | InstrumentKind::DrumKit => {}
            _ => {}
        }
    }

    pub fn all_notes_off(&mut self) {
        self.held_note = None;
        self.voice_sine.note_off();
        self.voice_saw.note_off();
        self.piano.all_notes_off();
        self.section.all_notes_off();
        self.bass.all_notes_off();
        self.drum_samples_left = 0;
    }

    pub fn process(&mut self) -> f32 {
        match self.kind {
            InstrumentKind::SineSynth => self.voice_sine.process(),
            InstrumentKind::SawSynth => self.voice_saw.process(),
            InstrumentKind::GrandPiano => self.piano.process(),
            InstrumentKind::ElectricPiano => self.piano.process() * 0.9,
            InstrumentKind::ElectricBass => self.bass.process(),
            k if is_section(k) => self.section.process(),
            InstrumentKind::SamplerStub | InstrumentKind::DrumKit => {
                if self.drum_samples_left == 0 {
                    return 0.0;
                }
                self.drum_samples_left -= 1;
                let env = self.drum_samples_left as f32 / (self.sample_rate * 0.09).max(1.0);
                let env = env.clamp(0.0, 1.0);
                let s = self.drum_phase.sin() * self.drum_amp * env;
                self.drum_phase =
                    (self.drum_phase + TAU * self.drum_hz / self.sample_rate) % TAU;
                s
            }
            _ => 0.0,
        }
    }
}

/// Per-track live controller voices mixed under clip playback.
#[derive(Debug)]
pub struct LivePlay {
    pub tracks: Vec<LiveTrackVoice>,
    sample_rate: f32,
}

impl LivePlay {
    pub fn new(track_count: usize, sample_rate: f32) -> Self {
        Self {
            tracks: (0..track_count)
                .map(|_| LiveTrackVoice::new(sample_rate))
                .collect(),
            sample_rate,
        }
    }

    pub fn ensure_tracks(&mut self, n: usize) {
        while self.tracks.len() < n {
            self.tracks.push(LiveTrackVoice::new(self.sample_rate));
        }
    }

    pub fn note_on(
        &mut self,
        track: usize,
        note: u8,
        velocity: f32,
        kind: InstrumentKind,
        gain: f32,
    ) {
        self.ensure_tracks(track + 1);
        if let Some(t) = self.tracks.get_mut(track) {
            t.configure(kind, gain);
            t.note_on(note, velocity);
        }
    }

    pub fn note_off(&mut self, track: usize, note: u8) {
        if let Some(t) = self.tracks.get_mut(track) {
            t.note_off(note);
        }
    }

    pub fn all_notes_off(&mut self) {
        for t in &mut self.tracks {
            t.all_notes_off();
        }
    }

    /// Add live voice samples into an existing per-track buffer.
    pub fn mix_into(&mut self, out: &mut [f32]) {
        for (i, track) in self.tracks.iter_mut().enumerate() {
            if let Some(slot) = out.get_mut(i) {
                *slot += track.process();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_note_produces_energy() {
        let mut live = LivePlay::new(1, 48_000.0);
        live.note_on(0, 60, 0.8, InstrumentKind::SineSynth, 0.4);
        let mut energy = 0.0f32;
        let mut buf = [0.0f32; 1];
        for _ in 0..2000 {
            buf[0] = 0.0;
            live.mix_into(&mut buf);
            energy += buf[0].abs();
        }
        assert!(energy > 0.0);
    }

    #[test]
    fn live_piano_chord_energy() {
        let mut live = LivePlay::new(1, 48_000.0);
        live.note_on(0, 60, 0.9, InstrumentKind::GrandPiano, 0.55);
        live.note_on(0, 64, 0.85, InstrumentKind::GrandPiano, 0.55);
        live.note_on(0, 67, 0.8, InstrumentKind::GrandPiano, 0.55);
        let mut energy = 0.0f32;
        let mut buf = [0.0f32; 1];
        for _ in 0..3000 {
            buf[0] = 0.0;
            live.mix_into(&mut buf);
            energy += buf[0].abs();
        }
        assert!(energy > 1.0, "expected chord energy, got {energy}");
    }

    #[test]
    fn live_brass_section_energy() {
        let mut live = LivePlay::new(1, 48_000.0);
        live.note_on(0, 48, 0.9, InstrumentKind::Brass, 0.4);
        live.note_on(0, 52, 0.85, InstrumentKind::Brass, 0.4);
        live.note_on(0, 55, 0.8, InstrumentKind::Brass, 0.4);
        let mut energy = 0.0f32;
        let mut buf = [0.0f32; 1];
        for _ in 0..4000 {
            buf[0] = 0.0;
            live.mix_into(&mut buf);
            energy += buf[0].abs();
        }
        assert!(energy > 0.5, "expected brass energy, got {energy}");
    }
}
