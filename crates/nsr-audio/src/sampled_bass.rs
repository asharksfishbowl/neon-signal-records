//! Real electric-bass samples (FreePats Yamaha RBX, CC0) — finger & pick.
//!
//! Replaces FluidR3's thin GM bass for `ElectricBass`. Modeled Karplus–Strong
//! remains the offline fallback when the WAV bank is missing.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use log::{info, warn};

use crate::audio_clip::load_wav_mono;

/// Fingered vs picked articulation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BassArticulation {
    Finger,
    Pick,
}

impl BassArticulation {
    pub fn from_sf_program(program: u8) -> Self {
        match program {
            34 | 36 | 37 => Self::Pick, // pick / slap → brighter attack set
            _ => Self::Finger,
        }
    }
}

#[derive(Debug, Clone)]
struct Zone {
    /// MIDI note the WAV was recorded at.
    root: u8,
    sample_rate: f32,
    samples: Arc<Vec<f32>>,
}

#[derive(Debug, Clone)]
struct Bank {
    zones: Vec<Zone>,
}

impl Bank {
    fn load(dir: &Path) -> Option<Self> {
        // FreePats Chromatic E1..D#2 (MIDI 28..39).
        const ROOTS: &[(u8, &str)] = &[
            (28, "E.wav"),
            (29, "F.wav"),
            (30, "F#.wav"),
            (31, "G.wav"),
            (32, "G#.wav"),
            (33, "A.wav"),
            (34, "A#.wav"),
            (35, "B.wav"),
            (36, "C.wav"),
            (37, "C#.wav"),
            (38, "D.wav"),
            (39, "D#.wav"),
        ];
        let mut zones = Vec::new();
        for &(root, name) in ROOTS {
            let path = dir.join(name);
            match load_wav_mono(&path) {
                Ok((samples, sr)) if !samples.is_empty() => {
                    zones.push(Zone {
                        root,
                        sample_rate: sr,
                        samples: Arc::new(samples),
                    });
                }
                Ok(_) => warn!("nsr-audio: empty bass sample {}", path.display()),
                Err(e) => warn!("nsr-audio: bass sample {}: {e}", path.display()),
            }
        }
        if zones.len() < 8 {
            return None;
        }
        zones.sort_by_key(|z| z.root);
        Some(Self { zones })
    }

    fn zone_for(&self, note: u8) -> Option<&Zone> {
        if self.zones.is_empty() {
            return None;
        }
        // Fold into the recorded octave so pitch-shift stays modest.
        let mut mapped = note.clamp(24, 72) as i32;
        while mapped > 39 {
            mapped -= 12;
        }
        while mapped < 28 {
            mapped += 12;
        }
        let mapped = mapped as u8;
        self.zones
            .iter()
            .min_by_key(|z| (z.root as i32 - mapped as i32).unsigned_abs())
    }
}

#[derive(Debug)]
struct Voice {
    track: usize,
    note: u8,
    samples: Arc<Vec<f32>>,
    /// Fractional read head.
    pos: f64,
    /// Samples advanced per host sample.
    step: f64,
    amp: f32,
    env: f32,
    releasing: bool,
    active: bool,
    /// Soft release coefficient.
    release_coeff: f32,
}

impl Voice {
    fn note_on(
        &mut self,
        track: usize,
        note: u8,
        velocity: f32,
        zone: &Zone,
        host_sr: f32,
    ) {
        let vel = velocity.clamp(0.05, 1.0);
        let pitch = 2f64.powf((note as f64 - zone.root as f64) / 12.0);
        let resample = zone.sample_rate as f64 / host_sr.max(1.0) as f64;
        self.track = track;
        self.note = note;
        self.samples = Arc::clone(&zone.samples);
        self.pos = 0.0;
        self.step = (resample * pitch).clamp(0.25, 4.0);
        self.amp = (0.55 + vel * 0.55).clamp(0.35, 1.15);
        self.env = 1.0;
        self.releasing = false;
        self.active = true;
        // ~45 ms release at typical rates.
        self.release_coeff = 1.0 - (1.0 / (host_sr * 0.045).max(1.0));
    }

    fn note_off(&mut self) {
        if self.active {
            self.releasing = true;
        }
    }

    fn force_off(&mut self) {
        self.active = false;
        self.releasing = false;
        self.env = 0.0;
    }

    fn process(&mut self) -> f32 {
        if !self.active || self.samples.is_empty() {
            return 0.0;
        }
        let len = self.samples.len() as f64;
        if self.pos >= len - 1.0 {
            self.force_off();
            return 0.0;
        }

        let i = self.pos.floor() as usize;
        let frac = (self.pos - i as f64) as f32;
        let a = self.samples[i];
        let b = self.samples.get(i + 1).copied().unwrap_or(a);
        let s = a + (b - a) * frac;

        self.pos += self.step;

        if self.releasing {
            self.env *= self.release_coeff;
            if self.env < 0.001 {
                self.force_off();
                return 0.0;
            }
        }

        s * self.amp * self.env
    }
}

/// Polyphonic sampled bass bus (finger / pick banks).
pub struct SampledBass {
    finger: Option<Bank>,
    pick: Option<Bank>,
    voices: Vec<Voice>,
    host_sr: f32,
    /// Per-track amplitude from faders (muted → 0).
    track_gain: Vec<f32>,
    /// Active voice counts per track (metering).
    track_notes: Vec<u16>,
    ready: bool,
    status: String,
}

impl std::fmt::Debug for SampledBass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SampledBass")
            .field("ready", &self.ready)
            .field("status", &self.status)
            .field("finger_zones", &self.finger.as_ref().map(|b| b.zones.len()))
            .field("pick_zones", &self.pick.as_ref().map(|b| b.zones.len()))
            .finish()
    }
}

impl SampledBass {
    pub fn try_load(sample_rate: f32) -> Self {
        let root = bass_assets_dir();
        let finger = Bank::load(&root.join("finger"));
        let pick = Bank::load(&root.join("pick"));
        let ready = finger.is_some();
        let status = if ready {
            let fz = finger.as_ref().map(|b| b.zones.len()).unwrap_or(0);
            let pz = pick.as_ref().map(|b| b.zones.len()).unwrap_or(0);
            info!(
                "nsr-audio: sampled bass ready ← {} (finger {fz} / pick {pz} zones)",
                root.display()
            );
            format!("Sampled bass ← {}", root.display())
        } else {
            warn!(
                "nsr-audio: sampled bass missing — place FreePats WAVs in {}",
                root.display()
            );
            format!("No bass samples in {}", root.display())
        };
        Self {
            finger,
            pick,
            voices: (0..8)
                .map(|_| Voice {
                    track: 0,
                    note: 0,
                    samples: Arc::new(Vec::new()),
                    pos: 0.0,
                    step: 1.0,
                    amp: 0.0,
                    env: 0.0,
                    releasing: false,
                    active: false,
                    release_coeff: 0.99,
                })
                .collect(),
            host_sr: sample_rate.max(1.0),
            track_gain: vec![1.0; 16],
            track_notes: vec![0; 16],
            ready,
            status,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.host_sr = sample_rate.max(1.0);
    }

    pub fn is_ready(&self) -> bool {
        self.ready
    }

    pub fn status(&self) -> &str {
        &self.status
    }

    pub fn sync_track_volumes(&mut self, track_volumes: &[(f32, bool)]) {
        if self.track_gain.len() < track_volumes.len() {
            self.track_gain.resize(track_volumes.len(), 1.0);
            self.track_notes.resize(track_volumes.len(), 0);
        }
        for (i, &(vol, muted)) in track_volumes.iter().enumerate() {
            self.track_gain[i] = if muted {
                0.0
            } else {
                vol.clamp(0.0, 1.5)
            };
        }
    }

    pub fn note_on(
        &mut self,
        track: usize,
        note: u8,
        velocity: f32,
        articulation: BassArticulation,
    ) {
        if !self.ready {
            return;
        }
        self.ensure_track(track);

        let bank = match articulation {
            BassArticulation::Finger => self.finger.as_ref(),
            BassArticulation::Pick => self.pick.as_ref().or(self.finger.as_ref()),
        };
        let Some(zone) = bank.and_then(|b| b.zone_for(note)) else {
            return;
        };
        // Clone zone handles so we can mutably borrow voices next.
        let root = zone.root;
        let sample_rate = zone.sample_rate;
        let samples = Arc::clone(&zone.samples);
        let zone = Zone {
            root,
            sample_rate,
            samples,
        };

        // Retrigger same pitch on this track.
        if let Some(v) = self
            .voices
            .iter_mut()
            .find(|v| v.active && v.track == track && v.note == note)
        {
            v.note_on(track, note, velocity, &zone, self.host_sr);
            return;
        }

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

        let was_active = self.voices[idx].active;
        let old_track = self.voices[idx].track;
        self.voices[idx].note_on(track, note, velocity, &zone, self.host_sr);
        if was_active {
            if let Some(c) = self.track_notes.get_mut(old_track) {
                *c = c.saturating_sub(1);
            }
        }
        if let Some(c) = self.track_notes.get_mut(track) {
            *c = c.saturating_add(1);
        }
    }

    pub fn note_off(&mut self, track: usize, note: u8) {
        for v in &mut self.voices {
            if v.active && v.track == track && v.note == note {
                v.note_off();
            }
        }
    }

    pub fn note_off_any(&mut self, note: u8) {
        for v in &mut self.voices {
            if v.active && v.note == note {
                v.note_off();
            }
        }
    }

    pub fn all_notes_off(&mut self) {
        for v in &mut self.voices {
            v.force_off();
        }
        self.track_notes.fill(0);
    }

    pub fn track_has_voices(&self, track: usize) -> bool {
        self.track_notes.get(track).copied().unwrap_or(0) > 0
            || self.voices.iter().any(|v| v.active && v.track == track)
    }

    /// Mix active voices into per-track scratch (faders applied here).
    pub fn mix_into(&mut self, scratch: &mut [f32]) {
        if !self.ready {
            return;
        }
        self.ensure_track(scratch.len().saturating_sub(1));
        for v in &mut self.voices {
            if !v.active {
                continue;
            }
            let track = v.track;
            let s = v.process();
            if !v.active {
                if let Some(c) = self.track_notes.get_mut(track) {
                    *c = c.saturating_sub(1);
                }
            }
            if track < scratch.len() {
                // Faders applied later in Mixer::mix_mono — don't double-attenuate.
                scratch[track] += s * 0.95;
            }
        }
    }

    fn ensure_track(&mut self, track: usize) {
        if self.track_gain.len() <= track {
            self.track_gain.resize(track + 1, 1.0);
            self.track_notes.resize(track + 1, 0);
        }
    }
}

fn bass_assets_dir() -> PathBuf {
    let mut candidates = Vec::new();
    candidates.push(PathBuf::from("assets/samples/bass"));
    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/samples/bass"));
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("assets/samples/bass"));
    }
    candidates
        .into_iter()
        .find(|p| p.join("finger").is_dir())
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/samples/bass"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_finger_bank_when_present() {
        let b = SampledBass::try_load(44_100.0);
        if !b.is_ready() {
            // CI / checkout without assets — skip soft.
            return;
        }
        b.finger.as_ref().unwrap();
        let mut b = SampledBass::try_load(44_100.0);
        b.note_on(0, 36, 0.8, BassArticulation::Finger);
        let mut scratch = vec![0.0f32; 2];
        let mut energy = 0.0f32;
        for _ in 0..2_000 {
            scratch.fill(0.0);
            b.mix_into(&mut scratch);
            energy += scratch[0].abs();
        }
        assert!(energy > 1.0, "expected sampled bass energy, got {energy}");
    }
}
