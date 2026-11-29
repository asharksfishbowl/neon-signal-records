/// Simple N-channel → stereo mixer with master gain, soft limiter, and peak meters.
#[derive(Debug, Clone)]
pub struct Mixer {
    pub master_gain: f32,
    pub channel_gains: Vec<f32>,
    pub channel_muted: Vec<bool>,
    /// Peak envelopes for UI meters (0..~1+).
    channel_peaks: Vec<f32>,
    master_peak: f32,
}

/// Snapshot of mixer meters for the UI.
#[derive(Debug, Clone, Default)]
pub struct MeterLevels {
    pub tracks: Vec<f32>,
    pub master: f32,
}

impl Mixer {
    pub fn new(channels: usize) -> Self {
        Self {
            master_gain: 0.75,
            channel_gains: vec![0.8; channels],
            channel_muted: vec![false; channels],
            channel_peaks: vec![0.0; channels],
            master_peak: 0.0,
        }
    }

    pub fn ensure_channels(&mut self, n: usize) {
        while self.channel_gains.len() < n {
            self.channel_gains.push(0.8);
            self.channel_muted.push(false);
            self.channel_peaks.push(0.0);
        }
    }

    pub fn set_channel_level(&mut self, index: usize, gain: f32, muted: bool) {
        self.ensure_channels(index + 1);
        if let Some(g) = self.channel_gains.get_mut(index) {
            *g = gain.clamp(0.0, 1.5);
        }
        if let Some(m) = self.channel_muted.get_mut(index) {
            *m = muted;
        }
    }

    pub fn set_master(&mut self, gain: f32) {
        self.master_gain = gain.clamp(0.0, 1.5);
    }

    /// Mix mono channel samples into a stereo frame (L=R) with soft limiting.
    /// Updates peak meters for the Levels UI.
    pub fn mix_mono(&mut self, channel_samples: &[f32]) -> (f32, f32) {
        self.ensure_channels(channel_samples.len());
        let mut sum = 0.0f32;
        for (i, &s) in channel_samples.iter().enumerate() {
            if self.channel_muted.get(i).copied().unwrap_or(false) {
                if let Some(p) = self.channel_peaks.get_mut(i) {
                    *p *= 0.999; // still decay while muted
                }
                continue;
            }
            let g = self.channel_gains.get(i).copied().unwrap_or(0.8);
            let wet = s * g;
            sum += wet;
            if let Some(p) = self.channel_peaks.get_mut(i) {
                let level = wet.abs();
                *p = (*p * 0.9995).max(level);
            }
        }
        let driven = sum * self.master_gain * 1.15;
        let out = (driven.tanh() * 0.92).clamp(-1.0, 1.0);
        self.master_peak = (self.master_peak * 0.9995).max(out.abs());
        (out, out)
    }

    /// Copy current peaks for the UI, then apply release ballistics.
    pub fn snapshot_meters(&mut self, release: f32) -> MeterLevels {
        let tracks = self.channel_peaks.clone();
        let master = self.master_peak;
        let rel = release.clamp(0.5, 0.99);
        for p in &mut self.channel_peaks {
            *p *= rel;
            if *p < 1e-4 {
                *p = 0.0;
            }
        }
        self.master_peak *= rel;
        if self.master_peak < 1e-4 {
            self.master_peak = 0.0;
        }
        MeterLevels { tracks, master }
    }
}
