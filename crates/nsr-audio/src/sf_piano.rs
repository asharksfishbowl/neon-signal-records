//! Sampled instruments via SoundFont (oxisynth) — FluidR3 GM.
//!
//! Each DAW track maps to its own melodic MIDI channel, and each channel renders
//! to its own audio group. That output is added to the track's mixer input, so
//! SoundFont tracks get the same fader / pan / FX / send chain as every other
//! track (like a multi-out instrument in a DAW). Drums stay on GM channel 10.

use std::fs::File;
use std::path::{Path, PathBuf};

use log::{info, warn};
use oxisynth::{MidiEvent, SoundFont, Synth, SynthDescriptor};
use thiserror::Error;

const SF2_NAME: &str = "FluidR3_GM.sf2";
const SF2_URL: &str =
    "https://github.com/pianobooster/fluid-soundfont/releases/download/v3.1/FluidR3_GM.sf2";

/// Melodic MIDI channels (skip GM drum channel 9).
const MELODIC_CHANNELS: [u8; 15] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 15];
/// GM percussion channel (0-based MIDI ch 10).
const CH_DRUM: u8 = 9;

const PROG_ACOUSTIC_GRAND: u8 = 0;
const PROG_ELECTRIC_PIANO: u8 = 4;
const PROG_STRING_ENSEMBLE: u8 = 48;

#[derive(Debug, Error)]
pub enum SfPianoError {
    #[error("soundfont io: {0}")]
    Io(#[from] std::io::Error),
    #[error("soundfont load: {0}")]
    Load(String),
    #[error("synth: {0}")]
    Synth(String),
}

/// Map a session track index → FluidR3 melodic MIDI channel.
pub fn melodic_channel_for_track(track: usize) -> u8 {
    MELODIC_CHANNELS[track % MELODIC_CHANNELS.len()]
}

/// Sampled piano / melodic / drum bus shared by live MIDI and the session sequencer.
pub struct SampledPiano {
    synth: Option<Synth>,
    ready: bool,
    status: String,
    path: Option<PathBuf>,
    /// Per-track tone filter (FluidR3 ignores most GM2 tone CCs, so we EQ each
    /// track's output ourselves).
    tones: Vec<TrackTone>,
    /// Per-MIDI-channel dry stereo for the current frame.
    groups: [(f32, f32); 16],
    /// Last GM drum-kit program selected on channel 10.
    drum_program: u8,
    /// Last program selected per MIDI channel (skip redundant ProgramChange).
    channel_program: [u8; 16],
    /// Last tone CCs sent per MIDI channel (11, 73, 72, 71, 74) to skip repeats.
    tone_ccs: [[u8; 5]; 16],
    /// Last CC7 (mute gate) sent per MIDI channel.
    gate_ccs: [u8; 16],
    /// Active note counts per MIDI channel (for metering / routing hints).
    channel_notes: [u16; 16],
    /// Track that should receive drum-meter energy.
    pub drum_meter_track: usize,
}

impl std::fmt::Debug for SampledPiano {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SampledPiano")
            .field("ready", &self.ready)
            .field("status", &self.status)
            .field("path", &self.path)
            .finish()
    }
}

impl SampledPiano {
    /// Try to load FluidR3 from disk (no network). Falls back to empty/not-ready.
    pub fn try_load(sample_rate: f32) -> Self {
        let Some(path) = find_soundfont() else {
            return Self::empty(format!(
                "No {SF2_NAME} — place it in assets/soundfonts/ (or run the app once to fetch)"
            ));
        };
        match load_synth(&path, sample_rate) {
            Ok(synth) => {
                info!("nsr-audio: sampled piano ready ← {}", path.display());
                Self {
                    synth: Some(synth),
                    ready: true,
                    status: format!("Sampled grand ← {}", path.display()),
                    path: Some(path),
                    tones: Vec::new(),
                    groups: [(0.0, 0.0); 16],
                    drum_program: 0,
                    channel_program: [0; 16],
                    tone_ccs: [[255; 5]; 16],
                    gate_ccs: [127; 16],
                    channel_notes: [0; 16],
                    drum_meter_track: 0,
                }
            }
            Err(e) => {
                warn!("nsr-audio: soundfont load failed: {e}");
                let mut s = Self::empty(format!("SoundFont failed: {e}"));
                s.path = Some(path);
                s
            }
        }
    }

    fn empty(status: String) -> Self {
        Self {
            synth: None,
            ready: false,
            status,
            path: None,
            tones: Vec::new(),
            groups: [(0.0, 0.0); 16],
            drum_program: 0,
            channel_program: [0; 16],
            tone_ccs: [[255; 5]; 16],
            gate_ccs: [127; 16],
            channel_notes: [0; 16],
            drum_meter_track: 0,
        }
    }

    /// Ensure SF2 exists (download if needed), then load. Call before starting audio.
    pub fn ensure_and_load(sample_rate: f32) -> Self {
        let path = preferred_soundfont_path();
        if let Err(e) = ensure_soundfont_file(&path) {
            warn!("nsr-audio: could not fetch soundfont: {e}");
            let mut s = Self::empty(format!("Fetch failed: {e}"));
            s.path = Some(path);
            return s;
        }
        Self::try_load(sample_rate)
    }

    pub fn is_ready(&self) -> bool {
        self.ready
    }

    pub fn status(&self) -> &str {
        self.status.as_str()
    }

    /// Open or close each track's MIDI channel. Level lives on the mixer fader;
    /// CC7 only gates muted tracks so their reverb send goes silent too.
    pub fn sync_track_volumes(&mut self, track_volumes: &[(f32, bool)]) {
        let gate = |muted: bool| if muted { 0u8 } else { 127u8 };
        let mut wanted: Vec<(u8, u8)> = track_volumes
            .iter()
            .take(MELODIC_CHANNELS.len())
            .enumerate()
            .map(|(track, &(_, muted))| (melodic_channel_for_track(track), gate(muted)))
            .collect();
        let drum_muted = track_volumes
            .get(self.drum_meter_track)
            .map(|v| v.1)
            .unwrap_or(false);
        wanted.push((CH_DRUM, gate(drum_muted)));

        let Some(synth) = self.synth.as_mut() else {
            return;
        };
        for (ch, value) in wanted {
            if self.gate_ccs[ch as usize] != value {
                self.gate_ccs[ch as usize] = value;
                let _ = synth.send_event(MidiEvent::ControlChange {
                    channel: ch,
                    ctrl: 7,
                    value,
                });
            }
        }
    }

    /// Apply a track's instrument macros to its own SF channel and tone filter.
    pub fn apply_tone(
        &mut self,
        track: usize,
        attack: f32,
        hardness: f32,
        brightness: f32,
        release: f32,
        cutoff: f32,
        resonance: f32,
        tone_gain: f32,
    ) {
        if self.tones.len() <= track {
            self.tones.resize(track + 1, TrackTone::default());
        }
        let tone = &mut self.tones[track];
        tone.brightness = brightness.clamp(0.0, 1.0);
        tone.cutoff = cutoff.clamp(0.0, 1.0);
        tone.resonance = resonance.clamp(0.0, 1.0);

        let Some(synth) = self.synth.as_mut() else {
            return;
        };
        let ch = melodic_channel_for_track(track);
        let to_cc = |v: f32| (v.clamp(0.0, 1.0) * 127.0).round() as u8;
        // Tone gain nudges expression, not channel volume (CC7 is the mute gate).
        let expr = ((0.75 + tone_gain.clamp(0.0, 1.5) * 0.2) * (0.9 + hardness * 0.1))
            .clamp(0.0, 1.0);
        let ctrls = [11u8, 73, 72, 71, 74];
        let values = [
            to_cc(expr),
            to_cc(attack),
            to_cc(release),
            to_cc(hardness * 0.55 + resonance * 0.45),
            to_cc(cutoff),
        ];
        let sent = &mut self.tone_ccs[ch as usize];
        for i in 0..ctrls.len() {
            if sent[i] != values[i] {
                sent[i] = values[i];
                let _ = synth.send_event(MidiEvent::ControlChange {
                    channel: ch,
                    ctrl: ctrls[i],
                    value: values[i],
                });
            }
        }
    }

    pub fn set_program(&mut self, channel: u8, program: u8) {
        if channel > 15 {
            return;
        }
        if self.channel_program[channel as usize] == program && self.ready {
            return;
        }
        self.channel_program[channel as usize] = program;
        let Some(synth) = self.synth.as_mut() else {
            return;
        };
        let _ = synth.send_event(MidiEvent::ProgramChange {
            channel,
            program_id: program,
        });
    }

    pub fn note_on_melodic(&mut self, track: usize, program: u8, note: u8, velocity: f32) {
        let ch = melodic_channel_for_track(track);
        self.set_program(ch, program);
        self.note_on(ch, note, velocity);
    }

    pub fn note_off_melodic(&mut self, track: usize, note: u8) {
        let ch = melodic_channel_for_track(track);
        self.note_off(ch, note);
    }

    pub fn note_on_grand(&mut self, track: usize, note: u8, velocity: f32) {
        self.note_on_melodic(track, PROG_ACOUSTIC_GRAND, note, velocity);
    }

    pub fn note_off_grand(&mut self, track: usize, note: u8) {
        self.note_off_melodic(track, note);
    }

    pub fn note_on_ep(&mut self, track: usize, note: u8, velocity: f32) {
        self.note_on_melodic(track, PROG_ELECTRIC_PIANO, note, velocity);
    }

    pub fn note_off_ep(&mut self, track: usize, note: u8) {
        self.note_off_melodic(track, note);
    }

    /// Select a FluidR3 / GM drum kit program on channel 10.
    pub fn set_drum_program(&mut self, program: u8) {
        if self.drum_program == program && self.ready {
            return;
        }
        self.drum_program = program;
        let Some(synth) = self.synth.as_mut() else {
            return;
        };
        let _ = synth.send_event(MidiEvent::ProgramChange {
            channel: CH_DRUM,
            program_id: program,
        });
    }

    pub fn note_on_drum(&mut self, track: usize, note: u8, velocity: f32) {
        self.drum_meter_track = track;
        self.note_on(CH_DRUM, note, velocity);
    }

    pub fn note_off_drum(&mut self, note: u8) {
        self.note_off(CH_DRUM, note);
    }

    /// Strings / orchestra program on the calling track's melodic channel.
    pub fn set_strings_program(&mut self, track: usize, program: u8) {
        let program = if program == 0 {
            PROG_STRING_ENSEMBLE
        } else {
            program
        };
        let ch = melodic_channel_for_track(track);
        self.set_program(ch, program);
    }

    pub fn note_on_strings(&mut self, track: usize, note: u8, velocity: f32) {
        self.note_on(melodic_channel_for_track(track), note, velocity);
    }

    pub fn note_off_strings(&mut self, track: usize, note: u8) {
        self.note_off_melodic(track, note);
    }

    fn note_on(&mut self, channel: u8, note: u8, velocity: f32) {
        let Some(synth) = self.synth.as_mut() else {
            return;
        };
        let vel = (velocity.clamp(0.0, 1.0) * 127.0).round() as u8;
        let vel = vel.max(1);
        let _ = synth.send_event(MidiEvent::NoteOn {
            channel,
            key: note,
            vel,
        });
        if let Some(c) = self.channel_notes.get_mut(channel as usize) {
            *c = c.saturating_add(1);
        }
    }

    fn note_off(&mut self, channel: u8, note: u8) {
        let Some(synth) = self.synth.as_mut() else {
            return;
        };
        let _ = synth.send_event(MidiEvent::NoteOff {
            channel,
            key: note,
        });
        if let Some(c) = self.channel_notes.get_mut(channel as usize) {
            *c = c.saturating_sub(1);
        }
    }

    pub fn all_notes_off(&mut self) {
        let Some(synth) = self.synth.as_mut() else {
            return;
        };
        for &ch in &MELODIC_CHANNELS {
            let _ = synth.send_event(MidiEvent::AllNotesOff { channel: ch });
        }
        let _ = synth.send_event(MidiEvent::AllNotesOff { channel: CH_DRUM });
        self.channel_notes = [0; 16];
    }

    /// True when a melodic channel belonging to `track` currently has voices.
    pub fn track_has_voices(&self, track: usize) -> bool {
        let ch = melodic_channel_for_track(track) as usize;
        self.channel_notes.get(ch).copied().unwrap_or(0) > 0
    }

    pub fn drums_have_voices(&self) -> bool {
        self.channel_notes[CH_DRUM as usize] > 0
    }

    /// Advance one frame: add each track's SoundFont output (mono, tone-filtered)
    /// into `scratch[track]`, pre-fader. Returns the shared reverb return (stereo),
    /// which belongs on the master like a send/return bus.
    pub fn process_tracks(&mut self, scratch: &mut [f32]) -> (f32, f32) {
        let Some(synth) = self.synth.as_mut() else {
            return (0.0, 0.0);
        };
        let (fx_l, fx_r) = synth.read_next_groups(&mut self.groups);
        let drum_track = self.drum_meter_track;
        for ch in 0..16usize {
            let (l, r) = self.groups[ch];
            if l == 0.0 && r == 0.0 && self.channel_notes[ch] == 0 {
                continue;
            }
            let track = if ch == CH_DRUM as usize {
                drum_track
            } else {
                match MELODIC_CHANNELS.iter().position(|&c| c as usize == ch) {
                    Some(t) => t,
                    None => continue,
                }
            };
            let Some(slot) = scratch.get_mut(track) else {
                continue;
            };
            if self.tones.len() <= track {
                self.tones.resize(track + 1, TrackTone::default());
            }
            *slot += self.tones[track].process((l + r) * 0.5 * SF_TRACK_GAIN);
        }
        (fx_l * SF_RETURN_GAIN, fx_r * SF_RETURN_GAIN)
    }
}

/// Lift FluidR3 to sit level with the other instruments at the same fader.
const SF_TRACK_GAIN: f32 = 1.8;
const SF_RETURN_GAIN: f32 = 1.5;

#[derive(Debug, Clone, Copy)]
struct TrackTone {
    brightness: f32,
    cutoff: f32,
    resonance: f32,
    lp: f32,
    bp: f32,
}

impl Default for TrackTone {
    fn default() -> Self {
        Self {
            brightness: 0.55,
            cutoff: 0.65,
            resonance: 0.15,
            lp: 0.0,
            bp: 0.0,
        }
    }
}

impl TrackTone {
    fn process(&mut self, dry: f32) -> f32 {
        let open = (self.brightness * 0.75 + self.cutoff * 0.25).clamp(0.0, 1.0);
        let coeff = 0.045 + open * open * 0.90;
        self.lp += coeff * (dry - self.lp);

        let band = dry - self.lp;
        self.bp = self.bp * (0.92 - self.resonance * 0.25) + band * (0.08 + self.resonance * 0.35);
        let reso_add = self.bp * self.resonance * 0.45;

        let shelf = ((self.brightness - 0.55) / 0.45).clamp(0.0, 1.0);
        let bright = self.lp + band * shelf * 1.05 + reso_add;

        let out = self.lp * (1.0 - open * 0.35) + bright * (open * 0.35 + 0.65);
        let compensate = 1.0 + (1.0 - open) * 0.12;
        (out * compensate).clamp(-1.5, 1.5)
    }
}

fn load_synth(path: &Path, sample_rate: f32) -> Result<Synth, SfPianoError> {
    let mut file = File::open(path)?;
    let font = SoundFont::load(&mut file).map_err(|e| SfPianoError::Load(format!("{e:?}")))?;

    let desc = SynthDescriptor {
        sample_rate: sample_rate.clamp(8_000.0, 96_000.0),
        // Strong enough for monitoring; mixer soft-limit catches peaks.
        gain: 0.85,
        reverb_active: true,
        chorus_active: false,
        polyphony: 128,
        // One output group per MIDI channel → one mixer channel strip per track.
        audio_groups: 16,
        ..SynthDescriptor::default()
    };
    let mut synth = Synth::new(desc).map_err(|e| SfPianoError::Synth(format!("{e:?}")))?;
    synth.add_font(font, true);

    for &ch in &MELODIC_CHANNELS {
        let _ = synth.send_event(MidiEvent::ProgramChange {
            channel: ch,
            program_id: PROG_ACOUSTIC_GRAND,
        });
        let _ = synth.send_event(MidiEvent::ControlChange {
            channel: ch,
            ctrl: 7,
            value: 127,
        });
        let _ = synth.send_event(MidiEvent::ControlChange {
            channel: ch,
            ctrl: 11,
            value: 127,
        });
    }
    let _ = synth.send_event(MidiEvent::ProgramChange {
        channel: CH_DRUM,
        program_id: 0,
    });
    let _ = synth.send_event(MidiEvent::ControlChange {
        channel: CH_DRUM,
        ctrl: 7,
        value: 127,
    });

    Ok(synth)
}

fn preferred_soundfont_path() -> PathBuf {
    find_soundfont().unwrap_or_else(|| crate::assets::soundfonts_dir().join(SF2_NAME))
}

fn find_soundfont() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    candidates.push(crate::assets::soundfonts_dir().join(SF2_NAME));
    candidates.push(PathBuf::from("assets/soundfonts").join(SF2_NAME));
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("assets/soundfonts").join(SF2_NAME));
    }
    if let Ok(home) = std::env::var("HOME") {
        candidates.push(
            PathBuf::from(&home)
                .join("Library/Audio/Sounds/Banks")
                .join(SF2_NAME),
        );
        candidates.push(
            PathBuf::from(&home)
                .join(".local/share/soundfonts")
                .join(SF2_NAME),
        );
    }
    candidates.into_iter().find(|p| p.is_file())
}

fn ensure_soundfont_file(path: &Path) -> Result<(), String> {
    if path.is_file() {
        let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
        if meta.len() > 50_000_000 {
            return Ok(());
        }
        warn!(
            "nsr-audio: {} looks incomplete ({} bytes) — re-fetching",
            path.display(),
            meta.len()
        );
        let _ = std::fs::remove_file(path);
    }

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    info!(
        "nsr-audio: downloading {SF2_NAME} (~148 MB) → {}",
        path.display()
    );
    let tmp = path.with_extension("sf2.partial");
    let status = std::process::Command::new("curl")
        .args([
            "-L",
            "--fail",
            "--progress-bar",
            "-o",
            tmp.to_str().unwrap_or("FluidR3_GM.sf2.partial"),
            SF2_URL,
        ])
        .status()
        .map_err(|e| format!("curl failed to start: {e}"))?;
    if !status.success() {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("curl exit {status}"));
    }
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    info!("nsr-audio: soundfont download complete");
    Ok(())
}

#[cfg(test)]
mod smoke {
    use super::*;

    #[test]
    fn note_on_produces_energy() {
        let mut s = SampledPiano::try_load(44_100.0);
        if !s.is_ready() {
            eprintln!("skip: no soundfont");
            return;
        }
        s.sync_track_volumes(&[(0.8, false), (0.8, false)]);
        s.note_on_melodic(0, 0, 60, 0.8);
        let mut energy = 0.0f32;
        let mut other = 0.0f32;
        let mut scratch = [0.0f32; 2];
        for _ in 0..8_000 {
            scratch = [0.0; 2];
            s.process_tracks(&mut scratch);
            energy += scratch[0].abs();
            other += scratch[1].abs();
        }
        assert!(other < 1e-3, "track 1 should be silent, got {other}");
        eprintln!("energy={energy}");
        assert!(energy > 1.0, "expected audible SF energy, got {energy}");
    }

    #[test]
    fn muted_track_is_silent() {
        let mut s = SampledPiano::try_load(44_100.0);
        if !s.is_ready() {
            return;
        }
        s.sync_track_volumes(&[(0.8, true)]);
        s.note_on_melodic(0, 0, 60, 0.9);
        let mut energy = 0.0f32;
        let mut scratch = [0.0f32; 1];
        for _ in 0..4_000 {
            scratch[0] = 0.0;
            let (l, r) = s.process_tracks(&mut scratch);
            energy += scratch[0].abs() + l.abs() + r.abs();
        }
        assert!(energy < 0.1, "muted energy={energy}");
    }
}
