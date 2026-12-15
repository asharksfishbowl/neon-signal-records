/** Auto-generated instrument gains — do not edit by hand.
 * Regenerate: `./scripts/check-instrument-levels.sh --write`
 * Mirrors crates/nsr-core/src/instrument_gains.rs (shared −12 dBFS base).
 */

import { instrumentProgram, type InstrumentKind } from "../project";

/** Calibrated GM melodic program gains (index = sf_program). */
export const MELODIC_SF: number[] = [
  0.4642, 0.4641, 0.3650, 0.4313, 0.4013, 0.4128, 0.3776, 0.3719,
  0.3961, 0.5236, 0.4019, 0.5460, 0.3889, 0.5261, 0.4247, 0.4454,
  0.3779, 0.3163, 0.3351, 0.4134, 0.4333, 0.3810, 0.4038, 0.4067,
  0.3514, 0.3332, 0.5000, 0.4361, 0.3266, 0.4336, 0.4182, 0.4235,
  0.0472, 0.0472, 0.0473, 0.0472, 0.2879, 0.3014, 0.3857, 0.2297,
  0.3840, 0.4840, 0.4210, 0.4034, 0.4050, 0.3244, 0.3396, 0.5158,
  0.4120, 0.3712, 0.4006, 0.4108, 0.4417, 0.3143, 0.4074, 0.3298,
  0.5000, 0.3323, 0.3262, 0.4091, 0.2832, 0.5000, 0.3495, 0.4343,
  0.4011, 0.3409, 0.3719, 0.3673, 0.3808, 0.4307, 0.3757, 0.3903,
  0.4094, 0.3945, 0.3660, 0.3735, 0.3459, 0.3074, 0.3065, 0.3561,
  0.4642, 0.4058, 0.4610, 0.4516, 0.3474, 0.3457, 0.5859, 0.4634,
  0.4697, 0.4204, 0.3900, 0.4019, 0.3487, 0.3035, 0.3659, 0.3158,
  0.4343, 0.4182, 0.4290, 0.3322, 0.3953, 0.6691, 0.4539, 0.3798,
  0.4023, 0.3255, 0.4219, 0.3641, 0.3556, 0.4232, 0.3970, 0.4786,
  0.4047, 0.4658, 0.3835, 0.4328, 0.3319, 0.3020, 0.3108, 0.8498,
  0.4168, 0.3287, 0.4464, 0.5047, 0.4622, 0.6168, 0.3812, 0.3249,
];

/** Calibrated GM drum-kit program gains (index = drum_program). */
export const DRUM_KIT: number[] = [
  0.2763, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.2654, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.2728, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.2581, 0.1958, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.2346, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.2349, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.2984, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.2763, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
];

export const GAIN_GRAND_PIANO = 0.4578;
export const GAIN_ELECTRIC_PIANO = 0.4013;
export const GAIN_ORGAN = 0.3779;
export const GAIN_CLAV = 0.3719;
export const GAIN_BRASS = 0.5000;
export const GAIN_STRINGS = 0.4120;
export const GAIN_FLUTE = 0.3945;
export const GAIN_REED = 0.3903;
export const GAIN_PERC_TUNED = 0.0315;
export const GAIN_ELECTRIC_BASS = 0.0472;
export const GAIN_SINE = 0.8133;
export const GAIN_SAW = 1.1207;
export const GAIN_SAMPLER_STUB = 0.4128;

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

/** Map preset gain × MIDI step velocity → FluidR3 note-on velocity (1–127). */
export function sfVelocityFromGain(presetGain: number, midiVel: number, trackVol = 1): number {
  const step = Math.max(0.04, Math.min(1, midiVel / 127));
  const amp = Math.max(0.04, Math.min(1, presetGain * 1.05 * step * Math.max(0, trackVol)));
  return Math.max(1, Math.min(127, Math.round(amp * 127)));
}
