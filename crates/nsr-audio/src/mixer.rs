/// N-channel → stereo mixer with pan, master gain, soft limiter, and peak meters.

#[derive(Debug, Clone)]
pub struct Mixer {
    pub master_gain: f32,
    pub channel_gains: Vec<f32>,
    pub channel_pans: Vec<f32>,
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
            // Ableton-style unity on the Main bus; soft-knee only near full scale.
            master_gain: 1.0,
            channel_gains: vec![1.0; channels],
            channel_pans: vec![0.0; channels],
            channel_muted: vec![false; channels],
            channel_peaks: vec![0.0; channels],
            master_peak: 0.0,
        }
    }

    pub fn ensure_channels(&mut self, n: usize) {
        while self.channel_gains.len() < n {
            self.channel_gains.push(1.0);
            self.channel_pans.push(0.0);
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

    pub fn set_channel_pan(&mut self, index: usize, pan: f32) {
        self.ensure_channels(index + 1);
        if let Some(p) = self.channel_pans.get_mut(index) {
            *p = pan.clamp(-1.0, 1.0);
        }
    }

    pub fn set_master(&mut self, gain: f32) {
        self.master_gain = gain.clamp(0.0, 1.5);
    }

    /// Bump a channel peak (e.g. sampled-piano bus that bypasses mix_mono).
    pub fn bump_channel_peak(&mut self, index: usize, level: f32) {
        self.ensure_channels(index + 1);
        if let Some(p) = self.channel_peaks.get_mut(index) {
            *p = (*p * 0.9995).max(level.abs());
        }
    }

    /// Bump master peak from the final stereo bus.
    pub fn bump_master_peak(&mut self, level: f32) {
        self.master_peak = (self.master_peak * 0.9995).max(level.abs());
    }

    /// Constant-power pan: pan −1 = full L, 0 = center, +1 = full R.
    pub fn pan_gains(pan: f32) -> (f32, f32) {
        let p = (pan.clamp(-1.0, 1.0) + 1.0) * 0.5; // 0..1
        let angle = p * std::f32::consts::FRAC_PI_2;
        (angle.cos(), angle.sin())
    }

    /// Mix mono channel samples into a stereo frame with pan + soft limiting.
    pub fn mix_mono(&mut self, channel_samples: &[f32]) -> (f32, f32) {
        self.mix_with_return(channel_samples, (0.0, 0.0))
    }

    /// Like [`Self::mix_mono`], plus a stereo return (e.g. the SoundFont reverb)
    /// summed pre-master so it shares master gain and limiting with the tracks.
    pub fn mix_with_return(&mut self, channel_samples: &[f32], ret: (f32, f32)) -> (f32, f32) {
        self.ensure_channels(channel_samples.len());
        let mut left = 0.0f32;
        let mut right = 0.0f32;
        for (i, &s) in channel_samples.iter().enumerate() {
            if self.channel_muted.get(i).copied().unwrap_or(false) {
                if let Some(p) = self.channel_peaks.get_mut(i) {
                    *p *= 0.999;
                }
                continue;
            }
            let g = self.channel_gains.get(i).copied().unwrap_or(1.0);
            let pan = self.channel_pans.get(i).copied().unwrap_or(0.0);
            let (gl, gr) = Self::pan_gains(pan);
            // Ableton/FL/Logic float path: tracks stay linear. Summing can exceed
            // 0 dBFS internally; only the master output protects the DAC.
            let wet = s * g;
            left += wet * gl;
            right += wet * gr;
            if let Some(p) = self.channel_peaks.get_mut(i) {
                let level = wet.abs() * 2.2;
                *p = (*p * 0.9995).max(level);
            }
        }
        left += ret.0;
        right += ret.1;
        // Master: linear until near full scale, then a soft knee into ~0 dBFS.
        // Matches “limit last / only when leaving” — not a mix compressor.
        let out_l = soft_knee(left * self.master_gain, 0.92, 0.995);
        let out_r = soft_knee(right * self.master_gain, 0.92, 0.995);
        self.master_peak = (self.master_peak * 0.9995).max(out_l.abs().max(out_r.abs()));
        (out_l, out_r)
    }

    /// Apply post-fader sends into return buses, then return summed scratch.
    ///
    /// `sends[src]` is a list of `(return_track_index, amount 0..1)`.
    /// Source samples are taken pre-mute (muted sources still don't send).
    pub fn apply_sends(&self, scratch: &mut [f32], sends: &[Vec<(usize, f32)>]) {
        if sends.is_empty() {
            return;
        }
        let mut buses = vec![0.0f32; scratch.len()];
        for (src, routes) in sends.iter().enumerate() {
            if src >= scratch.len() {
                break;
            }
            if self.channel_muted.get(src).copied().unwrap_or(false) {
                continue;
            }
            let dry = scratch[src] * self.channel_gains.get(src).copied().unwrap_or(1.0);
            for &(ret, amt) in routes {
                if ret < buses.len() && amt > 0.0001 {
                    buses[ret] += dry * amt.clamp(0.0, 1.0);
                }
            }
        }
        for (i, b) in buses.into_iter().enumerate() {
            if b.abs() > 1e-8 {
                scratch[i] += b;
            }
        }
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

    /// True while master or any channel peak is still visibly above zero.
    pub fn has_active_signal(&self) -> bool {
        self.master_peak > 0.002 || self.channel_peaks.iter().any(|&p| p > 0.002)
    }
}

/// Unity gain below `knee`, then a smooth tanh shoulder approaching `ceiling`.
/// Continuous in value and slope at the knee (no level jump when it engages).
pub fn soft_knee(x: f32, knee: f32, ceiling: f32) -> f32 {
    let a = x.abs();
    if a <= knee {
        return x;
    }
    let room = (ceiling - knee).max(1e-4);
    let y = knee + room * ((a - knee) / room).tanh();
    y.copysign(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soft_knee_is_continuous_and_bounded() {
        assert_eq!(soft_knee(0.5, 0.92, 0.995), 0.5);
        let below = soft_knee(0.92, 0.92, 0.995);
        let above = soft_knee(0.9201, 0.92, 0.995);
        assert!((above - below).abs() < 1e-3);
        assert!(soft_knee(10.0, 0.92, 0.995) <= 0.995);
        assert!(soft_knee(-10.0, 0.92, 0.995) >= -0.995);
    }

    #[test]
    fn one_track_level_does_not_move_another() {
        let mut m = Mixer::new(2);
        m.set_channel_level(0, 0.8, false);
        m.set_channel_level(1, 0.8, false);
        let (a, _) = m.mix_mono(&[0.2, 0.0]);
        m.set_channel_level(1, 0.2, false);
        let (b, _) = m.mix_mono(&[0.2, 0.0]);
        assert!((a - b).abs() < 1e-6);
    }
}
