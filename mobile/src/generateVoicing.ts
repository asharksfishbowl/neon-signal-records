/**
 * Desktop generate_theory voicing — motif melodies, voice-led harmony, bass idioms.
 * Port of crates/nsr-ui/src/panels/generate_theory.rs (render_melody / harmony / bass).
 */

import { Rng, type Genre, type TheoryChord, chordIntervals } from "./generateTheory";

export const STEPS_PER_BAR = 16;

export type MelodyShape = "verse" | "chorus" | "bridge" | "solo";

export type MonoPart = { notes: number[]; holds: number[]; vels: number[] };
export type PolyPart = { steps: number[][]; holds: number[]; vels: number[] };

function silentMono(steps: number): MonoPart {
  return { notes: Array(steps).fill(0), holds: Array(steps).fill(1), vels: Array(steps).fill(0) };
}

function silentPoly(steps: number): PolyPart {
  return { steps: Array.from({ length: steps }, () => []), holds: Array(steps).fill(1), vels: Array(steps).fill(0) };
}

function putMono(part: MonoPart, step: number, note: number, hold: number, vel: number) {
  if (step < 0 || step >= part.notes.length) return;
  part.notes[step] = note;
  part.holds[step] = Math.max(1, Math.min(64, hold));
  part.vels[step] = Math.max(1, Math.min(127, vel));
}

function humanize(rng: Rng, vel: number, amount: number): number {
  const jitter = rng.range(amount * 2 + 1) - amount;
  return Math.max(1, Math.min(127, vel + jitter));
}

function rootPc(chord: TheoryChord, key: number): number {
  return (key + chord.offset) % 12;
}

function thirdInterval(chord: TheoryChord): number {
  const q = chord.q;
  if (q === "sus2") return 2;
  if (q === "sus4" || q === "dom7sus4") return 5;
  if (q === "min" || q === "min7" || q === "min9" || q === "min6" || q === "dim" || q === "halfDim" || q === "dim7")
    return 3;
  return 4;
}

function corePcs(chord: TheoryChord, key: number): number[] {
  const r = rootPc(chord, key);
  return chordIntervals(chord.q)
    .filter((i) => i < 12)
    .map((i) => (r + i) % 12);
}

function isLegato(genre: Genre): boolean {
  return (
    genre === "pop" ||
    genre === "ambient" ||
    genre === "rnb" ||
    genre === "edm" ||
    genre === "synthwave" ||
    genre === "classical" ||
    genre === "baroque" ||
    genre === "romantic" ||
    genre === "impressionist" ||
    genre === "minimalist" ||
    genre === "cinematic" ||
    genre === "jazz" ||
    genre === "country" ||
    genre === "rock" ||
    genre === "metal" ||
    genre === "nuMetal" ||
    genre === "djent" ||
    genre === "percMetal" ||
    genre === "modalMetal" ||
    genre === "bossa" ||
    genre === "blues"
  );
}

function syncopation(genre: Genre): number {
  if (genre === "hiphop" || genre === "funk" || genre === "afro" || genre === "latin" || genre === "rnb" || genre === "trap")
    return 1.7;
  if (genre === "reggae" || genre === "bossa" || genre === "pop" || genre === "edm") return 1.1;
  return 0.7;
}

function keyScale(genre: Genre, minor: boolean, scale?: number[]): number[] {
  if (scale && scale.length) return scale;
  if (genre === "blues") return [0, 3, 4, 5, 7, 10];
  if (!minor && (genre === "pop" || genre === "afro" || genre === "country" || genre === "trap" || genre === "reggae"))
    return [0, 2, 4, 7, 9];
  if (minor && (genre === "pop" || genre === "afro" || genre === "trap" || genre === "reggae" || genre === "hiphop"))
    return [0, 3, 5, 7, 10];
  if (genre === "world" && minor) return [0, 1, 4, 5, 7, 8, 10];
  if (genre === "impressionist") return minor ? [0, 2, 3, 5, 7, 9, 10] : [0, 2, 4, 6, 7, 9, 11];
  if (minor && (genre === "baroque" || genre === "classical" || genre === "romantic")) return [0, 2, 3, 5, 7, 8, 11];
  if (!minor) return [0, 2, 4, 5, 7, 9, 11];
  if (genre === "funk" || genre === "rnb" || genre === "jazz") return [0, 2, 3, 5, 7, 9, 10];
  return [0, 2, 3, 5, 7, 8, 10];
}

function melodyPcs(chord: TheoryChord, key: number, genre: Genre, minor: boolean, scale?: number[]): number[] {
  const chordPcs = corePcs(chord, key);
  const out = [...chordPcs];
  for (const iv of keyScale(genre, minor, scale)) {
    const pc = (key + iv) % 12;
    const avoid = chordPcs.some((c) => (c + 1) % 12 === pc);
    if (!avoid && !out.includes(pc)) out.push(pc);
  }
  return out;
}

function pitchesIn(pcs: number[], lo: number, hi: number): number[] {
  const out: number[] = [];
  for (let n = lo; n <= hi; n++) if (pcs.includes(n % 12)) out.push(n);
  return out;
}

function nearest(cands: number[], target: number): number {
  if (!cands.length) return Math.max(0, Math.min(127, target));
  return cands.reduce((best, c) => (Math.abs(c - target) < Math.abs(best - target) ? c : best));
}

function rhythmMotif(count: number, genre: Genre, rng: Rng): number[] {
  const sync = syncopation(genre);
  const weights = Array.from({ length: STEPS_PER_BAR }, (_, s) => {
    const m = s % 4;
    if (m === 0) return 3;
    if (m === 2) return 2;
    return sync;
  });
  const out: number[] = [];
  const first = rng.pick([0, 0, 2, 1]);
  out.push(first);
  weights[first] = 0;
  while (out.length < Math.min(count, STEPS_PER_BAR)) {
    const total = weights.reduce((a, b) => a + b, 0);
    if (total <= 0) break;
    let r = rng.f() * total;
    let pick = 0;
    for (let i = 0; i < weights.length; i++) {
      if (r < weights[i]!) {
        pick = i;
        break;
      }
      r -= weights[i]!;
    }
    out.push(pick);
    weights[pick] = 0;
  }
  return out.sort((a, b) => a - b);
}

/** Motif melody — A A′ B A-cadence (desktop render_melody). */
export function renderMelody(
  prog: TheoryChord[],
  key: number,
  genre: Genre,
  minor: boolean,
  shape: MelodyShape,
  rng: Rng,
  scale?: number[],
): MonoPart {
  const bars = Math.max(1, prog.length);
  const part = silentMono(bars * STEPS_PER_BAR);
  let lo = 60;
  let hi = 74;
  let baseDensity = 5;
  if (shape === "chorus") {
    lo = 65;
    hi = 81;
    baseDensity = 6;
  } else if (shape === "bridge") {
    lo = 62;
    hi = 77;
    baseDensity = 5;
  } else if (shape === "solo") {
    lo = 60;
    hi = 84;
    baseDensity = 11;
  }
  let densAdj = 0;
  if (genre === "hiphop" || genre === "funk" || genre === "afro" || genre === "latin" || genre === "jazz") densAdj = 1;
  else if (genre === "ambient" || genre === "classical" || genre === "impressionist" || genre === "cinematic") densAdj = -2;
  else if (genre === "trap" || genre === "romantic") densAdj = -1;
  else if (genre === "minimalist") densAdj = -3;
  else if (genre === "baroque") densAdj = 1;
  const density = Math.max(2, Math.min(14, baseDensity + densAdj));
  const legato = isLegato(genre) && shape !== "solo";

  const motifA = rhythmMotif(density, genre, rng);
  const motifB = rhythmMotif(Math.min(density + 1, 14), genre, rng);
  let contourA: number[] | null = null;
  let cur = Math.floor((lo + hi) / 2) - 2;

  for (let bar = 0; bar < bars; bar++) {
    const chord = prog[bar]!;
    const chordPitches = pitchesIn(corePcs(chord, key), lo, hi);
    const scalePitches = pitchesIn(melodyPcs(chord, key, genre, minor, scale), lo, hi);
    const lastBar = bar + 1 === bars;
    const slot = bar % 4;
    const cadence = lastBar || (slot === 3 && bars > 4 && bar % 8 === 7);

    let onsets: number[];
    let reuse = false;
    if (slot === 0) {
      onsets = [...motifA];
      reuse = contourA != null;
    } else if (slot === 1) {
      onsets = [...motifA];
      if (onsets.length > 2 && rng.chance(0.5)) onsets.pop();
      reuse = true;
    } else if (slot === 2) {
      onsets = [...motifB];
    } else {
      onsets = motifA.filter((s) => s < 10);
      if (!onsets.length) onsets = [0];
      reuse = true;
    }
    if (cadence) {
      onsets = onsets.filter((s) => s < 9);
      if (!onsets.length) onsets = [0];
    }

    let prevInterval = 0;
    const pitches: number[] = [];
    for (let i = 0; i < onsets.length; i++) {
      const s = onsets[i]!;
      const strong = s % 8 === 0 || i === 0;
      const isLast = i + 1 === onsets.length;
      let target: number;
      if (cadence && isLast) {
        const r = rootPc(chord, key);
        const t = (r + thirdInterval(chord)) % 12;
        target = nearest(pitchesIn([r, t], lo, hi), cur);
      } else if (reuse && contourA && i < contourA.length) {
        const want = cur + contourA[i]!;
        const pool = strong ? chordPitches : scalePitches;
        target = nearest(pool.length ? pool : scalePitches, want);
      } else if (strong) {
        const bias = bar % 4 < 2 ? 2 : -2;
        target = nearest(chordPitches.length ? chordPitches : scalePitches, cur + bias);
      } else {
        const idx = scalePitches.findIndex((p) => p >= cur);
        const i0 = idx >= 0 ? idx : Math.max(0, scalePitches.length - 1);
        let delta = rng.chance(0.8) ? rng.pick([-1, 1, 1, -2, 2]) : rng.pick([-3, 3, 4, -4]);
        if (Math.abs(prevInterval) > 4) delta = -Math.sign(prevInterval) || -1;
        const j = Math.max(0, Math.min(scalePitches.length - 1, i0 + delta));
        target = scalePitches[j] ?? cur;
      }
      prevInterval = target - cur;
      cur = Math.max(lo, Math.min(hi, target));
      pitches.push(cur);
    }

    if (slot === 0 && !contourA) {
      const c: number[] = [];
      let last = pitches[0] ?? cur;
      pitches.forEach((p, i) => {
        c.push(i === 0 ? 0 : p - last);
        last = p;
      });
      contourA = c;
    }

    for (let i = 0; i < onsets.length; i++) {
      const s = onsets[i]!;
      const next = onsets[i + 1] ?? STEPS_PER_BAR;
      const gap = next - s;
      const hold =
        cadence && i + 1 === onsets.length ? STEPS_PER_BAR - s : legato ? gap : Math.min(gap, 2);
      const strong = s % 4 === 0;
      const arc = slot === 2 ? 6 : 0;
      const base = (strong ? 104 : 88) + arc;
      putMono(part, bar * STEPS_PER_BAR + s, pitches[i]!, hold, humanize(rng, base, 6));
    }
  }
  return part;
}

function voiceLead(chord: TheoryChord, key: number, prev: number[], lo: number, hi: number): number[] {
  let ivs = [...chordIntervals(chord.q)];
  if (ivs.length > 4) ivs = ivs.filter((i) => i !== 7);
  const rootPc0 = rootPc(chord, key);
  let best: { cost: number; cand: number[] } | null = null;
  for (const base of [36, 48, 60]) {
    const root = base + rootPc0;
    const stack = ivs.map((i) => root + i);
    for (let inv = 0; inv < stack.length; inv++) {
      const v = [...stack];
      for (let k = 0; k < inv; k++) {
        const low = v.shift()!;
        v.push(low + 12);
      }
      for (const shift of [-12, 0, 12]) {
        const cand = v.map((n) => n + shift);
        if (cand.some((n) => n < lo || n > hi)) continue;
        const mean = cand.reduce((a, b) => a + b, 0) / cand.length;
        const center = (lo + hi) / 2;
        const motion = prev.length
          ? cand.reduce((sum, n, i) => sum + Math.abs(n - (prev[Math.min(i, prev.length - 1)] ?? n)), 0)
          : 0;
        const cost = motion + Math.abs(mean - center) * 0.4;
        if (!best || cost < best.cost) best = { cost, cand };
      }
    }
  }
  return best?.cand ?? [];
}

function compPattern(genre: Genre, energy: number, bar: number, rng: Rng): [number, number][] {
  if (energy <= 1 && genre !== "reggae" && genre !== "classical") return [[0, 16]];
  switch (genre) {
    case "ambient":
    case "trap":
    case "synthwave":
      return [[0, 16]];
    case "rnb":
      return rng.chance(0.5)
        ? [[0, 16]]
        : [
            [0, 10],
            [10, 6],
          ];
    case "edm":
      return energy >= 3
        ? [
            [2, 1],
            [6, 1],
            [10, 1],
            [14, 1],
          ]
        : [
            [0, 8],
            [8, 8],
          ];
    case "pop":
    case "afro":
      return energy >= 3
        ? [
            [0, 3],
            [3, 3],
            [6, 2],
            [8, 3],
            [11, 3],
            [14, 2],
          ]
        : [
            [0, 6],
            [6, 2],
            [8, 8],
          ];
    case "rock":
    case "metal":
      return Array.from({ length: 8 }, (_, i) => [i * 2, genre === "metal" ? 1 : 2] as [number, number]);
    case "nuMetal":
      return energy >= 3
        ? [
            [0, 3],
            [3, 2],
            [6, 2],
            [8, 4],
            [12, 3],
            [15, 1],
          ]
        : [
            [0, 4],
            [6, 2],
            [8, 6],
            [14, 2],
          ];
    case "djent":
      return bar % 2 === 0
        ? [
            [0, 1],
            [3, 1],
            [6, 1],
            [10, 1],
            [13, 1],
          ]
        : [
            [0, 1],
            [2, 1],
            [5, 1],
            [8, 1],
            [11, 1],
            [14, 1],
          ];
    case "percMetal":
      return energy >= 3
        ? Array.from({ length: 16 }, (_, i) => [i, 1] as [number, number])
        : Array.from({ length: 8 }, (_, i) => [i * 2, 2] as [number, number]);
    case "modalMetal":
      return bar % 2 === 0
        ? [
            [0, 2],
            [3, 1],
            [6, 2],
            [10, 2],
            [13, 1],
          ]
        : [
            [0, 2],
            [3, 1],
            [6, 2],
            [10, 3],
          ];
    case "reggae":
      return [
        [2, 1],
        [6, 1],
        [10, 1],
        [14, 1],
      ];
    case "funk":
      return [
        [0, 1],
        [3, 1],
        [6, 1],
        [10, 1],
        [12, 1],
        [14, 1],
      ];
    case "jazz": {
      const m = (bar + rng.range(3)) % 3;
      if (m === 0)
        return [
          [0, 3],
          [6, 2],
        ];
      if (m === 1)
        return [
          [4, 2],
          [10, 4],
        ];
      return [
        [2, 2],
        [8, 3],
        [14, 2],
      ];
    }
    case "blues":
      return [
        [0, 3],
        [4, 3],
        [8, 3],
        [12, 3],
      ];
    case "bossa":
      return [
        [0, 2],
        [3, 2],
        [6, 2],
        [10, 2],
        [12, 2],
      ];
    case "latin":
      return [
        [0, 2],
        [3, 1],
        [4, 2],
        [6, 1],
        [8, 2],
        [11, 1],
        [12, 2],
        [14, 1],
      ];
    case "country":
      return [
        [4, 2],
        [12, 2],
      ];
    case "hiphop":
      return [
        [0, 6],
        [10, 6],
      ];
    case "world":
      return [
        [0, 4],
        [6, 2],
        [8, 4],
        [12, 4],
      ];
    default:
      return [];
  }
}

/** Voice-led harmony with genre comping (desktop render_harmony). */
export function renderHarmony(prog: TheoryChord[], key: number, genre: Genre, energy: number, rng: Rng): PolyPart {
  const bars = Math.max(1, prog.length);
  const part = silentPoly(bars * STEPS_PER_BAR);
  const heavy =
    genre === "metal" || genre === "nuMetal" || genre === "djent" || genre === "percMetal" || genre === "modalMetal";
  const lo = genre === "djent" || genre === "percMetal" ? 30 : heavy ? 35 : genre === "rock" ? 48 : 50;
  const hi = genre === "djent" || genre === "percMetal" ? 54 : heavy ? 59 : genre === "rock" ? 72 : 76;
  let prev: number[] = [];

  for (let bar = 0; bar < bars; bar++) {
    const chord = prog[bar]!;
    let voicing: number[];
    if (genre === "metal" || genre === "nuMetal" || genre === "djent" || genre === "percMetal" || genre === "modalMetal") {
      const floor = genre === "djent" || genre === "percMetal" ? 30 : 35;
      const r = floor + ((rootPc(chord, key) + 8) % 12);
      voicing =
        genre === "djent"
          ? [r, r + 7]
          : genre === "nuMetal"
            ? [r, r + 5, r + 12]
            : genre === "percMetal"
              ? [r, r + 6, r + 12]
              : [r, r + 7, r + 12];
    } else {
      voicing = voiceLead(chord, key, prev, lo, hi);
    }
    if (!voicing.length) continue;
    prev = [...voicing];
    const base = bar * STEPS_PER_BAR;
    const pattern = compPattern(genre, energy, bar, rng);
    if (!pattern.length) {
      const low = voicing[0]!;
      const mid = voicing[Math.floor(voicing.length / 2)]!;
      const high = voicing[voicing.length - 1]!;
      [low, high, mid, high, low, high, mid, high].forEach((n, i) => {
        const s = base + i * 2;
        part.steps[s] = [n];
        part.holds[s] = 2;
        part.vels[s] = humanize(rng, i % 4 === 0 ? 92 : 76, 5);
      });
      continue;
    }
    for (const [s, hold] of pattern) {
      const idx = base + s;
      part.steps[idx] = [...voicing];
      part.holds[idx] = hold;
      const accent = s % 4 === 0 ? 96 : 84;
      part.vels[idx] = humanize(rng, accent + (energy >= 3 ? 6 : 0), 5);
    }
  }
  return part;
}

type BassTok =
  | "root"
  | "fifth"
  | "octave"
  | "third"
  | "sixth"
  | "seventh"
  | "fifthBelow"
  | "approach"
  | "pedal";

/** Idiomatic bass (desktop render_bass). */
export function renderBass(prog: TheoryChord[], key: number, genre: Genre, energy: number, rng: Rng): MonoPart {
  const bars = Math.max(1, prog.length);
  const part = silentMono(bars * STEPS_PER_BAR);

  for (let bar = 0; bar < bars; bar++) {
    const chord = prog[bar]!;
    const next = prog[(bar + 1) % bars]!;
    let root = 36 + rootPc(chord, key);
    if (root > 45) root -= 12;
    let nextRoot = 36 + rootPc(next, key);
    if (nextRoot > 45) nextRoot -= 12;
    const third = root + thirdInterval(chord);
    const seventh =
      root +
      (chord.q === "maj7" || chord.q === "maj9"
        ? 11
        : chord.q === "maj" || chord.q === "maj6" || chord.q === "add9" || chord.q === "sus2" || chord.q === "sus4"
          ? 9
          : 10);

    const noteOf = (b: BassTok): number => {
      switch (b) {
        case "root":
          return root;
        case "fifth":
          return root + 7;
        case "octave":
          return root + 12;
        case "third":
          return third;
        case "sixth":
          return root + 9;
        case "seventh":
          return seventh;
        case "fifthBelow":
          return Math.max(24, root - 5);
        case "pedal": {
          let p = 36 + (key % 12);
          if (key % 12 > 9) p -= 12;
          return p;
        }
        case "approach":
          if (nextRoot === root) return root + 7;
          return rng.chance(0.5) ? Math.max(24, nextRoot - 1) : nextRoot + 1;
      }
    };

    type Pat = [number, BassTok, number];
    let pat: Pat[] = [];
    switch (genre) {
      case "jazz": {
        const mid = rng.pick(["third", "fifth", "sixth"] as BassTok[]);
        pat = [
          [0, "root", 4],
          [4, mid, 4],
          [8, "fifth", 4],
          [12, "approach", 4],
        ];
        break;
      }
      case "blues":
        pat = (["root", "third", "fifth", "sixth", "seventh", "sixth", "fifth", "third"] as BassTok[]).map(
          (b, i) => [i * 2, b, 2],
        );
        break;
      case "edm":
        pat =
          energy >= 3
            ? [
                [2, "root", 2],
                [6, "root", 2],
                [10, "root", 2],
                [14, "octave", 2],
              ]
            : [
                [0, "root", 8],
                [8, "root", 8],
              ];
        break;
      case "synthwave":
        pat = Array.from({ length: 8 }, (_, i) => [i * 2, "root", 1]);
        break;
      case "pop":
        pat =
          energy >= 3
            ? [
                [0, "root", 3],
                [3, "root", 3],
                [6, "fifth", 2],
                [8, "root", 3],
                [11, "root", 3],
                [14, "approach", 2],
              ]
            : [
                [0, "root", 6],
                [6, "root", 2],
                [8, "fifth", 6],
                [14, "approach", 2],
              ];
        break;
      case "hiphop":
        pat = [
          [0, "root", 3],
          [7, "root", 1],
          [10, "fifth", 3],
          [14, "approach", 2],
        ];
        break;
      case "trap":
        pat = [
          [0, "root", 6],
          [10, "root", 4],
        ];
        if (rng.chance(0.5)) pat.push([7, "octave", 2]);
        break;
      case "rnb":
        pat = [
          [0, "root", 4],
          [6, "fifth", 2],
          [8, "root", 4],
          [14, "approach", 2],
        ];
        break;
      case "funk":
        pat = [
          [0, "root", 1],
          [3, "octave", 1],
          [6, "root", 1],
          [7, "fifth", 1],
          [10, "root", 1],
          [12, "octave", 1],
          [14, "seventh", 1],
          [15, "approach", 1],
        ];
        break;
      case "rock":
        pat = Array.from({ length: 8 }, (_, i) => [i * 2, "root", 2]);
        break;
      case "metal":
        pat = Array.from({ length: 16 }, (_, i) => [i, "root", 1]);
        break;
      case "nuMetal":
        pat = [
          [0, "root", 3],
          [3, "root", 2],
          [6, "fifth", 2],
          [8, "root", 3],
          [11, "root", 2],
          [14, "octave", 2],
        ];
        break;
      case "djent":
        pat = [
          [0, "root", 1],
          [3, "root", 1],
          [6, "root", 1],
          [8, "fifth", 1],
          [10, "root", 1],
          [13, "root", 1],
          [15, "approach", 1],
        ];
        break;
      case "percMetal":
        pat = Array.from({ length: 16 }, (_, i) => [i, i % 8 === 6 ? "octave" : "root", 1]);
        break;
      case "modalMetal":
        pat = [
          [0, "root", 2],
          [2, "octave", 2],
          [4, "root", 2],
          [6, "fifth", 2],
          [8, "root", 2],
          [10, "octave", 2],
          [12, "root", 2],
        ];
        break;
      case "country":
        pat = [
          [0, "root", 4],
          [8, "fifthBelow", 4],
          [12, "approach", 4],
        ];
        break;
      case "reggae":
        pat = [
          [2, "root", 2],
          [4, "third", 2],
          [6, "fifth", 4],
          [12, "sixth", 2],
          [14, "approach", 2],
        ];
        break;
      case "latin":
        pat = [
          [0, "root", 3],
          [6, "fifth", 6],
          [12, "approach", 4],
        ];
        break;
      case "bossa":
        pat = [
          [0, "root", 6],
          [6, "root", 2],
          [8, "fifth", 6],
          [14, "fifth", 2],
        ];
        break;
      case "afro":
        pat = [
          [0, "root", 2],
          [3, "octave", 2],
          [6, "root", 2],
          [10, "fifth", 3],
          [13, "root", 3],
        ];
        break;
      case "ambient":
      case "romantic":
      case "minimalist":
      case "impressionist":
        pat = [[0, genre === "impressionist" ? "pedal" : "root", 16]];
        break;
      case "world":
        pat = [
          [0, "root", 4],
          [6, "fifth", 2],
          [8, "root", 4],
          [12, "fifth", 4],
        ];
        break;
      case "classical":
        pat = [
          [0, "root", 8],
          [8, "fifth", 8],
        ];
        break;
      case "baroque":
        pat = [
          [0, "root", 2],
          [2, "fifth", 2],
          [4, "octave", 2],
          [6, "fifth", 2],
          [8, "third", 2],
          [10, "fifth", 2],
          [12, "root", 2],
          [14, "approach", 2],
        ];
        break;
      case "cinematic":
        pat =
          energy >= 3
            ? Array.from({ length: 8 }, (_, i) => [i * 2, i === 4 ? "octave" : "root", 2] as Pat)
            : [[0, "root", 16]];
        break;
      default:
        pat = [
          [0, "root", 8],
          [8, "fifth", 8],
        ];
    }

    for (const [s, b, hold] of pat) {
      const strong = s % 8 === 0;
      putMono(part, bar * STEPS_PER_BAR + s, noteOf(b), hold, humanize(rng, strong ? 108 : 92, 6));
    }
    if (energy >= 3 && part.notes[bar * STEPS_PER_BAR + 15] === 0 && rng.chance(0.4)) {
      putMono(part, bar * STEPS_PER_BAR + 15, noteOf("approach"), 1, humanize(rng, 84, 5));
    }
  }
  return part;
}

/** Desktop swing_for — returns [percent, unit] where unit 1=16th, 2=8th. */
export function swingFor(styleLabel: string, family: string): [number, number] {
  const has = (s: string) => styleLabel.includes(s);
  if (has("Deep House")) return [55, 1];
  if (has("Amapiano")) return [56, 1];
  if (has("UK Garage")) return [59, 1];
  if (has("Neo-Soul")) return [60, 1];
  if (has("G-Funk")) return [56, 1];
  if (has("Bebop") || has("Gypsy")) return [62, 2];
  switch (family) {
    case "boomBap":
      return [58, 1];
    case "funk":
      return [54, 1];
    case "jazz":
      return [65, 2];
    case "blues":
      return [66, 2];
    case "triplet":
      return [64, 2];
    case "oneDrop":
      return [56, 1];
    case "fourOnFloor":
      return [52, 1];
    case "disco":
      return [51, 1];
    case "afrobeat":
      return [55, 1];
    case "highlife":
      return [54, 1];
    case "samba":
    case "bossa":
      return [53, 1];
    case "breakbeat":
      return [53, 1];
    case "country":
      return [52, 1];
    default:
      return [50, 1];
  }
}
