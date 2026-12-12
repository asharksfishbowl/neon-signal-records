use nsr_core::PluginDescriptor;

use crate::catalog::{db_to_lin, lin_to_db};

/// Event from a MIDI-style plugin (arpeggiator) for one clock tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MidiFxEvent {
    None,
    NoteOn { note: u8, velocity: f32 },
    NoteOff { note: u8 },
}

/// Realtime-safe-ish DSP plugin trait (process mono buffers in place).
pub trait DspPlugin: Send {
    fn descriptor(&self) -> &PluginDescriptor;
    fn set_param(&mut self, name: &str, value: f32);
    fn param(&self, name: &str) -> Option<f32>;
    fn process(&mut self, buffer: &mut [f32]);
    fn reset(&mut self);
    /// Current gain reduction in dB (positive), for dynamics plugins.
    fn meter(&self) -> f32 {
        0.0
    }
    /// MIDI note into a MIDI FX plugin (arpeggiator). Default: ignore.
    fn midi_note_on(&mut self, _note: u8, _velocity: f32) {}
    fn midi_note_off(&mut self, _note: u8) {}
    /// Replace the held chord (from a clip step). Default: ignore.
    fn midi_set_chord(&mut self, _notes: &[u8]) {}
    /// Advance MIDI FX to `beat` (quarter notes). Default: no event.
    fn midi_tick(&mut self, _beat: f64, _tempo_bpm: f32) -> MidiFxEvent {
        MidiFxEvent::None
    }
    fn is_midi_fx(&self) -> bool {
        false
    }
}

fn time_coef(ms: f32, sample_rate: f32) -> f32 {
    (-1.0 / (ms.max(0.01) * 0.001 * sample_rate)).exp()
}

/// Clean level trim (dB).
pub struct GainPlugin {
    desc: PluginDescriptor,
    gain_db: f32,
}

impl GainPlugin {
    pub fn new() -> Self {
        Self {
            desc: PluginDescriptor::neon("NSR Gain", "utility"),
            gain_db: 0.0,
        }
    }
}

impl Default for GainPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl DspPlugin for GainPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        &self.desc
    }

    fn set_param(&mut self, name: &str, value: f32) {
        if name.eq_ignore_ascii_case("Gain") {
            self.gain_db = value.clamp(-24.0, 24.0);
        }
    }

    fn param(&self, name: &str) -> Option<f32> {
        name.eq_ignore_ascii_case("Gain").then_some(self.gain_db)
    }

    fn process(&mut self, buffer: &mut [f32]) {
        let g = db_to_lin(self.gain_db);
        for s in buffer.iter_mut() {
            *s *= g;
        }
    }

    fn reset(&mut self) {}
}

/// Tanh saturator.
pub struct SoftClip {
    desc: PluginDescriptor,
    drive: f32,
    output_db: f32,
    mix: f32,
}

impl SoftClip {
    pub fn new() -> Self {
        Self {
            desc: PluginDescriptor::neon("NSR Soft Clip", "effect"),
            drive: 0.25,
            output_db: 0.0,
            mix: 1.0,
        }
    }
}

impl Default for SoftClip {
    fn default() -> Self {
        Self::new()
    }
}

impl DspPlugin for SoftClip {
    fn descriptor(&self) -> &PluginDescriptor {
        &self.desc
    }

    fn set_param(&mut self, name: &str, value: f32) {
        match name.to_ascii_lowercase().as_str() {
            "drive" => self.drive = value.clamp(0.0, 1.0),
            "output" => self.output_db = value.clamp(-12.0, 6.0),
            "mix" => self.mix = value.clamp(0.0, 1.0),
            _ => {}
        }
    }

    fn param(&self, name: &str) -> Option<f32> {
        match name.to_ascii_lowercase().as_str() {
            "drive" => Some(self.drive),
            "output" => Some(self.output_db),
            "mix" => Some(self.mix),
            _ => None,
        }
    }

    fn process(&mut self, buffer: &mut [f32]) {
        let drive = 1.0 + self.drive * 8.0;
        // Normalise so drive changes tone more than loudness.
        let norm = 1.0 / drive.tanh().max(1e-3) * (1.0 / (1.0 + self.drive * 1.5));
        let out = db_to_lin(self.output_db);
        for s in buffer.iter_mut() {
            let wet = (*s * drive).tanh() * norm;
            *s = (*s * (1.0 - self.mix) + wet * self.mix) * out;
        }
    }

    fn reset(&mut self) {}
}

/// Feedback delay with damped repeats.
pub struct SimpleDelay {
    desc: PluginDescriptor,
    buffer: Vec<f32>,
    write: usize,
    sample_rate: f32,
    time_ms: f32,
    feedback: f32,
    tone: f32,
    mix: f32,
    lp: f32,
}

impl SimpleDelay {
    pub fn new(sample_rate: f32) -> Self {
        let len = (sample_rate * 1.6) as usize;
        Self {
            desc: PluginDescriptor::neon("NSR Delay", "effect"),
            buffer: vec![0.0; len.max(2)],
            write: 0,
            sample_rate,
            time_ms: 375.0,
            feedback: 0.35,
            tone: 0.6,
            mix: 0.25,
            lp: 0.0,
        }
    }
}

impl DspPlugin for SimpleDelay {
    fn descriptor(&self) -> &PluginDescriptor {
        &self.desc
    }

    fn set_param(&mut self, name: &str, value: f32) {
        match name.to_ascii_lowercase().as_str() {
            "time" => self.time_ms = value.clamp(20.0, 1500.0),
            "feedback" => self.feedback = value.clamp(0.0, 0.95),
            "tone" => self.tone = value.clamp(0.0, 1.0),
            "mix" => self.mix = value.clamp(0.0, 1.0),
            _ => {}
        }
    }

    fn param(&self, name: &str) -> Option<f32> {
        match name.to_ascii_lowercase().as_str() {
            "time" => Some(self.time_ms),
            "feedback" => Some(self.feedback),
            "tone" => Some(self.tone),
            "mix" => Some(self.mix),
            _ => None,
        }
    }

    fn process(&mut self, buffer: &mut [f32]) {
        let n = self.buffer.len();
        let d = ((self.time_ms * 0.001 * self.sample_rate) as usize).clamp(1, n - 1);
        let a = 0.08 + self.tone * 0.92;
        for s in buffer.iter_mut() {
            let read = (self.write + n - d) % n;
            let delayed = self.buffer[read];
            self.lp += a * (delayed - self.lp);
            self.buffer[self.write] = *s + self.lp * self.feedback;
            self.write = (self.write + 1) % n;
            *s += self.lp * self.mix;
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write = 0;
        self.lp = 0.0;
    }
}

struct Comb {
    buf: Vec<f32>,
    i: usize,
    store: f32,
}

struct Allpass {
    buf: Vec<f32>,
    i: usize,
}

/// Mono Freeverb (8 damped combs → 4 allpasses).
pub struct SimpleReverb {
    desc: PluginDescriptor,
    combs: Vec<Comb>,
    allpasses: Vec<Allpass>,
    mix: f32,
    size: f32,
    damp: f32,
}

impl SimpleReverb {
    pub fn new(sample_rate: f32) -> Self {
        let k = sample_rate / 44_100.0;
        let len = |n: usize| ((n as f32 * k) as usize).max(4);
        Self {
            desc: PluginDescriptor::neon("NSR Reverb", "effect"),
            combs: [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617]
                .iter()
                .map(|&n| Comb {
                    buf: vec![0.0; len(n)],
                    i: 0,
                    store: 0.0,
                })
                .collect(),
            allpasses: [556, 441, 341, 225]
                .iter()
                .map(|&n| Allpass {
                    buf: vec![0.0; len(n)],
                    i: 0,
                })
                .collect(),
            mix: 0.28,
            size: 0.55,
            damp: 0.5,
        }
    }
}

impl DspPlugin for SimpleReverb {
    fn descriptor(&self) -> &PluginDescriptor {
        &self.desc
    }

    fn set_param(&mut self, name: &str, value: f32) {
        match name.to_ascii_lowercase().as_str() {
            "mix" => self.mix = value.clamp(0.0, 1.0),
            "size" => self.size = value.clamp(0.0, 1.0),
            "damp" => self.damp = value.clamp(0.0, 1.0),
            _ => {}
        }
    }

    fn param(&self, name: &str) -> Option<f32> {
        match name.to_ascii_lowercase().as_str() {
            "mix" => Some(self.mix),
            "size" => Some(self.size),
            "damp" => Some(self.damp),
            _ => None,
        }
    }

    fn process(&mut self, buffer: &mut [f32]) {
        let fb = 0.7 + self.size * 0.28;
        let damp = self.damp * 0.4;
        for s in buffer.iter_mut() {
            let input = *s * 0.015;
            let mut wet = 0.0;
            for c in &mut self.combs {
                let out = c.buf[c.i];
                c.store = out * (1.0 - damp) + c.store * damp;
                c.buf[c.i] = input + c.store * fb;
                c.i = (c.i + 1) % c.buf.len();
                wet += out;
            }
            for a in &mut self.allpasses {
                let b = a.buf[a.i];
                let out = b - wet;
                a.buf[a.i] = wet + b * 0.5;
                a.i = (a.i + 1) % a.buf.len();
                wet = out;
            }
            *s = *s * (1.0 - self.mix * 0.5) + wet * 3.0 * self.mix;
        }
    }

    fn reset(&mut self) {
        for c in &mut self.combs {
            c.buf.fill(0.0);
            c.store = 0.0;
            c.i = 0;
        }
        for a in &mut self.allpasses {
            a.buf.fill(0.0);
            a.i = 0;
        }
    }
}

/// Chorus (LFO-modulated short delay, interpolated).
pub struct SimpleChorus {
    desc: PluginDescriptor,
    buffer: Vec<f32>,
    write: usize,
    phase: f32,
    sample_rate: f32,
    mix: f32,
    depth: f32,
    rate_hz: f32,
}

impl SimpleChorus {
    pub fn new(sample_rate: f32) -> Self {
        let len = ((sample_rate * 0.04) as usize).max(16);
        Self {
            desc: PluginDescriptor::neon("NSR Chorus", "effect"),
            buffer: vec![0.0; len],
            write: 0,
            phase: 0.0,
            sample_rate,
            mix: 0.35,
            depth: 0.45,
            rate_hz: 0.8,
        }
    }
}

impl DspPlugin for SimpleChorus {
    fn descriptor(&self) -> &PluginDescriptor {
        &self.desc
    }

    fn set_param(&mut self, name: &str, value: f32) {
        match name.to_ascii_lowercase().as_str() {
            "mix" => self.mix = value.clamp(0.0, 1.0),
            "depth" => self.depth = value.clamp(0.0, 1.0),
            "rate" => self.rate_hz = value.clamp(0.05, 5.0),
            _ => {}
        }
    }

    fn param(&self, name: &str) -> Option<f32> {
        match name.to_ascii_lowercase().as_str() {
            "mix" => Some(self.mix),
            "depth" => Some(self.depth),
            "rate" => Some(self.rate_hz),
            _ => None,
        }
    }

    fn process(&mut self, buffer: &mut [f32]) {
        use std::f32::consts::TAU;
        let len = self.buffer.len();
        let base = 0.007 * self.sample_rate;
        let swing = self.depth * 0.005 * self.sample_rate;
        for s in buffer.iter_mut() {
            self.buffer[self.write] = *s;
            let delay = (base + swing * self.phase.sin()).clamp(1.0, len as f32 - 2.0);
            let pos = self.write as f32 - delay + len as f32;
            let i0 = pos.floor() as usize % len;
            let i1 = (i0 + 1) % len;
            let frac = pos.fract();
            let wet = self.buffer[i0] * (1.0 - frac) + self.buffer[i1] * frac;
            *s = *s * (1.0 - self.mix * 0.5) + wet * self.mix * 0.7;
            self.write = (self.write + 1) % len;
            self.phase = (self.phase + TAU * self.rate_hz / self.sample_rate) % TAU;
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write = 0;
        self.phase = 0.0;
    }
}

/// Feed-forward soft-knee compressor with smoothed gain computer.
pub struct Compressor {
    desc: PluginDescriptor,
    sample_rate: f32,
    threshold: f32,
    ratio: f32,
    attack_ms: f32,
    release_ms: f32,
    knee: f32,
    makeup: f32,
    mix: f32,
    /// Smoothed gain change in dB (≤ 0).
    gain_db: f32,
    env: f32,
}

impl Compressor {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            desc: PluginDescriptor::neon("NSR Compressor", "dynamics"),
            sample_rate,
            threshold: -18.0,
            ratio: 4.0,
            attack_ms: 10.0,
            release_ms: 150.0,
            knee: 6.0,
            makeup: 0.0,
            mix: 1.0,
            gain_db: 0.0,
            env: 0.0,
        }
    }

    /// Static curve: output level for an input level (both dB).
    pub fn curve(&self, x: f32) -> f32 {
        let (t, r, w) = (self.threshold, self.ratio, self.knee);
        let over = x - t;
        if 2.0 * over < -w {
            x
        } else if w > 0.0 && 2.0 * over.abs() <= w {
            x + (1.0 / r - 1.0) * (over + w * 0.5).powi(2) / (2.0 * w)
        } else {
            t + over / r
        }
    }
}

impl DspPlugin for Compressor {
    fn descriptor(&self) -> &PluginDescriptor {
        &self.desc
    }

    fn set_param(&mut self, name: &str, value: f32) {
        match name.to_ascii_lowercase().as_str() {
            "threshold" => self.threshold = value.clamp(-60.0, 0.0),
            "ratio" => self.ratio = value.clamp(1.0, 20.0),
            "attack" => self.attack_ms = value.clamp(0.1, 100.0),
            "release" => self.release_ms = value.clamp(10.0, 1000.0),
            "knee" => self.knee = value.clamp(0.0, 12.0),
            "makeup" => self.makeup = value.clamp(0.0, 24.0),
            "mix" => self.mix = value.clamp(0.0, 1.0),
            _ => {}
        }
    }

    fn param(&self, name: &str) -> Option<f32> {
        match name.to_ascii_lowercase().as_str() {
            "threshold" => Some(self.threshold),
            "ratio" => Some(self.ratio),
            "attack" => Some(self.attack_ms),
            "release" => Some(self.release_ms),
            "knee" => Some(self.knee),
            "makeup" => Some(self.makeup),
            "mix" => Some(self.mix),
            _ => None,
        }
    }

    fn process(&mut self, buffer: &mut [f32]) {
        let att = time_coef(self.attack_ms, self.sample_rate);
        let rel = time_coef(self.release_ms, self.sample_rate);
        // Fast peak detector so the attack stage sees transients.
        let det_rel = time_coef(5.0, self.sample_rate);
        let makeup = db_to_lin(self.makeup);
        for s in buffer.iter_mut() {
            let a = s.abs();
            self.env = if a > self.env { a } else { a + det_rel * (self.env - a) };
            let x = lin_to_db(self.env);
            let target = self.curve(x) - x;
            let c = if target < self.gain_db { att } else { rel };
            self.gain_db = target + c * (self.gain_db - target);
            let wet = *s * db_to_lin(self.gain_db) * makeup;
            *s = *s * (1.0 - self.mix) + wet * self.mix;
        }
    }

    fn reset(&mut self) {
        self.gain_db = 0.0;
        self.env = 0.0;
    }

    fn meter(&self) -> f32 {
        -self.gain_db
    }
}

/// Peak limiter: instant attack, smooth release, hard ceiling.
pub struct Limiter {
    desc: PluginDescriptor,
    sample_rate: f32,
    gain_db: f32,
    ceiling_db: f32,
    release_ms: f32,
    g: f32,
}

impl Limiter {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            desc: PluginDescriptor::neon("NSR Limiter", "dynamics"),
            sample_rate,
            gain_db: 0.0,
            ceiling_db: -1.0,
            release_ms: 80.0,
            g: 1.0,
        }
    }
}

impl DspPlugin for Limiter {
    fn descriptor(&self) -> &PluginDescriptor {
        &self.desc
    }

    fn set_param(&mut self, name: &str, value: f32) {
        match name.to_ascii_lowercase().as_str() {
            "gain" => self.gain_db = value.clamp(0.0, 24.0),
            "ceiling" => self.ceiling_db = value.clamp(-12.0, 0.0),
            "release" => self.release_ms = value.clamp(10.0, 500.0),
            _ => {}
        }
    }

    fn param(&self, name: &str) -> Option<f32> {
        match name.to_ascii_lowercase().as_str() {
            "gain" => Some(self.gain_db),
            "ceiling" => Some(self.ceiling_db),
            "release" => Some(self.release_ms),
            _ => None,
        }
    }

    fn process(&mut self, buffer: &mut [f32]) {
        let pre = db_to_lin(self.gain_db);
        let ceil = db_to_lin(self.ceiling_db);
        let rel = time_coef(self.release_ms, self.sample_rate);
        for s in buffer.iter_mut() {
            let x = *s * pre;
            let target = if x.abs() > ceil { ceil / x.abs() } else { 1.0 };
            self.g = if target < self.g { target } else { target + rel * (self.g - target) };
            *s = (x * self.g).clamp(-ceil, ceil);
        }
    }

    fn reset(&mut self) {
        self.g = 1.0;
    }

    fn meter(&self) -> f32 {
        -lin_to_db(self.g)
    }
}

#[derive(Clone, Copy, Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn set(&mut self, b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) {
        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }

    fn low_shelf(&mut self, sr: f32, f0: f32, db: f32) {
        let a = 10f32.powf(db / 40.0);
        let w = std::f32::consts::TAU * f0 / sr;
        let (sn, cs) = w.sin_cos();
        let alpha = sn / 2.0 * std::f32::consts::SQRT_2;
        let sa = 2.0 * a.sqrt() * alpha;
        self.set(
            a * ((a + 1.0) - (a - 1.0) * cs + sa),
            2.0 * a * ((a - 1.0) - (a + 1.0) * cs),
            a * ((a + 1.0) - (a - 1.0) * cs - sa),
            (a + 1.0) + (a - 1.0) * cs + sa,
            -2.0 * ((a - 1.0) + (a + 1.0) * cs),
            (a + 1.0) + (a - 1.0) * cs - sa,
        );
    }

    fn high_shelf(&mut self, sr: f32, f0: f32, db: f32) {
        let a = 10f32.powf(db / 40.0);
        let w = std::f32::consts::TAU * f0 / sr;
        let (sn, cs) = w.sin_cos();
        let alpha = sn / 2.0 * std::f32::consts::SQRT_2;
        let sa = 2.0 * a.sqrt() * alpha;
        self.set(
            a * ((a + 1.0) + (a - 1.0) * cs + sa),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * cs),
            a * ((a + 1.0) + (a - 1.0) * cs - sa),
            (a + 1.0) - (a - 1.0) * cs + sa,
            2.0 * ((a - 1.0) - (a + 1.0) * cs),
            (a + 1.0) - (a - 1.0) * cs - sa,
        );
    }

    fn peak(&mut self, sr: f32, f0: f32, db: f32, q: f32) {
        let a = 10f32.powf(db / 40.0);
        let w = std::f32::consts::TAU * f0 / sr;
        let (sn, cs) = w.sin_cos();
        let alpha = sn / (2.0 * q);
        self.set(
            1.0 + alpha * a,
            -2.0 * cs,
            1.0 - alpha * a,
            1.0 + alpha / a,
            -2.0 * cs,
            1.0 - alpha / a,
        );
    }

    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Three-band EQ (low shelf, mid bell, high shelf).
pub struct EqThree {
    desc: PluginDescriptor,
    sample_rate: f32,
    low: f32,
    mid: f32,
    mid_freq: f32,
    high: f32,
    bands: [Biquad; 3],
    dirty: bool,
}

impl EqThree {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            desc: PluginDescriptor::neon("NSR EQ Three", "eq"),
            sample_rate,
            low: 0.0,
            mid: 0.0,
            mid_freq: 1000.0,
            high: 0.0,
            bands: [Biquad::default(); 3],
            dirty: true,
        }
    }
}

impl DspPlugin for EqThree {
    fn descriptor(&self) -> &PluginDescriptor {
        &self.desc
    }

    fn set_param(&mut self, name: &str, value: f32) {
        let slot = match name.to_ascii_lowercase().as_str() {
            "low" => &mut self.low,
            "mid" => &mut self.mid,
            "mid freq" => &mut self.mid_freq,
            "high" => &mut self.high,
            _ => return,
        };
        let v = if name.eq_ignore_ascii_case("mid freq") {
            value.clamp(200.0, 5000.0)
        } else {
            value.clamp(-15.0, 15.0)
        };
        if *slot != v {
            *slot = v;
            self.dirty = true;
        }
    }

    fn param(&self, name: &str) -> Option<f32> {
        match name.to_ascii_lowercase().as_str() {
            "low" => Some(self.low),
            "mid" => Some(self.mid),
            "mid freq" => Some(self.mid_freq),
            "high" => Some(self.high),
            _ => None,
        }
    }

    fn process(&mut self, buffer: &mut [f32]) {
        if self.dirty {
            let sr = self.sample_rate;
            self.bands[0].low_shelf(sr, 200.0, self.low);
            self.bands[1].peak(sr, self.mid_freq, self.mid, 0.9);
            self.bands[2].high_shelf(sr, 5000.0, self.high);
            self.dirty = false;
        }
        for s in buffer.iter_mut() {
            let mut x = *s;
            for b in &mut self.bands {
                x = b.run(x);
            }
            *s = x;
        }
    }

    fn reset(&mut self) {
        for b in &mut self.bands {
            b.z1 = 0.0;
            b.z2 = 0.0;
        }
    }
}

/// Resonant TPT state-variable filter.
pub struct SvFilter {
    desc: PluginDescriptor,
    sample_rate: f32,
    mode: u8,
    cutoff: f32,
    resonance: f32,
    ic1: f32,
    ic2: f32,
}

impl SvFilter {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            desc: PluginDescriptor::neon("NSR Filter", "eq"),
            sample_rate,
            mode: 0,
            cutoff: 2000.0,
            resonance: 0.2,
            ic1: 0.0,
            ic2: 0.0,
        }
    }
}

impl DspPlugin for SvFilter {
    fn descriptor(&self) -> &PluginDescriptor {
        &self.desc
    }

    fn set_param(&mut self, name: &str, value: f32) {
        match name.to_ascii_lowercase().as_str() {
            "type" => self.mode = value.round().clamp(0.0, 2.0) as u8,
            "cutoff" => self.cutoff = value.clamp(20.0, 20_000.0),
            "resonance" => self.resonance = value.clamp(0.0, 1.0),
            _ => {}
        }
    }

    fn param(&self, name: &str) -> Option<f32> {
        match name.to_ascii_lowercase().as_str() {
            "type" => Some(self.mode as f32),
            "cutoff" => Some(self.cutoff),
            "resonance" => Some(self.resonance),
            _ => None,
        }
    }

    fn process(&mut self, buffer: &mut [f32]) {
        let fc = self.cutoff.min(self.sample_rate * 0.45);
        let g = (std::f32::consts::PI * fc / self.sample_rate).tan();
        let k = 2.0 - 1.95 * self.resonance;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        for s in buffer.iter_mut() {
            let x = *s;
            let v3 = x - self.ic2;
            let v1 = a1 * self.ic1 + a2 * v3;
            let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
            self.ic1 = 2.0 * v1 - self.ic1;
            self.ic2 = 2.0 * v2 - self.ic2;
            *s = match self.mode {
                1 => x - k * v1 - v2,
                2 => v1 * k,
                _ => v2,
            };
        }
    }

    fn reset(&mut self) {
        self.ic1 = 0.0;
        self.ic2 = 0.0;
    }
}

/// MIDI arpeggiator — holds a chord and emits timed notes (audio passthrough).
pub struct Arpeggiator {
    desc: PluginDescriptor,
    held: Vec<(u8, f32)>,
    pattern: u8,
    rate: u8,
    gate: f32,
    octaves: u8,
    step_idx: usize,
    last_step: i64,
    sounding: Option<u8>,
    rng: u32,
}

impl Arpeggiator {
    pub fn new() -> Self {
        Self {
            desc: PluginDescriptor::neon("NSR Arpeggiator", "midi"),
            held: Vec::new(),
            pattern: 0,
            rate: 2,
            gate: 0.7,
            octaves: 0,
            step_idx: 0,
            last_step: i64::MIN,
            sounding: None,
            rng: 0xA5A5_1234,
        }
    }

    fn next_rand(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }

    fn sequence(&self) -> Vec<(u8, f32)> {
        if self.held.is_empty() {
            return Vec::new();
        }
        let mut base = self.held.clone();
        match self.pattern {
            1 => base.reverse(),
            2 => {
                let up = base.clone();
                let mut down = base.clone();
                down.reverse();
                if down.len() > 2 {
                    let take_n = down.len().saturating_sub(2);
                    base = up;
                    base.extend(down.into_iter().skip(1).take(take_n));
                } else {
                    base = up;
                }
            }
            3 => {} // as played
            4 => {
                // random order each rebuild — sorted then shuffled lightly via index
            }
            _ => {}
        }
        let extra = self.octaves.min(2) as usize;
        let mut out = base.clone();
        for oct in 1..=extra {
            for &(n, v) in &base {
                let nn = n.saturating_add((12 * oct) as u8).min(108);
                out.push((nn, v));
            }
        }
        if self.pattern == 4 && out.len() > 1 {
            // deterministic shuffle from rng seed copy
            let mut r = self.rng;
            for i in (1..out.len()).rev() {
                r = r.wrapping_mul(1664525).wrapping_add(1013904223);
                let j = (r as usize) % (i + 1);
                out.swap(i, j);
            }
        }
        out
    }

    fn rate_div(&self) -> f64 {
        match self.rate {
            0 => 1.0,
            1 => 2.0,
            3 => 8.0,
            _ => 4.0,
        }
    }
}

impl Default for Arpeggiator {
    fn default() -> Self {
        Self::new()
    }
}

impl DspPlugin for Arpeggiator {
    fn descriptor(&self) -> &PluginDescriptor {
        &self.desc
    }

    fn set_param(&mut self, name: &str, value: f32) {
        match name.to_ascii_lowercase().as_str() {
            "pattern" => self.pattern = value.round().clamp(0.0, 4.0) as u8,
            "rate" => self.rate = value.round().clamp(0.0, 3.0) as u8,
            "gate" => self.gate = value.clamp(0.05, 1.0),
            "octaves" => self.octaves = value.round().clamp(0.0, 2.0) as u8,
            _ => {}
        }
    }

    fn param(&self, name: &str) -> Option<f32> {
        match name.to_ascii_lowercase().as_str() {
            "pattern" => Some(self.pattern as f32),
            "rate" => Some(self.rate as f32),
            "gate" => Some(self.gate),
            "octaves" => Some(self.octaves as f32),
            _ => None,
        }
    }

    fn process(&mut self, _buffer: &mut [f32]) {
        // MIDI FX — audio is passthrough.
    }

    fn reset(&mut self) {
        self.held.clear();
        self.step_idx = 0;
        self.last_step = i64::MIN;
        self.sounding = None;
    }

    fn midi_note_on(&mut self, note: u8, velocity: f32) {
        self.held.retain(|(n, _)| *n != note);
        self.held.push((note, velocity.clamp(0.0, 1.0)));
    }

    fn midi_note_off(&mut self, note: u8) {
        self.held.retain(|(n, _)| *n != note);
        if self.held.is_empty() {
            self.step_idx = 0;
            self.last_step = i64::MIN;
        }
    }

    fn midi_set_chord(&mut self, notes: &[u8]) {
        self.held = notes.iter().filter(|&&n| n != 0).map(|&n| (n, 0.85)).collect();
        self.step_idx = 0;
        self.last_step = i64::MIN;
    }

    fn midi_tick(&mut self, beat: f64, _tempo_bpm: f32) -> MidiFxEvent {
        let seq = self.sequence();
        if seq.is_empty() {
            if let Some(n) = self.sounding.take() {
                return MidiFxEvent::NoteOff { note: n };
            }
            return MidiFxEvent::None;
        }
        let div = self.rate_div();
        let step = (beat * div).floor() as i64;
        let phase = beat * div - step as f64;
        if step != self.last_step {
            self.last_step = step;
            let prev = self.sounding.take();
            let (note, vel) = if self.pattern == 4 {
                let i = (self.next_rand() * seq.len() as f32) as usize % seq.len();
                seq[i]
            } else {
                let i = self.step_idx % seq.len();
                self.step_idx = self.step_idx.wrapping_add(1);
                seq[i]
            };
            self.sounding = Some(note);
            if let Some(p) = prev {
                if p != note {
                    // Prefer note-on; caller may need off — emit on, off handled next tick via gate
                    let _ = p;
                }
            }
            return MidiFxEvent::NoteOn {
                note,
                velocity: vel,
            };
        }
        if let Some(n) = self.sounding {
            if phase > self.gate as f64 {
                self.sounding = None;
                return MidiFxEvent::NoteOff { note: n };
            }
        }
        MidiFxEvent::None
    }

    fn is_midi_fx(&self) -> bool {
        true
    }
}

/// Classic multi-stage phaser.
pub struct Phaser {
    desc: PluginDescriptor,
    sample_rate: f32,
    rate_hz: f32,
    depth: f32,
    feedback: f32,
    mix: f32,
    phase: f32,
    ap: [f32; 6],
    z: f32,
}

impl Phaser {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            desc: PluginDescriptor::neon("NSR Phaser", "effect"),
            sample_rate,
            rate_hz: 0.4,
            depth: 0.7,
            feedback: 0.35,
            mix: 0.5,
            phase: 0.0,
            ap: [0.0; 6],
            z: 0.0,
        }
    }
}

impl DspPlugin for Phaser {
    fn descriptor(&self) -> &PluginDescriptor {
        &self.desc
    }

    fn set_param(&mut self, name: &str, value: f32) {
        match name.to_ascii_lowercase().as_str() {
            "rate" => self.rate_hz = value.clamp(0.05, 8.0),
            "depth" => self.depth = value.clamp(0.0, 1.0),
            "feedback" => self.feedback = value.clamp(0.0, 0.9),
            "mix" => self.mix = value.clamp(0.0, 1.0),
            _ => {}
        }
    }

    fn param(&self, name: &str) -> Option<f32> {
        match name.to_ascii_lowercase().as_str() {
            "rate" => Some(self.rate_hz),
            "depth" => Some(self.depth),
            "feedback" => Some(self.feedback),
            "mix" => Some(self.mix),
            _ => None,
        }
    }

    fn process(&mut self, buffer: &mut [f32]) {
        use std::f32::consts::TAU;
        for s in buffer.iter_mut() {
            let lfo = 0.5 + 0.5 * self.phase.sin();
            let coeff = (0.1 + self.depth * 0.85 * lfo).clamp(0.05, 0.95);
            let mut x = *s + self.z * self.feedback;
            for a in &mut self.ap {
                let y = -x + *a;
                *a = x + coeff * y;
                x = y;
            }
            self.z = x;
            *s = *s * (1.0 - self.mix) + x * self.mix;
            self.phase = (self.phase + TAU * self.rate_hz / self.sample_rate) % TAU;
        }
    }

    fn reset(&mut self) {
        self.ap = [0.0; 6];
        self.z = 0.0;
        self.phase = 0.0;
    }
}

/// Flanger — short modulated delay with feedback.
pub struct Flanger {
    desc: PluginDescriptor,
    buffer: Vec<f32>,
    write: usize,
    phase: f32,
    sample_rate: f32,
    rate_hz: f32,
    depth: f32,
    feedback: f32,
    mix: f32,
}

impl Flanger {
    pub fn new(sample_rate: f32) -> Self {
        let len = ((sample_rate * 0.02) as usize).max(32);
        Self {
            desc: PluginDescriptor::neon("NSR Flanger", "effect"),
            buffer: vec![0.0; len],
            write: 0,
            phase: 0.0,
            sample_rate,
            rate_hz: 0.25,
            depth: 0.6,
            feedback: 0.4,
            mix: 0.45,
        }
    }
}

impl DspPlugin for Flanger {
    fn descriptor(&self) -> &PluginDescriptor {
        &self.desc
    }

    fn set_param(&mut self, name: &str, value: f32) {
        match name.to_ascii_lowercase().as_str() {
            "rate" => self.rate_hz = value.clamp(0.05, 5.0),
            "depth" => self.depth = value.clamp(0.0, 1.0),
            "feedback" => self.feedback = value.clamp(0.0, 0.9),
            "mix" => self.mix = value.clamp(0.0, 1.0),
            _ => {}
        }
    }

    fn param(&self, name: &str) -> Option<f32> {
        match name.to_ascii_lowercase().as_str() {
            "rate" => Some(self.rate_hz),
            "depth" => Some(self.depth),
            "feedback" => Some(self.feedback),
            "mix" => Some(self.mix),
            _ => None,
        }
    }

    fn process(&mut self, buffer: &mut [f32]) {
        use std::f32::consts::TAU;
        let len = self.buffer.len();
        let base = 0.001 * self.sample_rate;
        let swing = self.depth * 0.008 * self.sample_rate;
        for s in buffer.iter_mut() {
            let delay = (base + swing * (0.5 + 0.5 * self.phase.sin())).clamp(1.0, len as f32 - 2.0);
            let pos = self.write as f32 - delay + len as f32;
            let i0 = pos.floor() as usize % len;
            let i1 = (i0 + 1) % len;
            let frac = pos.fract();
            let wet = self.buffer[i0] * (1.0 - frac) + self.buffer[i1] * frac;
            let input = (*s + wet * self.feedback).clamp(-1.5, 1.5);
            self.buffer[self.write] = input;
            *s = *s * (1.0 - self.mix) + wet * self.mix;
            self.write = (self.write + 1) % len;
            self.phase = (self.phase + TAU * self.rate_hz / self.sample_rate) % TAU;
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write = 0;
        self.phase = 0.0;
    }
}

/// Amplitude tremolo.
pub struct Tremolo {
    desc: PluginDescriptor,
    sample_rate: f32,
    rate_hz: f32,
    depth: f32,
    phase: f32,
}

impl Tremolo {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            desc: PluginDescriptor::neon("NSR Tremolo", "effect"),
            sample_rate,
            rate_hz: 4.0,
            depth: 0.55,
            phase: 0.0,
        }
    }
}

impl DspPlugin for Tremolo {
    fn descriptor(&self) -> &PluginDescriptor {
        &self.desc
    }

    fn set_param(&mut self, name: &str, value: f32) {
        match name.to_ascii_lowercase().as_str() {
            "rate" => self.rate_hz = value.clamp(0.1, 20.0),
            "depth" => self.depth = value.clamp(0.0, 1.0),
            _ => {}
        }
    }

    fn param(&self, name: &str) -> Option<f32> {
        match name.to_ascii_lowercase().as_str() {
            "rate" => Some(self.rate_hz),
            "depth" => Some(self.depth),
            _ => None,
        }
    }

    fn process(&mut self, buffer: &mut [f32]) {
        use std::f32::consts::TAU;
        for s in buffer.iter_mut() {
            let mod_ = 1.0 - self.depth * (0.5 + 0.5 * self.phase.sin());
            *s *= mod_;
            self.phase = (self.phase + TAU * self.rate_hz / self.sample_rate) % TAU;
        }
    }

    fn reset(&mut self) {
        self.phase = 0.0;
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48_000.0;

    fn sine(freq: f32, amp: f32, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| (std::f32::consts::TAU * freq * i as f32 / SR).sin() * amp)
            .collect()
    }

    fn peak(b: &[f32]) -> f32 {
        b.iter().fold(0.0f32, |m, s| m.max(s.abs()))
    }

    #[test]
    fn compressor_reduces_loud_signal() {
        let mut c = Compressor::new(SR);
        c.set_param("Threshold", -20.0);
        c.set_param("Ratio", 4.0);
        c.set_param("Knee", 0.0);
        let mut buf = sine(220.0, 1.0, 48_000);
        c.process(&mut buf);
        let tail = peak(&buf[24_000..]);
        // 0 dB in, -20 threshold, 4:1 → -15 dB out ≈ 0.178.
        assert!((lin_to_db(tail) + 15.0).abs() < 1.5, "tail {}", lin_to_db(tail));
        assert!((c.meter() - 15.0).abs() < 1.5);
    }

    #[test]
    fn compressor_leaves_quiet_signal() {
        let mut c = Compressor::new(SR);
        c.set_param("Threshold", -10.0);
        let mut buf = sine(220.0, 0.05, 24_000);
        c.process(&mut buf);
        assert!((peak(&buf[12_000..]) - 0.05).abs() < 0.003);
    }

    #[test]
    fn limiter_holds_ceiling() {
        let mut l = Limiter::new(SR);
        l.set_param("Gain", 12.0);
        l.set_param("Ceiling", -3.0);
        let mut buf = sine(100.0, 0.8, 24_000);
        l.process(&mut buf);
        assert!(peak(&buf) <= db_to_lin(-3.0) + 1e-5);
        assert!(l.meter() > 6.0);
    }

    #[test]
    fn lowpass_attenuates_highs() {
        let mut f = SvFilter::new(SR);
        f.set_param("Cutoff", 500.0);
        let mut buf = sine(8000.0, 1.0, 24_000);
        f.process(&mut buf);
        assert!(peak(&buf[12_000..]) < 0.05);
    }

    #[test]
    fn eq_boosts_low_band() {
        let mut eq = EqThree::new(SR);
        eq.set_param("Low", 12.0);
        let mut buf = sine(60.0, 0.1, 48_000);
        eq.process(&mut buf);
        let gain = lin_to_db(peak(&buf[24_000..]) / 0.1);
        assert!(gain > 9.0 && gain < 13.0, "gain {gain}");
    }

    #[test]
    fn reverb_and_delay_stay_finite() {
        let mut r = SimpleReverb::new(SR);
        r.set_param("Size", 1.0);
        let mut d = SimpleDelay::new(SR);
        d.set_param("Feedback", 0.95);
        let mut buf = sine(330.0, 1.0, 96_000);
        r.process(&mut buf);
        d.process(&mut buf);
        assert!(buf.iter().all(|s| s.is_finite()) && peak(&buf) < 20.0);
    }
}
