//! Sampled grand piano via SoundFont (oxisynth) — the realistic path.
//!
//! Procedural additive/modal synths always drift toward EP / organ / harpsichord.
//! Real digital grands (and the VSTs in that TNW article) play **recordings**.
//! We load FluidR3_GM Acoustic Grand (program 0) when the SF2 is available.

use std::fs::File;
use std::path::{Path, PathBuf};

use log::{info, warn};
use oxisynth::{MidiEvent, SoundFont, Synth, SynthDescriptor};
use thiserror::Error;

const SF2_NAME: &str = "FluidR3_GM.sf2";
const SF2_URL: &str =
    "https://github.com/pianobooster/fluid-soundfont/releases/download/v3.1/FluidR3_GM.sf2";

const CH_GRAND: u8 = 0;
const CH_EP: u8 = 1;
/// Sampled strings / orchestra (GM melodic programs).
const CH_STRINGS: u8 = 2;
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

/// Sampled piano / EP bus shared by live MIDI and the session sequencer.
pub struct SampledPiano {
    synth: Option<Synth>,
    ready: bool,
    status: String,
    path: Option<PathBuf>,
    /// Tone macros (FluidR3 ignores many GM2 CCs on piano — we EQ the bus).
    brightness: f32,
    cutoff: f32,
    resonance: f32,
    /// One-pole lowpass state for brightness / cutoff.
    lp: f32,
    /// Mild resonant feedback state.
    bp: f32,
    /// Last GM drum-kit program selected on channel 10.
    drum_program: u8,
    /// Last GM strings program on the strings channel.
    strings_program: u8,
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
                    brightness: 0.55,
                    cutoff: 0.65,
                    resonance: 0.15,
                    lp: 0.0,
                    bp: 0.0,
                    drum_program: 0,
                    strings_program: PROG_STRING_ENSEMBLE,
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
            brightness: 0.55,
            cutoff: 0.65,
            resonance: 0.15,
            lp: 0.0,
            bp: 0.0,
            drum_program: 0,
            strings_program: PROG_STRING_ENSEMBLE,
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
        &self.status
    }

    /// Apply Ableton-style instrument macros.
    /// Brightness / cutoff / reso drive a bus EQ (FluidR3 piano ignores GM2 CC74).
    pub fn apply_tone(
        &mut self,
        attack: f32,
        hardness: f32,
        brightness: f32,
        release: f32,
        cutoff: f32,
        resonance: f32,
        tone_gain: f32,
    ) {
        self.brightness = brightness.clamp(0.0, 1.0);
        self.cutoff = cutoff.clamp(0.0, 1.0);
        self.resonance = resonance.clamp(0.0, 1.0);

        let Some(synth) = self.synth.as_mut() else {
            return;
        };
        let to_cc = |v: f32| (v.clamp(0.0, 1.0) * 127.0).round() as u8;
        let vol = ((0.72 + tone_gain.clamp(0.0, 1.5) * 0.28) * (0.85 + hardness * 0.15))
            .clamp(0.0, 1.0);
        let _ = synth.send_event(MidiEvent::ControlChange {
            channel: CH_GRAND,
            ctrl: 7,
            value: to_cc(vol),
        });
        let _ = synth.send_event(MidiEvent::ControlChange {
            channel: CH_GRAND,
            ctrl: 73, // attack time
            value: to_cc(attack),
        });
        let _ = synth.send_event(MidiEvent::ControlChange {
            channel: CH_GRAND,
            ctrl: 72, // release time
            value: to_cc(release),
        });
        let _ = synth.send_event(MidiEvent::ControlChange {
            channel: CH_GRAND,
            ctrl: 71, // timbre
            value: to_cc(hardness * 0.55 + resonance * 0.45),
        });
        let _ = synth.send_event(MidiEvent::ControlChange {
            channel: CH_EP,
            ctrl: 7,
            value: to_cc(vol * 0.9),
        });
    }

    pub fn note_on_grand(&mut self, note: u8, velocity: f32) {
        self.note_on(CH_GRAND, note, velocity);
    }

    pub fn note_off_grand(&mut self, note: u8) {
        self.note_off(CH_GRAND, note);
    }

    pub fn note_on_ep(&mut self, note: u8, velocity: f32) {
        self.note_on(CH_EP, note, velocity);
    }

    pub fn note_off_ep(&mut self, note: u8) {
        self.note_off(CH_EP, note);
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

    pub fn note_on_drum(&mut self, note: u8, velocity: f32) {
        self.note_on(CH_DRUM, note, velocity);
    }

    pub fn note_off_drum(&mut self, note: u8) {
        self.note_off(CH_DRUM, note);
    }

    /// Select a FluidR3 / GM strings program (ensemble, tremolo, violin, cello…).
    pub fn set_strings_program(&mut self, program: u8) {
        let program = if program == 0 {
            PROG_STRING_ENSEMBLE
        } else {
            program
        };
        if self.strings_program == program && self.ready {
            return;
        }
        self.strings_program = program;
        let Some(synth) = self.synth.as_mut() else {
            return;
        };
        let _ = synth.send_event(MidiEvent::ProgramChange {
            channel: CH_STRINGS,
            program_id: program,
        });
    }

    pub fn note_on_strings(&mut self, note: u8, velocity: f32) {
        self.note_on(CH_STRINGS, note, velocity);
    }

    pub fn note_off_strings(&mut self, note: u8) {
        self.note_off(CH_STRINGS, note);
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
    }

    fn note_off(&mut self, channel: u8, note: u8) {
        let Some(synth) = self.synth.as_mut() else {
            return;
        };
        let _ = synth.send_event(MidiEvent::NoteOff {
            channel,
            key: note,
        });
    }

    pub fn all_notes_off(&mut self) {
        let Some(synth) = self.synth.as_mut() else {
            return;
        };
        let _ = synth.send_event(MidiEvent::AllNotesOff { channel: CH_GRAND });
        let _ = synth.send_event(MidiEvent::AllNotesOff { channel: CH_EP });
        let _ = synth.send_event(MidiEvent::AllNotesOff { channel: CH_STRINGS });
        let _ = synth.send_event(MidiEvent::AllNotesOff { channel: CH_DRUM });
    }

    /// Advance the sampler by one frame; returns mono mix.
    pub fn process_mono(&mut self) -> f32 {
        let Some(synth) = self.synth.as_mut() else {
            return 0.0;
        };
        let (l, r) = synth.read_next();
        // Bus trim — FluidR3 grand sits quiet vs synths; lift without brickwalling.
        let dry = (l + r) * 0.5 * 1.55;

        // Openness: Bright dial dominates, Cutoff assists. Low = dark/muted, high = airy.
        let open = (self.brightness * 0.75 + self.cutoff * 0.25).clamp(0.0, 1.0);
        // One-pole LPF coefficient — squared curve so the bottom half of the dial is clearly darker.
        let coeff = 0.045 + open * open * 0.90;
        self.lp += coeff * (dry - self.lp);

        // Mild band emphasis from Resonance (state-variable-ish).
        let band = dry - self.lp;
        self.bp = self.bp * (0.92 - self.resonance * 0.25) + band * (0.08 + self.resonance * 0.35);
        let reso_add = self.bp * self.resonance * 0.55;

        // High-shelf: above ~55% Bright, bleed dry highs back in for sparkle.
        let shelf = ((self.brightness - 0.55) / 0.45).clamp(0.0, 1.0);
        let bright = self.lp + band * shelf * 1.15 + reso_add;

        // Crossfade so fully-open Bright is nearly dry + shelf, fully-closed is heavy LPF.
        let out = self.lp * (1.0 - open * 0.35) + bright * (open * 0.35 + 0.65);
        // Keep level roughly stable as the filter darkens (dark filters lose energy).
        let compensate = 1.0 + (1.0 - open) * 0.18;
        (out * compensate).clamp(-1.5, 1.5)
    }
}

fn load_synth(path: &Path, sample_rate: f32) -> Result<Synth, SfPianoError> {
    let mut file = File::open(path)?;
    let font = SoundFont::load(&mut file).map_err(|e| SfPianoError::Load(format!("{e:?}")))?;

    let desc = SynthDescriptor {
        sample_rate: sample_rate.clamp(8_000.0, 96_000.0),
        // oxisynth default is 0.2; grand needs more presence in a DAW mix.
        gain: 0.95,
        reverb_active: true,
        chorus_active: false,
        polyphony: 128,
        ..SynthDescriptor::default()
    };
    let mut synth = Synth::new(desc).map_err(|e| SfPianoError::Synth(format!("{e:?}")))?;
    synth.add_font(font, true);

    let _ = synth.send_event(MidiEvent::ProgramChange {
        channel: CH_GRAND,
        program_id: PROG_ACOUSTIC_GRAND,
    });
    let _ = synth.send_event(MidiEvent::ProgramChange {
        channel: CH_EP,
        program_id: PROG_ELECTRIC_PIANO,
    });
    let _ = synth.send_event(MidiEvent::ProgramChange {
        channel: CH_STRINGS,
        program_id: PROG_STRING_ENSEMBLE,
    });
    // GM percussion channel — Standard kit by default.
    let _ = synth.send_event(MidiEvent::ProgramChange {
        channel: CH_DRUM,
        program_id: 0,
    });
    // Channel volume / expression at full for the acoustic grand.
    let _ = synth.send_event(MidiEvent::ControlChange {
        channel: CH_GRAND,
        ctrl: 7, // volume
        value: 127,
    });
    let _ = synth.send_event(MidiEvent::ControlChange {
        channel: CH_GRAND,
        ctrl: 11, // expression
        value: 127,
    });
    let _ = synth.send_event(MidiEvent::ControlChange {
        channel: CH_EP,
        ctrl: 7,
        value: 115,
    });
    let _ = synth.send_event(MidiEvent::ControlChange {
        channel: CH_STRINGS,
        ctrl: 7,
        value: 120,
    });
    let _ = synth.send_event(MidiEvent::ControlChange {
        channel: CH_STRINGS,
        ctrl: 11,
        value: 127,
    });
    let _ = synth.send_event(MidiEvent::ControlChange {
        channel: CH_DRUM,
        ctrl: 7,
        value: 127,
    });

    Ok(synth)
}

fn preferred_soundfont_path() -> PathBuf {
    find_soundfont().unwrap_or_else(|| {
        workspace_assets_dir().join(SF2_NAME)
    })
}

fn find_soundfont() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    candidates.push(PathBuf::from("assets/soundfonts").join(SF2_NAME));
    candidates.push(workspace_assets_dir().join(SF2_NAME));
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

fn workspace_assets_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/soundfonts")
}

fn ensure_soundfont_file(path: &Path) -> Result<(), String> {
    if path.is_file() {
        let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
        // FluidR3 is ~141 MiB; reject tiny/partial downloads.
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

    info!("nsr-audio: downloading {SF2_NAME} (~148 MB) → {}", path.display());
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
