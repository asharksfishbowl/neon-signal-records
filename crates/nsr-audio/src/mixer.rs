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
            master_gain: 0.85,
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
            let g = self.channel_gains.get(i).copied().unwrap_or(0.8);
            let pan = self.channel_pans.get(i).copied().unwrap_or(0.0);
            let (gl, gr) = Self::pan_gains(pan);
            // Light per-track ceiling only when a channel is slamming — keeps quiet
            // parts loud instead of tanh-squashing everything early.
            let raw = s * g;
            let wet = if raw.abs() > 0.85 {
                raw.tanh()
            } else {
                raw
            };
            left += wet * gl;
            right += wet * gr;
            if let Some(p) = self.channel_peaks.get_mut(i) {
                let level = wet.abs() * 2.2;
                *p = (*p * 0.9995).max(level);
            }
        }
        let driven_l = left * self.master_gain * 1.12;
        let driven_r = right * self.master_gain * 1.12;
        let out_l = (driven_l.tanh() * 0.97).clamp(-1.0, 1.0);
        let out_r = (driven_r.tanh() * 0.97).clamp(-1.0, 1.0);
        self.master_peak = (self.master_peak * 0.9995).max(out_l.abs().max(out_r.abs()));
        (out_l, out_r)
    }

    /// Sum a CC7-levelled mono aux (SoundFont) into an already-limited stereo bus.
    pub fn sum_aux(&mut self, left: f32, right: f32, mono: f32, pan: f32) -> (f32, f32) {
        let (gl, gr) = Self::pan_gains(pan);
        // SF aux sits alongside the stem mix — slight extra presence.
        let wet = (mono * self.master_gain * 1.2).tanh() * 0.97;
        let out_l = (left + wet * gl).clamp(-1.0, 1.0);
        let out_r = (right + wet * gr).clamp(-1.0, 1.0);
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
            let dry = scratch[src] * self.channel_gains.get(src).copied().unwrap_or(0.8);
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
}
