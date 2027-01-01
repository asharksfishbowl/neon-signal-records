import {
  arrangementLengthBars,
  regionAtBar,
  type Clip,
  type InstrumentKind,
  type Project,
  type Track,
} from "../project";
import { instrumentGain, sfVelocityForProgram } from "./instrumentGains";
import { instrumentProgram } from "../project";
import { sfAllSoundsOff, sfNoteOff, sfNoteOn, sfPlayAt, soundfontReady, syncSfClock } from "./soundfont";

function midiToHz(note: number): number {
  return 440 * 2 ** ((note - 69) / 12);
}

export class MobileEngine {
  private ctx: AudioContext | null = null;
  private master: GainNode | null = null;
  private timer: number | null = null;
  private nextNoteTime = 0;
  private step = 0;
  private playing = false;
  private project: Project;
  private onStep: ((step: number, beat: number) => void) | null = null;
  /** Last scene launched by Arr Play (avoid re-firing every 16th). */
  private arrScene: number | null = null;
  private arrStartStep = 0;
  /** Prefer FluidR3 GM when loaded. */
  preferSoundfont = true;
  /**
   * When the display sleeps / app is backgrounded, JS timers throttle hard.
   * Schedule farther ahead so FluidR3 / Web Audio keep playing through black screen.
   */
  private backgrounded = false;

  constructor(project: Project) {
    this.project = project;
  }

  /** Call when the app leaves / enters the foreground (screen off counts as leave). */
  setBackgrounded(bg: boolean) {
    this.backgrounded = bg;
    if (!bg && this.ctx?.state === "suspended") {
      void this.ctx.resume();
    }
    // Top up the schedule immediately when blanking the screen.
    if (bg && this.playing) this.scheduler();
  }

  setProject(project: Project) {
    this.project = project;
    if (this.master) this.master.gain.value = project.masterVolume;
  }

  setOnStep(cb: ((step: number, beat: number) => void) | null) {
    this.onStep = cb;
  }

  get isPlaying() {
    return this.playing;
  }

  /** Current transport position in beats (16th grid). */
  get beat(): number {
    return this.step * 0.25;
  }

  get bar(): number {
    return this.beat / 4;
  }

  async ensure(): Promise<AudioContext> {
    if (!this.ctx) {
      this.ctx = new AudioContext();
      this.master = this.ctx.createGain();
      this.master.gain.value = this.project.masterVolume;
      this.master.connect(this.ctx.destination);
    }
    if (this.ctx.state === "suspended") await this.ctx.resume();
    return this.ctx;
  }

  /** Jump playhead to a beat (used when tapping an arrangement region). */
  seekBeats(beats: number) {
    this.step = Math.max(0, Math.floor(beats * 4));
    this.arrScene = null;
    this.arrStartStep = 0;
    this.tickArrangementFollow(true);
    this.onStep?.(this.step, this.beat);
  }

  async play() {
    const ctx = await this.ensure();
    await syncSfClock(ctx);
    this.playing = true;
    if (this.project.arrangementPlay) {
      this.tickArrangementFollow(true);
    }
    this.nextNoteTime = ctx.currentTime + 0.05;
    this.scheduler();
  }

  stop() {
    this.playing = false;
    if (this.timer != null) {
      window.clearTimeout(this.timer);
      this.timer = null;
    }
    this.step = 0;
    this.arrScene = null;
    this.onStep?.(0, 0);
    for (const track of this.project.tracks) {
      for (const clip of track.clips) clip.playing = false;
    }
  }

  private scheduler() {
    if (!this.playing || !this.ctx) return;
    if (this.timer != null) {
      window.clearTimeout(this.timer);
      this.timer = null;
    }
    const secondsPerBeat = 60 / this.project.tempoBpm;
    // Foreground: 120ms look-ahead. Background/screen-off: ~4s so throttled
    // timers still leave enough MIDI queued in FluidSynth / Web Audio.
    const ahead = this.backgrounded ? 4.0 : 0.2;
    const tickMs = this.backgrounded ? 500 : 25;
    while (this.nextNoteTime < this.ctx.currentTime + ahead) {
      this.tickArrangementFollow(false);
      this.scheduleStep(this.step, this.nextNoteTime);
      this.onStep?.(this.step, this.step * 0.25);
      this.nextNoteTime += secondsPerBeat * 0.25; // 16th notes
      this.step += 1;
      // Loop arrangement when Arr Play is on
      if (this.project.arrangementPlay) {
        const lenBars = arrangementLengthBars(this.project);
        const lenSteps = Math.max(1, Math.floor(lenBars * 16));
        if (this.step >= lenSteps) {
          this.step = 0;
          this.arrScene = null;
        }
      }
    }
    this.timer = window.setTimeout(() => this.scheduler(), tickMs);
  }

  /** Desktop Arr Play: launch the scene under the playhead. */
  private tickArrangementFollow(force: boolean) {
    if (!this.project.arrangementPlay || !this.project.arrangement.length) return;
    const region = regionAtBar(this.project, this.bar);
    if (!region) {
      this.arrStartStep = 0;
      if (this.arrScene != null) {
        for (const track of this.project.tracks) {
          for (const clip of track.clips) clip.playing = false;
        }
        this.arrScene = null;
      }
      return;
    }
    const startStep = region.startBar * 16;
    if (!force && this.arrScene === region.sceneIndex && this.arrStartStep === startStep) return;
    this.arrScene = region.sceneIndex;
    this.arrStartStep = startStep;
    this.launchScene(region.sceneIndex);
  }

  /** Launch one clip on a track (stops other clips on that track). */
  launchClip(trackIndex: number, sceneIndex: number) {
    const track = this.project.tracks[trackIndex];
    if (!track) return;
    for (const c of track.clips) c.playing = false;
    const clip = track.clips[sceneIndex];
    if (clip && clip.kind === "midi") clip.playing = true;
  }

  /** Launch every clip in a scene column. */
  launchScene(sceneIndex: number) {
    this.project.tracks.forEach((track, ti) => this.launchClip(ti, sceneIndex));
  }

  private activeClip(track: Track): Clip | null {
    return track.clips.find((c) => c.playing && c.kind === "midi") ?? null;
  }

  private scheduleStep(globalStep: number, time: number) {
    const anySolo = this.project.tracks.some((t) => t.solo);
    for (const track of this.project.tracks) {
      if (track.muted || (anySolo && !track.solo)) continue;
      const clip = this.activeClip(track);
      if (!clip) continue;
      const len = Math.max(1, Math.floor(clip.lengthBeats * 4)); // steps at 16th
      // Arr Play: clip step 0 sits on the region's first bar (desktop `start_beats`);
      // otherwise a 4-bar phrase starting on bar 2 would begin mid-phrase.
      const phase = this.project.arrangementPlay ? this.arrStartStep : 0;
      const local = (((globalStep - phase) % len) + len) % len;
      // Desktop sequencer swing: 50 = straight; >50 delays the 2nd half of each pair.
      // unit 1 = 16th pairs, unit 2 = 8th pairs (swing_unit).
      let when = time;
      const swingPct = clip.swing ?? 50;
      const swingUnit = Math.max(1, clip.swingUnit ?? 1);
      if (swingPct > 50) {
        const secondsPerBeat = 60 / this.project.tempoBpm;
        const u = swingUnit; // steps per swing unit
        const pair = 2 * u;
        const within = local % pair;
        if (within >= u) {
          const pairDur = secondsPerBeat * (u === 2 ? 0.5 : 0.25);
          const sw = Math.min(0.75, Math.max(0.5, swingPct / 100));
          when += (sw - 0.5) * pairDur;
        }
      }
      const hits = this.hitsForStep(clip, local);
      if (!hits.length) continue;
      const vol = track.volume * (track.fxGain ?? 1);
      // Prefer authored Generate velocities; fall back to a musical mid for older clips.
      // Desktop ClipFeel defaults missing velocities to 100 (unity step).
      const vel = clip.velocities?.[local] && clip.velocities[local]! > 0 ? clip.velocities[local]! : 100;
      // Only apply hold when this step is an onset (vel/notes present); rests skip.
      const holdSteps = Math.max(1, clip.holds?.[local] ?? 2);
      const stepSec = (60 / Math.max(40, this.project.tempoBpm)) * 0.25;
      const holdSec = holdSteps * stepSec;
      const trackIndex = this.project.tracks.indexOf(track);
      for (const written of hits) {
        const note = this.heardNote(track, written);
        if (note > 0)
          this.playNote(
            track.instrument,
            note,
            when,
            vol,
            track.pan,
            track.fxDelay,
            track.fxReverb,
            holdSec,
            vel,
            trackIndex,
          );
      }
      // Follow action at end of clip loop (Session mode only — Arr Play owns scene changes)
      if (
        !this.project.arrangementPlay &&
        local === len - 1 &&
        clip.followAction !== "none"
      ) {
        this.applyFollow(track, clip);
      }
    }
  }

  private applyFollow(track: Track, clip: Clip) {
    const idx = track.clips.indexOf(clip);
    if (idx < 0) return;
    if (clip.followAction === "stop") {
      clip.playing = false;
      return;
    }
    let next = idx;
    if (clip.followAction === "next") next = (idx + 1) % track.clips.length;
    if (clip.followAction === "prev") next = (idx - 1 + track.clips.length) % track.clips.length;
    for (const c of track.clips) c.playing = false;
    const n = track.clips[next];
    if (n && n.kind === "midi") n.playing = true;
  }

  get audioContext(): AudioContext | null {
    return this.ctx;
  }

  get masterNode(): GainNode | null {
    return this.master;
  }

  /** Immediate one-shot for piano / live input. */
  playLiveNote(kind: InstrumentKind, note: number, gain = 0.7, trackIndex = 0) {
    if (!this.ctx || !this.master) return;
    const heard = this.heardNote(this.project.tracks[trackIndex], note);
    this.playNote(kind, heard, this.ctx.currentTime, gain, 0, 0, 0, undefined, undefined, trackIndex);
  }

  /** Sustained live note (MIDI controllers) — SoundFont when ready, else one-shot. */
  liveNoteOn(kind: InstrumentKind, note: number, velocity = 100, gain = 0.7, trackIndex = 0) {
    if (!this.ctx || !this.master) return;
    const vel = Math.max(1, Math.min(127, velocity));
    const heard = this.heardNote(this.project.tracks[trackIndex], note);
    if (this.preferSoundfont && soundfontReady()) {
      // Match desktop: midi/100 scale (vel 100 = unity), not /127.
      const amp = sfVelocityForProgram(instrumentGain(kind), vel, instrumentProgram(kind), gain);
      if (sfNoteOn(kind, heard, amp, trackIndex)) return;
    }
    // Procedural fallback: desktop uses gain * (midi/100).
    this.playNote(kind, heard, this.ctx.currentTime, gain * (vel / 100), 0, 0, 0, undefined, vel, trackIndex);
  }

  liveNoteOff(kind: InstrumentKind, note: number, trackIndex = 0) {
    const heard = this.heardNote(this.project.tracks[trackIndex], note);
    if (this.preferSoundfont && soundfontReady()) sfNoteOff(kind, heard, trackIndex);
  }

  /** Written pitch plus the track octave. Drum kits keep the written note. */
  private heardNote(track: Track | undefined, note: number): number {
    if (!track || note <= 0) return note;
    const drums = track.instrument === "kit" || track.instrument.startsWith("kit-") || track.instrument === "hit";
    if (drums) return note;
    const shifted = note + Math.max(-3, Math.min(3, track.octave ?? 0)) * 12;
    return shifted >= 1 && shifted <= 127 ? shifted : 0;
  }

  allNotesOff() {
    sfAllSoundsOff();
  }

  /** Desktop `Clip::hits_at` — primary `notes` plus layered `poly`, not poly-only. */
  private hitsForStep(clip: Clip, step: number): number[] {
    const out: number[] = [];
    if (clip.notes.length) {
      const n = clip.notes[step % clip.notes.length] ?? 0;
      if (n > 0) out.push(n);
    }
    if (clip.poly.length) {
      const extra = clip.poly[step % clip.poly.length] ?? [];
      for (const n of extra) {
        if (n > 0 && !out.includes(n)) out.push(n);
      }
    }
    return out;
  }

  private playNote(
    kind: InstrumentKind,
    note: number,
    time: number,
    trackVol: number,
    pan = 0,
    delayAmt = 0,
    reverbAmt = 0,
    holdSec?: number,
    midiVel?: number,
    trackIndex = 0,
  ) {
    if (!this.ctx || !this.master) return;
    const preset = instrumentGain(kind);
    // Master lives on the GainNode; track fader + preset gain stage the voice.
    const mix = Math.max(0, trackVol) * preset;
    const gain = mix * this.project.masterVolume;
    const profile = this.voiceProfile(kind);
    const stepSec = (60 / Math.max(40, this.project.tempoBpm)) * 0.25;
    // Prefer clip hold length; fall back to instrument ring.
    const hold =
      holdSec != null && holdSec > 0
        ? Math.max(holdSec * 0.92, stepSec * 0.85)
        : kind === "strings" || kind === "pad" || kind === "organ"
          ? Math.max(profile.dur, stepSec * 5)
          : kind === "piano" || kind === "epiano" || kind === "guitar" || kind === "clav"
            ? Math.max(profile.dur, stepSec * 2.4)
            : Math.max(profile.dur, stepSec * 1.6);

    if (this.preferSoundfont && soundfontReady()) {
      // Desktop: preset×1.15×(midi/100) → SF; track/master are post-SF mixer.
      // Mobile SF bus uses engine gain 0.85 + ×1.8 (matches Mac). Track fader
      // still scales velocity as a stand-in for the missing multi-out mixer.
      // Pass trackIndex so each track keeps its own MIDI channel (desktop parity).
      const stepVel = midiVel != null && midiVel > 0 ? midiVel : 100;
      const vel = sfVelocityForProgram(preset, stepVel, instrumentProgram(kind), trackVol);
      if (sfPlayAt(this.ctx, kind, note, time, hold, vel, trackIndex)) return;
      // Never drop to oscillators while FluidR3 is up — that was the "retro
      // video game" sound users heard even when the status said FluidR3.
      if (sfNoteOn(kind, note, vel, trackIndex)) {
        const offAt = Math.max(40, hold * 1000);
        window.setTimeout(() => sfNoteOff(kind, note, trackIndex), offAt);
        return;
      }
    }
    if (kind === "kit" || kind === "hit" || kind.startsWith("kit-")) {
      this.playDrum(note, time, gain, pan);
      return;
    }
    const panner = this.ctx.createStereoPanner();
    panner.pan.setValueAtTime(Math.max(-1, Math.min(1, pan)), time);
    panner.connect(this.master);
    this.attachFx(panner, delayAmt, reverbAmt);

    const freq = midiToHz(note);

    // Acoustic-ish additive fallback (still thinner than FluidR3).
    if (
      kind === "piano" ||
      kind === "bell" ||
      kind === "epiano" ||
      kind === "guitar" ||
      kind === "clav" ||
      kind === "strings" ||
      kind === "pad" ||
      kind === "flute" ||
      kind === "reed" ||
      kind === "brass" ||
      kind === "organ" ||
      kind === "bass"
    ) {
      const partials: [number, number][] =
        kind === "bass"
          ? [
              [1, 1],
              [2, 0.35],
            ]
          : kind === "strings" || kind === "pad" || kind === "brass" || kind === "organ"
            ? [
                [1, 1],
                [2, 0.4],
                [3, 0.18],
                [4, 0.08],
              ]
            : [
                [1, 1],
                [2, 0.32],
                [3, 0.12],
                [5, 0.05],
              ];
      for (const [mult, amp] of partials) {
        const osc = this.ctx.createOscillator();
        const g = this.ctx.createGain();
        osc.type = kind === "reed" || kind === "brass" ? "sawtooth" : "sine";
        osc.frequency.setValueAtTime(freq * mult, time);
        const peak = Math.max(0.001, gain * profile.peak * amp);
        g.gain.setValueAtTime(0.0001, time);
        g.gain.exponentialRampToValueAtTime(peak, time + Math.max(0.008, profile.attack));
        g.gain.exponentialRampToValueAtTime(0.0001, time + hold / Math.sqrt(mult));
        if (profile.filterHz) {
          const filter = this.ctx.createBiquadFilter();
          filter.type = "lowpass";
          filter.frequency.setValueAtTime(profile.filterHz, time);
          osc.connect(filter);
          filter.connect(g);
        } else {
          osc.connect(g);
        }
        g.connect(panner);
        osc.start(time);
        osc.stop(time + hold + 0.08);
      }
      return;
    }

    const osc = this.ctx.createOscillator();
    const g = this.ctx.createGain();
    osc.type = profile.wave;
    osc.frequency.setValueAtTime(freq, time);
    g.gain.setValueAtTime(0.0001, time);
    g.gain.exponentialRampToValueAtTime(Math.max(0.001, gain * profile.peak), time + profile.attack);
    g.gain.exponentialRampToValueAtTime(0.0001, time + hold);

    if (profile.filterHz) {
      const filter = this.ctx.createBiquadFilter();
      filter.type = profile.filterType ?? "lowpass";
      filter.frequency.setValueAtTime(profile.filterHz, time);
      if (profile.filterQ) filter.Q.setValueAtTime(profile.filterQ, time);
      osc.connect(filter);
      filter.connect(g);
    } else {
      osc.connect(g);
    }
    g.connect(panner);
    osc.start(time);
    osc.stop(time + hold + 0.05);
  }

  private attachFx(node: AudioNode, delayAmt: number, reverbAmt: number) {
    if (!this.ctx || !this.master) return;
    if (delayAmt > 0.02) {
      const delay = this.ctx.createDelay(0.5);
      const dg = this.ctx.createGain();
      delay.delayTime.value = 0.22;
      dg.gain.value = Math.min(0.55, delayAmt * 0.45);
      node.connect(delay);
      delay.connect(dg);
      dg.connect(this.master);
    }
    if (reverbAmt > 0.02) {
      const d1 = this.ctx.createDelay(0.4);
      const d2 = this.ctx.createDelay(0.4);
      const rg = this.ctx.createGain();
      d1.delayTime.value = 0.08;
      d2.delayTime.value = 0.13;
      rg.gain.value = Math.min(0.4, reverbAmt * 0.35);
      node.connect(d1);
      d1.connect(d2);
      d2.connect(rg);
      rg.connect(this.master);
    }
  }

  private voiceProfile(kind: InstrumentKind): {
    wave: OscillatorType;
    peak: number;
    dur: number;
    attack: number;
    filterHz?: number;
    filterType?: BiquadFilterType;
    filterQ?: number;
  } {
    switch (kind) {
      case "epiano":
        return { wave: "triangle", peak: 0.26, dur: 0.55, attack: 0.01, filterHz: 2200 };
      case "organ":
        return { wave: "sine", peak: 0.22, dur: 0.7, attack: 0.02, filterHz: 3200 };
      case "clav":
        return { wave: "triangle", peak: 0.2, dur: 0.55, attack: 0.01, filterHz: 2400 };
      case "guitar":
        return { wave: "sawtooth", peak: 0.2, dur: 0.65, attack: 0.012, filterHz: 2200 };
      case "brass":
        return { wave: "sawtooth", peak: 0.18, dur: 0.7, attack: 0.05, filterHz: 1600 };
      case "strings":
      case "pad":
        return { wave: "sawtooth", peak: 0.12, dur: 1.4, attack: 0.12, filterHz: 1100 };
      case "flute":
        return { wave: "sine", peak: 0.2, dur: 0.55, attack: 0.04, filterHz: 4500 };
      case "reed":
        return { wave: "sawtooth", peak: 0.16, dur: 0.5, attack: 0.03, filterHz: 1800 };
      case "perc":
        return { wave: "triangle", peak: 0.28, dur: 0.35, attack: 0.005, filterHz: 1200 };
      case "bass":
        return { wave: "triangle", peak: 0.3, dur: 0.45, attack: 0.01, filterHz: 500 };
      case "lead":
      case "gm":
      case "saw":
        return { wave: "sawtooth", peak: 0.24, dur: 0.28, attack: 0.01, filterHz: 2000 };
      case "sine":
        return { wave: "sine", peak: 0.26, dur: 0.3, attack: 0.01 };
      case "bell":
        return { wave: "sine", peak: 0.22, dur: 0.9, attack: 0.005 };
      case "piano":
      default:
        return { wave: "triangle", peak: 0.24, dur: 0.85, attack: 0.008, filterHz: 3200 };
    }
  }

  private playDrum(note: number, time: number, gain: number, pan = 0) {
    if (!this.ctx || !this.master) return;
    const panner = this.ctx.createStereoPanner();
    panner.pan.setValueAtTime(Math.max(-1, Math.min(1, pan)), time);
    panner.connect(this.master);
    // GM-ish: 36 kick, 38 snare, 42 closed hat, 46 open hat, 49 crash, 45 low tom
    if (note === 36) {
      const osc = this.ctx.createOscillator();
      const g = this.ctx.createGain();
      osc.type = "sine";
      osc.frequency.setValueAtTime(140, time);
      osc.frequency.exponentialRampToValueAtTime(40, time + 0.12);
      g.gain.setValueAtTime(gain * 0.9, time);
      g.gain.exponentialRampToValueAtTime(0.0001, time + 0.2);
      osc.connect(g);
      g.connect(panner);
      osc.start(time);
      osc.stop(time + 0.22);
    } else if (note === 38 || note === 40) {
      const bufferSize = Math.floor(this.ctx.sampleRate * 0.12);
      const buffer = this.ctx.createBuffer(1, bufferSize, this.ctx.sampleRate);
      const data = buffer.getChannelData(0);
      for (let i = 0; i < bufferSize; i++) data[i] = Math.random() * 2 - 1;
      const src = this.ctx.createBufferSource();
      src.buffer = buffer;
      const filter = this.ctx.createBiquadFilter();
      filter.type = "bandpass";
      filter.frequency.value = 1800;
      const g = this.ctx.createGain();
      g.gain.setValueAtTime(gain * 0.55, time);
      g.gain.exponentialRampToValueAtTime(0.0001, time + 0.12);
      src.connect(filter);
      filter.connect(g);
      g.connect(panner);
      src.start(time);
      src.stop(time + 0.12);
    } else if (note === 42 || note === 44 || note === 46) {
      const bufferSize = Math.floor(this.ctx.sampleRate * (note === 46 ? 0.25 : 0.05));
      const buffer = this.ctx.createBuffer(1, bufferSize, this.ctx.sampleRate);
      const data = buffer.getChannelData(0);
      for (let i = 0; i < bufferSize; i++) data[i] = Math.random() * 2 - 1;
      const src = this.ctx.createBufferSource();
      src.buffer = buffer;
      const filter = this.ctx.createBiquadFilter();
      filter.type = "highpass";
      filter.frequency.value = 7000;
      const g = this.ctx.createGain();
      g.gain.setValueAtTime(gain * 0.25, time);
      g.gain.exponentialRampToValueAtTime(0.0001, time + (note === 46 ? 0.25 : 0.05));
      src.connect(filter);
      filter.connect(g);
      g.connect(panner);
      src.start(time);
      src.stop(time + (note === 46 ? 0.25 : 0.05));
    } else if (note === 49 || note === 51) {
      const osc = this.ctx.createOscillator();
      const g = this.ctx.createGain();
      osc.type = "triangle";
      osc.frequency.value = 500;
      g.gain.setValueAtTime(gain * 0.3, time);
      g.gain.exponentialRampToValueAtTime(0.0001, time + 0.8);
      osc.connect(g);
      g.connect(panner);
      osc.start(time);
      osc.stop(time + 0.85);
    } else {
      // tom / misc
      const osc = this.ctx.createOscillator();
      const g = this.ctx.createGain();
      osc.type = "sine";
      osc.frequency.setValueAtTime(180, time);
      osc.frequency.exponentialRampToValueAtTime(80, time + 0.15);
      g.gain.setValueAtTime(gain * 0.45, time);
      g.gain.exponentialRampToValueAtTime(0.0001, time + 0.18);
      osc.connect(g);
      g.connect(panner);
      osc.start(time);
      osc.stop(time + 0.2);
    }
  }

  /** Offline bounce of currently launched clips for `bars` bars. */
  async bounceWav(bars = 8): Promise<Blob> {
    const sampleRate = 44100;
    const beats = bars * 4;
    const duration = (beats * 60) / this.project.tempoBpm;
    const offline = new OfflineAudioContext(2, Math.ceil(sampleRate * duration), sampleRate);
    const master = offline.createGain();
    master.gain.value = this.project.masterVolume;
    master.connect(offline.destination);

    const secondsPerBeat = 60 / this.project.tempoBpm;
    const steps = Math.floor(beats * 4);
    const anySolo = this.project.tracks.some((t) => t.solo);

    // Temporarily use offline context for scheduling by duplicating synth logic
    const playNoteOffline = (kind: InstrumentKind, note: number, time: number, trackVol: number) => {
      const gain = trackVol * instrumentGain(kind) * this.project.masterVolume;
      if (kind === "kit" || kind === "hit" || kind.startsWith("kit-")) {
        // simplified kick/snare/hat for offline
        if (note === 36) {
          const osc = offline.createOscillator();
          const g = offline.createGain();
          osc.frequency.setValueAtTime(140, time);
          osc.frequency.exponentialRampToValueAtTime(40, time + 0.12);
          g.gain.setValueAtTime(gain * 0.9, time);
          g.gain.exponentialRampToValueAtTime(0.0001, time + 0.2);
          osc.connect(g);
          g.connect(master);
          osc.start(time);
          osc.stop(time + 0.22);
        } else {
          const bufferSize = Math.floor(sampleRate * 0.08);
          const buffer = offline.createBuffer(1, bufferSize, sampleRate);
          const data = buffer.getChannelData(0);
          for (let i = 0; i < bufferSize; i++) data[i] = Math.random() * 2 - 1;
          const src = offline.createBufferSource();
          src.buffer = buffer;
          const g = offline.createGain();
          g.gain.setValueAtTime(gain * 0.35, time);
          g.gain.exponentialRampToValueAtTime(0.0001, time + 0.08);
          src.connect(g);
          g.connect(master);
          src.start(time);
          src.stop(time + 0.08);
        }
        return;
      }
      const profile = this.voiceProfile(kind);
      const osc = offline.createOscillator();
      const g = offline.createGain();
      osc.type = profile.wave;
      osc.frequency.setValueAtTime(midiToHz(note), time);
      g.gain.setValueAtTime(0.0001, time);
      g.gain.exponentialRampToValueAtTime(Math.max(0.001, gain * profile.peak), time + profile.attack);
      g.gain.exponentialRampToValueAtTime(0.0001, time + profile.dur);
      osc.connect(g);
      g.connect(master);
      osc.start(time);
      osc.stop(time + profile.dur + 0.05);
    };

    for (let step = 0; step < steps; step++) {
      const time = step * secondsPerBeat * 0.25;
      for (const track of this.project.tracks) {
        if (track.muted || (anySolo && !track.solo)) continue;
        const clip = this.activeClip(track);
        if (!clip) continue;
        const len = Math.max(1, Math.floor(clip.lengthBeats * 4));
        const local = step % len;
        for (const note of this.hitsForStep(clip, local)) {
          if (note > 0) playNoteOffline(track.instrument, note, time, track.volume);
        }
      }
    }

    const rendered = await offline.startRendering();
    return audioBufferToWav(rendered);
  }
}

function audioBufferToWav(buffer: AudioBuffer): Blob {
  const numChan = buffer.numberOfChannels;
  const sampleRate = buffer.sampleRate;
  const format = 1;
  const bitDepth = 16;
  const samples = buffer.length;
  const blockAlign = (numChan * bitDepth) / 8;
  const byteRate = sampleRate * blockAlign;
  const dataSize = samples * blockAlign;
  const ab = new ArrayBuffer(44 + dataSize);
  const view = new DataView(ab);
  const writeStr = (off: number, str: string) => {
    for (let i = 0; i < str.length; i++) view.setUint8(off + i, str.charCodeAt(i));
  };
  writeStr(0, "RIFF");
  view.setUint32(4, 36 + dataSize, true);
  writeStr(8, "WAVE");
  writeStr(12, "fmt ");
  view.setUint32(16, 16, true);
  view.setUint16(20, format, true);
  view.setUint16(22, numChan, true);
  view.setUint32(24, sampleRate, true);
  view.setUint32(28, byteRate, true);
  view.setUint16(32, blockAlign, true);
  view.setUint16(34, bitDepth, true);
  writeStr(36, "data");
  view.setUint32(40, dataSize, true);

  const channels: Float32Array[] = [];
  for (let c = 0; c < numChan; c++) channels.push(buffer.getChannelData(c));
  let offset = 44;
  for (let i = 0; i < samples; i++) {
    for (let c = 0; c < numChan; c++) {
      const s = Math.max(-1, Math.min(1, channels[c][i] ?? 0));
      view.setInt16(offset, s < 0 ? s * 0x8000 : s * 0x7fff, true);
      offset += 2;
    }
  }
  return new Blob([ab], { type: "audio/wav" });
}
