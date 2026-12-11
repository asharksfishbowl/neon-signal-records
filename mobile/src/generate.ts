/** Generate — desktop Generate parity (theory banks, styles, roles, song). */

import type { InstrumentKind, Project, Track } from "./project";
import { midiClip } from "./project";
import {
  chordName as theoryChordName,
  chordNotesMidi,
  genreForStyle,
  isOrchestral,
  minorBias,
  pickProgression,
  pickSongProgressions,
  Rng,
  type Genre,
  type TheoryChord,
} from "./generateTheory";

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

function slug(label: string): string {
  return label
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");
}

/** Full desktop style catalog (generate_styles.rs). */
export const STYLES: StyleInfo[] = (
  [
    ["House", "Electronic", 124, "fourOnFloor"],
    ["Deep House", "Electronic", 120, "fourOnFloor"],
    ["Techno", "Electronic", 130, "techno"],
    ["Trance", "Electronic", 138, "trance"],
    ["Synthwave", "Electronic", 100, "fourOnFloor"],
    ["Disco", "Electronic", 118, "disco"],
    ["Drum & Bass", "Electronic", 174, "breakbeat"],
    ["Breakbeat", "Electronic", 135, "breakbeat"],
    ["Ambient", "Electronic", 80, "ambient"],
    ["UK Garage", "Electronic", 132, "breakbeat"],
    ["Hip-Hop Boom-Bap", "Hip-Hop & R&B", 90, "boomBap"],
    ["Trap", "Hip-Hop & R&B", 140, "trap"],
    ["Drill", "Hip-Hop & R&B", 142, "trap"],
    ["G-Funk", "Hip-Hop & R&B", 96, "funk"],
    ["Neo-Soul", "Hip-Hop & R&B", 88, "jazz"],
    ["Funk", "Hip-Hop & R&B", 100, "funk"],
    ["Phonk", "Hip-Hop & R&B", 130, "trap"],
    ["Classic Rock", "Rock & Metal", 120, "rock"],
    ["Indie Rock", "Rock & Metal", 118, "rock"],
    ["Punk", "Rock & Metal", 180, "rock"],
    ["Metal", "Rock & Metal", 160, "metal"],
    ["Shoegaze", "Rock & Metal", 110, "ambient"],
    ["Post-Rock", "Rock & Metal", 100, "ambient"],
    ["Swing Jazz", "Jazz & Blues", 140, "jazz"],
    ["Bebop", "Jazz & Blues", 200, "jazz"],
    ["Modal Jazz", "Jazz & Blues", 100, "jazz"],
    ["Blues Shuffle", "Jazz & Blues", 85, "blues"],
    ["Gypsy Jazz", "Jazz & Blues", 180, "jazz"],
    ["Pop", "Pop & Song", 120, "rock"],
    ["K-Pop", "Pop & Song", 128, "fourOnFloor"],
    ["City Pop", "Pop & Song", 108, "disco"],
    ["Country", "Pop & Song", 100, "country"],
    ["Folk Ballad", "Pop & Song", 90, "ambient"],
    ["Reggae One-Drop", "Caribbean", 78, "oneDrop"],
    ["Dancehall", "Caribbean", 100, "oneDrop"],
    ["Ska", "Caribbean", 140, "ska"],
    ["Soca", "Caribbean", 150, "fourOnFloor"],
    ["Calypso", "Caribbean", 120, "clave"],
    ["Kompa", "Caribbean", 100, "disco"],
    ["Salsa (3-2 Clave)", "Latin & Brazil", 95, "clave"],
    ["Salsa (2-3 Clave)", "Latin & Brazil", 95, "clave"],
    ["Cumbia", "Latin & Brazil", 92, "cumbia"],
    ["Merengue", "Latin & Brazil", 140, "march"],
    ["Bachata", "Latin & Brazil", 128, "rock"],
    ["Tango", "Latin & Brazil", 66, "march"],
    ["Milonga", "Latin & Brazil", 100, "clave"],
    ["Samba", "Latin & Brazil", 105, "samba"],
    ["Bossa Nova", "Latin & Brazil", 120, "bossa"],
    ["Baião", "Latin & Brazil", 110, "triplet"],
    ["Baile Funk", "Latin & Brazil", 130, "trap"],
    ["Reggaeton", "Latin & Brazil", 95, "clave"],
    ["Afrobeat", "Africa", 110, "afrobeat"],
    ["Afrobeats", "Africa", 105, "afrobeat"],
    ["Highlife", "Africa", 120, "highlife"],
    ["Amapiano", "Africa", 112, "fourOnFloor"],
    ["Gqom", "Africa", 120, "techno"],
    ["Soukous", "Africa", 125, "clave"],
    ["Mbalax", "Africa", 130, "triplet"],
    ["Desert Blues", "Africa", 90, "blues"],
    ["Maqsum", "Middle East & N. Africa", 100, "maqsum"],
    ["Baladi", "Middle East & N. Africa", 100, "maqsum"],
    ["Saidi", "Middle East & N. Africa", 110, "maqsum"],
    ["Malfuf", "Middle East & N. Africa", 120, "clave"],
    ["Raï", "Middle East & N. Africa", 110, "disco"],
    ["Gnawa", "Middle East & N. Africa", 90, "triplet"],
    ["Dabke", "Middle East & N. Africa", 120, "march"],
    ["Bhangra", "South Asia", 130, "bhangra"],
    ["Bollywood", "South Asia", 120, "disco"],
    ["Keherwa (Tabla)", "South Asia", 100, "bhangra"],
    ["Dadra", "South Asia", 90, "triplet"],
    ["Qawwali", "South Asia", 100, "triplet"],
    ["Taiko", "East & SE Asia", 100, "taiko"],
    ["Enka", "East & SE Asia", 72, "waltz"],
    ["J-Pop", "East & SE Asia", 128, "fourOnFloor"],
    ["Dangdut", "East & SE Asia", 120, "disco"],
    ["Luk Thung", "East & SE Asia", 100, "country"],
    ["C-Pop Ballad", "East & SE Asia", 76, "ambient"],
    ["Rachenitsa 7/8", "Europe Folk", 140, "aksak7"],
    ["Kalamatianos 7/8", "Europe Folk", 120, "aksak7"],
    ["Polka", "Europe Folk", 120, "polka"],
    ["Waltz", "Europe Folk", 90, "waltz"],
    ["Celtic Reel", "Europe Folk", 120, "polka"],
    ["Jig 6/8", "Europe Folk", 120, "triplet"],
    ["Flamenco Rumba", "Europe Folk", 100, "clave"],
    ["Tarantella", "Europe Folk", 140, "triplet"],
    ["Klezmer Freylekhs", "Europe Folk", 130, "polka"],
    ["Powwow", "Americas Roots", 100, "powwow"],
    ["Second Line", "Americas Roots", 110, "march"],
    ["Fife & Drum Blues", "Americas Roots", 100, "blues"],
    ["Norteño", "Americas Roots", 120, "polka"],
    ["Huayno", "Americas Roots", 100, "polka"],
    ["March", "Classical & Orchestral", 120, "march"],
    ["Baroque Pulse", "Classical & Orchestral", 80, "ambient"],
    ["Baroque Prelude", "Classical & Orchestral", 72, "ambient"],
    ["Classical Sonata", "Classical & Orchestral", 126, "ambient"],
    ["Classical Rondo", "Classical & Orchestral", 112, "ambient"],
    ["Pizzicato Scherzo", "Classical & Orchestral", 138, "ambient"],
    ["Romantic Nocturne", "Classical & Orchestral", 62, "ambient"],
    ["Romantic Symphony", "Classical & Orchestral", 96, "ambient"],
    ["Impressionist", "Classical & Orchestral", 68, "ambient"],
    ["Minimalist Pulse", "Classical & Orchestral", 120, "ambient"],
    ["Epic Orchestral", "Classical & Orchestral", 100, "ambient"],
    ["Film Score Adagio", "Classical & Orchestral", 64, "ambient"],
  ] as const
).map(([label, region, bpm, family]) => ({
  id: slug(label),
  label,
  region,
  bpm,
  family: family as GrooveFamily,
}));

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
  root: number;
  scale: ScaleKind;
  chordCount: 4 | 6 | 8;
  stepsPerChord: 4 | 8 | 16;
  lengthBeats: number;
  pattern: ArpPattern;
  rhythm: RhythmFeel;
  octave: number;
  includeSevenths: boolean;
  borrowChords: boolean;
  wildness: number;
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
    styleId: "hip-hop-boom-bap",
    songSurprise: true,
    targetTrack: 0,
  };
}

export function styleById(id: string): StyleInfo {
  return STYLES.find((s) => s.id === id) ?? STYLES.find((s) => s.id === "hip-hop-boom-bap") ?? STYLES[0]!;
}

export function styleGenre(style: StyleInfo): Genre {
  return genreForStyle(style.label, style.family);
}

export function applyStyleDefaults(state: GenerateState) {
  const style = styleById(state.styleId);
  const genre = styleGenre(style);
  if (style.family === "ambient") {
    state.stepsPerChord = 8;
    state.lengthBeats = 8;
    state.rhythm = "sparse";
  } else if (style.family === "waltz" || style.family === "triplet" || style.family === "maqsum") {
    state.stepsPerChord = 8;
    state.lengthBeats = 6;
    state.rhythm = "syncopated";
  } else if (style.family === "trap" || style.family === "breakbeat") {
    state.stepsPerChord = 16;
    state.lengthBeats = 4;
    state.rhythm = "dense";
  } else if (
    style.family === "fourOnFloor" ||
    style.family === "techno" ||
    style.family === "trance" ||
    style.family === "disco"
  ) {
    state.stepsPerChord = 16;
    state.lengthBeats = 4;
    state.rhythm = "straight";
  } else if (
    style.family === "jazz" ||
    style.family === "funk" ||
    style.family === "boomBap" ||
    style.family === "blues" ||
    style.family === "bossa"
  ) {
    state.stepsPerChord = 16;
    state.lengthBeats = 4;
    state.rhythm = "syncopated";
    state.includeSevenths = true;
  } else {
    state.stepsPerChord = 8;
    state.lengthBeats = 4;
  }
  // Suggest mode from genre bias when switching styles (keep user root).
  if (state.mode === "random") {
    const bias = minorBias(genre);
    if (bias >= 0.55) state.scale = genre === "metal" || genre === "world" ? "phrygian" : "naturalMinor";
    else if (bias <= 0.2) state.scale = "major";
    else if (genre === "jazz" || genre === "funk" || genre === "rnb") state.scale = "dorian";
    else if (genre === "blues") state.scale = "mixolydian";
    else state.scale = bias > 0.4 ? "naturalMinor" : "major";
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

function chordNameSimple(rootMidi: number, maj: boolean, seventh: boolean): string {
  const pc = NOTE_NAMES[rootMidi % 12]!;
  return `${pc}${maj ? "" : "m"}${seventh ? (maj ? "maj7" : "7") : ""}`;
}

function theoryToChord(keyPc: number, chord: TheoryChord, octaveBase: number): Chord {
  const notes = chordNotesMidi(keyPc, chord, octaveBase);
  const root = notes[0] ?? octaveBase + keyPc;
  return { name: theoryChordName(keyPc, chord), notes, root };
}

export function buildProgression(state: GenerateState): Chord[] {
  const octaveBase = 12 * state.octave;
  const rand = rng(state.seed);
  const style = styleById(state.styleId);
  const genre = styleGenre(style);

  if (state.mode === "preset") {
    const preset = GENERATE_PRESETS.find((p) => p.id === state.preset) ?? GENERATE_PRESETS[0]!;
    if (preset.absRoots) {
      return preset.absRoots.map((r) => {
        const useMin =
          preset.id === "amfcg"
            ? r === 45
            : preset.id === "dmbffc"
              ? r === 41
              : preset.id === "emcgd"
                ? r === 40
                : preset.id === "neon"
                  ? r === 41
                  : false;
        const notes = chordIntervals(!useMin, false).map((i) => r + i);
        return { name: chordNameSimple(r, !useMin, false), notes, root: r };
      });
    }
    return (preset.degrees ?? []).map((d) => {
      const root = degreeRoot(state.root, state.scale, d.deg, octaveBase);
      const seventh = !!d.seventh || state.includeSevenths;
      const notes = chordIntervals(d.maj, seventh).map((i) => root + i);
      return { name: chordNameSimple(root, d.maj, seventh), notes, root };
    });
  }

  // Desktop parity: Roman-numeral genre banks
  const theoryRng = new Rng(state.seed ^ 0xc0ffee);
  const minor = isMinorScale(state.scale);
  let theory = pickProgression(genre, minor, theoryRng, state.chordCount);
  if (theory.length < state.chordCount) {
    while (theory.length < state.chordCount) {
      theory = theory.concat(pickProgression(genre, minor, theoryRng));
    }
    theory = theory.slice(0, state.chordCount);
  } else if (theory.length > state.chordCount) {
    theory = theory.slice(0, state.chordCount);
  }

  return theory.map((c) => {
    let chord = theoryToChord(state.root, c, octaveBase);
    if (state.borrowChords && rand() < 0.18 + state.wildness * 0.35) {
      const root = Math.max(24, Math.min(84, chord.root + pick(rand, [-1, 1, -2, 3])));
      const maj = rand() > 0.5;
      const seventh = state.includeSevenths || rand() > 0.55;
      const notes = chordIntervals(maj, seventh).map((n) => root + n);
      chord = { name: chordNameSimple(root, maj, seventh), notes, root };
    }
    if (rand() < state.wildness * 0.25) {
      const shift = pick(rand, [-12, 12]);
      chord = {
        ...chord,
        root: Math.max(24, Math.min(84, chord.root + shift)),
        notes: chord.notes.map((n) => n + shift),
      };
    }
    return chord;
  });
}

function rhythmMask(feel: RhythmFeel, steps: number, rand: () => number): boolean[] {
  return Array.from({ length: steps }, (_, i) => {
    if (feel === "straight") return true;
    if (feel === "dense") return rand() > 0.15;
    if (feel === "sparse") return i % 2 === 0 && rand() > 0.25;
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
  const pat =
    pattern === "mix" ? pick(rand, ["up", "down", "upDown", "alberti", "broken", "randomWalk"] as ArpPattern[]) : pattern;
  if (pat === "down") seq = down;
  else if (pat === "upDown") seq = [...up, ...down.slice(1, -1)];
  else if (pat === "alberti") seq = alberti;
  else if (pat === "broken") seq = broken;
  else if (pat === "randomWalk" || pat === "chaos") {
    return Array.from({ length: steps }, () => {
      let n = pick(rand, tones);
      if (pat === "chaos" || rand() < wildness) n += pick(rand, [0, 0, 12, -12]);
      return n;
    });
  }

  return Array.from({ length: steps }, (_, i) => {
    let n = seq[i % seq.length]!;
    if (rand() < wildness * 0.2) n += 12;
    return n;
  });
}

function drumFamily(family: GrooveFamily): GrooveFamily {
  if (family === "trance") return "techno";
  if (family === "metal") return "rock";
  if (family === "ska") return "rock";
  if (family === "blues") return "jazz";
  if (family === "bossa" || family === "cumbia") return "clave";
  if (family === "afrobeat" || family === "highlife") return "clave";
  if (family === "maqsum" || family === "bhangra" || family === "aksak7" || family === "taiko" || family === "powwow")
    return "triplet";
  if (family === "polka" || family === "country") return "march";
  return family;
}

function drumPattern(family: GrooveFamily, steps: number, sceneIdx: number): number[][] {
  const kick = 36;
  const snare = 38;
  const hat = 42;
  const open = 46;
  const crash = 49;
  const empty = (): number[][] => Array.from({ length: steps }, () => []);
  const grid = empty();
  const fam = drumFamily(family);

  const set = (i: number, notes: number[]) => {
    grid[i % steps] = notes;
  };

  if (fam === "fourOnFloor" || fam === "disco" || fam === "techno") {
    for (let i = 0; i < steps; i++) {
      const hits: number[] = [];
      if (i % 4 === 0) hits.push(kick);
      if (i % 2 === 1) hits.push(hat);
      if (i % 8 === 4) hits.push(snare);
      if (fam === "disco" && i % 8 === 0) hits.push(open);
      grid[i] = hits;
    }
  } else if (fam === "boomBap") {
    for (let i = 0; i < steps; i++) {
      const hits: number[] = [];
      if (i === 0 || i === 9) hits.push(kick);
      if (i === 4 || i === 12) hits.push(snare);
      if (i % 2 === 0) hits.push(hat);
      grid[i] = hits;
    }
  } else if (fam === "trap") {
    for (let i = 0; i < steps; i++) {
      const hits: number[] = [];
      if (i === 0 || i === 7 || i === 10) hits.push(kick);
      if (i === 4 || i === 12) hits.push(snare);
      if (i % 2 === 0) hits.push(hat);
      grid[i] = hits;
    }
  } else if (fam === "rock" || fam === "march") {
    for (let i = 0; i < steps; i++) {
      const hits: number[] = [];
      if (i % 8 === 0 || i % 8 === 3) hits.push(kick);
      if (i % 8 === 4) hits.push(snare);
      if (i % 2 === 0) hits.push(hat);
      if (sceneIdx === 0 && i === 0) hits.push(crash);
      grid[i] = hits;
    }
  } else if (fam === "oneDrop") {
    for (let i = 0; i < steps; i++) {
      const hits: number[] = [];
      if (i === 4 || i === 12) hits.push(kick, snare);
      if (i % 2 === 1) hits.push(hat);
      grid[i] = hits;
    }
  } else if (fam === "clave" || fam === "samba") {
    const clave = sceneIdx % 2 === 0 ? [0, 3, 6, 10, 12] : [2, 4, 7, 10, 13];
    for (let i = 0; i < steps; i++) {
      const hits: number[] = [];
      if (clave.includes(i % 16)) hits.push(kick);
      if (i % 2 === 0) hits.push(hat);
      if (i % 8 === 4) hits.push(snare);
      grid[i] = hits;
    }
  } else if (fam === "breakbeat") {
    for (let i = 0; i < steps; i++) {
      const hits: number[] = [];
      if ([0, 3, 6, 10].includes(i % 16)) hits.push(kick);
      if ([4, 11, 13].includes(i % 16)) hits.push(snare);
      if (i % 2 === 0) hits.push(hat);
      grid[i] = hits;
    }
  } else if (fam === "funk" || fam === "jazz") {
    for (let i = 0; i < steps; i++) {
      const hits: number[] = [];
      if (i === 0 || i === 10) hits.push(kick);
      if (i === 4 || i === 12) hits.push(snare);
      if (i % 2 === 1) hits.push(hat);
      if (fam === "jazz" && i % 8 === 7) hits.push(open);
      grid[i] = hits;
    }
  } else if (fam === "waltz" || fam === "triplet") {
    for (let i = 0; i < steps; i++) {
      const hits: number[] = [];
      if (i % 6 === 0) hits.push(kick);
      if (i % 6 === 3) hits.push(snare);
      if (i % 2 === 0) hits.push(hat);
      grid[i] = hits;
    }
  } else {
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
  for (let i = 0; i < count; i++) {
    const scene = project.scenes[i];
    if (scene && names[i]) scene.name = names[i]!;
  }
}

/** Desktop instrument_for → mobile InstrumentKind. */
export function roleInstrument(role: TrackRole, genre: Genre, styleLabel = ""): InstrumentKind {
  if (isOrchestral(genre)) {
    if (role === "drums") return "perc";
    if (role === "bass") return "strings";
    if (role === "harmony") return "strings";
    if (styleLabel.includes("Nocturne")) return "piano";
    if (styleLabel.includes("Pizzicato")) return "strings";
    return "piano";
  }
  switch (role) {
    case "drums":
      return "kit";
    case "bass":
      // Electric / finger bass for all genres (GM 33); synth-bass color comes from SF later.
      return "bass";
    case "harmony":
      switch (genre) {
        case "jazz":
        case "rnb":
        case "hiphop":
        case "funk":
          return "epiano";
        case "ambient":
        case "edm":
        case "synthwave":
        case "trap":
          return "pad";
        case "rock":
          return "organ";
        case "metal":
          return "guitar";
        case "reggae":
          return "organ";
        case "latin":
        case "bossa":
          return "clav";
        case "country":
          return "guitar";
        case "world":
          return "strings";
        case "blues":
          return "organ";
        default:
          return "piano";
      }
    case "melody":
    default:
      switch (genre) {
        case "edm":
        case "synthwave":
          return "lead";
        case "trap":
          return "bell";
        case "hiphop":
          return "bell";
        case "jazz":
          return "reed";
        case "blues":
          return "reed";
        case "rnb":
          return "epiano";
        case "rock":
        case "metal":
          return "guitar";
        case "reggae":
          return "brass";
        case "latin":
          return "brass";
        case "bossa":
          return "flute";
        case "afro":
          return "perc";
        case "ambient":
          return "strings";
        case "country":
          return "guitar";
        case "world":
          return "reed";
        case "funk":
          return "clav";
        case "pop":
          return "piano";
        default:
          return "piano";
      }
  }
}

function autoRole(track: Track, index: number): TrackRole {
  const n = track.name.toLowerCase();
  const inst = track.instrument;
  if (n.includes("drum") || n.includes("kit") || n.includes("timp") || inst === "kit" || inst === "hit" || inst === "perc")
    return "drums";
  if (n.includes("bass") || inst === "bass") return "bass";
  if (
    n.includes("pad") ||
    n.includes("string") ||
    n.includes("chord") ||
    inst === "strings" ||
    inst === "pad" ||
    inst === "brass"
  )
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
  const genre = styleGenre(style);
  const steps = state.stepsPerChord;
  const instrument = roleInstrument(role, genre, style.label);
  const mask = rhythmMask(state.rhythm, steps, rand);

  if (role === "drums") {
    const poly = drumPattern(style.family, steps, sceneIdx);
    return {
      name: `${style.label} Kit ${sceneIdx + 1}`,
      notes: [36],
      poly,
      lengthBeats: state.lengthBeats,
      instrument: isOrchestral(genre) ? "perc" : "kit",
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
      if (genre === "jazz" || genre === "bossa") {
        return i % 4 === 0 ? base : i % 4 === 2 ? base + 7 : base + (chord.notes[1]! - chord.root);
      }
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

  const arp = arpNotes(
    chord.notes.map((n) => n + 12),
    state.pattern,
    steps,
    rand,
    state.wildness,
  );
  const notes = arp.map((n, i) => (mask[i] ? n : 0));
  return {
    name: `${chord.name} Mel`,
    notes,
    poly: [],
    lengthBeats: state.lengthBeats,
    instrument,
  };
}

function writeTrackScenes(track: Track, scenes: ReturnType<typeof fillRoleClip>[]) {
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

function pickStyleAcrossRegions(seed: number): string {
  const rand = rng(seed);
  const regions = [...new Set(STYLES.map((s) => s.region))];
  const region = pick(rand, regions);
  const pool = STYLES.filter((s) => s.region === region);
  return pick(rand, pool).id;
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
  project.name = `${NOTE_NAMES[state.root]} ${SCALES.find((s) => s.id === state.scale)?.label ?? ""} · ${style.label}`;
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
    s.styleId = pickStyleAcrossRegions(s.seed);
    s.root = Math.floor(rng(s.seed ^ 3)() * 12);
    applyStyleDefaults(s);
    s.seed = freshSeed();
  }
  const style = styleById(s.styleId);
  const genre = styleGenre(style);
  project.tempoBpm = Math.round(style.bpm);

  const minor = isMinorScale(s.scale);
  const theoryRng = new Rng(s.seed ^ 0x5eed);
  const [verse, chorus, bridge] = pickSongProgressions(genre, minor, theoryRng);
  const octaveBase = 12 * s.octave;

  const sectionDefs: { name: string; bank: TheoryChord[]; count: number }[] = [
    { name: "Intro", bank: verse, count: 2 },
    { name: "Verse", bank: verse, count: 4 },
    { name: "Chorus", bank: chorus, count: 4 },
    { name: "Verse 2", bank: verse, count: 4 },
    { name: "Chorus 2", bank: chorus, count: 4 },
    { name: "Bridge", bank: bridge, count: 2 },
    { name: "Outro", bank: verse, count: 2 },
  ];

  const allChords: Chord[] = [];
  const names: string[] = [];
  sectionDefs.forEach((sec) => {
    const loop = [...sec.bank];
    while (loop.length < sec.count) loop.push(...sec.bank);
    loop.slice(0, sec.count).forEach((tc, i) => {
      allChords.push(theoryToChord(s.root, tc, octaveBase));
      names.push(`${sec.name}${sec.count > 1 ? ` ${i + 1}` : ""}`);
    });
  });

  ensureScenes(project, allChords.length, names);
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
