/** Mobile project model aligned with nsr-core demo session. */

export type ClipKind = "midi" | "empty";

export type InstrumentKind =
  | "bell"
  | "pad"
  | "lead"
  | "bass"
  | "kit"
  | "sine"
  | "saw";

export type Clip = {
  id: string;
  name: string;
  kind: ClipKind;
  lengthBeats: number;
  color: string;
  notes: number[];
  poly: number[][];
  instrument: InstrumentKind;
  playing: boolean;
};

export type Track = {
  id: string;
  name: string;
  volume: number;
  muted: boolean;
  solo: boolean;
  armed: boolean;
  instrument: InstrumentKind;
  clips: Clip[];
};

export type Scene = {
  id: string;
  name: string;
  color: string;
};

export type Project = {
  name: string;
  tempoBpm: number;
  masterVolume: number;
  scenes: Scene[];
  tracks: Track[];
};

let uid = 0;
function id(prefix: string): string {
  uid += 1;
  return `${prefix}-${uid}`;
}

function midiClip(
  name: string,
  instrument: InstrumentKind,
  notes: number[],
  color: string,
  lengthBeats = notes.length || 4,
  poly: number[][] = [],
): Clip {
  return {
    id: id("clip"),
    name,
    kind: notes.length || poly.length ? "midi" : "empty",
    lengthBeats,
    color,
    notes,
    poly,
    instrument,
    playing: false,
  };
}

export function createDemoProject(): Project {
  const scenes: Scene[] = [
    { id: id("scene"), name: "Am — Intro", color: "#b967ff" },
    { id: id("scene"), name: "F — Drive", color: "#9a4de8" },
    { id: id("scene"), name: "C — Chorus", color: "#ff8ad8" },
    { id: id("scene"), name: "G — Breakdown", color: "#2de2e6" },
  ];

  const piano: Track = {
    id: id("track"),
    name: "Piano",
    volume: 0.85,
    muted: false,
    solo: false,
    armed: true,
    instrument: "bell",
    clips: [
      midiClip("Am Arp", "bell", [45, 48, 52, 57, 52, 48, 45, 52], "#b967ff", 8),
      midiClip("F Arp", "bell", [41, 45, 48, 53, 48, 45, 41, 48], "#d47aff", 8),
      midiClip("C Arp", "bell", [48, 52, 55, 60, 55, 52, 48, 55], "#ff8ad8", 8),
      midiClip("G Arp", "bell", [43, 47, 50, 55, 50, 47, 43, 50], "#9a4de8", 8),
    ],
  };

  const pads: Track = {
    id: id("track"),
    name: "Pads",
    volume: 0.55,
    muted: false,
    solo: false,
    armed: false,
    instrument: "pad",
    clips: [
      midiClip("Pad Am", "pad", [45], "#b967ff", 8, [[45, 52, 57], [45, 52, 57], [45, 52, 57], [45, 52, 57]]),
      midiClip("Pad F", "pad", [41], "#9a4de8", 8, [[41, 48, 53], [41, 48, 53], [41, 48, 53], [41, 48, 53]]),
      midiClip("Pad C", "pad", [48], "#c97aff", 8, [[48, 55, 60], [48, 55, 60], [48, 55, 60], [48, 55, 60]]),
      midiClip("Pad G", "pad", [43], "#8855d0", 8, [[43, 50, 55], [43, 50, 55], [43, 50, 55], [43, 50, 55]]),
    ],
  };

  const lead: Track = {
    id: id("track"),
    name: "Lead",
    volume: 0.7,
    muted: false,
    solo: false,
    armed: false,
    instrument: "lead",
    clips: [
      midiClip("Lead Am", "lead", [69, 72, 76, 72], "#ff6bc9", 4),
      midiClip("Lead F", "lead", [72, 73, 77, 72], "#ff7ad0", 4),
      midiClip("Lead C", "lead", [72, 76, 79, 84], "#ff8ad8", 4),
      midiClip("Lead G", "lead", [71, 74, 79, 74], "#ff55b0", 4),
    ],
  };

  const bass: Track = {
    id: id("track"),
    name: "Bass",
    volume: 0.9,
    muted: false,
    solo: false,
    armed: false,
    instrument: "bass",
    clips: [
      midiClip("Bass A", "bass", [33, 33, 40, 33], "#67b9ff", 4),
      midiClip("Bass F", "bass", [29, 29, 36, 29], "#4d9ae8", 4),
      midiClip("Bass C", "bass", [36, 36, 43, 36], "#55aaff", 4),
      midiClip("Bass G", "bass", [31, 31, 38, 31], "#3d88d0", 4),
    ],
  };

  const drums: Track = {
    id: id("track"),
    name: "Drums",
    volume: 0.8,
    muted: false,
    solo: false,
    armed: false,
    instrument: "kit",
    clips: [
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
    ],
  };

  return {
    name: "Neon Signal Demo",
    tempoBpm: 120,
    masterVolume: 0.75,
    scenes,
    tracks: [piano, pads, lead, bass, drums],
  };
}

export function emptyClip(instrument: InstrumentKind): Clip {
  return midiClip("Empty", instrument, [], "#444466", 8);
}

export function addTrack(project: Project, name: string, instrument: InstrumentKind): void {
  const clips = project.scenes.map(() => emptyClip(instrument));
  project.tracks.push({
    id: id("track"),
    name,
    volume: 0.8,
    muted: false,
    solo: false,
    armed: false,
    instrument,
    clips,
  });
}

export function addScene(project: Project, name: string): void {
  project.scenes.push({ id: id("scene"), name, color: "#b967ff" });
  for (const track of project.tracks) {
    track.clips.push(emptyClip(track.instrument));
  }
}

export const INSTRUMENTS: { id: InstrumentKind; label: string }[] = [
  { id: "bell", label: "Glow Bell" },
  { id: "pad", label: "String Pad" },
  { id: "lead", label: "Signal Lead" },
  { id: "bass", label: "Sunset Bass" },
  { id: "kit", label: "Drum Kit" },
  { id: "sine", label: "Sine" },
  { id: "saw", label: "Saw" },
];
