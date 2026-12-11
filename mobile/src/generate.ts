/** Generate — desktop Generate parity (roles, styles, presets, random, song). */

import type { InstrumentKind, Project, Track } from "./project";
import { midiClip } from "./project";

export type ScaleKind =
  | "naturalMinor"
  | "major"
  | "dorian"
  | "mixolydian"
  | "phrygian"
  | "lydian"
  | "harmonicMinor";

export type TrackRole = "melody" | "harmony" | "bass" | "drums";
export type GenerateMode = "random" | "preset";
export type ArpPattern =
  | "up"
  | "down"
  | "upDown"
  | "alberti"
  | "broken"
  | "randomWalk"
  | "chaos"
  | "mix";
export type RhythmFeel = "straight" | "syncopated" | "sparse" | "dense";

export type GrooveFamily =
  | "fourOnFloor"
  | "boomBap"
  | "trap"
  | "rock"
  | "breakbeat"
  | "ambient"
  | "jazz"
  | "funk"
  | "disco"
  | "oneDrop"
  | "clave"
  | "samba"
  | "techno"
  | "march"
  | "waltz"
  | "triplet";

export type StyleInfo = {
  id: string;
  label: string;
  region: string;
  bpm: number;
  family: GrooveFamily;
};

export const NOTE_NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"] as const;

export const SCALES: { id: ScaleKind; label: string }[] = [
  { id: "naturalMinor", label: "Natural minor" },
  { id: "major", label: "Major" },
  { id: "dorian", label: "Dorian" },
  { id: "mixolydian", label: "Mixolydian" },
  { id: "phrygian", label: "Phrygian" },
  { id: "lydian", label: "Lydian" },
  { id: "harmonicMinor", label: "Harmonic minor" },
];

export const ROLES: { id: TrackRole; label: string }[] = [
  { id: "melody", label: "Melody" },
  { id: "harmony", label: "Harmony" },
  { id: "bass", label: "Bass" },
  { id: "drums", label: "Drums" },
];

export const ARP_PATTERNS: { id: ArpPattern; label: string }[] = [
  { id: "up", label: "Arp up" },
  { id: "down", label: "Arp down" },
  { id: "upDown", label: "Arp up-down" },
  { id: "alberti", label: "Alberti" },
  { id: "broken", label: "Broken chord" },
  { id: "randomWalk", label: "Random walk" },
  { id: "chaos", label: "Chaos" },
  { id: "mix", label: "Mix (per chord)" },
];

export const RHYTHMS: { id: RhythmFeel; label: string }[] = [
  { id: "straight", label: "Straight" },
  { id: "syncopated", label: "Syncopated" },
  { id: "sparse", label: "Sparse" },
  { id: "dense", label: "Dense" },
];

export const GENERATE_PRESETS: {
  id: string;
  label: string;
  /** Absolute MIDI roots when set; otherwise degree-based. */
  absRoots?: number[];
  degrees?: { deg: number; maj: boolean; seventh?: boolean }[];
}[] = [
  { id: "amfcg", label: "Am → F → C → G", absRoots: [45, 41, 48, 43] },
  { id: "dmbffc", label: "Dm → Bb → F → C", absRoots: [41, 46, 41, 48] },
  { id: "emcgd", label: "Em → C → G → D", absRoots: [40, 48, 43, 38] },
  { id: "neon", label: "Neon Drive (Fm–Db–Ab–Eb)", absRoots: [41, 49, 44, 39] },
  {
    id: "pop",
    label: "Pop I–V–vi–IV",
    degrees: [
      { deg: 0, maj: true },
      { deg: 4, maj: true },
      { deg: 5, maj: false },
      { deg: 3, maj: true },
    ],
  },
  {
    id: "jazz",
    label: "Jazz ii–V–I–VI",
    degrees: [
      { deg: 1, maj: false, seventh: true },
      { deg: 4, maj: true, seventh: true },
      { deg: 0, maj: true, seventh: true },
      { deg: 5, maj: true, seventh: true },
    ],
  },
];

/** Curated style catalog (desktop generate_styles subset + regions). */
export const STYLES: StyleInfo[] = [
  { id: "house", label: "House", region: "Electronic", bpm: 124, family: "fourOnFloor" },
  { id: "techno", label: "Techno", region: "Electronic", bpm: 130, family: "techno" },
  { id: "trance", label: "Trance", region: "Electronic", bpm: 138, family: "techno" },
  { id: "synthwave", label: "Synthwave", region: "Electronic", bpm: 100, family: "fourOnFloor" },
  { id: "disco", label: "Disco", region: "Electronic", bpm: 118, family: "disco" },
  { id: "dnb", label: "Drum & Bass", region: "Electronic", bpm: 174, family: "breakbeat" },
  { id: "breakbeat", label: "Breakbeat", region: "Electronic", bpm: 135, family: "breakbeat" },
  { id: "ambient", label: "Ambient", region: "Electronic", bpm: 80, family: "ambient" },
  { id: "boombap", label: "Hip-Hop Boom-Bap", region: "Hip-Hop & R&B", bpm: 90, family: "boomBap" },
  { id: "trap", label: "Trap", region: "Hip-Hop & R&B", bpm: 140, family: "trap" },
  { id: "funk", label: "Funk", region: "Hip-Hop & R&B", bpm: 100, family: "funk" },
  { id: "neosoul", label: "Neo-Soul", region: "Hip-Hop & R&B", bpm: 88, family: "jazz" },
  { id: "rock", label: "Classic Rock", region: "Rock & Metal", bpm: 120, family: "rock" },
  { id: "punk", label: "Punk", region: "Rock & Metal", bpm: 180, family: "rock" },
  { id: "metal", label: "Metal", region: "Rock & Metal", bpm: 160, family: "rock" },
  { id: "swing", label: "Swing Jazz", region: "Jazz & Blues", bpm: 140, family: "jazz" },
  { id: "blues", label: "Blues Shuffle", region: "Jazz & Blues", bpm: 85, family: "jazz" },
  { id: "pop", label: "Pop", region: "Pop & Song", bpm: 120, family: "rock" },
  { id: "kpop", label: "K-Pop", region: "Pop & Song", bpm: 128, family: "fourOnFloor" },
  { id: "reggae", label: "Reggae One-Drop", region: "Caribbean", bpm: 78, family: "oneDrop" },
  { id: "ska", label: "Ska", region: "Caribbean", bpm: 140, family: "rock" },
  { id: "salsa", label: "Salsa (3-2 Clave)", region: "Latin & Brazil", bpm: 95, family: "clave" },
  { id: "cumbia", label: "Cumbia", region: "Latin & Brazil", bpm: 92, family: "clave" },
  { id: "samba", label: "Samba", region: "Latin & Brazil", bpm: 105, family: "samba" },
  { id: "bossa", label: "Bossa Nova", region: "Latin & Brazil", bpm: 120, family: "jazz" },
  { id: "reggaeton", label: "Reggaeton", region: "Latin & Brazil", bpm: 95, family: "clave" },
  { id: "afrobeat", label: "Afrobeat", region: "Africa", bpm: 110, family: "clave" },
  { id: "amapiano", label: "Amapiano", region: "Africa", bpm: 112, family: "fourOnFloor" },
  { id: "maqsum", label: "Maqsum", region: "Middle East & N. Africa", bpm: 100, family: "triplet" },
  { id: "bhangra", label: "Bhangra", region: "South Asia", bpm: 130, family: "triplet" },
  { id: "waltz", label: "Waltz", region: "Europe Folk", bpm: 90, family: "waltz" },
  { id: "polka", label: "Polka", region: "Europe Folk", bpm: 120, family: "march" },
  { id: "march", label: "March", region: "Classical & Orchestral", bpm: 120, family: "march" },
  { id: "baroque", label: "Baroque Pulse", region: "Classical & Orchestral", bpm: 80, family: "ambient" },
];

const SCALE_INTERVALS: Record<ScaleKind, number[]> = {
  major: [0, 2, 4, 5, 7, 9, 11],
  lydian: [0, 2, 4, 6, 7, 9, 11],
  mixolydian: [0, 2, 4, 5, 7, 9, 10],
  naturalMinor: [0, 2, 3, 5, 7, 8, 10],
  dorian: [0, 2, 3, 5, 7, 9, 10],
  phrygian: [0, 1, 3, 5, 7, 8, 10],
  harmonicMinor: [0, 2, 3, 5, 7, 8, 11],
};

const COLORS = ["#b967ff", "#9a4de8", "#ff8ad8", "#2de2e6", "#ffaa55", "#67b9ff", "#05ffa1", "#ff6b8a"];

export type GenerateState = {
  mode: GenerateMode;
  preset: string;
  root: number; // 0..11 pitch class
  scale: ScaleKind;
  chordCount: 4 | 6 | 8;
  stepsPerChord: 4 | 8 | 16;
  lengthBeats: number;
  pattern: ArpPattern;
  rhythm: RhythmFeel;
  octave: number; // 1..5
  includeSevenths: boolean;
  borrowChords: boolean;
  wildness: number; // 0..1
  seed: number;
  role: TrackRole;
  styleId: string;
  songSurprise: boolean;
  targetTrack: number;
};

export function freshSeed(): number {
  return (Math.floor(Math.random() * 0xffffffff) ^ Date.now()) >>> 0;
}

export function defaultGenerateState(): GenerateState {
  return {
    mode: "random",
    preset: "amfcg",
    root: 9,
    scale: "naturalMinor",
    chordCount: 4,
    stepsPerChord: 8,
    lengthBeats: 4,
    pattern: "mix",
    rhythm: "syncopated",
    octave: 3,
    includeSevenths: false,
    borrowChords: true,
    wildness: 0.28,
    seed: freshSeed(),
    role: "melody",
    styleId: "boombap",
    songSurprise: true,
    targetTrack: 0,
  };
}

export function styleById(id: string): StyleInfo {
  return STYLES.find((s) => s.id === id) ?? STYLES[0]!;
}

export function applyStyleDefaults(state: GenerateState) {
  const style = styleById(state.styleId);
  if (style.family === "ambient") {
    state.stepsPerChord = 8;
    state.lengthBeats = 8;
    state.rhythm = "sparse";
  } else if (style.family === "waltz" || style.family === "triplet") {
    state.stepsPerChord = 8;
    state.lengthBeats = 6;
    state.rhythm = "syncopated";
  } else if (style.family === "trap" || style.family === "breakbeat") {
    state.stepsPerChord = 16;
    state.lengthBeats = 4;
    state.rhythm = "dense";
  } else if (style.family === "fourOnFloor" || style.family === "techno" || style.family === "disco") {
    state.stepsPerChord = 16;
    state.lengthBeats = 4;
    state.rhythm = "straight";
  } else if (style.family === "jazz" || style.family === "funk" || style.family === "boomBap") {
    state.stepsPerChord = 16;
    state.lengthBeats = 4;
    state.rhythm = "syncopated";
  } else {
    state.stepsPerChord = 8;
    state.lengthBeats = 4;
  }
}

type Chord = { name: string; notes: number[]; root: number };

function rng(seed: number): () => number {
  let s = seed >>> 0 || 1;
  return () => {
    s = (Math.imul(s, 1664525) + 1013904223) >>> 0;
    return s / 0x100000000;
  };
}

function pick<T>(rand: () => number, arr: T[]): T {
  return arr[Math.floor(rand() * arr.length) % arr.length]!;
}

function isMinorScale(scale: ScaleKind): boolean {
  return scale === "naturalMinor" || scale === "dorian" || scale === "phrygian" || scale === "harmonicMinor";
}

function chordIntervals(maj: boolean, seventh: boolean, dim = false): number[] {
  if (dim) return seventh ? [0, 3, 6, 9] : [0, 3, 6];
  if (maj) return seventh ? [0, 4, 7, 11] : [0, 4, 7];
  return seventh ? [0, 3, 7, 10] : [0, 3, 7];
}

function degreeRoot(keyRootPc: number, scale: ScaleKind, degree: number, octaveMidi: number): number {
  const iv = SCALE_INTERVALS[scale];
  return octaveMidi + keyRootPc + (iv[degree % 7] ?? 0);
}

function chordName(rootMidi: number, maj: boolean, seventh: boolean): string {
  const pc = NOTE_NAMES[rootMidi % 12]!;
  return `${pc}${maj ? "" : "m"}${seventh ? (maj ? "maj7" : "7") : ""}`;
}

export function buildProgression(state: GenerateState): Chord[] {
  const octaveBase = 12 * state.octave;
  const rand = rng(state.seed);

  if (state.mode === "preset") {
    const preset = GENERATE_PRESETS.find((p) => p.id === state.preset) ?? GENERATE_PRESETS[0]!;
    if (preset.absRoots) {
      return preset.absRoots.map((r) => {
        const maj = !isMinorScale(state.scale) && r % 12 !== state.root;
        // Classic named presets: keep absolute roots; quality from triad thirds in source
        const minorish = [45, 41, 40].includes(r) || preset.id === "neon";
        const useMin =
          preset.id === "amfcg"
            ? r === 45
            : preset.id === "dmbffc"
              ? r === 41
              : preset.id === "emcgd"
                ? r === 40
                : preset.id === "neon"
                  ? r === 41
                  : minorish;
        const notes = chordIntervals(!useMin, false).map((i) => r + i);
        return { name: chordName(r, !useMin, false), notes, root: r };
      });
    }
    return (preset.degrees ?? []).map((d) => {
      const root = degreeRoot(state.root, state.scale, d.deg, octaveBase);
      const seventh = !!d.seventh || state.includeSevenths;
      const notes = chordIntervals(d.maj, seventh).map((i) => root + i);
      return { name: chordName(root, d.maj, seventh), notes, root };
    });
  }

  // Random in key
  const degreesPool = [0, 3, 4, 5, 1, 2, 6];
  const diatonicMaj = !isMinorScale(state.scale);
  const qualities = diatonicMaj
    ? [true, false, false, true, true, false, false]
    : [false, false, true, false, false, true, true];

  const out: Chord[] = [];
  for (let i = 0; i < state.chordCount; i++) {
    let deg = degreesPool[i % degreesPool.length]!;
    if (rand() < state.wildness) deg = pick(rand, degreesPool);
    let maj = qualities[deg] ?? true;
    let seventh = state.includeSevenths;
    let root = degreeRoot(state.root, state.scale, deg, octaveBase);
    if (state.borrowChords && rand() < 0.25 + state.wildness * 0.4) {
      root += pick(rand, [-1, 1, -2, 3]);
      maj = rand() > 0.5;
      seventh = seventh || rand() > 0.6;
    }
    if (rand() < state.wildness * 0.3) root += pick(rand, [-12, 12]);
    root = Math.max(24, Math.min(84, root));
    const notes = chordIntervals(maj, seventh).map((n) => root + n);
    out.push({ name: chordName(root, maj, seventh), notes, root });
  }
  return out;
}

function rhythmMask(feel: RhythmFeel, steps: number, rand: () => number): boolean[] {
  return Array.from({ length: steps }, (_, i) => {
    if (feel === "straight") return true;
    if (feel === "dense") return rand() > 0.15;
    if (feel === "sparse") return i % 2 === 0 && rand() > 0.25;
    // syncopated
    return i % 2 === 1 || i % 4 === 0;
  });
}

function arpNotes(chord: number[], pattern: ArpPattern, steps: number, rand: () => number, wildness: number): number[] {
  const tones = [...chord];
  if (!tones.length) return Array(steps).fill(0);
  const up = [...tones];
  const down = [...tones].reverse();
  const alberti = [tones[0]!, tones[2] ?? tones[0]!, tones[1] ?? tones[0]!, tones[2] ?? tones[0]!];
  const broken = [tones[0]!, tones[1] ?? tones[0]!, tones[2] ?? tones[0]!, tones[1] ?? tones[0]!];

  let seq: number[] = up;
  const pat = pattern === "mix" ? pick(rand, ["up", "down", "upDown", "alberti", "broken", "randomWalk"] as ArpPattern[]) : pattern;
  if (pat === "down") seq = down;
  else if (pat === "upDown") seq = [...up, ...down.slice(1, -1)];
  else if (pat === "alberti") seq = alberti;
  else if (pat === "broken") seq = broken;
  else if (pat === "randomWalk" || pat === "chaos") {
    seq = Array.from({ length: steps }, () => {
      let n = pick(rand, tones);
      if (pat === "chaos" || rand() < wildness) n += pick(rand, [0, 0, 12, -12]);
      return n;
    });
    return seq;
  }

  return Array.from({ length: steps }, (_, i) => {
    let n = seq[i % seq.length]!;
    if (rand() < wildness * 0.2) n += 12;
    return n;
  });
}

function drumPattern(family: GrooveFamily, steps: number, sceneIdx: number): number[][] {
  const kick = 36;
  const snare = 38;
  const hat = 42;
  const open = 46;
  const crash = 49;
  const empty = (): number[][] => Array.from({ length: steps }, () => []);
  const grid = empty();

  const set = (i: number, notes: number[]) => {
    grid[i % steps] = notes;
  };

  if (family === "fourOnFloor" || family === "disco" || family === "techno") {
    for (let i = 0; i < steps; i++) {
      const hits: number[] = [];
      if (i % 4 === 0) hits.push(kick);
      if (i % 2 === 1) hits.push(hat);
      if (i % 8 === 4) hits.push(snare);
      if (family === "disco" && i % 8 === 0) hits.push(open);
      grid[i] = hits;
    }
  } else if (family === "boomBap") {
    for (let i = 0; i < steps; i++) {
      const hits: number[] = [];
      if (i === 0 || i === 9) hits.push(kick);
      if (i === 4 || i === 12) hits.push(snare);
      if (i % 2 === 0) hits.push(hat);
      grid[i] = hits;
    }
  } else if (family === "trap") {
    for (let i = 0; i < steps; i++) {
      const hits: number[] = [];
      if (i === 0 || i === 7 || i === 10) hits.push(kick);
      if (i === 4 || i === 12) hits.push(snare);
      if (i % 2 === 0) hits.push(hat);
      grid[i] = hits;
    }
  } else if (family === "rock" || family === "march") {
    for (let i = 0; i < steps; i++) {
      const hits: number[] = [];
      if (i % 8 === 0 || i % 8 === 3) hits.push(kick);
      if (i % 8 === 4) hits.push(snare);
      if (i % 2 === 0) hits.push(hat);
      if (sceneIdx === 0 && i === 0) hits.push(crash);
      grid[i] = hits;
    }
  } else if (family === "oneDrop") {
    for (let i = 0; i < steps; i++) {
      const hits: number[] = [];
      if (i === 4 || i === 12) hits.push(kick, snare);
      if (i % 2 === 1) hits.push(hat);
      grid[i] = hits;
    }
  } else if (family === "clave" || family === "samba") {
    const clave = sceneIdx % 2 === 0 ? [0, 3, 6, 10, 12] : [2, 4, 7, 10, 13];
    for (let i = 0; i < steps; i++) {
      const hits: number[] = [];
      if (clave.includes(i % 16)) hits.push(kick);
      if (i % 2 === 0) hits.push(hat);
      if (i % 8 === 4) hits.push(snare);
      grid[i] = hits;
    }
  } else if (family === "breakbeat") {
    for (let i = 0; i < steps; i++) {
      const hits: number[] = [];
      if ([0, 3, 6, 10].includes(i % 16)) hits.push(kick);
      if ([4, 11, 13].includes(i % 16)) hits.push(snare);
      if (i % 2 === 0) hits.push(hat);
      grid[i] = hits;
    }
  } else if (family === "funk" || family === "jazz") {
    for (let i = 0; i < steps; i++) {
      const hits: number[] = [];
      if (i === 0 || i === 10) hits.push(kick);
      if (i === 4 || i === 12) hits.push(snare);
      if (i % 2 === 1) hits.push(hat);
      if (family === "jazz" && i % 8 === 7) hits.push(open);
      grid[i] = hits;
    }
  } else if (family === "waltz" || family === "triplet") {
    for (let i = 0; i < steps; i++) {
      const hits: number[] = [];
      if (i % 6 === 0) hits.push(kick);
      if (i % 6 === 3) hits.push(snare);
      if (i % 2 === 0) hits.push(hat);
      grid[i] = hits;
    }
  } else {
    // ambient
    for (let i = 0; i < steps; i++) {
      if (i % 8 === 0) set(i, [kick]);
      else if (i % 4 === 2) set(i, [hat]);
    }
  }
  return grid;
}

function ensureScenes(project: Project, count: number, names: string[]) {
  while (project.scenes.length < count) {
    const i = project.scenes.length;
    project.scenes.push({
      id: `scene-gen-${i}-${Date.now()}`,
      name: names[i] ?? `Scene ${i + 1}`,
      color: COLORS[i % COLORS.length]!,
    });
    for (const track of project.tracks) {
      track.clips.push(midiClip("Empty", track.instrument, [], "#444466", 8));
    }
  }
  // Trim names on existing
  for (let i = 0; i < count; i++) {
    const scene = project.scenes[i];
    if (scene && names[i]) scene.name = names[i]!;
  }
}

function roleInstrument(role: TrackRole): InstrumentKind {
  switch (role) {
    case "harmony":
      return "strings";
    case "bass":
      return "bass";
    case "drums":
      return "kit";
    default:
      return "piano";
  }
}

function autoRole(track: Track, index: number): TrackRole {
  const n = track.name.toLowerCase();
  const inst = track.instrument;
  if (n.includes("drum") || n.includes("kit") || inst === "kit" || inst === "hit") return "drums";
  if (n.includes("bass") || inst === "bass") return "bass";
  if (n.includes("pad") || n.includes("string") || inst === "strings" || inst === "pad" || inst === "brass")
    return "harmony";
  if (index === 1) return "harmony";
  if (index === 3) return "bass";
  if (index >= 4) return "drums";
  return "melody";
}

function fillRoleClip(
  state: GenerateState,
  role: TrackRole,
  chord: Chord,
  sceneIdx: number,
  rand: () => number,
): { name: string; notes: number[]; poly: number[][]; lengthBeats: number; instrument: InstrumentKind } {
  const style = styleById(state.styleId);
  const steps = state.stepsPerChord;
  const instrument = roleInstrument(role);
  const mask = rhythmMask(state.rhythm, steps, rand);

  if (role === "drums") {
    const poly = drumPattern(style.family, steps, sceneIdx);
    return {
      name: `${style.label} Kit ${sceneIdx + 1}`,
      notes: [36],
      poly,
      lengthBeats: state.lengthBeats,
      instrument: "kit",
    };
  }

  if (role === "harmony") {
    const poly = Array.from({ length: Math.max(4, Math.floor(steps / 2)) }, (_, i) =>
      mask[i * 2] ? [...chord.notes] : [],
    );
    return {
      name: `${chord.name} Pad`,
      notes: [chord.root],
      poly,
      lengthBeats: state.lengthBeats,
      instrument,
    };
  }

  if (role === "bass") {
    const notes = Array.from({ length: steps }, (_, i) => {
      if (!mask[i]) return 0;
      const base = chord.root - 12;
      return i % 4 === 2 ? base + 7 : base;
    });
    return {
      name: `${chord.name} Bass`,
      notes,
      poly: [],
      lengthBeats: state.lengthBeats,
      instrument,
    };
  }

  // melody
  const arp = arpNotes(chord.notes.map((n) => n + 12), state.pattern, steps, rand, state.wildness);
  const notes = arp.map((n, i) => (mask[i] ? n : 0));
  return {
    name: `${chord.name} Mel`,
    notes,
    poly: [],
    lengthBeats: state.lengthBeats,
    instrument,
  };
}

function writeTrackScenes(
  track: Track,
  scenes: ReturnType<typeof fillRoleClip>[],
) {
  scenes.forEach((s, i) => {
    if (!track.clips[i]) {
      track.clips[i] = midiClip(s.name, s.instrument, s.notes, COLORS[i % COLORS.length]!, s.lengthBeats, s.poly);
    } else {
      const c = track.clips[i]!;
      c.name = s.name;
      c.notes = s.notes;
      c.poly = s.poly;
      c.instrument = s.instrument;
      c.lengthBeats = s.lengthBeats;
      c.kind = s.notes.some((n) => n > 0) || s.poly.some((p) => p.length) ? "midi" : "empty";
      c.color = COLORS[i % COLORS.length]!;
      c.playing = false;
      c.swing = 0;
    }
  });
  track.instrument = scenes[0]?.instrument ?? track.instrument;
}

function syncArrangement(project: Project, sceneCount: number, barsPer = 2) {
  project.arrangement = Array.from({ length: sceneCount }, (_, i) => ({
    id: `arr-${i}-${Date.now()}`,
    sceneIndex: i,
    startBar: i * barsPer,
    lengthBars: barsPer,
  }));
}

export function applyGenerateTrack(project: Project, state: GenerateState) {
  const style = styleById(state.styleId);
  project.tempoBpm = Math.round(style.bpm);
  const chords = buildProgression(state);
  const names = chords.map((c) => c.name);
  ensureScenes(project, chords.length, names);
  const rand = rng(state.seed ^ 0x51);
  const track = project.tracks[state.targetTrack];
  if (!track) return;
  const scenes = chords.map((c, i) => fillRoleClip(state, state.role, c, i, rand));
  writeTrackScenes(track, scenes);
  syncArrangement(project, chords.length);
  project.name = `${NOTE_NAMES[state.root]} ${SCALES.find((s) => s.id === state.scale)?.label ?? ""} · ${state.role}`;
}

export function applyGenerateBand(project: Project, state: GenerateState) {
  const style = styleById(state.styleId);
  project.tempoBpm = Math.round(style.bpm);
  const chords = buildProgression(state);
  ensureScenes(
    project,
    chords.length,
    chords.map((c) => c.name),
  );
  project.tracks.forEach((track, ti) => {
    const role = autoRole(track, ti);
    const rand = rng(state.seed ^ (ti + 1) * 0x9e3779b9);
    const scenes = chords.map((c, i) => fillRoleClip({ ...state, role }, role, c, i, rand));
    writeTrackScenes(track, scenes);
  });
  syncArrangement(project, chords.length);
  project.name = `Band · ${style.label} · ${NOTE_NAMES[state.root]}`;
}

export function applyGenerateSong(project: Project, state: GenerateState) {
  let s = { ...state };
  if (s.songSurprise) {
    s.styleId = pick(rng(s.seed), STYLES).id;
    s.root = Math.floor(rng(s.seed ^ 3)() * 12);
    s.scale = pick(rng(s.seed ^ 5), SCALES).id;
    applyStyleDefaults(s);
    s.seed = freshSeed();
  }
  const style = styleById(s.styleId);
  project.tempoBpm = Math.round(style.bpm);

  const sectionDefs = [
    { name: "Intro", chords: 2 },
    { name: "Verse", chords: 4 },
    { name: "Chorus", chords: 4 },
    { name: "Verse 2", chords: 4 },
    { name: "Chorus 2", chords: 4 },
    { name: "Bridge", chords: 2 },
    { name: "Outro", chords: 2 },
  ];

  const allChords: Chord[] = [];
  const names: string[] = [];
  sectionDefs.forEach((sec, si) => {
    const local: GenerateState = {
      ...s,
      chordCount: sec.chords as 4 | 6 | 8,
      seed: (s.seed + si * 997) >>> 0,
      mode: "random",
    };
    // force 2 for intro/bridge/outro via building then slicing
    const built = buildProgression({ ...local, chordCount: 4 });
    const slice = built.slice(0, sec.chords);
    slice.forEach((c, i) => {
      allChords.push(c);
      names.push(`${sec.name}${sec.chords > 1 ? ` ${i + 1}` : ""}`);
    });
  });

  ensureScenes(project, allChords.length, names);
  // Drop extra scenes beyond song length for clarity
  project.scenes = project.scenes.slice(0, allChords.length);
  for (const track of project.tracks) {
    track.clips = track.clips.slice(0, allChords.length);
  }

  project.tracks.forEach((track, ti) => {
    const role = autoRole(track, ti);
    const rand = rng(s.seed ^ (ti + 3) * 0x85ebca6b);
    const scenes = allChords.map((c, i) => {
      const wild = i >= 10 && i < 12 ? Math.min(1, s.wildness + 0.25) : s.wildness;
      return fillRoleClip({ ...s, role, wildness: wild }, role, c, i, rand);
    });
    writeTrackScenes(track, scenes);
  });
  syncArrangement(project, allChords.length, 2);
  project.arrangementPlay = true;
  project.name = `Song · ${style.label} · ${NOTE_NAMES[s.root]}`;
}

/** Legacy helpers kept for older call sites. */
export function applyPreset(project: Project, presetId: string) {
  const state = defaultGenerateState();
  state.mode = "preset";
  state.preset = presetId;
  applyGenerateBand(project, state);
}

export function applyRandomInKey(project: Project, keyRootMidi: number, scale: ScaleKind, bars = 4) {
  const state = defaultGenerateState();
  state.mode = "random";
  state.root = ((keyRootMidi % 12) + 12) % 12;
  state.scale = scale;
  state.chordCount = (bars === 8 ? 8 : bars === 6 ? 6 : 4) as 4 | 6 | 8;
  state.octave = Math.floor(keyRootMidi / 12);
  applyGenerateBand(project, state);
}
