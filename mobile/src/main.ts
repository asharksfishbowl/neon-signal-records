import { App } from "@capacitor/app";
import { Haptics, ImpactStyle } from "@capacitor/haptics";
import { StatusBar, Style } from "@capacitor/status-bar";

const SCENES = [
  { id: "am", name: "Am — Intro", start: 0, accent: "#b967ff" },
  { id: "f", name: "F — Drive", start: 4, accent: "#9a4de8" },
  { id: "c", name: "C — Chorus", start: 8, accent: "#ff8ad8" },
  { id: "g", name: "G — Breakdown", start: 12, accent: "#2de2e6" },
] as const;

const SCENE_LEN = 4;
const TOTAL = 16;

const audio = new Audio("./audio/progression.wav");
audio.preload = "auto";

const playBtn = document.querySelector<HTMLButtonElement>("#play-btn")!;
const stopBtn = document.querySelector<HTMLButtonElement>("#stop-btn")!;
const seek = document.querySelector<HTMLInputElement>("#seek")!;
const timeCur = document.querySelector<HTMLSpanElement>("#time-cur")!;
const timeDur = document.querySelector<HTMLSpanElement>("#time-dur")!;
const nowPlaying = document.querySelector<HTMLParagraphElement>("#now-playing")!;
const sceneGrid = document.querySelector<HTMLDivElement>("#scene-grid")!;

let activeScene = 0;
let seeking = false;

function fmt(sec: number): string {
  const s = Math.max(0, Math.floor(sec));
  const m = Math.floor(s / 60);
  const r = s % 60;
  return `${m}:${r.toString().padStart(2, "0")}`;
}

function sceneAt(t: number): number {
  return Math.min(SCENES.length - 1, Math.floor(t / SCENE_LEN));
}

function syncSceneUI(idx: number) {
  activeScene = idx;
  const scene = SCENES[idx];
  nowPlaying.textContent = audio.paused
    ? `Ready · ${scene.name}`
    : `Playing · ${scene.name}`;
  sceneGrid.querySelectorAll<HTMLButtonElement>(".scene-pad").forEach((btn, i) => {
    btn.classList.toggle("is-active", i === idx);
  });
}

function setPlayingUI(playing: boolean) {
  playBtn.textContent = playing ? "Pause" : "Play";
  playBtn.classList.toggle("btn-primary", !playing);
  playBtn.classList.toggle("is-active", playing);
  playBtn.classList.toggle("btn-ghost", playing);
}

async function tap() {
  try {
    await Haptics.impact({ style: ImpactStyle.Light });
  } catch {
    /* web / unsupported */
  }
}

async function togglePlay() {
  await tap();
  if (audio.paused) {
    try {
      await audio.play();
      setPlayingUI(true);
      syncSceneUI(sceneAt(audio.currentTime));
    } catch (err) {
      nowPlaying.textContent =
        err instanceof Error ? `Playback blocked: ${err.message}` : "Playback blocked";
    }
  } else {
    audio.pause();
    setPlayingUI(false);
    syncSceneUI(sceneAt(audio.currentTime));
  }
}

async function stop() {
  await tap();
  audio.pause();
  audio.currentTime = 0;
  setPlayingUI(false);
  syncSceneUI(0);
  seek.value = "0";
  timeCur.textContent = "0:00";
}

async function jumpToScene(idx: number) {
  await tap();
  audio.currentTime = SCENES[idx].start;
  syncSceneUI(idx);
  seek.value = String(Math.round((SCENES[idx].start / TOTAL) * 1000));
  timeCur.textContent = fmt(SCENES[idx].start);
  if (audio.paused) {
    try {
      await audio.play();
      setPlayingUI(true);
    } catch {
      /* ignore */
    }
  }
}

function onTimeUpdate() {
  if (seeking) return;
  const t = audio.currentTime;
  const dur = Number.isFinite(audio.duration) && audio.duration > 0 ? audio.duration : TOTAL;
  seek.value = String(Math.round((t / dur) * 1000));
  timeCur.textContent = fmt(t);
  timeDur.textContent = fmt(dur);
  const idx = sceneAt(t);
  if (idx !== activeScene) syncSceneUI(idx);
}

SCENES.forEach((scene, idx) => {
  const btn = document.createElement("button");
  btn.type = "button";
  btn.className = "scene-pad";
  btn.style.setProperty("--accent", scene.accent);
  btn.innerHTML = `<strong>${scene.name.split("—")[0].trim()}</strong><span>${scene.name}</span>`;
  btn.addEventListener("click", () => void jumpToScene(idx));
  sceneGrid.appendChild(btn);
});

playBtn.addEventListener("click", () => void togglePlay());
stopBtn.addEventListener("click", () => void stop());

seek.addEventListener("pointerdown", () => {
  seeking = true;
});
seek.addEventListener("pointerup", () => {
  seeking = false;
});
seek.addEventListener("input", () => {
  const dur = Number.isFinite(audio.duration) && audio.duration > 0 ? audio.duration : TOTAL;
  const t = (Number(seek.value) / 1000) * dur;
  audio.currentTime = t;
  timeCur.textContent = fmt(t);
  syncSceneUI(sceneAt(t));
});

audio.addEventListener("timeupdate", onTimeUpdate);
audio.addEventListener("loadedmetadata", () => {
  const dur = Number.isFinite(audio.duration) && audio.duration > 0 ? audio.duration : TOTAL;
  timeDur.textContent = fmt(dur);
});
audio.addEventListener("ended", () => {
  setPlayingUI(false);
  syncSceneUI(0);
  seek.value = "0";
  timeCur.textContent = "0:00";
});

syncSceneUI(0);
setPlayingUI(false);

void (async () => {
  try {
    await StatusBar.setStyle({ style: Style.Dark });
    await StatusBar.setBackgroundColor({ color: "#07010f" });
  } catch {
    /* browser */
  }
  try {
    App.addListener("appStateChange", ({ isActive }) => {
      if (!isActive && !audio.paused) {
        audio.pause();
        setPlayingUI(false);
        syncSceneUI(sceneAt(audio.currentTime));
      }
    });
  } catch {
    /* browser */
  }
})();
