/** Build a Type-1 Standard MIDI File from the mobile project model. */

import type { Project, Track } from "./project";

const TPQN = 480;

type MidiEv = { tick: number; status: number; note: number; vel: number };

function writeVlq(buf: number[], value: number) {
  const stack: number[] = [];
  stack.push(value & 0x7f);
  value >>= 7;
  while (value > 0) {
    stack.push((value & 0x7f) | 0x80);
    value >>= 7;
  }
  for (let i = stack.length - 1; i >= 0; i--) buf.push(stack[i]!);
}

function writeMetaText(buf: number[], delta: number, meta: number, text: string) {
  writeVlq(buf, delta);
  buf.push(0xff, meta);
  const bytes = new TextEncoder().encode(text);
  writeVlq(buf, bytes.length);
  for (const b of bytes) buf.push(b);
}

function writeEnd(buf: number[], delta: number) {
  writeVlq(buf, delta);
  buf.push(0xff, 0x2f, 0x00);
}

function appendClip(
  events: MidiEv[],
  clip: Track["clips"][number],
  startBeats: number,
  lengthBeats: number,
) {
  const steps = Math.max(1, clip.notes.length);
  const stepBeats = Math.max(0.25, lengthBeats) / steps;
  const startTick = Math.round(startBeats * TPQN);
  for (let si = 0; si < clip.notes.length; si++) {
    const hits: number[] = [];
    const n = clip.notes[si] ?? 0;
    if (n) hits.push(n);
    for (const extra of clip.poly[si] ?? []) if (extra) hits.push(extra);
    if (!hits.length) continue;
    const vel = Math.max(1, Math.min(127, clip.velocities[si] || 100));
    const hold = Math.max(1, clip.holds[si] || 1);
    const on = startTick + Math.round(si * stepBeats * TPQN);
    const off = on + Math.max(Math.round(hold * stepBeats * TPQN), TPQN / 16);
    for (const note of hits) {
      events.push({ tick: on, status: 0x90, note, vel });
      events.push({ tick: off, status: 0x80, note, vel: 0 });
    }
  }
}

function programForInstrument(inst: string): number | null {
  if (inst === "kit" || inst === "perc" || inst === "hit") return null;
  const m = /^gm-(\d+)/.exec(inst);
  if (m) return Math.max(0, Math.min(127, Number(m[1])));
  if (inst.includes("bass")) return 33;
  if (inst.includes("piano") || inst === "epiano") return 0;
  if (inst.includes("pad") || inst.includes("strings")) return 48;
  if (inst.includes("guitar")) return 27;
  if (inst.includes("lead") || inst.includes("saw")) return 81;
  return 0;
}

function channelFor(track: Track, index: number): number {
  if (track.instrument === "kit" || track.instrument === "perc" || track.instrument === "hit") {
    return 9;
  }
  let ch = index % 15;
  if (ch >= 9) ch += 1;
  return ch;
}

/** Return a downloadable .mid Blob. */
export function buildMidiBlob(project: Project): Blob {
  const trackEvents: MidiEv[][] = project.tracks.map(() => []);

  // Prefer arrangement regions when present (mobile: startBar / lengthBars).
  if (project.arrangement.length > 0) {
    for (const region of project.arrangement) {
      // Mobile arrangement is scene-based (shared across tracks). Expand each track's clip at that scene.
      for (let ti = 0; ti < project.tracks.length; ti++) {
        const track = project.tracks[ti]!;
        const clip = track.clips[region.sceneIndex];
        if (!clip || clip.kind === "empty" || !clip.notes.some((n) => n > 0)) continue;
        appendClip(trackEvents[ti]!, clip, region.startBar * 4, region.lengthBars * 4);
      }
    }
  } else {
    let cursor = 0;
    const scenes = project.scenes.length;
    for (let si = 0; si < scenes; si++) {
      let sceneLen = 4;
      for (let ti = 0; ti < project.tracks.length; ti++) {
        const clip = project.tracks[ti]!.clips[si];
        if (!clip || clip.kind === "empty" || !clip.notes.some((n) => n > 0)) continue;
        sceneLen = Math.max(sceneLen, clip.lengthBeats);
        appendClip(trackEvents[ti]!, clip, cursor, clip.lengthBeats);
      }
      cursor += sceneLen;
    }
  }

  const tracks: number[][] = [];
  const tempo: number[] = [];
  writeVlq(tempo, 0);
  const us = Math.round(60_000_000 / Math.max(1, project.tempoBpm));
  tempo.push(0xff, 0x51, 0x03, (us >> 16) & 0xff, (us >> 8) & 0xff, us & 0xff);
  writeMetaText(tempo, 0, 0x03, project.name);
  writeEnd(tempo, 0);
  tracks.push(tempo);

  project.tracks.forEach((track, ti) => {
    const events = trackEvents[ti]!;
    if (!events.length) return;
    events.sort((a, b) => a.tick - b.tick || a.status - b.status);
    const data: number[] = [];
    writeMetaText(data, 0, 0x03, track.name);
    const ch = channelFor(track, ti);
    const prog = programForInstrument(track.instrument);
    if (prog != null) {
      writeVlq(data, 0);
      data.push(0xc0 | (ch & 0x0f), prog);
    }
    let last = 0;
    for (const ev of events) {
      writeVlq(data, Math.max(0, ev.tick - last));
      data.push(ev.status | (ch & 0x0f), ev.note, ev.vel);
      last = ev.tick;
    }
    writeEnd(data, 0);
    tracks.push(data);
  });

  const out: number[] = [];
  const pushStr = (s: string) => {
    for (let i = 0; i < s.length; i++) out.push(s.charCodeAt(i));
  };
  const pushU32 = (n: number) => {
    out.push((n >> 24) & 0xff, (n >> 16) & 0xff, (n >> 8) & 0xff, n & 0xff);
  };
  const pushU16 = (n: number) => {
    out.push((n >> 8) & 0xff, n & 0xff);
  };
  pushStr("MThd");
  pushU32(6);
  pushU16(1);
  pushU16(tracks.length);
  pushU16(TPQN);
  for (const t of tracks) {
    pushStr("MTrk");
    pushU32(t.length);
    out.push(...t);
  }
  return new Blob([new Uint8Array(out)], { type: "audio/midi" });
}
