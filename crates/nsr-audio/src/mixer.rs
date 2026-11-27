/// Simple N-channel → stereo mixer with master gain.
#[derive(Debug, Clone)]
pub struct Mixer {
    pub master_gain: f32,
    pub channel_gains: Vec<f32>,
    pub channel_muted: Vec<bool>,
}

impl Mixer {
    pub fn new(channels: usize) -> Self {
        Self {
            master_gain: 0.85,
            channel_gains: vec![0.8; channels],
            channel_muted: vec![false; channels],
        }
    }

    pub fn ensure_channels(&mut self, n: usize) {
        while self.channel_gains.len() < n {
            self.channel_gains.push(0.8);
            self.channel_muted.push(false);
        }
    }

    /// Mix mono channel samples into a stereo frame (L=R).
    pub fn mix_mono(&self, channel_samples: &[f32]) -> (f32, f32) {
        let mut sum = 0.0f32;
        for (i, &s) in channel_samples.iter().enumerate() {
            if self.channel_muted.get(i).copied().unwrap_or(false) {
                continue;
            }
            let g = self.channel_gains.get(i).copied().unwrap_or(0.8);
            sum += s * g;
        }
        let out = (sum * self.master_gain).clamp(-1.0, 1.0);
        (out, out)
    }
}
