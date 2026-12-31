//! Offline mastering for bounces: gentle tone, glue, and a −1 dB ceiling.
//!
//! This is a mix polish pass, not a replacement for the track inserts. It
//! keeps peaks under the ceiling so WAV and MP3 exports stay clean.

/// Peak ceiling after mastering, about −1 dBFS.
pub const MASTER_CEILING: f32 = 0.891;

/// Apply a light mastering chain in place.
pub fn master_pcm(samples: &mut [f32], sample_rate: f32) {
    if samples.is_empty() || sample_rate < 8_000.0 {
        return;
    }
    highpass(samples, sample_rate, 28.0);
    glue_compress(samples, sample_rate);
    lift_toward_target(samples);
    limit(samples, MASTER_CEILING);
}

fn highpass(samples: &mut [f32], sample_rate: f32, hz: f32) {
    let rc = 1.0 / (2.0 * std::f32::consts::PI * hz.max(1.0));
    let dt = 1.0 / sample_rate;
    let a = rc / (rc + dt);
    let mut prev_x = 0.0;
    let mut prev_y = 0.0;
    for s in samples.iter_mut() {
        let x = *s;
        let y = a * (prev_y + x - prev_x);
        prev_x = x;
        prev_y = y;
        *s = y;
    }
}

fn glue_compress(samples: &mut [f32], sample_rate: f32) {
    let threshold = 0.22;
    let ratio = 2.2;
    let attack = (-1.0 / (0.012 * sample_rate)).exp();
    let release = (-1.0 / (0.140 * sample_rate)).exp();
    let mut env = 0.0f32;
    for s in samples.iter_mut() {
        let peak = s.abs();
        let coeff = if peak > env { attack } else { release };
        env = coeff * env + (1.0 - coeff) * peak;
        if env > threshold {
            let over = env / threshold;
            let gain = over.powf(1.0 / ratio - 1.0);
            *s *= gain;
        }
    }
}

fn lift_toward_target(samples: &mut [f32]) {
    let mut sum = 0.0f32;
    let mut peak = 0.0f32;
    for &s in samples.iter() {
        sum += s * s;
        peak = peak.max(s.abs());
    }
    if peak < 1e-5 {
        return;
    }
    let rms = (sum / samples.len() as f32).sqrt();
    // About −16 dBFS RMS, capped so a quiet bounce does not jump more than 4 dB
    // and a hot bounce is left for the limiter.
    let target = 0.158;
    let mut gain = (target / rms.max(1e-6)).clamp(0.7, 1.58);
    if peak * gain > MASTER_CEILING {
        gain = MASTER_CEILING / peak;
    }
    if (gain - 1.0).abs() > 0.01 {
        for s in samples.iter_mut() {
            *s *= gain;
        }
    }
}

fn limit(samples: &mut [f32], ceiling: f32) {
    for s in samples.iter_mut() {
        let x = *s;
        let a = x.abs();
        if a > ceiling {
            *s = x.signum() * ceiling;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mastering_holds_a_hot_bounce_under_the_ceiling() {
        let mut pcm: Vec<f32> = (0..8_000)
            .map(|i| 0.98 * (i as f32 * 0.07).sin())
            .collect();
        master_pcm(&mut pcm, 44_100.0);
        let peak = pcm.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(peak <= MASTER_CEILING + 1e-4, "peak {peak}");
        let energy: f32 = pcm.iter().map(|s| s.abs()).sum();
        assert!(energy > 10.0, "mastered bounce went silent: {energy}");
    }
}
