use nsr_core::PluginDescriptor;

/// Realtime-safe-ish DSP plugin trait (process mono buffers in place).
pub trait DspPlugin: Send {
    fn descriptor(&self) -> &PluginDescriptor;
    fn set_param(&mut self, name: &str, value: f32);
    fn param(&self, name: &str) -> Option<f32>;
    fn process(&mut self, buffer: &mut [f32]);
    fn reset(&mut self);
}

/// Simple gain / mix utility.
pub struct GainPlugin {
    desc: PluginDescriptor,
    gain: f32,
}

impl GainPlugin {
    pub fn new() -> Self {
        Self {
            desc: PluginDescriptor::neon("NSR Gain", "utility"),
            gain: 1.0,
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
        if name.eq_ignore_ascii_case("Mix") || name.eq_ignore_ascii_case("Gain") {
            self.gain = value.clamp(0.0, 2.0);
        }
    }

    fn param(&self, name: &str) -> Option<f32> {
        if name.eq_ignore_ascii_case("Mix") || name.eq_ignore_ascii_case("Gain") {
            Some(self.gain)
        } else {
            None
        }
    }

    fn process(&mut self, buffer: &mut [f32]) {
        for s in buffer.iter_mut() {
            *s *= self.gain;
        }
    }

    fn reset(&mut self) {}
}

/// Soft clip / drive effect stub.
pub struct SoftClip {
    desc: PluginDescriptor,
    drive: f32,
    mix: f32,
}

impl SoftClip {
    pub fn new() -> Self {
        Self {
            desc: PluginDescriptor::neon("NSR Soft Clip", "effect"),
            drive: 0.2,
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
            "mix" => self.mix = value.clamp(0.0, 1.0),
            _ => {}
        }
    }

    fn param(&self, name: &str) -> Option<f32> {
        match name.to_ascii_lowercase().as_str() {
            "drive" => Some(self.drive),
            "mix" => Some(self.mix),
            _ => None,
        }
    }

    fn process(&mut self, buffer: &mut [f32]) {
        let drive = 1.0 + self.drive * 8.0;
        for s in buffer.iter_mut() {
            let wet = (*s * drive).tanh();
            *s = *s * (1.0 - self.mix) + wet * self.mix;
        }
    }

    fn reset(&mut self) {}
}

/// Fixed short delay stub (feedback + mix).
pub struct SimpleDelay {
    desc: PluginDescriptor,
    buffer: Vec<f32>,
    write: usize,
    feedback: f32,
    mix: f32,
}

impl SimpleDelay {
    pub fn new(sample_rate: f32) -> Self {
        let len = (sample_rate * 0.25) as usize; // 250ms
        Self {
            desc: PluginDescriptor::neon("NSR Delay", "effect"),
            buffer: vec![0.0; len.max(1)],
            write: 0,
            feedback: 0.35,
            mix: 0.25,
        }
    }
}

impl DspPlugin for SimpleDelay {
    fn descriptor(&self) -> &PluginDescriptor {
        &self.desc
    }

    fn set_param(&mut self, name: &str, value: f32) {
        match name.to_ascii_lowercase().as_str() {
            "feedback" | "drive" => self.feedback = value.clamp(0.0, 0.95),
            "mix" => self.mix = value.clamp(0.0, 1.0),
            _ => {}
        }
    }

    fn param(&self, name: &str) -> Option<f32> {
        match name.to_ascii_lowercase().as_str() {
            "feedback" | "drive" => Some(self.feedback),
            "mix" => Some(self.mix),
            _ => None,
        }
    }

    fn process(&mut self, buffer: &mut [f32]) {
        let n = self.buffer.len();
        for s in buffer.iter_mut() {
            let delayed = self.buffer[self.write];
            let out = *s + delayed * self.mix;
            self.buffer[self.write] = *s + delayed * self.feedback;
            self.write = (self.write + 1) % n;
            *s = out;
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write = 0;
    }
}

/// Lightweight stereo-ish room reverb (mono comb + allpass stub).
pub struct SimpleReverb {
    desc: PluginDescriptor,
    comb: Vec<f32>,
    comb_i: usize,
    allpass: Vec<f32>,
    allpass_i: usize,
    mix: f32,
    size: f32,
}

impl SimpleReverb {
    pub fn new(sample_rate: f32) -> Self {
        let comb_len = ((sample_rate * 0.045) as usize).max(8);
        let ap_len = ((sample_rate * 0.012) as usize).max(4);
        Self {
            desc: PluginDescriptor::neon("NSR Reverb", "effect"),
            comb: vec![0.0; comb_len],
            comb_i: 0,
            allpass: vec![0.0; ap_len],
            allpass_i: 0,
            mix: 0.28,
            size: 0.55,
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
            "size" | "drive" | "feedback" => self.size = value.clamp(0.0, 0.95),
            _ => {}
        }
    }

    fn param(&self, name: &str) -> Option<f32> {
        match name.to_ascii_lowercase().as_str() {
            "mix" => Some(self.mix),
            "size" | "drive" | "feedback" => Some(self.size),
            _ => None,
        }
    }

    fn process(&mut self, buffer: &mut [f32]) {
        let fb = 0.55 + self.size * 0.35;
        let cn = self.comb.len();
        let an = self.allpass.len();
        for s in buffer.iter_mut() {
            let c = self.comb[self.comb_i];
            self.comb[self.comb_i] = *s + c * fb;
            self.comb_i = (self.comb_i + 1) % cn;

            let a = self.allpass[self.allpass_i];
            let ap_in = c;
            let ap_out = -ap_in + a;
            self.allpass[self.allpass_i] = ap_in + a * 0.5;
            self.allpass_i = (self.allpass_i + 1) % an;

            *s = *s * (1.0 - self.mix) + ap_out * self.mix;
        }
    }

    fn reset(&mut self) {
        self.comb.fill(0.0);
        self.allpass.fill(0.0);
        self.comb_i = 0;
        self.allpass_i = 0;
    }
}

/// Simple chorus (modulated delay).
pub struct SimpleChorus {
    desc: PluginDescriptor,
    buffer: Vec<f32>,
    write: usize,
    phase: f32,
    sample_rate: f32,
    mix: f32,
    depth: f32,
    rate: f32,
}

impl SimpleChorus {
    pub fn new(sample_rate: f32) -> Self {
        let len = ((sample_rate * 0.03) as usize).max(16);
        Self {
            desc: PluginDescriptor::neon("NSR Chorus", "effect"),
            buffer: vec![0.0; len],
            write: 0,
            phase: 0.0,
            sample_rate,
            mix: 0.35,
            depth: 0.45,
            rate: 0.35,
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
            "depth" | "drive" => self.depth = value.clamp(0.0, 1.0),
            "rate" | "feedback" => self.rate = value.clamp(0.05, 1.0),
            _ => {}
        }
    }

    fn param(&self, name: &str) -> Option<f32> {
        match name.to_ascii_lowercase().as_str() {
            "mix" => Some(self.mix),
            "depth" | "drive" => Some(self.depth),
            "rate" | "feedback" => Some(self.rate),
            _ => None,
        }
    }

    fn process(&mut self, buffer: &mut [f32]) {
        use std::f32::consts::TAU;
        let n = self.buffer.len() as f32;
        let len = self.buffer.len();
        let lfo_hz = 0.2 + self.rate * 1.8;
        for s in buffer.iter_mut() {
            self.buffer[self.write] = *s;
            let mod_samples = (2.0 + self.depth * 10.0) * (1.0 + self.phase.sin()) * 0.5;
            let read = (self.write as f32 - mod_samples).rem_euclid(n) as usize % len;
            let wet = self.buffer[read];
            *s = *s * (1.0 - self.mix) + wet * self.mix;
            self.write = (self.write + 1) % len;
            self.phase = (self.phase + TAU * lfo_hz / self.sample_rate) % TAU;
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write = 0;
        self.phase = 0.0;
    }
}
