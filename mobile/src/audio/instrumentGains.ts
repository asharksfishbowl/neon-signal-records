/** Auto-generated instrument gains — do not edit by hand.
 * Regenerate: `./scripts/check-instrument-levels.sh --write`
 * Mirrors crates/nsr-core/src/instrument_gains.rs (RMS loudness, −12 dBFS peak ceiling).
 */

import { instrumentProgram, type InstrumentKind } from "../project";

/** Calibrated GM melodic program gains (index = sf_program). */
export const MELODIC_SF: number[] = [
  0.5195, 0.5271, 0.3920, 0.5000, 0.3709, 0.4431, 0.3432, 0.3360,
  0.3529, 0.5259, 0.3688, 0.5399, 0.3469, 0.5000, 0.3933, 0.4213,
  0.4120, 0.2987, 0.3045, 0.3722, 0.3878, 0.3395, 0.3671, 0.3602,
  0.3143, 0.3215, 0.3525, 0.4223, 0.3057, 0.3892, 0.3803, 0.3740,
  0.2583, 0.2583, 0.2586, 0.2583, 0.2649, 0.2669, 0.3448, 0.2253,
  0.3456, 0.4588, 0.3794, 0.3570, 0.3704, 0.2905, 0.3222, 0.4268,
  0.3994, 0.3326, 0.3587, 0.3503, 0.4038, 0.3033, 0.3883, 0.3141,
  0.3229, 0.3199, 0.2971, 0.3910, 0.3008, 0.3266, 0.3349, 0.4251,
  0.3676, 0.3370, 0.3479, 0.3946, 0.3465, 0.3924, 0.3374, 0.3857,
  0.3584, 0.3606, 0.3514, 0.3545, 0.3052, 0.2716, 0.2770, 0.3190,
  0.4070, 0.3824, 0.4352, 0.4397, 0.3417, 0.3077, 0.5587, 0.4332,
  0.4419, 0.4063, 0.3852, 0.3542, 0.3435, 0.2714, 0.3268, 0.2933,
  0.3905, 0.3738, 0.3880, 0.3156, 0.3597, 0.6180, 0.4343, 0.3397,
  0.3869, 0.3108, 0.4124, 0.3254, 0.3191, 0.3889, 0.3462, 0.4363,
  0.3256, 0.4464, 0.3432, 0.3874, 0.3032, 0.2742, 0.2786, 0.8010,
  0.3802, 0.2898, 0.4301, 0.4666, 0.4365, 0.6042, 0.3400, 0.2932,
];

/** Calibrated GM drum-kit program gains (index = drum_program). */
export const DRUM_KIT: number[] = [
  0.2490, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425,
  0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425,
  0.2461, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425,
  0.2285, 0.1892, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425,
  0.2298, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425,
  0.2287, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425,
  0.2692, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425,
  0.2490, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425,
  0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425,
  0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425,
  0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425,
  0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425,
  0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425,
  0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425,
  0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425,
  0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425, 0.2425,
];

export const GAIN_GRAND_PIANO = 0.5195;
export const GAIN_ELECTRIC_PIANO = 0.3709;
export const GAIN_ORGAN = 0.4120;
export const GAIN_CLAV = 0.3360;
export const GAIN_BRASS = 0.3266;
export const GAIN_STRINGS = 0.3994;
export const GAIN_FLUTE = 0.3606;
export const GAIN_REED = 0.3857;
export const GAIN_PERC_TUNED = 0.2352;
export const GAIN_ELECTRIC_BASS = 0.2583;
export const GAIN_SINE = 0.5078;
export const GAIN_SAW = 0.8761;
export const GAIN_SAMPLER_STUB = 0.3240;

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
