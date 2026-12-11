/** Generate helpers — classic presets + random-in-key (desktop Generate parity). */

import type { Clip, InstrumentKind, Project, Track } from "./project";
import { midiClip } from "./project";

export type ScaleKind = "major" | "naturalMinor" | "dorian" | "mixolydian";
export type TrackRole = "arp" | "pad" | "lead" | "bass" | "drums";

const PRESETS: Record<string, { name: string; roots: number[] }> = {
  amfcg: { name: "Am → F → C → G", roots: [45, 41, 48, 43] },
  dmbffc: { name: "Dm → Bb → F → C", roots: [41, 46, 41, 48] },
  emcgd: { name: "Em → C → G → D", roots: [40, 48, 43, 38] },
  neon: { name: "Neon Drive", roots: [45, 48, 41, 43] },
  pop: { name: "I–V–vi–IV", roots: [48, 43, 45, 41] },
};

const SCALE_INTERVALS: Record<ScaleKind, number[]> = {
  major: [0, 2, 4, 5, 7, 9, 11],
  naturalMinor: [0, 2, 3, 5, 7, 8, 10],
  dorian: [0, 2, 3, 5, 7, 9, 10],
  mixolydian: [0, 2, 4, 5, 7, 9, 10],
};

const COLORS = ["#b967ff", "#9a4de8", "#ff8ad8", "#2de2e6", "#ffaa55", "#67b9ff"];

function triad(root: number, minor: boolean): number[] {
  return [root, root + (minor ? 3 : 4), root + 7];
}

function arpUp(notes: number[], steps: number): number[] {
  const out: number[] = [];
  for (let i = 0; i < steps; i++) out.push(notes[i % notes.length]!);
  return out;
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
}

function fillTrackScenes(
  track: Track,
  scenes: { name: string; notes: number[]; poly?: number[][] }[],
  instrument: InstrumentKind,
  lengthBeats: number,
) {
  scenes.forEach((s, i) => {
    if (!track.clips[i]) {
      track.clips[i] = midiClip(s.name, instrument, s.notes, COLORS[i % COLORS.length]!, lengthBeats, s.poly ?? []);
    } else {
      const c = track.clips[i]!;
      c.name = s.name;
      c.notes = s.notes;
      c.poly = s.poly ?? [];
      c.instrument = instrument;
      c.lengthBeats = lengthBeats;
      c.kind = s.notes.length || (s.poly?.length ?? 0) ? "midi" : "empty";
      c.color = COLORS[i % COLORS.length]!;
      c.playing = false;
    }
  });
  track.instrument = instrument;
}

export function applyPreset(project: Project, presetId: string) {
  const preset = PRESETS[presetId] ?? PRESETS.amfcg!;
  const roots = preset.roots;
  ensureScenes(
    project,
    roots.length,
    roots.map((_, i) => preset.name.split("→")[i]?.trim() ?? `Scene ${i + 1}`),
  );

  const piano = project.tracks[0];
  const pads = project.tracks[1];
  const lead = project.tracks[2];
  const bass = project.tracks[3];
  const drums = project.tracks[4];

  if (piano) {
    fillTrackScenes(
      piano,
      roots.map((r, i) => ({
        name: `Arp ${i + 1}`,
        notes: arpUp([r, r + 3, r + 7, r + 12], 8),
      })),
      "bell",
      8,
    );
  }
  if (pads) {
    fillTrackScenes(
      pads,
      roots.map((r, i) => {
        const chord = triad(r, true);
        return {
          name: `Pad ${i + 1}`,
          notes: [chord[0]!],
          poly: [chord, chord, chord, chord],
        };
      }),
      "pad",
      8,
    );
  }
  if (lead) {
    fillTrackScenes(
      lead,
      roots.map((r, i) => ({
        name: `Lead ${i + 1}`,
        notes: [r + 24, r + 27, r + 31, r + 27],
      })),
      "lead",
      4,
    );
  }
  if (bass) {
    fillTrackScenes(
      bass,
      roots.map((r, i) => ({
        name: `Bass ${i + 1}`,
        notes: [r - 12, r - 12, r - 5, r - 12],
      })),
      "bass",
      4,
    );
  }
  if (drums) {
    fillTrackScenes(
      drums,
      roots.map((_, i) => ({
        name: i % 2 === 0 ? "Kick Soft" : "Full Kit",
        notes: [36],
        poly:
          i % 2 === 0
            ? [[36, 42], [42], [36, 42], [42]]
            : [[36, 42, 49], [42], [38, 42], [42], [36, 42], [42, 45], [38, 46], [42]],
      })),
      "kit",
      8,
    );
  }
  project.name = preset.name;
}

export function applyRandomInKey(
  project: Project,
  keyRoot: number,
  scale: ScaleKind,
  bars = 4,
) {
  const intervals = SCALE_INTERVALS[scale];
  const degrees = [0, 3, 4, 5]; // I–IV–V–vi-ish relative picks
  const roots = Array.from({ length: bars }, (_, i) => {
    const deg = degrees[i % degrees.length]!;
    return keyRoot + (intervals[deg % 7] ?? 0) + (deg >= 7 ? 12 : 0);
  });
  const minorish = scale !== "major" && scale !== "mixolydian";
  ensureScenes(
    project,
    bars,
    roots.map((r, i) => `Rnd ${i + 1} (${r})`),
  );

  project.tracks.forEach((track, ti) => {
    const role: TrackRole =
      ti === 0 ? "arp" : ti === 1 ? "pad" : ti === 2 ? "lead" : ti === 3 ? "bass" : "drums";
    const scenes = roots.map((r, i) => {
      if (role === "drums") {
        return {
          name: `Kit ${i + 1}`,
          notes: [36],
          poly: [[36, 42], [42], [38, 42], [42]],
        };
      }
      if (role === "pad") {
        const chord = triad(r, minorish);
        return { name: `Pad ${i + 1}`, notes: [chord[0]!], poly: [chord, chord, chord, chord] };
      }
      if (role === "bass") {
        return { name: `Bass ${i + 1}`, notes: [r - 12, r - 12, r - 5, r - 12] };
      }
      if (role === "lead") {
        return { name: `Lead ${i + 1}`, notes: [r + 24, r + 27, r + 31, r + 24] };
      }
      return { name: `Arp ${i + 1}`, notes: arpUp([r, r + 3, r + 7, r + 12], 8) };
    });
    const inst: InstrumentKind =
      role === "drums" ? "kit" : role === "bass" ? "bass" : role === "pad" ? "pad" : role === "lead" ? "lead" : "bell";
    fillTrackScenes(track, scenes, inst, role === "arp" || role === "pad" ? 8 : 4);
  });
  project.name = `Random ${scale}`;
}

export const GENERATE_PRESETS = Object.entries(PRESETS).map(([id, p]) => ({
  id,
  label: p.name,
}));
