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
