/** Auto-generated instrument gains — do not edit by hand.
 * Regenerate: `./scripts/check-instrument-levels.sh --write`
 * Mirrors crates/nsr-core/src/instrument_gains.rs (shared −12 dBFS base).
 */

import { instrumentProgram, type InstrumentKind } from "../project";

/** Calibrated GM melodic program gains (index = sf_program). */
export const MELODIC_SF: number[] = [
  0.5991, 0.5963, 0.4631, 0.5698, 0.5123, 0.5271, 0.4722, 0.4601,
  0.4988, 0.6757, 0.5192, 0.7016, 0.4880, 0.7551, 0.5562, 0.5826,
  0.5366, 0.4377, 0.4316, 0.5271, 0.5633, 0.4763, 0.5183, 0.5040,
  0.4204, 0.4240, 0.5491, 0.5981, 0.4430, 0.5745, 0.5296, 0.5559,
  0.1154, 0.1154, 0.1160, 0.1154, 0.3818, 0.3915, 0.4680, 0.3212,
  0.4781, 0.6080, 0.5473, 0.5042, 0.5242, 0.4125, 0.4351, 0.6777,
  0.5499, 0.4538, 0.5033, 0.5337, 0.5477, 0.4350, 0.5626, 0.4223,
  0.5000, 0.4579, 0.4252, 0.5233, 0.5000, 0.5025, 0.4554, 0.5837,
  0.5492, 0.4309, 0.4627, 0.4883, 0.4826, 0.5460, 0.4643, 0.5104,
  0.5245, 0.5064, 0.4657, 0.4626, 0.4164, 0.3936, 0.3926, 0.4302,
  0.5991, 0.5838, 0.5117, 0.5035, 0.4848, 0.4094, 0.7755, 0.5890,
  0.6009, 0.5266, 0.5152, 0.5032, 0.4742, 0.4012, 0.4501, 0.4311,
  0.5618, 0.5379, 0.5532, 0.4523, 0.5081, 0.7497, 0.5757, 0.4666,
  0.5357, 0.4438, 0.5602, 0.4426, 0.4376, 0.5534, 0.4799, 0.5632,
  0.5173, 0.5954, 0.4696, 0.5332, 0.4008, 0.3992, 0.3983, 1.0950,
  0.5528, 0.4288, 0.5823, 0.6202, 0.5946, 1.0950, 0.4679, 0.4181,
];

/** Calibrated GM drum-kit program gains (index = drum_program). */
export const DRUM_KIT: number[] = [
  0.3382, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.3498, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.3585, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.3423, 0.2643, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.3308, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.3323, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.3899, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.3382, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
  0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200, 0.6200,
];

export const GAIN_GRAND_PIANO = 0.5897;
export const GAIN_ELECTRIC_PIANO = 0.5123;
export const GAIN_ORGAN = 0.5366;
export const GAIN_CLAV = 0.4601;
export const GAIN_BRASS = 0.5025;
export const GAIN_STRINGS = 0.5499;
export const GAIN_FLUTE = 0.5064;
export const GAIN_REED = 0.5104;
export const GAIN_PERC_TUNED = 0.1771;
export const GAIN_ELECTRIC_BASS = 0.1154;
export const GAIN_SINE = 1.0950;
export const GAIN_SAW = 1.0950;
export const GAIN_SAMPLER_STUB = 0.5957;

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
  // Desktop synth-bass programs get a small boost (sequencer.rs).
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
