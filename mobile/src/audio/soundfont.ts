/**
 * Optional FluidR3 GM SoundFont engine (desktop parity).
 * Downloads ~142MB once, caches in IndexedDB, falls back to procedural synth.
 */

import { Synthesizer, waitForReady } from "js-synthesizer";
import type { InstrumentKind } from "../project";

const SF2_URL =
  "https://github.com/pianobooster/fluid-soundfont/releases/download/v3.1/FluidR3_GM.sf2";
const SF2_CACHE_KEY = "nsr-fluidr3-gm-v3.1";
const WASM_SCRIPT = "/wasm/libfluidsynth-2.4.6.js";

/** GM program per InstrumentKind (drums use channel 9). */
export const GM_PROGRAM: Record<InstrumentKind, number> = {
  piano: 0,
  epiano: 4,
  organ: 18,
  clav: 7,
  bell: 98,
  sine: 80,
  saw: 81,
  lead: 87,
  gm: 80,
  bass: 33, // Fingered Bass — Jazz Acoustic is 32; Synth Bass 1 is 38
  strings: 48,
  pad: 89,
  brass: 56, // Trumpet section feel; 61 is Brass Section
  flute: 73,
  reed: 66, // Alto Sax (jazz/blues leads)
  kit: 0,
  hit: 0,
  perc: 12, // Marimba
};

let synth: Synthesizer | null = null;
let node: AudioNode | null = null;
let loading: Promise<boolean> | null = null;
let ready = false;
let status = "Procedural synth (SoundFont off)";
let scriptLoaded = false;

export function soundfontStatus(): string {
  return status;
}

export function soundfontReady(): boolean {
  return ready;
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

async function fetchSf2(onProgress?: (pct: number) => void): Promise<ArrayBuffer> {
  const cached = await idbGet();
  if (cached && cached.byteLength > 1_000_000) {
    status = "SoundFont ready (cached FluidR3)";
    return cached;
  }
  status = "Downloading FluidR3 GM (~142 MB)…";
  const res = await fetch(SF2_URL);
  if (!res.ok) throw new Error(`SF2 download failed (${res.status})`);
  const total = Number(res.headers.get("content-length") || 0);
  if (!res.body) {
    const buf = await res.arrayBuffer();
    await idbPut(buf);
    return buf;
  }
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
      ? `Downloading FluidR3… ${Math.round((received / total) * 100)}%`
      : `Downloading FluidR3… ${(received / 1e6).toFixed(0)} MB`;
  }
  const out = new Uint8Array(received);
  let off = 0;
  for (const c of chunks) {
    out.set(c, off);
    off += c.length;
  }
  const buf = out.buffer;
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
      s.init(ctx.sampleRate);
      const audioNode = s.createAudioNode(ctx, 2048);
      audioNode.connect(dest);
      const buf = await fetchSf2(onProgress);
      status = "Loading SoundFont into synth…";
      await s.loadSFont(buf);
      for (let ch = 0; ch < 9; ch++) s.midiProgramChange(ch, 0);
      s.midiSetChannelType(9, true);
      synth = s;
      node = audioNode;
      ready = true;
      status = "Real instruments · FluidR3 GM";
      return true;
    } catch (e) {
      ready = false;
      synth = null;
      try {
        node?.disconnect();
      } catch {
        /* */
      }
      node = null;
      status = e instanceof Error ? `SoundFont failed: ${e.message}` : "SoundFont failed";
      return false;
    } finally {
      loading = null;
    }
  })();
  return loading;
}

export function disableSoundfont() {
  try {
    synth?.midiAllSoundsOff();
  } catch {
    /* */
  }
  try {
    node?.disconnect();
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
  ready = false;
  status = "Procedural synth (SoundFont off)";
}

let nextCh = 0;
const kindChannel = new Map<string, number>();

function channelFor(kind: InstrumentKind): number {
  if (kind === "kit" || kind === "hit") return 9;
  let ch = kindChannel.get(kind);
  if (ch == null) {
    ch = nextCh % 9;
    nextCh += 1;
    kindChannel.set(kind, ch);
  }
  return ch;
}

export function sfNoteOn(kind: InstrumentKind, note: number, velocity = 90) {
  if (!synth || !ready) return false;
  const ch = channelFor(kind);
  if (kind !== "kit" && kind !== "hit") {
    synth.midiProgramChange(ch, GM_PROGRAM[kind] ?? 0);
  }
  synth.midiNoteOn(ch, note, Math.max(1, Math.min(127, velocity)));
  return true;
}

export function sfNoteOff(kind: InstrumentKind, note: number) {
  if (!synth || !ready) return;
  const ch = channelFor(kind);
  synth.midiNoteOff(ch, note);
}

/** Schedule a note relative to AudioContext time (best-effort via timers). */
export function sfPlayAt(
  ctx: AudioContext,
  kind: InstrumentKind,
  note: number,
  when: number,
  durSec: number,
  velocity = 90,
) {
  if (!synth || !ready) return false;
  const delayMs = Math.max(0, (when - ctx.currentTime) * 1000);
  window.setTimeout(() => {
    if (!sfNoteOn(kind, note, velocity)) return;
    window.setTimeout(() => sfNoteOff(kind, note), Math.max(40, durSec * 1000));
  }, delayMs);
  return true;
}

export function sfPlay(kind: InstrumentKind, note: number, durSec: number, velocity = 90) {
  if (!sfNoteOn(kind, note, velocity)) return false;
  window.setTimeout(() => sfNoteOff(kind, note), Math.max(40, durSec * 1000));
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
