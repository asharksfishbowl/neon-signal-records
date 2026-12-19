//! Offline per-instrument level metering for factory gain calibration.

use nsr_core::{
    Clip, ClipKind, InstrumentKind, InstrumentPreset, Project, TrackKind,
};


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
    /// Suggested preset gain so probe RMS lands near the loudness target
    /// without the probe peak crossing the headroom ceiling.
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
            "Mallets" => 72,
            // Timpani speaks in the low register; C5 is a weak edge of the sample.
            "Percussion" if sf_program == 47 => 45,
            "Percussion" => 60,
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
    preset.gain = measure_gain.clamp(0.03, 1.5);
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
        // Measure at the same default faders users get — instrument gain is the base.
        track.volume = nsr_core::DEFAULT_TRACK_LEVEL;
        track.muted = false;
        track.solo = false;
        track.controls.tone_gain = 1.0;
        track.controls.pan = 0.0;
    }
    project.master_volume = nsr_core::DEFAULT_MASTER_LEVEL;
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
///
/// Peaks are taken **pre soft-knee** (voice × default track × default master) so
/// calibration isn't fooled by the mixer limiter plateau.
pub fn measure_instrument(
    preset: &InstrumentPreset,
    sample_rate: f32,
    measure_gain: f32,
    target_rms_db: f32,
    peak_ceiling_db: f32,
) -> InstrumentLevel {
    let project = build_probe_project(preset, measure_gain);
    let (peak_raw, rms_raw) = render_probe_linear_levels(&project, sample_rate);
    let track_g = nsr_core::DEFAULT_TRACK_LEVEL;
    let master_g = nsr_core::DEFAULT_MASTER_LEVEL;
    let peak = peak_raw * track_g * master_g;
    let rms = rms_raw * track_g * master_g;
    let peak_db = amp_to_db(peak);
    let rms_db = amp_to_db(rms);
    let silent = peak < 1e-4;
    let clipped = peak >= 0.98;

    let suggested_gain = if silent {
        preset.gain
    } else {
        // Match probe RMS, then pull back if that gain would cross the peak ceiling.
        // Wide clamp: hot SF drums need low gains; quiet voices can sit above 1.0
        // until the SoundFont velocity curve saturates.
        gain_for_loudness(
            measure_gain,
            peak_db,
            rms_db,
            target_rms_db,
            peak_ceiling_db,
        )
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

/// Offline probe that meters the dry voice bus (no mixer soft-knee).
fn render_probe_linear_levels(project: &Project, sample_rate: f32) -> (f32, f32) {
    use crate::{
        launches_for_scene, ClipFeel, SessionSequencer, TrackFxBank, TransportClock,
    };

    let tracks = project.tracks.len().max(1);
    let mut clock = TransportClock::new(project.tempo_bpm, sample_rate);
    let mut sequencer = SessionSequencer::new(tracks, sample_rate);
    let mut track_fx = TrackFxBank::new(tracks, sample_rate);
    let racks: Vec<Vec<crate::FxSlotSync>> = project
        .tracks
        .iter()
        .map(|t| {
            t.device_rack
                .iter()
                .map(|slot| crate::FxSlotSync {
                    name: slot.plugin.name.clone(),
                    bypassed: slot.bypassed,
                    params: slot.params.clone(),
                })
                .collect()
        })
        .collect();
    track_fx.sync(&racks);

    let mut sampled = crate::SampledPiano::try_load(sample_rate);
    let mut bass = crate::SampledBass::try_load(sample_rate);
    let mut scratch = vec![0.0f32; tracks];
    let mut peak = 0.0f32;
    let mut sum_sq = 0.0f64;
    let mut n = 0usize;

    clock.playing = true;
    for scene in 0..project.scenes.len().max(1) {
        let launches = launches_for_scene(project, scene);
        if launches.is_empty() {
            continue;
        }
        let scene_beats = launches
            .iter()
            .map(|l| l.length_beats)
            .fold(4.0f32, f32::max);
        sequencer.stop_all(&mut sampled, &mut bass);
        for launch in &launches {
            sequencer.ensure_tracks(launch.track + 1, sample_rate);
            sequencer.launch_track(
                launch.track,
                launch.notes.clone(),
                launch.poly.clone(),
                launch.length_beats,
                launch.kind,
                launch.gain,
                launch.drum_program,
                launch.sf_program,
                ClipFeel {
                    anchor_beat: Some(clock.beat_position),
                    ..launch.feel.clone()
                },
            );
        }
        let scene_end = clock.beat_position + scene_beats as f64;
        while clock.beat_position < scene_end {
            clock.advance(1);
            scratch.fill(0.0);
            sequencer.process_tracks(clock.beat_position, &mut scratch, &mut sampled, &mut bass);
            bass.mix_into(&mut scratch);
            // FluidR3 / SF voices arrive on the stereo return, not the per-track scratch.
            let sf_return = sampled.process_tracks(&mut scratch);
            track_fx.process_tracks(&mut scratch);
            let mut frame = 0.0f32;
            for &s in &scratch {
                frame += s;
            }
            frame += (sf_return.0 + sf_return.1) * 0.5;
            peak = peak.max(frame.abs());
            sum_sq += (frame as f64) * (frame as f64);
            n += 1;
        }
    }
    let rms = if n == 0 {
        0.0
    } else {
        (sum_sq / n as f64).sqrt() as f32
    };
    (peak, rms)
}

/// Probe gain used for the first calibration pass.
pub const CALIBRATION_GAIN: f32 = 0.50;

/// Shared probe loudness. Matching RMS (not peak) keeps a decaying piano
/// audible next to sustained pads, leads, and organs.
pub const TARGET_RMS_DB: f32 = -20.0;

/// Single-note probe peak ceiling. Chords and a full band then land nearer
/// the old −6 dBFS track window instead of sitting on the master knee.
pub const PEAK_CEILING_DB: f32 = -12.0;

/// Pianos decay, so a −12 dBFS peak leaves them quieter than sustained voices.
/// Let piano-family probes peak nearer −9 dBFS while everything else keeps the
/// tighter ceiling.
fn peak_ceiling_for(preset: &InstrumentPreset, peak_ceiling_db: f32) -> f32 {
    let piano = matches!(
        preset.kind,
        InstrumentKind::GrandPiano | InstrumentKind::ElectricPiano
    ) || (matches!(preset.kind, InstrumentKind::MelodicSf) && preset.sf_program <= 5);
    if piano {
        peak_ceiling_db.max(-9.0)
    } else {
        peak_ceiling_db
    }
}

fn gain_for_loudness(
    measure_gain: f32,
    peak_db: f32,
    rms_db: f32,
    target_rms_db: f32,
    peak_ceiling_db: f32,
) -> f32 {
    let rms_scale = 10f32.powf((target_rms_db - rms_db) / 20.0);
    let mut gain = measure_gain * rms_scale;
    let peak_after = peak_db + 20.0 * (gain / measure_gain.max(1e-4)).log10();
    if peak_after > peak_ceiling_db {
        let peak_scale = 10f32.powf((peak_ceiling_db - peak_db) / 20.0);
        gain = measure_gain * peak_scale;
    }
    gain.clamp(0.03, 1.35)
}

fn loudness_error(level: &InstrumentLevel, target_rms_db: f32, peak_ceiling_db: f32) -> f32 {
    if level.peak_db > peak_ceiling_db + 0.4 {
        20.0 + (level.peak_db - peak_ceiling_db)
    } else {
        (level.rms_db - target_rms_db).abs()
    }
}

/// Iteratively chase the RMS target under the peak ceiling. SF velocity curves
/// are nonlinear, so we keep the gain that actually measured closest.
fn calibrate_instrument(
    preset: &InstrumentPreset,
    sample_rate: f32,
    target_rms_db: f32,
    peak_ceiling_db: f32,
) -> InstrumentLevel {
    let mut gain = CALIBRATION_GAIN;
    let peak_ceiling_db = peak_ceiling_for(preset, peak_ceiling_db);
    let mut last = measure_instrument(preset, sample_rate, gain, target_rms_db, peak_ceiling_db);
    let mut best_gain = gain;
    let mut best_err = loudness_error(&last, target_rms_db, peak_ceiling_db);
    if last.silent {
        best_err = 90.0;
    }

    for _ in 0..8 {
        if last.silent {
            break;
        }
        let next = last.suggested_gain;
        // Dampen steps — FluidR3 velocity is compressive at the top.
        gain = (gain * 0.3 + next * 0.7).clamp(0.03, 1.35);
        last = measure_instrument(preset, sample_rate, gain, target_rms_db, peak_ceiling_db);
        if last.silent {
            continue;
        }
        let err = loudness_error(&last, target_rms_db, peak_ceiling_db);
        if err < best_err {
            best_err = err;
            best_gain = gain;
        }
        if err <= 0.85 && last.peak_db <= peak_ceiling_db + 0.4 {
            best_gain = gain;
            break;
        }
    }

    // If the search stopped short, try the suggested gain and keep it only
    // when the measured loudness error actually improves.
    for _ in 0..4 {
        let probe = measure_instrument(preset, sample_rate, best_gain, target_rms_db, peak_ceiling_db);
        if probe.silent {
            break;
        }
        let next = probe.suggested_gain;
        if (next - best_gain).abs() < 0.004 {
            break;
        }
        let candidate = measure_instrument(preset, sample_rate, next, target_rms_db, peak_ceiling_db);
        if candidate.silent {
            break;
        }
        let err = loudness_error(&candidate, target_rms_db, peak_ceiling_db);
        if err + 0.15 < best_err && candidate.peak_db <= peak_ceiling_db + 0.4 {
            best_err = err;
            best_gain = next;
        } else {
            break;
        }
    }

    let mut done = measure_instrument(
        preset,
        sample_rate,
        best_gain,
        target_rms_db,
        peak_ceiling_db,
    );
    done.suggested_gain = best_gain;
    done.current_gain = preset.gain;
    done
}

/// Measure every factory preset.
///
/// When `calibrate` is true, iteratively finds a preset gain near the RMS target.
/// When false, probes at each preset's current gain (verification).
pub fn measure_factory_bank(
    sample_rate: f32,
    target_rms_db: f32,
    peak_ceiling_db: f32,
    calibrate: bool,
) -> Vec<InstrumentLevel> {
    let bank = InstrumentPreset::factory_bank();
    let mut out = Vec::with_capacity(bank.len());
    for preset in &bank {
        if calibrate {
            out.push(calibrate_instrument(
                preset,
                sample_rate,
                target_rms_db,
                peak_ceiling_db,
            ));
        } else {
            out.push(measure_instrument(
                preset,
                sample_rate,
                preset.gain,
                target_rms_db,
                peak_ceiling_for(preset, peak_ceiling_db),
            ));
        }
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
                melodic[level.sf_program as usize] = level.suggested_gain;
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
    out.push_str(
        "//! Loudness target ≈ -20 dBFS RMS, probe peak ceiling ≈ -12 dBFS, at DEFAULT_TRACK_LEVEL / DEFAULT_MASTER_LEVEL.\n\n",
    );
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

    // Unlisted GM kits inherit the median calibrated kit so a spare program
    // does not jump to the old 0.62 placeholder.
    let mut measured_kits: Vec<f32> = drums.iter().copied().filter(|g| (*g - 0.62).abs() > 0.001).collect();
    if !measured_kits.is_empty() {
        measured_kits.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let fill = measured_kits[measured_kits.len() / 2];
        for g in &mut drums {
            if (*g - 0.62).abs() <= 0.001 {
                *g = fill;
            }
        }
    }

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

/// Build TypeScript source for `mobile/src/audio/instrumentGains.ts`.
pub fn generate_gains_ts(levels: &[InstrumentLevel]) -> String {
    // Reuse the Rust tables so mobile stays bit-identical to desktop.
    let rs = generate_gains_rs(levels);
    let melodic = extract_f32_array(&rs, "MELODIC_SF");
    let drums = extract_f32_array(&rs, "DRUM_KIT");
    let mut out = String::new();
    out.push_str("/** Auto-generated instrument gains — do not edit by hand.\n");
    out.push_str(" * Regenerate: `./scripts/check-instrument-levels.sh --write`\n");
    out.push_str(
        " * Mirrors crates/nsr-core/src/instrument_gains.rs (RMS loudness, −12 dBFS peak ceiling).\n */\n\n",
    );
    out.push_str("import { instrumentProgram, type InstrumentKind } from \"../project\";\n\n");
    out.push_str("/** Calibrated GM melodic program gains (index = sf_program). */\n");
    out.push_str("export const MELODIC_SF: number[] = [\n");
    format_ts_array(&mut out, &melodic);
    out.push_str("];\n\n");
    out.push_str("/** Calibrated GM drum-kit program gains (index = drum_program). */\n");
    out.push_str("export const DRUM_KIT: number[] = [\n");
    format_ts_array(&mut out, &drums);
    out.push_str("];\n\n");

    for name in [
        "GAIN_GRAND_PIANO",
        "GAIN_ELECTRIC_PIANO",
        "GAIN_ORGAN",
        "GAIN_CLAV",
        "GAIN_BRASS",
        "GAIN_STRINGS",
        "GAIN_FLUTE",
        "GAIN_REED",
        "GAIN_PERC_TUNED",
        "GAIN_ELECTRIC_BASS",
        "GAIN_SINE",
        "GAIN_SAW",
        "GAIN_SAMPLER_STUB",
    ] {
        let v = extract_f32_const(&rs, name);
        out.push_str(&format!("export const {name} = {v:.4};\n"));
    }

    out.push_str(
        r#"
function isDrumKind(kind: InstrumentKind): boolean {
  return kind === "kit" || kind === "hit" || kind.startsWith("kit-");
}

/** Desktop `InstrumentPreset.gain` for a mobile instrument id. */
export function instrumentGain(kind: InstrumentKind): number {
  if (isDrumKind(kind)) {
    const prog = instrumentProgram(kind) & 127;
    return DRUM_KIT[prog] ?? 0.28;
  }
  // Procedural-only voices (no FluidR3 program balance).
  if (kind === "sine") return GAIN_SINE;
  if (kind === "saw") return GAIN_SAW;
  const prog = instrumentProgram(kind) & 127;
  return MELODIC_SF[prog] ?? 0.45;
}

/**
 * Map preset gain × clip MIDI velocity → FluidR3 note-on velocity (1–127).
 *
 * Must match desktop `ClipFeel::velocity_scale` + SF trigger in sequencer.rs:
 *   step = midiVel / 100   (NOT /127 — vel 100 means unity)
 *   amp  = presetGain * 1.15 * step
 * then MIDI = amp * 127.
 *
 * Track fader is a separate linear stage on desktop (post-SF mixer). Mobile's
 * single SF bus can't do that, so `trackVol` scales amp after the SF curve.
 */
export function sfVelocityFromGain(presetGain: number, midiVel: number, trackVol = 1): number {
  const step = midiVel > 0 ? Math.min(127, midiVel) / 100 : 1;
  let amp = Math.max(0.03, Math.min(1, presetGain * 1.15 * step));
  amp = Math.max(0.03, Math.min(1, amp * Math.max(0, trackVol)));
  return Math.max(1, Math.min(127, Math.round(amp * 127)));
}

/** Same as desktop: synth bass programs 36–39 sit a touch hotter. */
export function sfVelocityForProgram(
  presetGain: number,
  midiVel: number,
  program: number,
  trackVol = 1,
): number {
  let vel = sfVelocityFromGain(presetGain, midiVel, trackVol);
  if (program >= 36 && program <= 39) {
    vel = Math.max(1, Math.min(127, Math.round(vel * 1.12)));
  }
  return vel;
}
"#,
    );
    out
}

fn extract_f32_array(src: &str, name: &str) -> Vec<f32> {
    let marker = format!("pub const {name}: [f32; 128] = [");
    let start = src.find(&marker).map(|i| i + marker.len()).unwrap_or(0);
    let end = src[start..].find("];").map(|i| start + i).unwrap_or(src.len());
    src[start..end]
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect()
}

fn extract_f32_const(src: &str, name: &str) -> f32 {
    let marker = format!("pub const {name}: f32 = ");
    src.find(&marker)
        .and_then(|i| {
            let rest = &src[i + marker.len()..];
            rest.split(';').next()?.trim().parse().ok()
        })
        .unwrap_or(0.5)
}

fn format_ts_array(out: &mut String, values: &[f32]) {
    for (i, g) in values.iter().enumerate() {
        if i % 8 == 0 {
            out.push_str("  ");
        }
        out.push_str(&format!("{g:.4}"));
        out.push(',');
        if i % 8 == 7 {
            out.push('\n');
        } else if i + 1 < values.len() {
            out.push(' ');
        }
    }
    if values.len() % 8 != 0 {
        out.push('\n');
    }
}
