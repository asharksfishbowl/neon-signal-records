//! Warmer procedural grand-piano voice (additive + body resonance).
//!
//! Anti-click: continuous filter state, soft steals, and headroom-friendly gain.

use std::f32::consts::TAU;

fn midi_to_hz(note: u8) -> f32 {
    440.0 * 2f32.powf((note as f32 - 69.0) / 12.0)
}

const PARTIALS: usize = 8;

/// One monophonic piano voice.
#[derive(Debug, Clone)]
pub struct PianoVoice {
    sample_rate: f32,
    active: bool,
    note: u8,
    phases: [f32; PARTIALS],
    amps: [f32; PARTIALS],
    ratios: [f32; PARTIALS],
    base_hz: f32,
    env: f32,
    vel: f32,
    releasing: bool,
    hammer: f32,
    hammer_lp: f32,
    hammer_phase: f32,
    tone_lp: f32,
    body: f32,
    body_phase: f32,
    /// DC blocker state.
    dc_x: f32,
    dc_y: f32,
}

impl PianoVoice {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            active: false,
            note: 0,
            phases: [0.0; PARTIALS],
            amps: [0.0; PARTIALS],
            ratios: [1.0, 2.001, 3.004, 4.01, 5.02, 6.04, 7.07, 8.12],
            base_hz: 440.0,
            env: 0.0,
            vel: 0.0,
            releasing: false,
            hammer: 0.0,
            hammer_lp: 0.0,
            hammer_phase: 0.0,
            tone_lp: 0.0,
            body: 0.0,
            body_phase: 0.0,
            dc_x: 0.0,
            dc_y: 0.0,
        }
    }

    pub fn note_on(&mut self, midi_note: u8, velocity: f32) {
        let vel = velocity.clamp(0.0, 1.0);
        let retrigger = self.active && !self.releasing;

        self.note = midi_note;
        self.base_hz = midi_to_hz(midi_note);
        self.active = true;
        self.releasing = false;
        self.vel = vel;

        // Anti-pop: keep filter/phase continuity on retrigger; only nudge env down.
        if retrigger {
            self.env *= 0.35;
        } else {
            self.env = 0.0;
            // Fresh voice — start silent into the LP so attack isn't a step.
            self.tone_lp *= 0.25;
            self.body *= 0.25;
        }

        self.hammer = vel * 0.08;
        self.hammer_phase = midi_note as f32 * 0.17;

        let key = midi_note as f32;
        let dark = (1.0 - (key - 36.0) / 60.0).clamp(0.35, 1.0);
        let bright = (0.12 + vel * 0.28) * (1.0 - dark * 0.35);
        let level = 0.55 + vel * 0.28;

        let weights = [1.00, 0.40, 0.16, 0.08, 0.04, 0.018, 0.01, 0.005];
        for i in 0..PARTIALS {
            let tilt = (-0.6 * i as f32).exp();
            let w = weights[i] * tilt * (1.0 + bright * (i as f32 * 0.07));
            self.amps[i] = w * level * (0.75 + 0.25 * dark);
        }
        self.amps[0] *= 1.2 + dark * 0.3;
        self.amps[1] *= 0.8 + dark * 0.1;
    }

    pub fn note_off(&mut self) {
        if self.active {
            self.releasing = true;
        }
    }

    pub fn force_off(&mut self) {
        // Quick fade path — prefer note_off; force only when stealing.
        self.releasing = true;
        self.env *= 0.15;
        if self.env < 0.002 {
            self.active = false;
            self.env = 0.0;
            self.amps = [0.0; PARTIALS];
            self.hammer = 0.0;
            self.body = 0.0;
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn note(&self) -> u8 {
        self.note
    }

    /// Envelope level — used for quietest-voice stealing.
    pub fn level(&self) -> f32 {
        self.env
    }

    pub fn process(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }

        let sr = self.sample_rate.max(1.0);
        let key = self.note as f32;

        let decay = 0.2 + (72.0 - key).max(0.0) * 0.005;
        if self.releasing {
            // ~120–200ms release — smoother than a hard cut.
            self.env *= 1.0 - (4.5 / sr);
            if self.env < 0.0005 {
                self.active = false;
                self.env = 0.0;
                self.amps = [0.0; PARTIALS];
                self.hammer = 0.0;
                return 0.0;
            }
        } else {
            let attack_s = 0.008 + (1.0 - self.vel) * 0.006;
            let attack = 1.0 - (-1.0 / (sr * attack_s)).exp();
            self.env += (1.0 - self.env) * attack;
            self.env *= 1.0 - (decay / sr);
        }

        let mut raw = 0.0f32;
        for i in 0..PARTIALS {
            let hz = self.base_hz * self.ratios[i];
            if hz > sr * 0.38 || hz > 5_800.0 {
                continue;
            }
            raw += self.phases[i].sin() * self.amps[i];
            self.phases[i] = (self.phases[i] + TAU * hz / sr) % TAU;
            let pd = 0.5 + i as f32 * 0.9 + (key - 48.0).max(0.0) * 0.01;
            self.amps[i] *= 1.0 - (pd / sr);
        }

        if self.hammer > 0.0004 {
            let noise = ((self.hammer_phase * 12.9898).sin() * 43758.5453).fract() * 2.0 - 1.0;
            let a = 1.0 - (-TAU * 650.0 / sr).exp();
            self.hammer_lp += a * (noise - self.hammer_lp);
            raw += self.hammer_lp * self.hammer * 0.22;
            self.hammer *= 1.0 - (16.0 / sr);
            self.hammer_phase += 1.0;
        }

        let body_hz = self.base_hz * 0.5;
        if body_hz < sr * 0.4 {
            self.body_phase = (self.body_phase + TAU * body_hz / sr) % TAU;
            self.body = self.body * 0.988 + raw * 0.028;
            raw += self.body_phase.sin() * self.body * 0.16;
        }

        let cutoff = (1_600.0 + self.vel * 1_500.0 + (key - 48.0).max(0.0) * 15.0).clamp(1_100.0, 3_800.0);
        let lp_a = 1.0 - (-TAU * cutoff / sr).exp();
        self.tone_lp += lp_a * (raw - self.tone_lp);

        let mut out = self.tone_lp * self.env * 0.28;

        // DC blocker
        let y = out - self.dc_x + 0.995 * self.dc_y;
        self.dc_x = out;
        self.dc_y = y;
        out = y;

        out.tanh()
    }
}

const PIANO_VOICES: usize = 12;

/// Simple voice-stealing polyphonic piano for live MIDI.
#[derive(Debug, Clone)]
pub struct PianoPoly {
    voices: Vec<PianoVoice>,
}

impl PianoPoly {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            voices: (0..PIANO_VOICES)
                .map(|_| PianoVoice::new(sample_rate))
                .collect(),
        }
    }

    pub fn note_on(&mut self, note: u8, velocity: f32) {
        if let Some(v) = self.voices.iter_mut().find(|v| v.is_active() && v.note() == note) {
            v.note_on(note, velocity);
            return;
        }
        if let Some(v) = self.voices.iter_mut().find(|v| !v.is_active()) {
            v.note_on(note, velocity);
            return;
        }
        // Steal quietest voice with a soft release first.
        let steal = self
            .voices
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                a.level()
                    .partial_cmp(&b.level())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(i, _)| i)
            .unwrap_or(0);
        if let Some(v) = self.voices.get_mut(steal) {
            v.force_off();
            v.note_on(note, velocity);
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
            v.note_off();
        }
    }

    pub fn process(&mut self) -> f32 {
        let mut sum = 0.0f32;
        for v in &mut self.voices {
            sum += v.process();
        }
        // Headroom for chords — soft bus compress/limit.
        let limited = (sum * 0.7).tanh();
        limited * 0.95
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn piano_note_has_energy() {
        let mut p = PianoPoly::new(48_000.0);
        p.note_on(60, 0.9);
        let mut energy = 0.0f32;
        for _ in 0..4000 {
            energy += p.process().abs();
        }
        assert!(energy > 0.3, "expected piano energy, got {energy}");
    }

    #[test]
    fn soft_notes_are_quieter_than_hard() {
        let mut soft = PianoVoice::new(48_000.0);
        let mut hard = PianoVoice::new(48_000.0);
        soft.note_on(60, 0.3);
        hard.note_on(60, 0.95);
        let mut e_soft = 0.0f32;
        let mut e_hard = 0.0f32;
        for _ in 0..3000 {
            e_soft += soft.process().abs();
            e_hard += hard.process().abs();
        }
        assert!(e_hard > e_soft * 1.15);
    }
}
