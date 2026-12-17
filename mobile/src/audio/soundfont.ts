/**
 * FluidR3 GM SoundFont engine — desktop voice parity.
 * Auto-loads on first play/generate (cached in IndexedDB after ~142MB download).
 */

import { Synthesizer, waitForReady } from "js-synthesizer";
import type { ISequencer } from "js-synthesizer";
import { instrumentProgram, type InstrumentKind } from "../project";

/** Packaged with the app (desktop does the same). Remote is last-resort only. */
const SF2_BUNDLED = "/soundfonts/FluidR3_GM.sf2";
const SF2_URL =
  "https://github.com/pianobooster/fluid-soundfont/releases/download/v3.1/FluidR3_GM.sf2";
const SF2_CACHE_KEY = "nsr-fluidr3-gm-v3.1";
const WASM_SCRIPT = "/wasm/libfluidsynth-2.4.6.js";
const PREF_KEY = "nsr-prefer-soundfont";

/** GM program for any instrument id (drums use channel 9). */
export function gmProgramFor(kind: InstrumentKind): number {
  return instrumentProgram(kind);
}

/** @deprecated prefer gmProgramFor — kept for older call sites */
export const GM_PROGRAM: Record<string, number> = new Proxy(
  {},
  { get: (_t, prop) => (typeof prop === "string" ? gmProgramFor(prop) : 0) },
);

/** Match desktop oxisynth `SynthDescriptor.gain`. */
const SF_ENGINE_GAIN = 0.85;
/** Match desktop `SF_TRACK_GAIN` — multi-out bus lift into the mixer. */
const SF_BUS_GAIN = 1.8;
/** Same melodic channel map as desktop `sf_piano::MELODIC_CHANNELS` (skip drum ch 9). */
const MELODIC_CHANNELS = [0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 15] as const;
/** GM percussion channel (0-based MIDI ch 10). */
const CH_DRUM = 9;

let synth: Synthesizer | null = null;
let node: AudioNode | null = null;
/** Desktop SF_TRACK_GAIN stage between FluidSynth and the master bus. */
let busGain: GainNode | null = null;
/** FluidSynth MIDI sequencer — sample-accurate vs setTimeout (fixes off-beat drums). */
let sequencer: ISequencer | null = null;
let seqClientId = -1;
/**
 * Maps AudioContext time → FluidSynth sequencer ticks. Relative ticks (the old
 * path) are measured from wherever the 2048-sample ScriptProcessor last
 * rendered, so every note landed up to ~46 ms early/late at random — audible as
 * "off beat". One absolute mapping keeps the grid rigid.
 */
let clockSync: { tick0: number; ctx0: number } | null = null;
/** Headroom so absolute ticks are never already in the past when they arrive. */
const SEQ_PAD_MS = 130;
let loading: Promise<boolean> | null = null;
let ready = false;
let status = "Loading real instruments…";
let scriptLoaded = false;
let userDisabled = false;

/** Fallback queue drained against AudioContext clock (sub-5ms). */
type QueuedEv = { when: number; run: () => void };
const audioQueue: QueuedEv[] = [];
let queueRaf = 0;
let queueCtx: AudioContext | null = null;

function drainAudioQueue() {
  queueRaf = 0;
  if (!queueCtx) return;
  const now = queueCtx.currentTime;
  // Fire anything due within 4ms — keeps drums on the grid.
  while (audioQueue.length && audioQueue[0]!.when <= now + 0.004) {
    const ev = audioQueue.shift()!;
    try {
      ev.run();
    } catch {
      /* */
    }
  }
  if (audioQueue.length) {
    queueRaf = window.setTimeout(drainAudioQueue, 4);
  }
}

function enqueueAudio(ctx: AudioContext, when: number, run: () => void) {
  queueCtx = ctx;
  const item = { when, run };
  let i = audioQueue.findIndex((e) => e.when > when);
  if (i < 0) audioQueue.push(item);
  else audioQueue.splice(i, 0, item);
  if (!queueRaf) queueRaf = window.setTimeout(drainAudioQueue, 4);
}

try {
  userDisabled = localStorage.getItem(PREF_KEY) === "off";
} catch {
  userDisabled = false;
}

export function soundfontStatus(): string {
  return status;
}

export function soundfontReady(): boolean {
  return ready;
}

export function soundfontPreferred(): boolean {
  return !userDisabled;
}

export function setSoundfontPreferred(on: boolean) {
  userDisabled = !on;
  try {
    localStorage.setItem(PREF_KEY, on ? "on" : "off");
  } catch {
    /* */
  }
  if (!on) {
    disableSoundfont();
    status = "Procedural synth (SoundFont off)";
  }
}

async function ensureWasmScript(): Promise<void> {
  if (scriptLoaded && typeof (globalThis as { Module?: unknown }).Module !== "undefined") {
    await waitForReady();
    return;
  }
  await new Promise<void>((resolve, reject) => {
    const existing = document.querySelector<HTMLScriptElement>(`script[src="${WASM_SCRIPT}"]`);
    if (existing) {
      existing.addEventListener("load", () => resolve());
      existing.addEventListener("error", () => reject(new Error("FluidSynth script failed")));
      if ((globalThis as { Module?: unknown }).Module) resolve();
      return;
    }
    const s = document.createElement("script");
    s.src = WASM_SCRIPT;
    s.async = true;
    s.onload = () => resolve();
    s.onerror = () => reject(new Error("Failed to load FluidSynth WASM"));
    document.head.appendChild(s);
  });
  await waitForReady();
  scriptLoaded = true;
}

async function idbGet(): Promise<ArrayBuffer | null> {
  return new Promise((resolve) => {
    const req = indexedDB.open("nsr-sf2", 1);
    req.onupgradeneeded = () => {
      if (!req.result.objectStoreNames.contains("sf")) req.result.createObjectStore("sf");
    };
    req.onsuccess = () => {
      const db = req.result;
      if (!db.objectStoreNames.contains("sf")) {
        resolve(null);
        return;
      }
      const tx = db.transaction("sf", "readonly");
      const get = tx.objectStore("sf").get(SF2_CACHE_KEY);
      get.onsuccess = () => resolve((get.result as ArrayBuffer) ?? null);
      get.onerror = () => resolve(null);
    };
    req.onerror = () => resolve(null);
  });
}

async function idbPut(buf: ArrayBuffer): Promise<void> {
  return new Promise((resolve) => {
    const req = indexedDB.open("nsr-sf2", 1);
    req.onupgradeneeded = () => {
      if (!req.result.objectStoreNames.contains("sf")) req.result.createObjectStore("sf");
    };
    req.onsuccess = () => {
      const db = req.result;
      const tx = db.transaction("sf", "readwrite");
      tx.objectStore("sf").put(buf, SF2_CACHE_KEY);
      tx.oncomplete = () => resolve();
      tx.onerror = () => resolve();
    };
    req.onerror = () => resolve();
  });
}

async function readBody(res: Response, onProgress?: (pct: number) => void): Promise<ArrayBuffer> {
  const total = Number(res.headers.get("content-length") || 0);
  if (!res.body) return res.arrayBuffer();
  const reader = res.body.getReader();
  const chunks: Uint8Array[] = [];
  let received = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    chunks.push(value);
    received += value.length;
    if (total) onProgress?.(received / total);
    status = total
      ? `Loading FluidR3… ${Math.round((received / total) * 100)}%`
      : `Loading FluidR3… ${(received / 1e6).toFixed(0)} MB`;
  }
  const out = new Uint8Array(received);
  let off = 0;
  for (const c of chunks) {
    out.set(c, off);
    off += c.length;
  }
  return out.buffer;
}

async function fetchSf2(onProgress?: (pct: number) => void): Promise<ArrayBuffer> {
  // 1) Bundled with the APK / iOS / web package (preferred — offline, no GitHub)
  status = "Loading packaged FluidR3…";
  try {
    const bundled = await fetch(SF2_BUNDLED);
    if (bundled.ok) {
      const buf = await readBody(bundled, onProgress);
      if (buf.byteLength > 1_000_000) {
        status = "SoundFont ready (packaged FluidR3)";
        void idbPut(buf);
        return buf;
      }
    }
  } catch {
    /* fall through */
  }

  // 2) IndexedDB from a previous successful load
  const cached = await idbGet();
  if (cached && cached.byteLength > 1_000_000) {
    status = "SoundFont ready (cached FluidR3)";
    return cached;
  }

  // 3) Last resort: download (dev builds without a packaged SF2)
  status = "Packaged SoundFont missing — downloading FluidR3 (~142 MB)…";
  const res = await fetch(SF2_URL);
  if (!res.ok) {
    throw new Error(
      `FluidR3 not packaged and download failed (${res.status}). Rebuild with scripts/package-android.sh / package-ios.sh.`,
    );
  }
  const buf = await readBody(res, onProgress);
  await idbPut(buf);
  return buf;
}

/** Initialize FluidSynth + load FluidR3 (cached). */
export async function enableSoundfont(
  ctx: AudioContext,
  dest: AudioNode,
  onProgress?: (pct: number) => void,
): Promise<boolean> {
  if (ready && synth) return true;
  if (loading) return loading;
  loading = (async () => {
    try {
      status = "Starting FluidSynth…";
      await ensureWasmScript();
      const s = new Synthesizer();
      // Desktop uses 16 MIDI channels + high polyphony so dense Generate songs
      // don't steal voices into thin / chiptune-sounding leftovers.
      s.init(ctx.sampleRate, { midiChannelCount: 16, polyphony: 256 });
      // Desktop oxisynth defaults to 0.85 — js-synthesizer's default is ~0.5.
      try {
        s.setGain(SF_ENGINE_GAIN);
      } catch {
        /* older builds */
      }
      const audioNode = s.createAudioNode(ctx, 2048);
      // Desktop multiplies each SF track by SF_TRACK_GAIN (1.8) into the mixer.
      const bus = ctx.createGain();
      bus.gain.value = SF_BUS_GAIN;
      audioNode.connect(bus);
      bus.connect(dest);
      const buf = await fetchSf2(onProgress);
      status = "Loading SoundFont into synth…";
      await s.loadSFont(buf);
      for (const ch of MELODIC_CHANNELS) s.midiProgramChange(ch, 0);
      s.midiSetChannelType(CH_DRUM, true);
      synth = s;
      node = audioNode;
      busGain = bus;
      // Sample-accurate MIDI scheduling (desktop FluidSynth path).
      try {
        const seq = await Synthesizer.createSequencer();
        seqClientId = await seq.registerSynthesizer(s);
        seq.setTimeScale(1000); // 1 tick = 1 ms
        sequencer = seq;
      } catch {
        sequencer = null;
        seqClientId = -1;
      }
      ready = true;
      setSoundfontPreferred(true);
      status = "Real instruments · FluidR3 GM (desktop voices)";
      return true;
    } catch (e) {
      ready = false;
      synth = null;
      try {
        node?.disconnect();
      } catch {
        /* */
      }
      try {
        busGain?.disconnect();
      } catch {
        /* */
      }
      node = null;
      busGain = null;
      status = e instanceof Error ? `SoundFont failed: ${e.message}` : "SoundFont failed";
      return false;
    } finally {
      loading = null;
    }
  })();
  return loading;
}

/**
 * Desktop parity: ensure FluidR3 is loaded before playback/generate.
 * No-ops if the user explicitly disabled SoundFont.
 */
export async function ensureRealInstruments(
  ctx: AudioContext,
  dest: AudioNode,
  onProgress?: (pct: number) => void,
): Promise<boolean> {
  if (userDisabled) {
    status = "Procedural synth (SoundFont off)";
    return false;
  }
  return enableSoundfont(ctx, dest, onProgress);
}

export function disableSoundfont() {
  try {
    synth?.midiAllSoundsOff();
  } catch {
    /* */
  }
  try {
    sequencer?.removeAllEvents();
    sequencer?.close();
  } catch {
    /* */
  }
  sequencer = null;
  seqClientId = -1;
  audioQueue.length = 0;
  if (queueRaf) {
    window.clearTimeout(queueRaf);
    queueRaf = 0;
  }
  try {
    node?.disconnect();
  } catch {
    /* */
  }
  try {
    busGain?.disconnect();
  } catch {
    /* */
  }
  try {
    synth?.close();
  } catch {
    /* */
  }
  synth = null;
  node = null;
  busGain = null;
  ready = false;
  status = "Procedural synth (SoundFont off)";
}

function isDrumKind(kind: InstrumentKind): boolean {
  return kind === "kit" || kind === "hit" || kind.startsWith("kit-");
}

/** Desktop `melodic_channel_for_track` — one stable MIDI channel per DAW track. */
export function melodicChannelForTrack(track: number): number {
  return MELODIC_CHANNELS[((track % MELODIC_CHANNELS.length) + MELODIC_CHANNELS.length) % MELODIC_CHANNELS.length]!;
}

function channelFor(kind: InstrumentKind, trackIndex?: number): number {
  if (isDrumKind(kind)) return CH_DRUM;
  if (trackIndex != null && trackIndex >= 0) return melodicChannelForTrack(trackIndex);
  // Live/piano without a track: keep a single spare melodic channel.
  return MELODIC_CHANNELS[0]!;
}

function applyProgram(ch: number, kind: InstrumentKind) {
  if (!synth) return;
  try {
    if (isDrumKind(kind)) {
      synth.midiProgramChange(CH_DRUM, gmProgramFor(kind));
    } else {
      synth.midiProgramChange(ch, gmProgramFor(kind));
    }
  } catch {
    /* */
  }
}

/** Pending note-off timers keyed by channel:note — cancel on retrigger so holds don't chop. */
const pendingOff = new Map<string, number>();

function noteKey(ch: number, note: number) {
  return `${ch}:${note}`;
}

function clearPendingOff(ch: number, note: number) {
  const key = noteKey(ch, note);
  const t = pendingOff.get(key);
  if (t != null) {
    window.clearTimeout(t);
    pendingOff.delete(key);
  }
}

export function sfNoteOn(
  kind: InstrumentKind,
  note: number,
  velocity = 90,
  trackIndex?: number,
) {
  if (!synth || !ready) return false;
  const ch = channelFor(kind, trackIndex);
  clearPendingOff(ch, note);
  applyProgram(ch, kind);
  // Retrigger: silence previous sounding note first for clean attacks.
  try {
    synth.midiNoteOff(ch, note);
  } catch {
    /* */
  }
  synth.midiNoteOn(ch, note, Math.max(1, Math.min(127, velocity)));
  return true;
}

export async function syncSfClock(ctx: AudioContext): Promise<void> {
  if (!sequencer) {
    clockSync = null;
    return;
  }
  try {
    const before = ctx.currentTime;
    const tick = await sequencer.getTick();
    const after = ctx.currentTime;
    clockSync = { tick0: tick, ctx0: (before + after) / 2 };
  } catch {
    clockSync = null;
  }
}

export function sfNoteOff(kind: InstrumentKind, note: number, trackIndex?: number) {
  if (!synth || !ready) return;
  const ch = channelFor(kind, trackIndex);
  clearPendingOff(ch, note);
  synth.midiNoteOff(ch, note);
}

/**
 * Schedule a note relative to AudioContext time.
 * Prefers FluidSynth sequencer (sample-accurate); falls back to a clock-drained queue.
 * Avoids setTimeout(delay) which made kits feel off-beat / video-gamey.
 *
 * `trackIndex` must match desktop: each session track owns a MIDI channel so
 * Generate ensembles don't thrash programs on a shared channel (that sounded
 * like thin / retro synth even with FluidR3 loaded).
 */
export function sfPlayAt(
  ctx: AudioContext,
  kind: InstrumentKind,
  note: number,
  when: number,
  durSec: number,
  velocity = 90,
  trackIndex?: number,
) {
  if (!synth || !ready) return false;
  const ch = channelFor(kind, trackIndex);
  const vel = Math.max(1, Math.min(127, velocity));
  const durMs = Math.max(40, durSec * 1000);
  const delaySec = Math.max(0, when - ctx.currentTime);
  const preset = gmProgramFor(kind);

  if (sequencer) {
    try {
      const absolute = clockSync != null;
      const tick = absolute
        ? Math.max(0, Math.round(clockSync!.tick0 + (when - clockSync!.ctx0) * 1000 + SEQ_PAD_MS))
        : Math.max(0, Math.round(delaySec * 1000));
      // Program change on the same tick as the note (desktop sets program per track channel).
      sequencer.sendEventAt(
        { type: "programchange", channel: ch, preset },
        Math.max(0, tick - 1),
        absolute,
      );
      sequencer.sendEventAt(
        { type: "note", channel: ch, key: note, vel, duration: Math.round(durMs) },
        tick,
        absolute,
      );
      return true;
    } catch {
      /* fall through to queue */
    }
  }

  // Immediate program + clock-aligned note queue.
  applyProgram(ch, kind);
  enqueueAudio(ctx, when, () => {
    if (!synth || !ready) return;
    applyProgram(ch, kind);
    clearPendingOff(ch, note);
    try {
      synth.midiNoteOff(ch, note);
    } catch {
      /* */
    }
    synth.midiNoteOn(ch, note, vel);
    const offAt = when + durSec;
    enqueueAudio(ctx, offAt, () => {
      if (!synth || !ready) return;
      synth.midiNoteOff(ch, note);
    });
  });
  return true;
}

export function sfPlay(
  kind: InstrumentKind,
  note: number,
  durSec: number,
  velocity = 90,
  trackIndex?: number,
) {
  if (!synth || !ready) return false;
  const ch = channelFor(kind, trackIndex);
  if (!sfNoteOn(kind, note, velocity, trackIndex)) return false;
  clearPendingOff(ch, note);
  const tid = window.setTimeout(() => {
    pendingOff.delete(noteKey(ch, note));
    sfNoteOff(kind, note, trackIndex);
  }, Math.max(50, durSec * 1000));
  pendingOff.set(noteKey(ch, note), tid);
  return true;
}

export function sfAllSoundsOff() {
  if (!synth || !ready) return;
  try {
    synth.midiAllSoundsOff();
  } catch {
    /* */
  }
}
