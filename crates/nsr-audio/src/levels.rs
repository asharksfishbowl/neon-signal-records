//! Offline per-instrument level metering for factory gain calibration.

use nsr_core::{
    Clip, ClipKind, InstrumentKind, InstrumentPreset, Project, TrackKind,
};

use crate::render_progression;

/// Measured loudness for one factory preset.
#[derive(Debug, Clone)]
pub struct InstrumentLevel {
    pub name: String,
    pub category: String,
    pub kind: InstrumentKind,
    pub sf_program: u8,
    pub drum_program: u8,
    pub current_gain: f32,
    /// Peak absolute sample (0..∞), after soft-knee mixer.
    pub peak: f32,
    pub rms: f32,
    pub peak_db: f32,
    pub rms_db: f32,
    /// Suggested preset gain so peak lands near `target_peak_db`.
    pub suggested_gain: f32,
    pub clipped: bool,
    pub silent: bool,
}

fn amp_to_db(amp: f32) -> f32 {
    if amp <= 1e-9 {
        -90.0
    } else {
        20.0 * amp.log10()
    }
}

fn probe_note(kind: InstrumentKind, category: &str, sf_program: u8) -> u8 {
    match kind {
        InstrumentKind::DrumKit | InstrumentKind::SamplerStub => 36, // kick
        InstrumentKind::ElectricBass => 36,                         // C2
        InstrumentKind::PercussionTuned => 48,
        _ => match category {
            "Bass" => 36,
            "Guitars" => 52,
            "Mallets" | "Percussion" => 72,
            // Contrabass / tuba / low strings need a low probe note.
            "Strings" if matches!(sf_program, 42 | 43) => 36,
            "Brass" if sf_program == 58 => 36, // tuba
            "Wind" if matches!(sf_program, 70 | 67) => 48, // bassoon / bari
            _ => 60, // C4
        },
    }
}

fn build_probe_project(preset: &InstrumentPreset, measure_gain: f32) -> Project {
    let mut project = Project::blank();
    // Strip down to a single instrument + one MIDI track.
    let mut preset = preset.clone();
    preset.gain = measure_gain.clamp(0.05, 1.5);
    project.instruments = vec![preset];
    let id = project.instruments[0].id;

    project.tracks.retain(|t| t.kind == TrackKind::Midi);
    while project.tracks.len() > 1 {
        let last = project.tracks.len() - 1;
        if project.remove_track(last).is_err() {
            break;
        }
    }
    if project.tracks.is_empty() {
        project.add_midi_track("Probe");
    }
    project.scenes.truncate(1);
    if project.scenes.is_empty() {
        project.scenes.push(nsr_core::Scene::new("Probe", 0));
    }
    for track in &mut project.tracks {
        track.clips.truncate(1);
        if track.clips.is_empty() {
            track.clips.push(Clip::empty("Probe"));
        }
        track.volume = 1.0;
        track.muted = false;
        track.solo = false;
        track.controls.tone_gain = 1.0;
        track.controls.pan = 0.0;
    }
    project.master_volume = 1.0;
    let _ = project.assign_instrument(0, id);

    let note = probe_note(
        project.instruments[0].kind,
        &project.instruments[0].category,
        project.instruments[0].sf_program,
    );
    let track = &mut project.tracks[0];
    let clip = &mut track.clips[0];
    *clip = Clip::midi("Probe", id, vec![0; 16], [0xb9, 0x67, 0xff]);
    clip.length_beats = 4.0;

    if project.instruments[0].kind == InstrumentKind::DrumKit {
        // Kick / snare / hat / kick — catch kit hotspots.
        clip.notes = vec![36, 0, 0, 0, 38, 0, 42, 0, 36, 0, 0, 0, 38, 42, 0, 0];
        clip.velocities = vec![110; 16];
        clip.holds = vec![1; 16];
    } else {
        // Sustained mid note + a higher accent.
        clip.notes = vec![note, 0, 0, 0, 0, 0, 0, 0, note.saturating_add(7), 0, 0, 0, 0, 0, 0, 0];
        clip.velocities = vec![100; 16];
        clip.holds = vec![6, 1, 1, 1, 1, 1, 1, 1, 4, 1, 1, 1, 1, 1, 1, 1];
        clip.kind = ClipKind::Midi;
    }
    project
}

/// Render a short probe and return peak/RMS for `preset` at `measure_gain`.
pub fn measure_instrument(
    preset: &InstrumentPreset,
    sample_rate: f32,
    measure_gain: f32,
    target_peak_db: f32,
) -> InstrumentLevel {
    let project = build_probe_project(preset, measure_gain);
    let pcm = render_progression(&project, sample_rate, Some(4.0));
    let peak = pcm.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let rms = if pcm.is_empty() {
        0.0
    } else {
        (pcm.iter().map(|s| s * s).sum::<f32>() / pcm.len() as f32).sqrt()
    };
    let peak_db = amp_to_db(peak);
    let rms_db = amp_to_db(rms);
    let silent = peak < 1e-4;
    let clipped = peak >= 0.98;

    let suggested_gain = if silent {
        preset.gain
    } else {
        // Scale from the measurement gain toward the target peak.
        // Keep the result in a range that stays under the mixer soft-knee.
        let delta_db = target_peak_db - peak_db;
        let scale = 10f32.powf(delta_db / 20.0);
        (measure_gain * scale).clamp(0.18, 0.88)
    };

    InstrumentLevel {
        name: preset.name.clone(),
        category: preset.category.clone(),
        kind: preset.kind,
        sf_program: preset.sf_program,
        drum_program: preset.drum_program,
        current_gain: preset.gain,
        peak,
        rms,
        peak_db,
        rms_db,
        suggested_gain,
        clipped,
        silent,
    }
}

/// Probe gain used for calibration — below the mixer soft-knee so scaling stays linear.
pub const CALIBRATION_GAIN: f32 = 0.50;

/// Measure every factory preset.
///
/// When `calibrate` is true, probes at [`CALIBRATION_GAIN`] to compute new gains.
/// When false, probes at each preset's current gain (verification).
pub fn measure_factory_bank(
    sample_rate: f32,
    target_peak_db: f32,
    calibrate: bool,
) -> Vec<InstrumentLevel> {
    let bank = InstrumentPreset::factory_bank();
    let mut out = Vec::with_capacity(bank.len());
    for preset in &bank {
        let g = if calibrate {
            CALIBRATION_GAIN
        } else {
            preset.gain
        };
        out.push(measure_instrument(preset, sample_rate, g, target_peak_db));
    }
    out
}

/// Build Rust source for `instrument_gains.rs` from measurements.
pub fn generate_gains_rs(levels: &[InstrumentLevel]) -> String {
    let mut melodic = [0.58f32; 128];
    let mut drums = [0.62f32; 128];
    let mut kind_gains: Vec<(&str, f32)> = Vec::new();

    // Prefer first measured value per program (aliases share).
    for level in levels {
        if level.silent {
            continue;
        }
        match level.kind {
            InstrumentKind::MelodicSf => {
                melodic[level.sf_program as usize] = level.suggested_gain;
            }
            InstrumentKind::DrumKit => {
                drums[level.drum_program as usize] = level.suggested_gain;
            }
            InstrumentKind::GrandPiano => kind_gains.push(("GrandPiano", level.suggested_gain)),
            InstrumentKind::ElectricPiano => kind_gains.push(("ElectricPiano", level.suggested_gain)),
            InstrumentKind::Organ => kind_gains.push(("Organ", level.suggested_gain)),
            InstrumentKind::Clav => kind_gains.push(("Clav", level.suggested_gain)),
            InstrumentKind::Brass => kind_gains.push(("Brass", level.suggested_gain)),
            InstrumentKind::Strings => {
                // strings_sf uses program; also store kind default from first Strings hit
                if level.sf_program != 0 || level.name.contains("String") {
                    melodic[level.sf_program as usize] = level.suggested_gain;
                }
                kind_gains.push(("Strings", level.suggested_gain));
            }
            InstrumentKind::WindFlute => kind_gains.push(("WindFlute", level.suggested_gain)),
            InstrumentKind::WindReed => kind_gains.push(("WindReed", level.suggested_gain)),
            InstrumentKind::PercussionTuned => {
                kind_gains.push(("PercussionTuned", level.suggested_gain))
            }
            InstrumentKind::ElectricBass => kind_gains.push(("ElectricBass", level.suggested_gain)),
            InstrumentKind::SineSynth => kind_gains.push(("SineSynth", level.suggested_gain)),
            InstrumentKind::SawSynth => kind_gains.push(("SawSynth", level.suggested_gain)),
            InstrumentKind::SamplerStub => kind_gains.push(("SamplerStub", level.suggested_gain)),
        }
    }

    fn pick(kind: &str, rows: &[(&str, f32)], default: f32) -> f32 {
        rows.iter()
            .find(|(k, _)| *k == kind)
            .map(|(_, g)| *g)
            .unwrap_or(default)
    }

    let mut out = String::new();
    out.push_str("//! Auto-generated instrument gains — do not edit by hand.\n");
    out.push_str("//! Regenerate: `./scripts/check-instrument-levels.sh --write`\n");
    out.push_str("//! Target peak ≈ -12 dBFS at unity track/master (calibrated at gain 0.50).\n\n");
    out.push_str("#![allow(clippy::unreadable_literal)]\n\n");
    out.push_str("/// Calibrated GM melodic program gains (index = sf_program).\n");
    out.push_str("pub const MELODIC_SF: [f32; 128] = [\n");
    for (i, g) in melodic.iter().enumerate() {
        if i % 8 == 0 {
            out.push_str("    ");
        }
        out.push_str(&format!("{g:.4}"));
        if i + 1 < 128 {
            out.push_str(", ");
        }
        if i % 8 == 7 {
            out.push('\n');
        }
    }
    if 128 % 8 != 0 {
        out.push('\n');
    }
    out.push_str("];\n\n");

    out.push_str("/// Calibrated GM drum-kit program gains (index = drum_program).\n");
    out.push_str("pub const DRUM_KIT: [f32; 128] = [\n");
    for (i, g) in drums.iter().enumerate() {
        if i % 8 == 0 {
            out.push_str("    ");
        }
        out.push_str(&format!("{g:.4}"));
        if i + 1 < 128 {
            out.push_str(", ");
        }
        if i % 8 == 7 {
            out.push('\n');
        }
    }
    if 128 % 8 != 0 {
        out.push('\n');
    }
    out.push_str("];\n\n");

    out.push_str(&format!(
        "pub const GAIN_GRAND_PIANO: f32 = {:.4};\n",
        pick("GrandPiano", &kind_gains, 0.65)
    ));
    out.push_str(&format!(
        "pub const GAIN_ELECTRIC_PIANO: f32 = {:.4};\n",
        pick("ElectricPiano", &kind_gains, 0.62)
    ));
    out.push_str(&format!(
        "pub const GAIN_ORGAN: f32 = {:.4};\n",
        pick("Organ", &kind_gains, 0.60)
    ));
    out.push_str(&format!(
        "pub const GAIN_CLAV: f32 = {:.4};\n",
        pick("Clav", &kind_gains, 0.60)
    ));
    out.push_str(&format!(
        "pub const GAIN_BRASS: f32 = {:.4};\n",
        pick("Brass", &kind_gains, 0.60)
    ));
    out.push_str(&format!(
        "pub const GAIN_STRINGS: f32 = {:.4};\n",
        pick("Strings", &kind_gains, 0.60)
    ));
    out.push_str(&format!(
        "pub const GAIN_FLUTE: f32 = {:.4};\n",
        pick("WindFlute", &kind_gains, 0.58)
    ));
    out.push_str(&format!(
        "pub const GAIN_REED: f32 = {:.4};\n",
        pick("WindReed", &kind_gains, 0.58)
    ));
    out.push_str(&format!(
        "pub const GAIN_PERC_TUNED: f32 = {:.4};\n",
        pick("PercussionTuned", &kind_gains, 0.58)
    ));
    out.push_str(&format!(
        "pub const GAIN_ELECTRIC_BASS: f32 = {:.4};\n",
        pick("ElectricBass", &kind_gains, 0.68)
    ));
    out.push_str(&format!(
        "pub const GAIN_SINE: f32 = {:.4};\n",
        pick("SineSynth", &kind_gains, 0.55)
    ));
    out.push_str(&format!(
        "pub const GAIN_SAW: f32 = {:.4};\n",
        pick("SawSynth", &kind_gains, 0.52)
    ));
    out.push_str(&format!(
        "pub const GAIN_SAMPLER_STUB: f32 = {:.4};\n",
        pick("SamplerStub", &kind_gains, 0.58)
    ));
    out.push_str(
        "\npub fn melodic_sf(program: u8) -> f32 {\n    MELODIC_SF[program as usize]\n}\n\n",
    );
    out.push_str(
        "pub fn drum_kit(program: u8) -> f32 {\n    DRUM_KIT[program as usize]\n}\n",
    );
    out
}
