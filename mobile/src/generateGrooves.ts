/**
 * Desktop generate_grooves + render_drums — authentic 16th-grid pockets.
 * Port of crates/nsr-ui/src/panels/generate_grooves.rs + generate_theory::render_drums.
 */

import { Rng, type Genre } from "./generateTheory";
import { STEPS_PER_BAR, type PolyPart } from "./generateVoicing";

/** Mirrors generate.ts GrooveFamily — kept local to avoid circular imports. */
export type GrooveFamily =
  | "fourOnFloor"
  | "boomBap"
  | "trap"
  | "rock"
  | "metal"
  | "breakbeat"
  | "ambient"
  | "jazz"
  | "blues"
  | "funk"
  | "disco"
  | "oneDrop"
  | "ska"
  | "clave"
  | "cumbia"
  | "samba"
  | "bossa"
  | "afrobeat"
  | "highlife"
  | "techno"
  | "trance"
  | "march"
  | "waltz"
  | "polka"
  | "triplet"
  | "maqsum"
  | "bhangra"
  | "aksak7"
  | "taiko"
  | "powwow"
  | "country";

export const KICK = 36;
export const RIM = 37;
export const SNARE = 38;
export const CLAP = 39;
export const TOM_L = 45;
export const TOM_M = 47;
export const TOM_H = 50;
export const HAT_C = 42;
export const HAT_O = 46;
export const CRASH = 49;
export const RIDE = 51;
const RIDE_BELL = 53;
const CONGA_H = 62;
const CONGA_L = 64;
const TIMBALE = 65;
const AGOGO = 67;
const MARACAS = 70;
const CLAVE = 75;
const WOOD = 76;
const CHINA = 52;

export type DrumLevel = "none" | "light" | "full" | "build";

function push(step: number[], note: number) {
  if (note && !step.includes(note)) step.push(note);
}

function hits(g: number[][], note: number, steps: number[]) {
  for (const i of steps) {
    if (i >= 0 && i < 16) push(g[i]!, note);
  }
}

function emptyBar(): number[][] {
  return Array.from({ length: 16 }, () => [] as number[]);
}

/** Desktop groove_bar — family-authentic pockets on a 16th grid. */
export function grooveBar(
  family: GrooveFamily,
  bar: number,
  rng: Rng,
  wild: number,
  styleLabel = "",
): number[][] {
  const g = emptyBar();
  const w = Math.max(0, Math.min(1, wild));

  if (styleLabel.includes("Percussive Metal")) {
    hits(g, KICK, [0, 1, 2, 4, 5, 8, 9, 10, 12, 13]);
    if (styleLabel.includes("Drive")) hits(g, KICK, [3, 6, 7, 11, 14, 15]);
    hits(g, SNARE, [4, 12]);
    hits(g, HAT_C, [0, 2, 6, 8, 10, 14]);
    push(g[0]!, CHINA);
    hits(g, TOM_H, [6]);
    hits(g, TOM_L, [14]);
    hits(g, CONGA_H, [3, 11]);
    hits(g, TIMBALE, [7, 15]);
    if (bar % 2 === 1) hits(g, TOM_M, [13, 15]);
    if (w > 0.3) push(g[11]!, SNARE);
    return g;
  }
  if (styleLabel.includes("Modal Alt Metal")) {
    hits(g, KICK, [0, 6, 8, 10]);
    if (styleLabel.includes("Drive")) hits(g, KICK, [3, 11, 14]);
    hits(g, SNARE, [4, 12]);
    hits(g, HAT_C, [0, 2, 4, 6, 8, 10, 12]);
    if (bar % 2 === 0) push(g[14]!, HAT_O);
    else {
      g[14] = [];
      g[15] = [];
    }
    if (rng.chance(0.45)) push(g[0]!, CRASH);
    return g;
  }
  if (/Nu Metal|Alt Metal|Rap Metal/.test(styleLabel)) {
    hits(g, KICK, [0, 3, 6, 10]);
    if (styleLabel.includes("Rap") || rng.chance(0.35)) {
      push(g[7]!, KICK);
      push(g[14]!, KICK);
    }
    if (styleLabel.includes("Groove") || rng.chance(0.4)) hits(g, SNARE, [8]);
    else hits(g, SNARE, [4, 12]);
    hits(g, HAT_C, [0, 2, 4, 6, 8, 10, 12, 14]);
    if (w > 0.25) push(g[15]!, HAT_O);
    if (rng.chance(0.4)) push(g[0]!, CRASH);
    return g;
  }
  if (styleLabel.includes("Djent") || styleLabel === "Modern Metal") {
    hits(g, KICK, [0, 3, 6, 10, 13]);
    if (styleLabel.includes("Prog")) hits(g, KICK, [1, 8]);
    else if (styleLabel === "Modern Metal" && rng.chance(0.5)) hits(g, KICK, [2, 8, 14]);
    hits(g, SNARE, [4, 12]);
    for (let i = 0; i < 16; i++) push(g[i]!, HAT_C);
    if (rng.chance(0.35)) push(g[0]!, CRASH);
    return g;
  }

  switch (family) {
    case "fourOnFloor":
    case "disco":
    case "trance":
      // Kick every quarter; clap 2 & 4; open hats on offbeat 8ths (desktop).
      hits(g, KICK, [0, 4, 8, 12]);
      hits(g, CLAP, [4, 12]);
      hits(g, HAT_O, [2, 6, 10, 14]);
      if (w > 0.35) hits(g, HAT_C, [1, 3, 5, 7, 9, 11, 13, 15]);
      break;
    case "techno":
      hits(g, KICK, [0, 4, 8, 12]);
      hits(g, HAT_C, [0, 2, 4, 6, 8, 10, 12, 14]);
      hits(g, HAT_O, [2, 6, 10, 14]);
      if (rng.chance(0.4)) hits(g, RIM, [6, 14]);
      break;
    case "boomBap": {
      const kickPat =
        rng.range(3) === 0 ? [0, 7, 10] : rng.range(2) === 0 ? [0, 6, 10] : [0, 7, 8, 10];
      hits(g, KICK, kickPat);
      hits(g, SNARE, [4, 12]);
      hits(g, HAT_C, [0, 2, 4, 6, 8, 10, 12, 14]);
      if (w > 0.3) {
        push(g[15]!, HAT_O);
        if (rng.chance(0.4)) push(g[11]!, RIM);
      }
      break;
    }
    case "trap":
      hits(g, KICK, [0, 7, 14]);
      hits(g, SNARE, [8]); // half-time snare on 3
      for (let i = 0; i < 16; i++) push(g[i]!, HAT_C);
      hits(g, HAT_O, [13, 14, 15]);
      if (rng.chance(0.35)) push(g[3]!, KICK);
      break;
    case "rock":
    case "metal":
      hits(g, KICK, [0, 8]);
      if (family === "metal" || rng.chance(0.5)) hits(g, KICK, [0, 4, 8, 12]);
      hits(g, SNARE, [4, 12]);
      hits(g, HAT_C, [0, 2, 4, 6, 8, 10, 12, 14]);
      if (rng.chance(0.45)) push(g[0]!, CRASH);
      if (family === "metal" && rng.chance(0.4)) hits(g, KICK, [2, 6, 10, 14]);
      break;
    case "country":
      hits(g, KICK, [0, 8]);
      hits(g, SNARE, [4, 12]);
      hits(g, HAT_C, [0, 2, 4, 6, 8, 10, 12, 14]);
      hits(g, RIM, [4, 12]);
      break;
    case "funk":
      hits(g, KICK, [0, 6, 10]);
      hits(g, SNARE, [4, 12]);
      hits(g, HAT_C, [0, 2, 3, 4, 6, 8, 10, 11, 12, 14]);
      push(g[7]!, HAT_O);
      if (w > 0.25) push(g[9]!, RIM);
      break;
    case "breakbeat":
      if (rng.chance(0.5)) {
        hits(g, KICK, [0, 2, 7, 8, 10]);
        hits(g, SNARE, [4, 12]);
      } else {
        hits(g, KICK, [0, 3, 6, 10]);
        hits(g, SNARE, [4, 7, 12]);
      }
      hits(g, HAT_C, [0, 2, 4, 6, 8, 10, 12, 14]);
      if (rng.chance(0.5)) {
        hits(g, TOM_L, [13]);
        hits(g, TOM_M, [14]);
        hits(g, TOM_H, [15]);
      }
      break;
    case "ambient":
      hits(g, KICK, [0]);
      hits(g, HAT_O, [0, 8]);
      if (rng.chance(0.4)) push(g[8]!, RIDE);
      break;
    case "jazz":
      // Ride ding-dinga-ding; soft kick; rim on 2 & 4.
      hits(g, RIDE, [0, 3, 4, 7, 8, 11, 12, 15]);
      hits(g, KICK, [0, 10]);
      hits(g, RIM, [4, 12]);
      if (rng.chance(0.45)) push(g[4]!, RIDE_BELL);
      if (w > 0.3) push(g[14]!, HAT_C);
      break;
    case "blues":
      hits(g, KICK, [0, 6]);
      hits(g, SNARE, [4, 12]);
      hits(g, HAT_C, [0, 3, 4, 7, 8, 11, 12, 15]);
      break;
    case "oneDrop":
      hits(g, KICK, [8]);
      hits(g, RIM, [8]);
      hits(g, HAT_C, [2, 6, 10, 14]);
      if (w > 0.35) hits(g, HAT_C, [0, 4, 8, 12]);
      break;
    case "ska":
      hits(g, KICK, [0, 8]);
      hits(g, SNARE, [4, 12]);
      hits(g, HAT_C, [2, 6, 10, 14]);
      hits(g, RIM, [2, 6, 10, 14]);
      break;
    case "clave":
      // Son clave 3-2 across two bars.
      if (bar % 2 === 0) {
        hits(g, CLAVE, [0, 6, 12]);
        hits(g, KICK, [0, 8]);
      } else {
        hits(g, CLAVE, [4, 8]);
        hits(g, KICK, [0, 8]);
      }
      hits(g, CONGA_H, [4]);
      hits(g, CONGA_L, [12, 14]);
      hits(g, HAT_C, [0, 4, 8, 12]);
      hits(g, RIDE_BELL, [0, 8]);
      break;
    case "samba":
      hits(g, KICK, [0, 4, 8, 12]);
      push(g[3]!, KICK);
      push(g[11]!, KICK);
      hits(g, RIM, [0, 2, 3, 6, 9, 10, 13, 15]);
      hits(g, MARACAS, [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
      hits(g, AGOGO, [0, 6, 8, 14]);
      break;
    case "bossa":
      hits(g, RIM, [0, 3, 6, 10, 13]);
      hits(g, KICK, [0, 4, 8, 12]);
      push(g[3]!, KICK);
      push(g[11]!, KICK);
      hits(g, HAT_C, [0, 4, 8, 12]);
      hits(g, RIDE, [0, 4, 8, 12]);
      break;
    case "cumbia":
      hits(g, KICK, [0, 8]);
      hits(g, SNARE, [4, 12]);
      hits(g, HAT_C, [0, 2, 4, 6, 8, 10, 12, 14]);
      hits(g, TIMBALE, [4, 12]);
      hits(g, MARACAS, [2, 6, 10, 14]);
      break;
    case "maqsum":
      hits(g, KICK, [0, 8]);
      hits(g, TOM_L, [0]);
      hits(g, RIM, [4, 12]);
      hits(g, SNARE, [4, 12]);
      hits(g, HAT_C, [0, 2, 4, 6, 8, 10, 12, 14]);
      if (rng.chance(0.4)) push(g[6]!, RIM);
      break;
    case "bhangra":
      hits(g, KICK, [0, 6, 8, 14]);
      hits(g, SNARE, [4, 12]);
      hits(g, TOM_L, [0, 8]);
      hits(g, HAT_C, [0, 2, 3, 4, 6, 8, 10, 11, 12, 14]);
      hits(g, HAT_O, [7, 15]);
      break;
    case "afrobeat":
      hits(g, KICK, [0, 6, 8]);
      if (bar % 2 === 1) push(g[14]!, KICK);
      hits(g, CLAP, [4, 12]);
      hits(g, RIM, [0, 3, 6, 10, 12]);
      hits(g, MARACAS, [0, 2, 4, 6, 8, 10, 12, 14]);
      hits(g, CONGA_H, [2, 7, 11, 15]);
      break;
    case "highlife":
      hits(g, KICK, [0, 8]);
      hits(g, SNARE, [4, 12]);
      hits(g, HAT_C, [0, 2, 4, 6, 8, 10, 12, 14]);
      hits(g, CONGA_L, [6, 14]);
      hits(g, RIDE_BELL, [0, 6, 8, 14]);
      break;
    case "waltz":
      hits(g, KICK, [0, 6, 11]);
      hits(g, RIM, [4, 9, 14]);
      hits(g, RIDE, [0, 4, 6, 8, 11, 12]);
      break;
    case "triplet":
      hits(g, KICK, [0, 6, 12]);
      hits(g, SNARE, [3, 9]);
      hits(g, HAT_C, [0, 2, 3, 5, 6, 8, 9, 11, 12, 14]);
      break;
    case "aksak7":
      hits(g, KICK, [0, 4, 8]);
      hits(g, SNARE, [2, 6, 11]);
      hits(g, HAT_C, [0, 2, 4, 6, 8, 10, 11, 13]);
      hits(g, WOOD, [0, 4, 8]);
      break;
    case "march":
    case "polka":
      hits(g, KICK, [0, 8]);
      hits(g, SNARE, family === "polka" ? [4, 6, 12, 14] : [4, 12]);
      hits(g, HAT_C, [0, 2, 4, 6, 8, 10, 12, 14]);
      if (rng.chance(0.35)) push(g[0]!, CRASH);
      break;
    case "taiko":
      hits(g, TOM_L, [0, 8]);
      hits(g, TOM_M, [4, 12]);
      hits(g, TOM_H, [2, 6, 10, 14]);
      hits(g, KICK, [0, 8]);
      hits(g, WOOD, [0, 4, 8, 12]);
      break;
    case "powwow":
      hits(g, TOM_L, [0, 4, 8, 12]);
      hits(g, TOM_M, [2, 6, 10, 14]);
      hits(g, KICK, [0, 8]);
      if (bar % 4 === 3) hits(g, TOM_H, [0, 2, 4, 6, 8, 10, 12, 14]);
      break;
    default:
      hits(g, KICK, [0, 8]);
      hits(g, SNARE, [4, 12]);
      hits(g, HAT_C, [0, 2, 4, 6, 8, 10, 12, 14]);
  }

  if (w > 0.45) {
    for (const i of [1, 5, 9, 13]) {
      if (!g[i]!.length && rng.chance(w * 0.2)) push(g[i]!, HAT_C);
    }
  }
  return g;
}

function ghostFamily(f: GrooveFamily): boolean {
  return (
    f === "boomBap" ||
    f === "funk" ||
    f === "jazz" ||
    f === "breakbeat" ||
    f === "rock" ||
    f === "blues" ||
    f === "oneDrop"
  );
}

function humanize(rng: Rng, vel: number, amount: number): number {
  const jitter = rng.range(amount * 2 + 1) - amount;
  return Math.max(1, Math.min(127, vel + jitter));
}

/** Desktop drum_velocity — kick/snare accents, hat tiers, ghosts. */
export function drumVelocity(hits: number[], step: number, ghost: boolean, rng: Rng): number {
  const s = step % STEPS_PER_BAR;
  const hasKick = hits.includes(KICK);
  const hasBack = hits.includes(SNARE) || hits.includes(CLAP);
  let base: number;
  if (ghost) base = 42;
  else if (hasKick && (s === 0 || s === 8)) base = 118;
  else if (hasBack && (s === 4 || s === 12)) base = 108;
  else if (hasKick || hasBack) base = 98;
  else if (s % 4 === 0) base = 100;
  else if (s % 2 === 0) base = 84;
  else base = 62;
  return humanize(rng, base, ghost ? 4 : 5);
}

function silentPoly(steps: number): PolyPart {
  return {
    steps: Array.from({ length: steps }, () => []),
    holds: Array(steps).fill(1),
    vels: Array(steps).fill(0),
  };
}

/**
 * Desktop render_drums — multi-bar groove with light/full/build levels,
 * ghost notes, crash, and optional fill into the next section.
 */
export function renderDrums(
  family: GrooveFamily,
  bars: number,
  level: DrumLevel,
  crash: boolean,
  fill: boolean,
  wild: number,
  rng: Rng,
  styleLabel = "",
): PolyPart {
  const nBars = Math.max(1, bars);
  const part = silentPoly(nBars * STEPS_PER_BAR);
  if (level === "none") return part;

  const seeds = [rng.next(), rng.next()];
  for (let bar = 0; bar < nBars; bar++) {
    const barRng = new Rng(seeds[bar % 2]! ^ (bar * 0x9e3779b9));
    let groove = grooveBar(family, bar, barRng, wild, styleLabel);
    const ghosts = Array(STEPS_PER_BAR).fill(false);

    if (level === "light") {
      groove = groove.map((step, s) =>
        step.filter((n) => n === HAT_C || n === HAT_O || (n === KICK && s % 8 === 0)),
      );
    } else if (level === "build") {
      groove = emptyBar();
      const progress = (bar + 0.5) / nBars;
      const every = progress < 0.5 ? 4 : progress < 0.75 ? 2 : 1;
      for (let s = 0; s < STEPS_PER_BAR; s++) {
        if (s % 4 === 0) push(groove[s]!, KICK);
        if (s % every === 0) push(groove[s]!, SNARE);
      }
    }

    if (level === "full" && ghostFamily(family)) {
      const slots = [3, 7, 9, 11, 13, 15];
      for (let i = 0; i < 2; i++) {
        const s = rng.pick(slots);
        if (!groove[s]!.includes(SNARE) && !groove[s]!.includes(KICK) && rng.chance(0.7)) {
          push(groove[s]!, SNARE);
          ghosts[s] = true;
        }
      }
    }

    if (crash && bar === 0 && level !== "light") {
      push(groove[0]!, CRASH);
    }

    const isFillBar = fill && bar + 1 === nBars && level === "full";
    if (isFillBar) {
      const fillNotes = [SNARE, SNARE, TOM_H, TOM_M, SNARE, TOM_M, TOM_L, TOM_L];
      const start = rng.chance(0.5) ? 12 : 8;
      for (let s = start; s < STEPS_PER_BAR; s++) {
        groove[s] = groove[s]!.filter((n) => n === KICK);
        const fi = (s - start + (16 - (STEPS_PER_BAR - start))) % fillNotes.length;
        push(groove[s]!, fillNotes[fi]!);
      }
    }

    for (let s = 0; s < STEPS_PER_BAR; s++) {
      const idx = bar * STEPS_PER_BAR + s;
      const hit = groove[s]!;
      if (!hit.length) continue;
      let vel = drumVelocity(hit, s, ghosts[s]!, rng);
      if (level === "build") {
        const progress = (bar * STEPS_PER_BAR + s) / (nBars * STEPS_PER_BAR);
        vel = Math.round(55 + progress * 65);
      } else if (isFillBar && s >= 8 && hit.some((n) => n !== KICK && n !== HAT_C)) {
        vel = Math.min(127, 78 + (s - 8) * 5);
      } else if (level === "light") {
        vel = Math.round((vel * 85) / 100);
      }
      part.steps[idx] = [...hit];
      part.vels[idx] = Math.max(1, Math.min(127, vel));
      part.holds[idx] = 1;
    }
  }
  return part;
}

/** Map section energy → DrumLevel (desktop sec.drums). */
export function drumLevelForEnergy(energy: number, genre?: Genre): DrumLevel {
  if (energy <= 0) return "none";
  if (energy === 1) return "light";
  if (energy >= 4) return "build";
  if (genre === "ambient" && energy < 3) return "light";
  return "full";
}
