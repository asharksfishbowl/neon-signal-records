use nsr_core::InstrumentKind;
use std::f32::consts::TAU;

/// Simple monophonic voice trait for preset stubs.
pub trait Voice: Send {
    fn note_on(&mut self, midi_note: u8, velocity: f32);
    fn note_off(&mut self);
    fn process(&mut self) -> f32;
    fn is_active(&self) -> bool;
}

fn midi_to_hz(note: u8) -> f32 {
    440.0 * 2f32.powf((note as f32 - 69.0) / 12.0)
}

/// Soft sine synth stub.
#[derive(Debug, Clone)]
pub struct SineVoice {
    phase: f32,
    freq: f32,
    amp: f32,
    sample_rate: f32,
    active: bool,
}

impl SineVoice {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            phase: 0.0,
            freq: 440.0,
            amp: 0.0,
            sample_rate,
            active: false,
        }
    }
}

impl Voice for SineVoice {
    fn note_on(&mut self, midi_note: u8, velocity: f32) {
        self.freq = midi_to_hz(midi_note);
        self.amp = velocity.clamp(0.0, 1.0) * 0.35;
        self.active = true;
    }

    fn note_off(&mut self) {
        self.active = false;
        self.amp = 0.0;
    }

    fn process(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }
        let sample = self.phase.sin() * self.amp;
        self.phase = (self.phase + TAU * self.freq / self.sample_rate) % TAU;
        sample
    }

    fn is_active(&self) -> bool {
        self.active
    }
}

/// Bright saw synth stub (naive aliasing — fine for starter).
#[derive(Debug, Clone)]
pub struct SawVoice {
    phase: f32,
    freq: f32,
    amp: f32,
    sample_rate: f32,
    active: bool,
}

impl SawVoice {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            phase: 0.0,
            freq: 110.0,
            amp: 0.0,
            sample_rate,
            active: false,
        }
    }
}

impl Voice for SawVoice {
    fn note_on(&mut self, midi_note: u8, velocity: f32) {
        self.freq = midi_to_hz(midi_note);
        self.amp = velocity.clamp(0.0, 1.0) * 0.25;
        self.active = true;
    }

    fn note_off(&mut self) {
        self.active = false;
        self.amp = 0.0;
    }

    fn process(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }
        // phase 0..1 → bipolar saw
        let sample = (2.0 * self.phase - 1.0) * self.amp;
        self.phase = (self.phase + self.freq / self.sample_rate) % 1.0;
        sample
    }

    fn is_active(&self) -> bool {
        self.active
    }
}

/// Build a voice for an instrument kind.
#[allow(dead_code)]
pub fn voice_for(kind: InstrumentKind, sample_rate: f32) -> Box<dyn Voice> {
    match kind {
        InstrumentKind::SawSynth => Box::new(SawVoice::new(sample_rate)),
        // Dedicated engines live in piano/section modules — sine is a safe fallback.
        _ => Box::new(SineVoice::new(sample_rate)),
    }
}
