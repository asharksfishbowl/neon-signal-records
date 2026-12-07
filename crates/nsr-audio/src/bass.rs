//! Modeled electric / finger bass — pluck, string, pickup, and cabinet.
//! Used when FluidR3 is unavailable; otherwise SF Fingered Bass is preferred.

use std::f32::consts::TAU;

fn midi_to_hz(note: u8) -> f32 {
    440.0 * 2f32.powf((note as f32 - 69.0) / 12.0)
}

fn hash_noise(phase: &mut f32) -> f32 {
    *phase = (*phase * 1.773 + 11.37).sin() * 43758.5453;
    phase.fract() * 2.0 - 1.0
}

/// One fretted/electric bass note (Karplus–Strong + pickup + body).
#[derive(Debug, Clone)]
pub struct BassVoice {
    sample_rate: f32,
    active: bool,
    releasing: bool,
    /// Circular delay for the string.
    delay: Vec<f32>,
    write: usize,
    /// One-pole string damping (closer to 1 = longer sustain).
    damp: f32,
    /// Body / cabinet states.
    body_lp: f32,
    body_bp: f32,
    /// Magnetic pickup resonance (~700–900 Hz presence, muted highs).
    pick_lp: f32,
    pick_bp: f32,
    /// Soft DC blocker.
    dc_x: f32,
    dc_y: f32,
    /// Amplitude envelope after pluck.
    env: f32,
    amp: f32,
    /// Pluck transient samples remaining.
    pluck_left: u32,
    pluck_amp: f32,
    noise_phase: f32,
    /// Sub sine for weight (electric bass fundamentals).
    sub_phase: f32,
    sub_hz: f32,
    /// Short attack pitch stretch (fretting feel).
    pitch_glide: f32,
    age: f32,
}

impl BassVoice {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sample_rate.max(1.0),
            active: false,
            releasing: false,
            delay: Vec::new(),
            write: 0,
            damp: 0.996,
            body_lp: 0.0,
            body_bp: 0.0,
            pick_lp: 0.0,
            pick_bp: 0.0,
            dc_x: 0.0,
            dc_y: 0.0,
            env: 0.0,
            amp: 0.0,
            pluck_left: 0,
            pluck_amp: 0.0,
            noise_phase: 0.0,
            sub_phase: 0.0,
            sub_hz: 55.0,
            pitch_glide: 0.0,
            age: 0.0,
        }
    }

    pub fn force_off(&mut self) {
        self.active = false;
        self.releasing = false;
        self.env = 0.0;
        self.pluck_left = 0;
        self.body_lp = 0.0;
        self.body_bp = 0.0;
        self.pick_lp = 0.0;
        self.pick_bp = 0.0;
        self.dc_x = 0.0;
        self.dc_y = 0.0;
        self.delay.fill(0.0);
    }

    pub fn note_off(&mut self) {
        if self.active {
            self.releasing = true;
        }
    }

    pub fn note_on(&mut self, midi_note: u8, velocity: f32) {
        let vel = velocity.clamp(0.05, 1.0);
        let note = midi_note.clamp(24, 72); // bass register
        let hz = midi_to_hz(note).clamp(30.0, 400.0);
        self.sub_hz = hz;
        self.amp = (0.48 + vel * 0.45).clamp(0.28, 0.98);
        self.env = 1.0;
        self.releasing = false;
        self.active = true;
        self.age = 0.0;
        self.body_lp = 0.0;
        self.body_bp = 0.0;
        self.pick_lp = 0.0;
        self.pick_bp = 0.0;
        self.dc_x = 0.0;
        self.dc_y = 0.0;
        self.sub_phase = 0.0;
        // ~12 cents sharp on attack, settles — fretting / string stretch.
        self.pitch_glide = 0.012 * (0.4 + vel * 0.6);

        let delay_len = ((self.sample_rate / hz).round() as usize).clamp(8, 2048);
        self.delay.resize(delay_len, 0.0);
        self.delay.fill(0.0);
        self.write = 0;

        // Soft notes darker / longer; hard plucks brighter and punchier.
        let bright = (vel * 0.6 + (hz / 200.0) * 0.18).clamp(0.12, 0.9);
        self.damp = 0.991 + (1.0 - bright) * 0.0075;

        // Finger-flesh excitation: lowpassed noise concentrated near pluck point.
        // Pluck ~1/5 along the string for round electric tone (not bridge-harsh).
        let pluck_pos = (delay_len as f32 * 0.22).clamp(2.0, delay_len as f32 - 2.0);
        let mut phase = note as f32 * 12.9898 + vel * 7.1;
        let mut lp = 0.0f32;
        for i in 0..delay_len {
            let n = hash_noise(&mut phase);
            // Flesh: heavy one-pole on the excitation.
            lp += 0.28 * (n - lp);
            let dist = (i as f32 - pluck_pos).abs() / (delay_len as f32 * 0.35).max(1.0);
            let w = (1.0 - dist).clamp(0.0, 1.0).powf(1.4);
            // Mild raised-cosine so energy isn't a brick.
            let taper = (i as f32 / delay_len as f32 * TAU).sin().abs().sqrt();
            self.delay[i] = lp * w * taper * (0.5 + vel * 0.55);
        }

        // Finger attack click (short, dark).
        let ms = (3.5 + vel * 7.0).clamp(2.5, 12.0);
        self.pluck_left = (self.sample_rate * ms / 1000.0) as u32;
        self.pluck_amp = vel * 0.42;
        self.noise_phase = note as f32 * 0.17;
    }

    pub fn process(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }
        let sr = self.sample_rate;
        self.age += 1.0 / sr;

        if self.delay.is_empty() {
            self.force_off();
            return 0.0;
        }

        // Settle fretting glide.
        self.pitch_glide *= 1.0 - (18.0 / sr);

        // Karplus–Strong with mild 2-point averaging (string stiffness).
        let n = self.delay.len();
        let i0 = self.write;
        let i1 = (i0 + 1) % n;
        let i2 = (i0 + 2) % n;
        let averaged = 0.55 * self.delay[i0] + 0.30 * self.delay[i1] + 0.15 * self.delay[i2];
        let string = averaged * self.damp;
        self.delay[i0] = string;
        // Occasional fractional advance when glide is present (slight pitch bend).
        self.write = if self.pitch_glide > 0.002 && (self.age * 400.0).fract() < self.pitch_glide {
            (i1 + 1) % n
        } else {
            i1
        };

        // Body / hollow: warm low shelf + mid bump ~150–200 Hz.
        let open = (0.10 + (self.sub_hz / 160.0) * 0.07).clamp(0.07, 0.24);
        self.body_lp += open * (string - self.body_lp);
        let band = string - self.body_lp;
        self.body_bp = self.body_bp * 0.93 + band * 0.16;
        let body = self.body_lp * 0.92 + self.body_bp * 0.48 + string * 0.08;

        // Magnetic pickup: rolls off highs, mild presence.
        self.pick_lp += 0.22 * (body - self.pick_lp);
        let pick_hi = body - self.pick_lp;
        self.pick_bp = self.pick_bp * 0.88 + pick_hi * 0.22;
        let picked = self.pick_lp * 1.05 + self.pick_bp * 0.35;

        // Soft amp / preamp saturation — rounds the wave like an active bass DI.
        let driven = (picked * 1.35).tanh() * 0.92;

        // Sub fundamental for mix weight (follows note, not a saw).
        self.sub_phase = (self.sub_phase + TAU * self.sub_hz / sr) % TAU;
        let sub = self.sub_phase.sin() * 0.26 * self.env;
        // Gentle 2nd harmonic from the amp (even-order = warm).
        let sub2 = (self.sub_phase * 2.0).sin() * 0.06 * self.env;

        // Dark finger transient.
        let mut click = 0.0;
        if self.pluck_left > 0 {
            self.pluck_left -= 1;
            let t = self.pluck_left as f32 / (sr * 0.009).max(1.0);
            let n = hash_noise(&mut self.noise_phase);
            // Lowpass the click so it isn't a digital tick.
            self.pick_lp += 0.35 * (n - self.pick_lp);
            click = self.pick_lp * self.pluck_amp * t.clamp(0.0, 1.0) * 0.28;
        }

        // Envelope: natural decay while held; mute on release.
        if self.releasing {
            self.env *= 1.0 - (3.2 / sr);
            if self.env < 0.001 {
                self.force_off();
                return 0.0;
            }
        } else {
            self.env *= 1.0 - (0.11 / sr);
            self.env = self.env.max(0.18); // sustain floor while fretted
        }

        let mut out = (driven * 0.88 + sub + sub2 + click) * self.amp * self.env;

        // DC blocker
        let y = out - self.dc_x + 0.995 * self.dc_y;
        self.dc_x = out;
        self.dc_y = y;
        out = y;

        out.clamp(-1.15, 1.15) * 0.88
    }
}

/// Small polyphonic bass (walking lines / double-stops).
#[derive(Debug)]
pub struct BassPoly {
    voices: Vec<BassVoice>,
    sample_rate: f32,
}

impl BassPoly {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            voices: (0..6).map(|_| BassVoice::new(sample_rate)).collect(),
            sample_rate,
        }
    }

    pub fn note_on(&mut self, note: u8, velocity: f32) {
        // Retrigger same pitch on an existing voice when possible.
        let target = midi_to_hz(note);
        if let Some(i) = self
            .voices
            .iter()
            .position(|v| v.active && (v.sub_hz - target).abs() < 0.5)
        {
            self.voices[i].note_on(note, velocity);
            return;
        }
        // Steal quietest / inactive voice.
        let idx = self
            .voices
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let ae = if a.active { a.env } else { -1.0 };
                let be = if b.active { b.env } else { -1.0 };
                ae.partial_cmp(&be).unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(i, _)| i)
            .unwrap_or(0);
        self.voices[idx].note_on(note, velocity);
    }

    pub fn note_off(&mut self, note: u8) {
        let hz = midi_to_hz(note);
        for v in &mut self.voices {
            if v.active && (v.sub_hz - hz).abs() < 1.5 {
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
        let mut s = 0.0;
        for v in &mut self.voices {
            s += v.process();
        }
        s.clamp(-1.3, 1.3)
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pluck_produces_energy() {
        let mut b = BassVoice::new(44_100.0);
        b.note_on(36, 0.85);
        let mut e = 0.0f32;
        for _ in 0..4_000 {
            e += b.process().abs();
        }
        assert!(e > 5.0, "expected bass energy, got {e}");
    }
}
