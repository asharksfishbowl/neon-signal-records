//! Modal grand-piano voice — anti-harpsichord tuning.
//!
//! Why the last version sounded like a harpsichord / fortepiano:
//! - Pluck-like onset: all partials at full brightness immediately
//! - Spectrum too bright (~harpsichord −6 dB/oct); real felt hammers are darker
//! - No finite hammer–string contact (Hall / Askenfelt: ~½ period ≈ 2–5 ms midrange)
//!
//! Acoustic grand cues we model now:
//! - Soft felt contact low-pass that opens over contact time (highs arrive late/soft)
//! - Steeper spectral tilt (−10…−18 dB/oct), velocity opens brightness
//! - Strong fundamental + slow sustain; high partials die fast
//! - Mild unison beating; modest inharmonicity (not metallic clang)

use std::f32::consts::{PI, TAU};

fn midi_to_hz(note: u8) -> f32 {
    440.0 * 2f32.powf((note as f32 - 69.0) / 12.0)
}

const PARTIALS: usize = 14;

#[derive(Debug, Clone)]
pub struct PianoVoice {
    sample_rate: f32,
    active: bool,
    note: u8,
    phase_a: [f32; PARTIALS],
    phase_b: [f32; PARTIALS],
    amp_fast: [f32; PARTIALS],
    amp_slow: [f32; PARTIALS],
    /// Target amplitudes after felt contact finishes (highs fade in).
    amp_target_fast: [f32; PARTIALS],
    amp_target_slow: [f32; PARTIALS],
    ratios: [f32; PARTIALS],
    base_hz: f32,
    vel: f32,
    releasing: bool,
    /// Hammer–string contact progress 0→1 over ~contact_samples.
    contact: f32,
    contact_inc: f32,
    /// Felt filter (starts dark, opens as hammer leaves the string).
    felt_lp: f32,
    felt_cut_start: f32,
    felt_cut_end: f32,
    board_lp: f32,
    dc_x: f32,
    dc_y: f32,
}

impl PianoVoice {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            active: false,
            note: 0,
            phase_a: [0.0; PARTIALS],
            phase_b: [0.0; PARTIALS],
            amp_fast: [0.0; PARTIALS],
            amp_slow: [0.0; PARTIALS],
            amp_target_fast: [0.0; PARTIALS],
            amp_target_slow: [0.0; PARTIALS],
            ratios: [0.0; PARTIALS],
            base_hz: 440.0,
            vel: 0.0,
            releasing: false,
            contact: 0.0,
            contact_inc: 0.0,
            felt_lp: 0.0,
            felt_cut_start: 1_200.0,
            felt_cut_end: 3_500.0,
            board_lp: 0.0,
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
        self.contact = 0.0;
        self.felt_lp *= if retrigger { 0.4 } else { 0.1 };
        self.board_lp *= if retrigger { 0.35 } else { 0.12 };

        // Modest stiffness — too much B → clangy / early-piano / harpsichord metal.
        let b = (1.1e-4 * (60.0 / self.base_hz.max(40.0)).powf(1.35)).clamp(2.5e-5, 4.5e-4);
        for i in 0..PARTIALS {
            let n = (i + 1) as f32;
            self.ratios[i] = n * (1.0 + b * n * n).sqrt();
        }

        if !retrigger {
            for i in 0..PARTIALS {
                let jitter = (midi_note as f32 * 0.41 + i as f32 * 1.9).sin() * 0.35;
                self.phase_a[i] = jitter;
                self.phase_b[i] = jitter + 0.22 + i as f32 * 0.04;
            }
        }

        let key = midi_note as f32;
        // Soft modern felt (not leather fortepiano / plectrum).
        // Soft notes stay dark; only forte digs into the hard under-felt.
        let hardness = 0.12 + vel * vel * 0.55;

        // Contact time ≈ half period in midrange (Hall), longer when soft/heavy felt.
        let half_period = 0.5 / self.base_hz.max(40.0);
        let contact_s = (half_period * (1.35 - vel * 0.25) + 0.0015)
            .clamp(0.0020, 0.0065);
        self.contact_inc = 1.0 / (contact_s * self.sample_rate.max(1.0));

        // Felt LP: starts very dark (damps highs while hammer is on the string),
        // then opens to a still-piano-ish brightness — never harpsichord-open.
        self.felt_cut_start = (700.0 + vel * 500.0 + (key - 48.0).max(0.0) * 8.0).clamp(550.0, 1_600.0);
        self.felt_cut_end = (2_200.0 + hardness * 2_800.0 + (key - 48.0) * 30.0)
            .clamp(1_800.0, 5_200.0);

        // Strike position ~1/8 — spectral notches, but dark tilt dominates.
        let strike = 0.125;
        let level = 0.70 + vel * 0.28;
        // Harpsichord ≈ −6 dB/oct. Grand felt ≈ −12…−18; we sit in that range.
        let tilt_db = -14.0 - (1.0 - hardness) * 6.0 + vel * 3.5;

        for i in 0..PARTIALS {
            let n = (i + 1) as f32;
            let hammer_shape = (n * PI * strike).sin().abs().max(0.015);
            // Heavy fundamental — “singing” piano body, not pluck sparkle.
            let fund = match i {
                0 => 1.55 + (55.0 - key).max(0.0) * 0.012,
                1 => 0.95,
                2 => 0.72,
                _ => 1.0,
            };
            let slope = 10f32.powf((tilt_db * (n - 1.0) / 12.0) / 20.0);
            // Extra high-partial mute (felt width damping).
            let felt_mute = (-0.22 * (n - 1.0) * (1.15 - hardness)).exp();
            let a = level * hammer_shape * slope * fund * felt_mute;

            // Most energy in slow sustain; less bright “pluck” bank.
            let fast_frac = 0.18 + vel * 0.22;
            self.amp_target_fast[i] = a * fast_frac;
            self.amp_target_slow[i] = a * (1.0 - fast_frac);

            if retrigger {
                self.amp_fast[i] *= 0.3;
                self.amp_slow[i] *= 0.4;
            } else {
                // During contact, only low partials are fully present (felt muffles).
                let gate = (-0.55 * i as f32).exp();
                self.amp_fast[i] = self.amp_target_fast[i] * gate * 0.35;
                self.amp_slow[i] = self.amp_target_slow[i] * gate * 0.55;
            }
        }
    }

    pub fn note_off(&mut self) {
        if self.active {
            self.releasing = true;
        }
    }

    pub fn force_off(&mut self) {
        self.releasing = true;
        for i in 0..PARTIALS {
            self.amp_fast[i] *= 0.08;
            self.amp_slow[i] *= 0.12;
            self.amp_target_fast[i] *= 0.08;
            self.amp_target_slow[i] *= 0.12;
        }
        let energy: f32 = self.amp_fast.iter().chain(self.amp_slow.iter()).sum();
        if energy < 0.002 {
            self.active = false;
            self.clear_amps();
        }
    }

    fn clear_amps(&mut self) {
        self.amp_fast = [0.0; PARTIALS];
        self.amp_slow = [0.0; PARTIALS];
        self.amp_target_fast = [0.0; PARTIALS];
        self.amp_target_slow = [0.0; PARTIALS];
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn note(&self) -> u8 {
        self.note
    }

    pub fn level(&self) -> f32 {
        self.amp_slow.iter().take(4).sum::<f32>() + self.amp_fast.iter().take(4).sum::<f32>() * 0.5
    }

    pub fn process(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }

        let sr = self.sample_rate.max(1.0);
        let key = self.note as f32;

        // Advance hammer contact → fade partials toward full (post-bounce) targets.
        if self.contact < 1.0 {
            self.contact = (self.contact + self.contact_inc).min(1.0);
            // Smoothstep — felt compression / release.
            let t = self.contact * self.contact * (3.0 - 2.0 * self.contact);
            for i in 0..PARTIALS {
                self.amp_fast[i] += (self.amp_target_fast[i] - self.amp_fast[i]) * (0.08 + t * 0.25);
                self.amp_slow[i] += (self.amp_target_slow[i] - self.amp_slow[i]) * (0.06 + t * 0.20);
            }
        }

        let damp = if self.releasing {
            1.0 + (key - 40.0).max(0.0) * 0.04
        } else {
            1.0
        };

        // Tight unison (~1–2.5 cents) — wide chorus → EP/harpsichord shimmer.
        let cents = 1.2 + self.vel * 0.6;
        let detune = 2f32.powf(cents / 1200.0);

        let mut raw = 0.0f32;
        let mut energy = 0.0f32;

        for i in 0..PARTIALS {
            let hz = self.base_hz * self.ratios[i];
            if hz > sr * 0.42 || hz > 9_500.0 {
                self.amp_fast[i] = 0.0;
                self.amp_slow[i] = 0.0;
                continue;
            }

            let partial = self.phase_a[i].sin() * 0.62 + self.phase_b[i].sin() * 0.38;
            let amp = self.amp_fast[i] + self.amp_slow[i];
            raw += partial * amp;
            energy += amp;

            self.phase_a[i] = (self.phase_a[i] + TAU * hz / sr) % TAU;
            self.phase_b[i] = (self.phase_b[i] + TAU * hz * detune / sr) % TAU;

            // Slower sustain than before (grand sings); highs still die first.
            let w = TAU * hz;
            let sigma_slow = (0.22 + 2.2e-8 * w * w) * damp;
            let sigma_fast = (1.6 + 5.5e-8 * w * w) * damp;
            let key_loss = 1.0 - (70.0 - key).max(0.0) * 0.005;
            self.amp_slow[i] *= 1.0 - (sigma_slow * key_loss / sr);
            self.amp_fast[i] *= 1.0 - (sigma_fast * key_loss / sr);
            self.amp_target_slow[i] *= 1.0 - (sigma_slow * key_loss / sr);
            self.amp_target_fast[i] *= 1.0 - (sigma_fast * key_loss / sr);

            if self.amp_slow[i] < 1e-6 {
                self.amp_slow[i] = 0.0;
            }
            if self.amp_fast[i] < 1e-6 {
                self.amp_fast[i] = 0.0;
            }
        }

        // Felt contact filter — the main anti-harpsichord ingredient.
        let t = self.contact * self.contact * (3.0 - 2.0 * self.contact);
        let cut = self.felt_cut_start + (self.felt_cut_end - self.felt_cut_start) * t;
        let lp_a = 1.0 - (-TAU * cut / sr).exp();
        self.felt_lp += lp_a * (raw - self.felt_lp);

        // Mild soundboard shelf (darker than previous).
        let board_cut = (1_800.0 + self.vel * 1_600.0).clamp(1_500.0, 4_000.0);
        let ba = 1.0 - (-TAU * board_cut / sr).exp();
        self.board_lp += ba * (self.felt_lp - self.board_lp);

        let mut out = self.board_lp * 0.42;

        let y = out - self.dc_x + 0.995 * self.dc_y;
        self.dc_x = out;
        self.dc_y = y;
        out = y;

        if energy < 0.0006 {
            self.active = false;
            self.clear_amps();
            return 0.0;
        }

        out.clamp(-1.15, 1.15) * 0.95
    }
}

const PIANO_VOICES: usize = 16;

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
        let limited = sum * (1.0 / (1.0 + sum.abs() * 0.32));
        limited * 0.96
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
        for _ in 0..8000 {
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
        for _ in 0..6000 {
            e_soft += soft.process().abs();
            e_hard += hard.process().abs();
        }
        assert!(e_hard > e_soft * 1.15);
    }

    #[test]
    fn attack_starts_darker_than_sustain_peak() {
        // Felt contact: early spectrum energy should be lower than after ~5 ms.
        let mut v = PianoVoice::new(48_000.0);
        v.note_on(60, 0.7);
        let mut early = 0.0f32;
        let mut later = 0.0f32;
        for i in 0..480 {
            let s = v.process().abs();
            if i < 48 {
                early += s;
            }
            if (200..280).contains(&i) {
                later += s;
            }
        }
        assert!(
            later > early * 0.85,
            "expected contact swell (early {early} vs later {later}) — pluck/harpsichord onset"
        );
    }
}
