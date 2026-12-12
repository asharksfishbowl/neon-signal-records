/** Mobile project model aligned with nsr-core demo session. */

export type ClipKind = "midi" | "empty";

/** Desktop InstrumentKind parity + demo aliases (bell/pad/lead) + guitar. */
export type InstrumentKind =
  | "bell"
  | "pad"
  | "lead"
  | "bass"
  | "kit"
  | "hit"
  | "sine"
  | "saw"
  | "piano"
  | "epiano"
  | "organ"
  | "clav"
  | "guitar"
  | "brass"
  | "strings"
  | "flute"
  | "reed"
  | "perc"
  | "gm";

export type FollowAction = "none" | "next" | "prev" | "stop";

export type Clip = {
  id: string;
  name: string;
  kind: ClipKind;
  lengthBeats: number;
  color: string;
  notes: number[];
  poly: number[][];
  /** Per-step velocity 1–127 (onset steps); 0 = rest. */
  velocities: number[];
  /** Gate length in 16th steps for each onset. */
  holds: number[];
  instrument: InstrumentKind;
  playing: boolean;
  /** MPC-style swing percent (50 = straight). */
  swing: number;
  /** 1 = swing 16ths, 2 = swing 8ths (desktop swing_unit). */
  swingUnit: number;
  followAction: FollowAction;
};

export type Track = {
  id: string;
  name: string;
  volume: number;
  pan: number;
  muted: boolean;
  solo: boolean;
  armed: boolean;
  instrument: InstrumentKind;
  fxGain: number;
  fxDelay: number;
  fxReverb: number;
  clips: Clip[];
};

export type Scene = {
  id: string;
  name: string;
  color: string;
};

export type ArrangementRegion = {
  id: string;
  sceneIndex: number;
  startBar: number;
  lengthBars: number;
};

export type Project = {
  name: string;
  tempoBpm: number;
  masterVolume: number;
  launchQuantize: "none" | "beat" | "bar";
  /** When true, transport follows the Arrangement timeline (desktop Arr Play). */
  arrangementPlay: boolean;
  scenes: Scene[];
  tracks: Track[];
  arrangement: ArrangementRegion[];
};

/** Total arrangement length in bars. */
export function arrangementLengthBars(project: Project): number {
  return Math.max(
    1,
    ...project.arrangement.map((r) => r.startBar + r.lengthBars),
    1,
  );
}

/** Scene region under a bar position (loops within arrangement length). */
export function regionAtBar(project: Project, bar: number): ArrangementRegion | null {
  const len = arrangementLengthBars(project);
  const b = ((bar % len) + len) % len;
  return (
    project.arrangement.find((r) => b >= r.startBar && b < r.startBar + r.lengthBars) ?? null
  );
}

let uid = 0;
function id(prefix: string): string {
  uid += 1;
  return `${prefix}-${uid}`;
}

export function midiClip(
  name: string,
  instrument: InstrumentKind,
  notes: number[],
  color: string,
  lengthBeats = notes.length || 4,
  poly: number[][] = [],
  velocities: number[] = [],
  holds: number[] = [],
  swing = 0,
  swingUnit = 1,
): Clip {
  return {
    id: id("clip"),
    name,
    kind: notes.length || poly.length ? "midi" : "empty",
    lengthBeats,
    color,
    notes,
    poly,
    velocities,
    holds,
    instrument,
    playing: false,
    swing,
    swingUnit,
    followAction: "none",
  };
}

function mkTrack(
  name: string,
  instrument: InstrumentKind,
  armed: boolean,
  volume: number,
  clips: Clip[],
): Track {
  return {
    id: id("track"),
    name,
    volume,
    pan: 0,
    muted: false,
    solo: false,
    armed,
    instrument,
    fxGain: 1,
    fxDelay: 0,
    fxReverb: 0,
    clips,
  };
}

export function createEmptyProject(): Project {
  const instrument: InstrumentKind = "piano";
  return {
    name: "Untitled",
    tempoBpm: 120,
    masterVolume: 0.85,
    launchQuantize: "bar",
    arrangementPlay: false,
    scenes: [{ id: id("scene"), name: "Scene 1", color: "#b967ff" }],
    tracks: [mkTrack("Track 1", instrument, true, 0.85, [emptyClip(instrument)])],
    arrangement: [{ id: id("arr"), sceneIndex: 0, startBar: 0, lengthBars: 2 }],
  };
}

const STORAGE_KEY = "nsr-mobile-project-v1";

export function saveProjectLocal(project: Project): void {
  try {
    localStorage.setItem(STORAGE_KEY, exportProjectJson(project));
  } catch {
    /* quota / private mode */
  }
}

export function loadProjectLocal(): Project | null {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return null;
    return importProjectJson(raw);
  } catch {
    return null;
  }
}

export function createDemoProject(): Project {
  const scenes: Scene[] = [
    { id: id("scene"), name: "Am — Intro", color: "#b967ff" },
    { id: id("scene"), name: "F — Drive", color: "#9a4de8" },
    { id: id("scene"), name: "C — Chorus", color: "#ff8ad8" },
    { id: id("scene"), name: "G — Breakdown", color: "#2de2e6" },
  ];

  const piano = mkTrack("Piano", "piano", true, 0.85, [
    midiClip("Am Arp", "piano", [45, 48, 52, 57, 52, 48, 45, 52], "#b967ff", 8),
    midiClip("F Arp", "piano", [41, 45, 48, 53, 48, 45, 41, 48], "#d47aff", 8),
    midiClip("C Arp", "piano", [48, 52, 55, 60, 55, 52, 48, 55], "#ff8ad8", 8),
    midiClip("G Arp", "piano", [43, 47, 50, 55, 50, 47, 43, 50], "#9a4de8", 8),
  ]);

  const pads = mkTrack("Pads", "strings", false, 0.55, [
    midiClip("Pad Am", "strings", [45], "#b967ff", 8, [[45, 52, 57], [45, 52, 57], [45, 52, 57], [45, 52, 57]]),
    midiClip("Pad F", "strings", [41], "#9a4de8", 8, [[41, 48, 53], [41, 48, 53], [41, 48, 53], [41, 48, 53]]),
    midiClip("Pad C", "strings", [48], "#c97aff", 8, [[48, 55, 60], [48, 55, 60], [48, 55, 60], [48, 55, 60]]),
    midiClip("Pad G", "strings", [43], "#8855d0", 8, [[43, 50, 55], [43, 50, 55], [43, 50, 55], [43, 50, 55]]),
  ]);

  const lead = mkTrack("Melody", "reed", false, 0.7, [
    midiClip("Mel Am", "reed", [69, 72, 76, 72], "#ff6bc9", 4),
    midiClip("Mel F", "reed", [72, 73, 77, 72], "#ff7ad0", 4),
    midiClip("Mel C", "reed", [72, 76, 79, 84], "#ff8ad8", 4),
    midiClip("Mel G", "reed", [71, 74, 79, 74], "#ff55b0", 4),
  ]);

  const bass = mkTrack("Bass", "bass", false, 0.9, [
    midiClip("Bass A", "bass", [33, 33, 40, 33], "#67b9ff", 4),
    midiClip("Bass F", "bass", [29, 29, 36, 29], "#4d9ae8", 4),
    midiClip("Bass C", "bass", [36, 36, 43, 36], "#55aaff", 4),
    midiClip("Bass G", "bass", [31, 31, 38, 31], "#3d88d0", 4),
  ]);

  const drums = mkTrack("Drums", "kit", false, 0.8, [
    midiClip("Kick Soft", "kit", [36], "#ffb967", 4, [[36, 42], [42], [36, 42], [42]]),
    midiClip(
      "Kick Pulse",
      "kit",
      [36],
      "#ffaa55",
      8,
      [[36, 42], [42], [36, 38, 42], [42], [36, 42], [42], [36, 38, 46], [42]],
    ),
    midiClip(
      "Full Kit",
      "kit",
      [36],
      "#e89a4d",
      8,
      [[36, 42, 49], [42], [38, 42], [42], [36, 42], [42, 45], [38, 46], [42]],
    ),
    midiClip("Half-time", "kit", [36], "#d08840", 4, [[36, 42], [], [38, 42], [46]]),
  ]);

  return {
    name: "Neon Signal Demo",
    tempoBpm: 120,
    masterVolume: 0.75,
    launchQuantize: "bar",
    arrangementPlay: false,
    scenes,
    tracks: [piano, pads, lead, bass, drums],
    arrangement: scenes.map((s, i) => ({
      id: id("arr"),
      sceneIndex: i,
      startBar: i * 2,
      lengthBars: 2,
    })),
  };
}

export function emptyClip(instrument: InstrumentKind): Clip {
  return midiClip("Empty", instrument, [], "#444466", 8);
}

export function addTrack(project: Project, name: string, instrument: InstrumentKind): void {
  const clips = project.scenes.map(() => emptyClip(instrument));
  project.tracks.push(mkTrack(name, instrument, false, 0.8, clips));
}

export function addScene(project: Project, name: string): void {
  const sceneIndex = project.scenes.length;
  project.scenes.push({ id: id("scene"), name, color: "#b967ff" });
  for (const track of project.tracks) {
    track.clips.push(emptyClip(track.instrument));
  }
  const last = project.arrangement[project.arrangement.length - 1];
  const startBar = last ? last.startBar + last.lengthBars : 0;
  project.arrangement.push({
    id: id("arr"),
    sceneIndex,
    startBar,
    lengthBars: 2,
  });
}

export function exportProjectJson(project: Project): string {
  return JSON.stringify(project, null, 2);
}

export function importProjectJson(raw: string): Project {
  const data = JSON.parse(raw) as Project;
  if (!data.tracks || !data.scenes) throw new Error("Invalid project JSON");
  data.launchQuantize ??= "bar";
  data.arrangementPlay ??= false;
  data.arrangement ??= data.scenes.map((_, i) => ({
    id: `arr-${i}`,
    sceneIndex: i,
    startBar: i * 2,
    lengthBars: 2,
  }));
  for (const t of data.tracks) {
    t.pan ??= 0;
    t.fxGain ??= 1;
    t.fxDelay ??= 0;
    t.fxReverb ??= 0;
    for (const c of t.clips) {
      c.swing ??= 0;
      c.swingUnit ??= 1;
      c.velocities ??= [];
      c.holds ??= [];
      c.followAction ??= "none";
    }
  }
  return data;
}

export const INSTRUMENTS: { id: InstrumentKind; label: string; group: string }[] = [
  { id: "piano", label: "Grand Piano", group: "Keys" },
  { id: "epiano", label: "Electric Piano", group: "Keys" },
  { id: "organ", label: "Organ", group: "Keys" },
  { id: "clav", label: "Clav / Nylon", group: "Keys" },
  { id: "guitar", label: "Guitar", group: "Keys" },
  { id: "bell", label: "Bell / Vibes", group: "Keys" },
  { id: "sine", label: "Sine", group: "Synths" },
  { id: "saw", label: "Saw", group: "Synths" },
  { id: "lead", label: "Signal Lead", group: "Synths" },
  { id: "gm", label: "GM Melodic", group: "Synths" },
  { id: "bass", label: "Electric Bass", group: "Bass" },
  { id: "strings", label: "Strings", group: "Ensemble" },
  { id: "pad", label: "Warm Pad", group: "Ensemble" },
  { id: "brass", label: "Brass", group: "Ensemble" },
  { id: "flute", label: "Flute", group: "Wind" },
  { id: "reed", label: "Sax / Reed", group: "Wind" },
  { id: "kit", label: "Drum Kit", group: "Percussion" },
  { id: "hit", label: "Drum Hit", group: "Percussion" },
  { id: "perc", label: "Marimba / Perc", group: "Percussion" },
];

export function instrumentOptionsHtml(selected: InstrumentKind): string {
  const groups = [...new Set(INSTRUMENTS.map((i) => i.group))];
  return groups
    .map((g) => {
      const opts = INSTRUMENTS.filter((i) => i.group === g)
        .map(
          (i) =>
            `<option value="${i.id}" ${selected === i.id ? "selected" : ""}>${i.label}</option>`,
        )
        .join("");
      return `<optgroup label="${g}">${opts}</optgroup>`;
    })
    .join("");
}
