/**
 * Web MIDI controller hub — desktop midi_ports / midir parity for mobile.
 * Uses the browser Web MIDI API (USB/BT MIDI where the OS WebView supports it).
 */

export type MidiPortInfo = {
  id: string;
  name: string;
  manufacturer: string;
};

export type MidiHubHandlers = {
  onNoteOn: (note: number, velocity: number) => void;
  onNoteOff: (note: number) => void;
  onControlChange?: (controller: number, value: number) => void;
  onStatus?: (msg: string, error?: boolean) => void;
};

let access: MIDIAccess | null = null;
let connectedId: string | null = null;
let connectedName: string | null = null;
let selectedId: string | null = null;
let handlers: MidiHubHandlers | null = null;
let mapPads = false;
let status = "MIDI idle";

function midiSupported(): boolean {
  return typeof navigator !== "undefined" && typeof navigator.requestMIDIAccess === "function";
}

export function midiStatus(): string {
  return status;
}

export function midiConnectedName(): string | null {
  return connectedName;
}

export function midiSelectedId(): string | null {
  return selectedId;
}

export function midiMapPads(): boolean {
  return mapPads;
}

export function setMidiMapPads(on: boolean) {
  mapPads = on;
}

export function setMidiHandlers(h: MidiHubHandlers) {
  handlers = h;
}

export function listMidiInputs(): MidiPortInfo[] {
  if (!access) return [];
  const out: MidiPortInfo[] = [];
  access.inputs.forEach((input) => {
    out.push({
      id: input.id,
      name: input.name || input.id,
      manufacturer: input.manufacturer || "",
    });
  });
  return out.sort((a, b) => a.name.localeCompare(b.name));
}

/** Prefer a keys/pads port over MCU/HUI control surfaces (desktop hint). */
export function bestPlayableInput(): MidiPortInfo | null {
  const ports = listMidiInputs();
  if (!ports.length) return null;
  const scored = ports.map((p) => {
    const n = p.name.toLowerCase();
    let score = 0;
    if (n.includes("mcu") || n.includes("hui")) score -= 50;
    if (n.includes("midi") && !n.includes("thru")) score += 20;
    if (n.includes("keyboard") || n.includes("keys") || n.includes("minilab") || n.includes("launchkey"))
      score += 30;
    if (n.includes("pad")) score += 10;
    return { p, score };
  });
  scored.sort((a, b) => b.score - a.score);
  return scored[0]?.p ?? null;
}

function detachAll() {
  if (!access) return;
  access.inputs.forEach((input) => {
    input.onmidimessage = null;
  });
}

function attach(input: MIDIInput) {
  input.onmidimessage = (ev) => {
    const data = ev.data;
    if (!data || data.length < 2) return;
    const statusByte = data[0]!;
    const cmd = statusByte & 0xf0;
    const note = data[1]!;
    const vel = data.length > 2 ? data[2]! : 0;

    if (cmd === 0x90) {
      if (vel > 0) handlers?.onNoteOn(note, vel);
      else handlers?.onNoteOff(note);
    } else if (cmd === 0x80) {
      handlers?.onNoteOff(note);
    } else if (cmd === 0xb0) {
      handlers?.onControlChange?.(note, vel);
    }
  };
}

export async function refreshMidiAccess(): Promise<MidiPortInfo[]> {
  if (!midiSupported()) {
    status = "Web MIDI not available in this browser / WebView";
    handlers?.onStatus?.(status, true);
    return [];
  }
  try {
    access = await navigator.requestMIDIAccess({ sysex: false });
    access.onstatechange = () => {
      status = `MIDI ports: ${listMidiInputs().length} in`;
      handlers?.onStatus?.(status);
    };
    const ports = listMidiInputs();
    if (!selectedId) {
      const best = bestPlayableInput();
      selectedId = best?.id ?? ports[0]?.id ?? null;
    } else if (!ports.some((p) => p.id === selectedId)) {
      selectedId = ports[0]?.id ?? null;
    }
    const best = bestPlayableInput();
    const hint = best ? ` — try “${best.name}”` : "";
    status = `MIDI ports: ${ports.length} in${hint}`;
    handlers?.onStatus?.(status);
    return ports;
  } catch (e) {
    status = e instanceof Error ? `MIDI access denied: ${e.message}` : "MIDI access denied";
    handlers?.onStatus?.(status, true);
    return [];
  }
}

export function selectMidiInput(id: string | null) {
  selectedId = id;
  if (connectedId && connectedId !== id) {
    disconnectMidi();
  }
}

export function connectMidi(): boolean {
  if (!access || !selectedId) {
    status = "Select a MIDI input first (Refresh if empty)";
    handlers?.onStatus?.(status, true);
    return false;
  }
  const input = access.inputs.get(selectedId);
  if (!input) {
    status = "Selected MIDI port not found — Refresh";
    handlers?.onStatus?.(status, true);
    return false;
  }
  detachAll();
  attach(input);
  connectedId = input.id;
  connectedName = input.name || input.id;
  status = `Connected: ${connectedName}`;
  handlers?.onStatus?.(status);
  return true;
}

export function disconnectMidi() {
  detachAll();
  connectedId = null;
  connectedName = null;
  status = "MIDI controller disconnected";
  handlers?.onStatus?.(status);
}

/** Push / pad grid: notes 36–99 → 8×8 (desktop PadCoord). */
export function padCoordFromNote(note: number): { row: number; col: number } | null {
  if (note < 36 || note > 99) return null;
  const n = note - 36;
  return { row: Math.floor(n / 8), col: n % 8 };
}

export function isMidiSupported(): boolean {
  return midiSupported();
}
