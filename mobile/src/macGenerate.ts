/**
 * Exact Mac Generate via shared Rust (`nsr-generate`) compiled to WASM.
 * Converts nsr-core Project JSON → mobile Project.
 */

import type { Clip, InstrumentKind, Project, Scene, Track } from "./project";
import { INSTRUMENTS } from "./project";
import init, { generate_song as wasmGenerateSong } from "./wasm/nsr-generate/nsr_generate.js";

let ready: Promise<void> | null = null;

export async function ensureMacGenerate(): Promise<void> {
  if (!ready) {
    ready = init().then(() => undefined);
  }
  await ready;
}

type CoreClip = {
  name: string;
  kind: string;
  length_beats: number;
  instrument?: { 0?: string } | string | null;
  color: [number, number, number];
  notes: number[];
  poly?: number[][];
  velocities?: number[];
  holds?: number[];
  swing?: number;
  swing_unit?: number;
  is_playing?: boolean;
};

type CoreTrack = {
  name: string;
  kind: string;
  clips: CoreClip[];
  instrument?: { 0?: string } | string | null;
  volume: number;
  muted: boolean;
  solo: boolean;
  armed: boolean;
  controls?: { pan?: number };
  octave?: number;
};

type CoreInstrument = {
  id: { 0?: string } | string;
  name: string;
  kind: string;
  drum_program?: number;
  sf_program?: number;
};

type CoreProject = {
  name: string;
  tempo_bpm: number;
  master_volume?: number;
  arrangement_play?: boolean;
  scenes: { name: string; index: number }[];
  tracks: CoreTrack[];
  instruments: CoreInstrument[];
  arrangement: {
    regions: { track: number; scene: number; start_beats: number; length_beats: number }[];
  };
};

type WasmSongResult = {
  ok: boolean;
  error?: string;
  message?: string;
  seed?: number;
  style_label?: string;
  root?: number;
  scale?: string;
  project?: CoreProject;
};

function uuidOf(id: { 0?: string } | string | null | undefined): string | null {
  if (!id) return null;
  if (typeof id === "string") return id;
  return id[0] ?? null;
}

function rgbHex(c: [number, number, number] | undefined): string {
  if (!c) return "#b967ff";
  return `#${c.map((n) => n.toString(16).padStart(2, "0")).join("")}`;
}

/** Map desktop kit preset name → mobile kit id. */
function kitIdFromName(name: string): InstrumentKind {
  const n = name.toLowerCase();
  const table: [string, InstrumentKind][] = [
    ["boom-bap", "kit-boom-bap"],
    ["trap", "kit-trap"],
    ["808", "kit-808"],
    ["analog 808", "kit-808"],
    ["house", "kit-house"],
    ["techno", "kit-techno"],
    ["electronic", "kit-techno"],
    ["rock", "kit-rock"],
    ["metal", "kit-metal"],
    ["power", "kit-rock"],
    ["jazz", "kit-jazz"],
    ["brush", "kit-brush"],
    ["lo-fi", "kit-lofi"],
    ["lofi", "kit-lofi"],
    ["orchestra", "kit-orch"],
    ["concert", "kit-orch"],
    ["cinema", "kit-orch"],
    ["latin", "kit-latin"],
    ["reggae", "kit-reggae"],
    ["dnb", "kit-dnb"],
    ["phonk", "kit-phonk"],
    ["world", "kit-world"],
    ["room", "kit-latin"],
  ];
  for (const [needle, id] of table) {
    if (n.includes(needle)) return id;
  }
  return "kit";
}

function melodicIdFromPreset(inst: CoreInstrument): InstrumentKind {
  const kind = inst.kind;
  const prog = inst.sf_program ?? 0;

  // Timpani is GM program 47. Older projects stored it as tuned percussion or strings.
  if (inst.name.toLowerCase().includes("timp") || ((prog & 127) === 47 && kind !== "DrumKit")) {
    return "gm-047-timpani";
  }

  if (kind === "DrumKit") {
    // Prefer exact mobile kit id by desktop preset name / drum program.
    const byLabel = INSTRUMENTS.find(
      (i) =>
        (i.id === "kit" || i.id.startsWith("kit-")) &&
        i.label.toLowerCase() === inst.name.toLowerCase(),
    );
    if (byLabel) return byLabel.id;
    const byProg = INSTRUMENTS.find(
      (i) =>
        (i.id === "kit" || i.id.startsWith("kit-")) &&
        i.program === ((inst.drum_program ?? 0) & 127),
    );
    if (byProg) return byProg.id;
    return kitIdFromName(inst.name);
  }

  // Desktop MelodicSf / named factory presets → exact GM program (never sine/saw
  // oscillators — those were the "retro video game" path).
  if (kind === "MelodicSf" || kind === "ElectricBass") {
    const byLabel = INSTRUMENTS.find(
      (i) => i.label.toLowerCase() === inst.name.toLowerCase(),
    );
    if (byLabel) return byLabel.id;
    const gm = INSTRUMENTS.find(
      (i) => i.id.startsWith("gm-") && i.program === (prog & 127),
    );
    if (gm) return gm.id;
    if (kind === "ElectricBass") return "bass";
  }

  const byKind: Record<string, InstrumentKind> = {
    GrandPiano: "piano",
    ElectricPiano: "epiano",
    Organ: "organ",
    Clav: "clav",
    Brass: "brass",
    Strings: "strings",
    WindFlute: "flute",
    WindReed: "reed",
    PercussionTuned: "perc",
    ElectricBass: "bass",
    // Only true procedural synths on desktop — still play via FluidR3 GM leads.
    SineSynth: "gm-080-square-lead",
    SawSynth: "gm-081-saw-lead",
    SamplerStub: "hit",
  };
  if (byKind[kind]) return byKind[kind]!;

  const byLabel = INSTRUMENTS.find(
    (i) => i.label.toLowerCase() === inst.name.toLowerCase(),
  );
  if (byLabel) return byLabel.id;

  const gm = INSTRUMENTS.find(
    (i) => i.id.startsWith("gm-") && i.program === (prog & 127),
  );
  if (gm) return gm.id;

  return "piano";
}

function resolveInstrument(
  instruments: CoreInstrument[],
  id: { 0?: string } | string | null | undefined,
  trackName: string,
): InstrumentKind {
  const uid = uuidOf(id);
  const preset = uid
    ? instruments.find((i) => uuidOf(i.id) === uid)
    : undefined;
  if (preset) return melodicIdFromPreset(preset);
  const lower = trackName.toLowerCase();
  if (lower.includes("timp")) return "gm-047-timpani";
  if (lower.includes("drum") || lower.includes("kit")) return "kit";
  if (lower.includes("bass")) return "bass";
  if (lower.includes("pad") || lower.includes("string")) return "strings";
  return "piano";
}

function convertClip(c: CoreClip, instrument: InstrumentKind): Clip {
  const empty = c.kind === "Empty" || (!c.notes?.length && !(c.poly?.length));
  return {
    id: `clip-${Math.random().toString(36).slice(2, 9)}`,
    name: c.name,
    kind: empty ? "empty" : "midi",
    lengthBeats: c.length_beats || 4,
    color: rgbHex(c.color),
    notes: c.notes ?? [],
    poly: c.poly ?? [],
    velocities: c.velocities ?? [],
    holds: c.holds ?? [],
    instrument,
    playing: !!c.is_playing,
    swing: c.swing ?? 0,
    swingUnit: c.swing_unit ?? 1,
    followAction: "none",
  };
}

/** Collapse per-track desktop regions into mobile scene-timeline regions. */
function convertArrangement(
  regions: CoreProject["arrangement"]["regions"],
): Project["arrangement"] {
  const seen = new Map<string, { sceneIndex: number; startBar: number; lengthBars: number }>();
  for (const r of regions) {
    const startBar = Math.round(r.start_beats / 4);
    const lengthBars = Math.max(1, Math.round(r.length_beats / 4));
    const key = `${r.scene}:${startBar}:${lengthBars}`;
    if (!seen.has(key)) {
      seen.set(key, { sceneIndex: r.scene, startBar, lengthBars });
    }
  }
  return [...seen.values()]
    .sort((a, b) => a.startBar - b.startBar || a.sceneIndex - b.sceneIndex)
    .map((r, i) => ({
      id: `arr-${i}`,
      sceneIndex: r.sceneIndex,
      startBar: r.startBar,
      lengthBars: r.lengthBars,
    }));
}

export function coreProjectToMobile(core: CoreProject): Project {
  const instruments = core.instruments ?? [];
  const scenes: Scene[] = (core.scenes ?? []).map((s, i) => ({
    id: `scene-${i}`,
    name: s.name,
    color: "#b967ff",
  }));

  const tracks: Track[] = (core.tracks ?? [])
    .filter((t) => t.kind === "Midi" || t.kind === "midi")
    .map((t, ti) => {
      const instrument = resolveInstrument(instruments, t.instrument, t.name);
      return {
        id: `track-${ti}`,
        name: t.name,
        volume: t.volume ?? 0.85,
        pan: t.controls?.pan ?? 0,
        muted: !!t.muted,
        solo: !!t.solo,
        armed: !!t.armed,
        instrument,
        fxGain: 1,
        fxDelay: 0,
        fxReverb: 0,
        octave: t.octave ?? 0,
        clips: (t.clips ?? []).map((c) => {
          const clipInst = resolveInstrument(
            instruments,
            c.instrument ?? t.instrument,
            t.name,
          );
          return convertClip(c, clipInst);
        }),
      };
    });

  return {
    name: core.name || "Random Song",
    tempoBpm: Math.round(core.tempo_bpm || 120),
    masterVolume: core.master_volume ?? 1,
    launchQuantize: "bar",
    arrangementPlay: !!core.arrangement_play,
    scenes,
    tracks,
    arrangement: convertArrangement(core.arrangement?.regions ?? []),
  };
}

export type MacSongParams = {
  seed: number;
  styleLabel: string;
  root: number;
  scale: string;
  surprise: boolean;
};

export type MacSongOk = {
  message: string;
  project: Project;
  seed: number;
  styleLabel: string;
  root: number;
  scale: string;
};

/** Run Mac Random Song and return a mobile project. */
export async function generateSongFromMac(params: MacSongParams): Promise<MacSongOk> {
  await ensureMacGenerate();
  const scale = params.scale;
  const raw = wasmGenerateSong(
    params.seed >>> 0,
    params.styleLabel,
    params.root % 12,
    scale,
    params.surprise,
  );
  const result = JSON.parse(raw) as WasmSongResult;
  if (!result.ok || !result.project) {
    throw new Error(result.error || "Mac generate failed");
  }
  return {
    message: result.message ?? "Random song",
    project: coreProjectToMobile(result.project),
    seed: result.seed ?? params.seed,
    styleLabel: result.style_label ?? params.styleLabel,
    root: result.root ?? params.root,
    scale: result.scale ?? params.scale,
  };
}
