//! Procedural section instruments — brass, strings, wind, organ/clav, tuned perc.

use nsr_core::InstrumentKind;
use std::f32::consts::TAU;

fn midi_to_hz(note: u8) -> f32 {
    440.0 * 2f32.powf((note as f32 - 69.0) / 12.0)
}

fn is_section_kind(kind: InstrumentKind) -> bool {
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

/// One voice of a section instrument.
#[derive(Debug, Clone)]
pub struct SectionVoice {
    sample_rate: f32,
    kind: InstrumentKind,
    active: bool,
    note: u8,
    phases: [f32; 4],
    base_hz: f32,
    amp: f32,
    env: f32,
    releasing: bool,
    age: f32,
    noise_phase: f32,
}

impl SectionVoice {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            kind: InstrumentKind::Brass,
            active: false,
            note: 0,
            phases: [0.0; 4],
            base_hz: 440.0,
            amp: 0.0,
            env: 0.0,
            releasing: false,
            age: 0.0,
            noise_phase: 0.0,
        }
    }

    pub fn note_on(&mut self, kind: InstrumentKind, midi_note: u8, velocity: f32) {
        let vel = velocity.clamp(0.0, 1.0);
        self.kind = kind;
        self.note = midi_note;
        self.base_hz = midi_to_hz(midi_note);
        self.active = true;
        self.releasing = false;
        self.env = 0.0;
        self.age = 0.0;
        self.phases = [0.0; 4];
        // Scale with velocity so tuned percussion (Deep Tom) can be gain-staged.
        self.amp = vel * 0.90;
        self.noise_phase = midi_note as f32 * 0.13;
    }

    pub fn note_off(&mut self) {
        if self.active {
            self.releasing = true;
        }
    }

    pub fn force_off(&mut self) {
        self.active = false;
        self.env = 0.0;
        self.amp = 0.0;
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn note(&self) -> u8 {
        self.note
    }

    pub fn process(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }

        let sr = self.sample_rate.max(1.0);
        self.age += 1.0 / sr;

        let (attack_s, release_s, sustain_decay) = match self.kind {
            InstrumentKind::Strings => (0.12, 0.35, 0.08),
            InstrumentKind::Brass => (0.04, 0.18, 0.12),
            InstrumentKind::WindFlute => (0.05, 0.2, 0.1),
            InstrumentKind::WindReed => (0.035, 0.16, 0.14),
            InstrumentKind::Organ => (0.01, 0.08, 0.02),
            InstrumentKind::Clav => (0.002, 0.12, 2.5),
            InstrumentKind::PercussionTuned => (0.002, 0.55, 1.8),
            _ => (0.02, 0.15, 0.2),
        };

        if self.releasing {
            self.env *= 1.0 - (1.0 / (sr * release_s).max(1.0));
            if self.env < 0.001 {
                self.force_off();
                return 0.0;
            }
        } else {
            let a = 1.0 - (-1.0 / (sr * attack_s).max(1.0)).exp();
            self.env += (1.0 - self.env) * a;
            if sustain_decay > 0.0 {
                self.env *= 1.0 - (sustain_decay / sr);
            }
        }

        let s = match self.kind {
            InstrumentKind::Brass => self.render_brass(sr),
            InstrumentKind::Strings => self.render_strings(sr),
            InstrumentKind::WindFlute => self.render_flute(sr),
            InstrumentKind::WindReed => self.render_reed(sr),
            InstrumentKind::Organ => self.render_organ(sr),
            InstrumentKind::Clav => self.render_clav(sr),
            InstrumentKind::PercussionTuned => self.render_perc(sr),
            _ => 0.0,
        };

        (s * self.env * self.amp).clamp(-1.0, 1.0)
    }

    fn advance(&mut self, i: usize, hz: f32, sr: f32) -> f32 {
        if hz > sr * 0.45 {
            return 0.0;
        }
        let y = self.phases[i].sin();
        self.phases[i] = (self.phases[i] + TAU * hz / sr) % TAU;
        y
    }

    fn saw(&mut self, i: usize, hz: f32, sr: f32) -> f32 {
        if hz > sr * 0.45 {
            return 0.0;
        }
        let y = 2.0 * (self.phases[i] / TAU) - 1.0;
        self.phases[i] = (self.phases[i] + TAU * hz / sr) % TAU;
        y
    }

    fn noise(&mut self) -> f32 {
        self.noise_phase += 1.0;
        ((self.noise_phase * 12.9898).sin() * 43758.5453).fract() * 2.0 - 1.0
    }

    fn render_brass(&mut self, sr: f32) -> f32 {
        let hz = self.base_hz;
        // Bright saw + odd harmonics with gentle growl.
        let mut s = self.saw(0, hz, sr) * 0.55;
        s += self.advance(1, hz * 2.0, sr) * 0.28;
        s += self.advance(2, hz * 3.01, sr) * 0.16;
        s += self.advance(3, hz * 4.04, sr) * 0.08;
        // Soft lip buzz
        s += self.noise() * 0.03 * (1.0 - self.age * 4.0).clamp(0.0, 1.0);
        s * 0.55
    }

    fn render_strings(&mut self, sr: f32) -> f32 {
        let hz = self.base_hz;
        // Detuned dual saws for ensemble width.
        let a = self.saw(0, hz * 0.997, sr);
        let b = self.saw(1, hz * 1.003, sr);
        let c = self.advance(2, hz * 2.0, sr) * 0.2;
        ((a + b) * 0.35 + c) * 0.7
    }

    fn render_flute(&mut self, sr: f32) -> f32 {
        let hz = self.base_hz;
        let mut s = self.advance(0, hz, sr) * 0.7;
        s += self.advance(1, hz * 2.0, sr) * 0.18;
        s += self.advance(2, hz * 3.0, sr) * 0.06;
        // Breath noise
        s += self.noise() * 0.04;
        s * 0.55
    }

    fn render_reed(&mut self, sr: f32) -> f32 {
        let hz = self.base_hz;
        // Odd-harmonic rich tone (clarinet-ish).
        let mut s = self.advance(0, hz, sr) * 0.65;
        s += self.advance(1, hz * 3.0, sr) * 0.28;
        s += self.advance(2, hz * 5.0, sr) * 0.12;
        s += self.advance(3, hz * 7.0, sr) * 0.05;
        s * 0.5
    }

    fn render_organ(&mut self, sr: f32) -> f32 {
        let hz = self.base_hz;
        // Drawbar-ish: 16' 8' 4' 2'
        let mut s = self.advance(0, hz * 0.5, sr) * 0.35;
        s += self.advance(1, hz, sr) * 0.45;
        s += self.advance(2, hz * 2.0, sr) * 0.3;
        s += self.advance(3, hz * 4.0, sr) * 0.15;
        s * 0.45
    }

    fn render_clav(&mut self, sr: f32) -> f32 {
        let hz = self.base_hz;
        let mut s = self.saw(0, hz, sr) * 0.5;
        s += self.advance(1, hz * 2.01, sr) * 0.25;
        s += self.noise() * 0.08 * (-self.age * 40.0).exp();
        s * 0.5
    }

    fn render_perc(&mut self, sr: f32) -> f32 {
        let hz = self.base_hz * (1.0 - self.age * 1.2).max(0.55);
        let mut s = self.advance(0, hz, sr);
        s += self.advance(1, hz * 1.5, sr) * 0.35;
        s += self.noise() * 0.2 * (-self.age * 18.0).exp();
        s * 0.7
    }
}

const SECTION_VOICES: usize = 10;

/// Polyphonic section engine shared by brass / strings / wind / organ / clav / timp.
#[derive(Debug, Clone)]
pub struct SectionPoly {
    voices: Vec<SectionVoice>,
    kind: InstrumentKind,
}

impl SectionPoly {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            voices: (0..SECTION_VOICES)
                .map(|_| SectionVoice::new(sample_rate))
                .collect(),
            kind: InstrumentKind::Brass,
        }
    }

    pub fn configure(&mut self, kind: InstrumentKind) {
        if is_section_kind(kind) {
            self.kind = kind;
        }
    }

    pub fn note_on(&mut self, kind: InstrumentKind, note: u8, velocity: f32) {
        self.configure(kind);
        if let Some(v) = self.voices.iter_mut().find(|v| v.is_active() && v.note() == note) {
            v.note_on(self.kind, note, velocity);
            return;
        }
        if let Some(v) = self.voices.iter_mut().find(|v| !v.is_active()) {
            v.note_on(self.kind, note, velocity);
            return;
        }
        if let Some(v) = self.voices.first_mut() {
            v.note_on(self.kind, note, velocity);
        }
    }

    pub fn note_off(&mut self, note: u8) {
        for v in &mut self.voices {
            if v.is_active() && v.note() == note {
                v.note_off();
            }
        }
    }

    pub fn all_notes_off(&mut self) {
        for v in &mut self.voices {
            v.force_off();
        }
    }

    pub fn process(&mut self) -> f32 {
        let mut sum = 0.0f32;
        for v in &mut self.voices {
            sum += v.process();
        }
        sum.clamp(-1.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brass_and_strings_have_energy() {
        for kind in [
            InstrumentKind::Brass,
            InstrumentKind::Strings,
            InstrumentKind::WindFlute,
            InstrumentKind::WindReed,
            InstrumentKind::Organ,
            InstrumentKind::Clav,
            InstrumentKind::PercussionTuned,
        ] {
            let mut p = SectionPoly::new(48_000.0);
            p.note_on(kind, 60, 0.9);
            let mut energy = 0.0f32;
            for _ in 0..5000 {
                energy += p.process().abs();
            }
            assert!(energy > 0.3, "{kind:?} expected energy, got {energy}");
        }
    }
}
