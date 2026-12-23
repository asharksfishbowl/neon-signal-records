//! Simple WAV audio-clip player with optional tempo warping.

use std::fs::File;
use std::io::Read;
use std::path::Path;

/// One playing (or loaded) audio clip voice.
#[derive(Debug, Clone)]
pub struct AudioClipVoice {
    pub track: usize,
    pub samples: Vec<f32>,
    pub sample_rate: f32,
    /// Playback rate multiplier (1.0 = original).
    pub rate: f32,
    pub length_beats: f32,
    pub gain: f32,
    /// Phase in source samples.
    pub phase: f64,
    pub playing: bool,
}

impl AudioClipVoice {
    pub fn next_sample(&mut self, _tempo_bpm: f32, host_sr: f32) -> f32 {
        if !self.playing || self.samples.is_empty() {
            return 0.0;
        }
        let len = self.samples.len().max(1) as f64;
        let i = self.phase.floor() as usize % self.samples.len();
        let s = self.samples[i] * self.gain;
        // Advance by rate relative to host sample rate vs file sample rate.
        let step = (self.sample_rate / host_sr.max(1.0)) as f64 * self.rate as f64;
        self.phase += step.max(1e-6);
        // Loop the buffer (warp length is approximate via rate).
        if self.phase >= len {
            self.phase %= len;
        }
        let _ = self.length_beats; // reserved for future clip-gate length
        s
    }
}

#[derive(Debug, Default)]
pub struct AudioClipPlayer {
    pub voices: Vec<AudioClipVoice>,
}

impl AudioClipPlayer {
    pub fn new() -> Self {
        Self {
            voices: Vec::new(),
        }
    }

    pub fn stop_track(&mut self, track: usize) {
        self.voices.retain(|v| v.track != track);
    }

    pub fn stop_all(&mut self) {
        self.voices.clear();
    }

    /// `start_secs` skips into the clip, for regions whose start was trimmed.
    #[allow(clippy::too_many_arguments)]
    pub fn launch(
        &mut self,
        track: usize,
        samples: Vec<f32>,
        sample_rate: f32,
        rate: f32,
        length_beats: f32,
        gain: f32,
        start_secs: f64,
    ) {
        self.stop_track(track);
        if samples.is_empty() {
            return;
        }
        let phase = (start_secs.max(0.0) * (sample_rate * rate.max(0.05)) as f64)
            % samples.len() as f64;
        self.voices.push(AudioClipVoice {
            track,
            samples,
            sample_rate: sample_rate.max(1.0),
            rate: rate.max(0.05),
            length_beats: length_beats.max(0.25),
            gain,
            phase,
            playing: true,
        });
    }

    pub fn mix_into(&mut self, out: &mut [f32], tempo_bpm: f32, host_sr: f32) {
        for v in &mut self.voices {
            if v.track < out.len() && v.playing {
                out[v.track] += v.next_sample(tempo_bpm, host_sr);
            }
        }
        self.voices.retain(|v| v.playing);
    }
}

/// Load a mono f32 buffer from a 16-bit PCM WAV (basic RIFF).
pub fn load_wav_mono(path: &Path) -> Result<(Vec<f32>, f32), String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("not a RIFF/WAVE file".into());
    }
    let mut offset = 12usize;
    let mut fmt_channels = 1u16;
    let mut sample_rate = 44_100u32;
    let mut bits = 16u16;
    let mut data_off = None;
    let mut data_len = 0usize;
    while offset + 8 <= bytes.len() {
        let id = &bytes[offset..offset + 4];
        let size = u32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().unwrap()) as usize;
        let body = offset + 8;
        if id == b"fmt " && size >= 16 {
            fmt_channels = u16::from_le_bytes(bytes[body + 2..body + 4].try_into().unwrap());
            sample_rate = u32::from_le_bytes(bytes[body + 4..body + 8].try_into().unwrap());
            bits = u16::from_le_bytes(bytes[body + 14..body + 16].try_into().unwrap());
        } else if id == b"data" {
            data_off = Some(body);
            data_len = size.min(bytes.len().saturating_sub(body));
        }
        offset = body + size + (size % 2); // word align
    }
    let data_off = data_off.ok_or_else(|| "WAV missing data chunk".to_string())?;
    if bits != 16 {
        return Err(format!("unsupported bit depth {bits} (need 16)"));
    }
    let frame_bytes = (bits as usize / 8) * fmt_channels as usize;
    if frame_bytes == 0 {
        return Err("bad WAV format".into());
    }
    let frames = data_len / frame_bytes;
    let mut samples = Vec::with_capacity(frames);
    for f in 0..frames {
        let base = data_off + f * frame_bytes;
        let mut acc = 0.0f32;
        for ch in 0..fmt_channels as usize {
            let i = base + ch * 2;
            if i + 2 > bytes.len() {
                break;
            }
            let s = i16::from_le_bytes([bytes[i], bytes[i + 1]]);
            acc += s as f32 / i16::MAX as f32;
        }
        samples.push(acc / fmt_channels.max(1) as f32);
    }
    Ok((samples, sample_rate as f32))
}
