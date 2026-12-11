import { App } from "@capacitor/app";
import { Haptics, ImpactStyle } from "@capacitor/haptics";
import { StatusBar, Style } from "@capacitor/status-bar";
import { MobileEngine } from "./audio/engine";
import {
  INSTRUMENTS,
  addScene,
  addTrack,
  createDemoProject,
  type Clip,
  type InstrumentKind,
  type Project,
} from "./project";

const root = document.querySelector<HTMLDivElement>("#app")!;
let project: Project = createDemoProject();
const engine = new MobileEngine(project);

type TabId = "session" | "editor" | "levels";

let tab: TabId = "session";
let selected: { track: number; scene: number } | null = { track: 0, scene: 0 };
let currentStep = 0;
let statusMsg = "Launch clips, hit Play — full session DAW on your phone.";
let statusError = false;
let menuOpen = false;

const TAB_LABEL: Record<TabId, string> = {
  session: "Session",
  editor: "Clip",
  levels: "Levels",
};

async function tap() {
  try {
    await Haptics.impact({ style: ImpactStyle.Light });
  } catch {
    /* web */
  }
}

function selectedClip(): Clip | null {
  if (!selected) return null;
  return project.tracks[selected.track]?.clips[selected.scene] ?? null;
}

function setStatus(msg: string, error = false) {
  statusMsg = msg;
  statusError = error;
}

function render() {
  const clip = selectedClip();
  document.body.classList.toggle("menu-open", menuOpen);
  root.innerHTML = `
    <header class="topbar">
      <div class="topbar-brand">
        <p class="kicker">Mobile DAW · v0.2.2 · ${TAB_LABEL[tab]}</p>
        <h1>Neon Signal Records</h1>
      </div>
      <button
        type="button"
        class="menu-toggle ${menuOpen ? "is-open" : ""}"
        data-act="menu-toggle"
        aria-label="${menuOpen ? "Close menu" : "Open menu"}"
        aria-expanded="${menuOpen}"
        aria-controls="app-drawer"
      >
        <span></span><span></span><span></span>
      </button>
    </header>

    <button type="button" class="menu-backdrop ${menuOpen ? "is-open" : ""}" data-act="menu-close" aria-label="Close menu"></button>
    <aside id="app-drawer" class="drawer ${menuOpen ? "is-open" : ""}" aria-hidden="${!menuOpen}">
      <div class="drawer-head">
        <div>
          <p class="kicker">Menu</p>
          <strong>${project.name}</strong>
        </div>
        <button type="button" class="btn btn-ghost" data-act="menu-close" aria-label="Close">Close</button>
      </div>
      <nav class="drawer-nav" aria-label="Views">
        <button type="button" class="btn ${tab === "session" ? "btn-primary" : "btn-ghost"}" data-tab="session">Session</button>
        <button type="button" class="btn ${tab === "editor" ? "btn-primary" : "btn-ghost"}" data-tab="editor">Clip editor</button>
        <button type="button" class="btn ${tab === "levels" ? "btn-primary" : "btn-ghost"}" data-tab="levels">Levels</button>
      </nav>
      <div class="drawer-section">
        <h2>Project</h2>
        <button type="button" class="btn btn-ghost" data-act="add-track">Add track</button>
        <button type="button" class="btn btn-ghost" data-act="add-scene">Add scene</button>
        <button type="button" class="btn btn-ghost" data-act="bounce">Bounce WAV</button>
        <button type="button" class="btn btn-ghost" data-act="reset-demo">Reset demo</button>
      </div>
      <p class="drawer-note">Session, clip edit, levels, and bounce run on your phone. Desktop still has SoundFonts and hardware MIDI.</p>
    </aside>

    <div class="transport-bar">
      <div class="transport">
        <button type="button" class="btn ${engine.isPlaying ? "btn-ghost is-on" : "btn-primary"}" data-act="play">${engine.isPlaying ? "Pause" : "Play"}</button>
        <button type="button" class="btn btn-ghost" data-act="stop">Stop</button>
        <button type="button" class="btn btn-ghost" data-act="scene-launch">Launch scene</button>
      </div>
      <div class="transport-meta">
        <label><span>Tempo</span><input type="range" min="60" max="180" value="${project.tempoBpm}" data-act="tempo" /><span id="tempo-val">${project.tempoBpm}</span></label>
        <label><span>Master</span><input type="range" min="0" max="100" value="${Math.round(project.masterVolume * 100)}" data-act="master" /><span>${Math.round(project.masterVolume * 100)}</span></label>
      </div>
      <p class="status ${statusError ? "error" : ""}">${statusMsg}</p>
    </div>

    <main class="main">
      ${tab === "session" ? renderSession() : ""}
      ${tab === "editor" ? renderEditor(clip) : ""}
      ${tab === "levels" ? renderLevels() : ""}
    </main>
  `;

  bind();
}

function shortSceneName(name: string): string {
  // "Am — Intro" → "Am"
  const part = name.split(/[—-]/)[0]?.trim();
  return part || name;
}

function shortClipName(name: string): string {
  return name.replace(/\s+/g, " ").trim();
}

function renderSession(): string {
  const sceneCount = Math.max(1, project.scenes.length);
  const head = `
    <div class="session-row" style="--scene-count:${sceneCount}">
      <div class="track-label"><strong>Trk</strong></div>
      ${project.scenes
        .map(
          (s, si) =>
            `<button type="button" class="scene-head" data-launch-scene="${si}" title="${escapeAttr(s.name)}"><span class="scene-short">${escapeAttr(shortSceneName(s.name))}</span><span class="scene-full">${escapeAttr(s.name)}</span></button>`,
        )
        .join("")}
    </div>`;

  const rows = project.tracks
    .map((track, ti) => {
      const cells = track.clips
        .map((clip, si) => {
          const selectedCls =
            selected?.track === ti && selected?.scene === si ? "is-selected" : "";
          const playingCls = clip.playing ? "is-playing" : "";
          const emptyCls = clip.kind === "empty" ? "is-empty" : "";
          const steps = clip.kind === "empty" ? "·" : String(clip.notes.length || clip.poly.length);
          return `<button type="button" class="clip-cell ${playingCls} ${selectedCls} ${emptyCls}" style="--clip:${clip.color}" data-clip="${ti}:${si}" title="${escapeAttr(clip.name)}">
            <strong>${escapeAttr(shortClipName(clip.name))}</strong>
            <span>${steps}</span>
          </button>`;
        })
        .join("");
      return `<div class="session-row" style="--scene-count:${sceneCount}">
        <div class="track-label" title="${escapeAttr(track.name)}"><strong>${escapeAttr(track.name)}</strong></div>
        ${cells}
      </div>`;
    })
    .join("");

  return `<section class="panel session-panel">
    <h2>Session</h2>
    <div class="session-fit"><div class="session-grid">${head}${rows}</div></div>
  </section>`;
}

function renderEditor(clip: Clip | null): string {
  if (!clip || !selected) {
    return `<section class="panel"><h2>Clip editor</h2><p class="status">Select a clip in Session.</p></section>`;
  }
  const track = project.tracks[selected.track]!;
  const steps = clip.poly.length
    ? clip.poly.map((p) => (p[0] ?? 0))
    : clip.notes.length
      ? clip.notes
      : Array(8).fill(0);
  while (steps.length < 8) steps.push(0);

  return `<section class="panel">
    <h2>Clip · ${track.name} / ${project.scenes[selected.scene]?.name ?? ""}</h2>
    <div class="editor-tools" style="margin-top:0">
      <input type="text" data-act="clip-name" value="${escapeAttr(clip.name)}" aria-label="Clip name" />
      <select data-act="clip-inst" aria-label="Instrument">
        ${INSTRUMENTS.map((i) => `<option value="${i.id}" ${clip.instrument === i.id ? "selected" : ""}>${i.label}</option>`).join("")}
      </select>
    </div>
    <p class="kicker" style="margin:0.75rem 0 0.4rem">Steps · tap to cycle note</p>
    <div class="editor-steps">
      ${steps
        .slice(0, 8)
        .map((n, i) => {
          const now = engine.isPlaying && currentStep % 8 === i ? "is-now" : "";
          return `<button type="button" class="step ${n ? "is-on" : ""} ${now}" data-step="${i}">${n || "·"}</button>`;
        })
        .join("")}
    </div>
    <div class="editor-tools row">
      <button type="button" class="btn btn-ghost" data-act="clear-clip">Clear</button>
      <button type="button" class="btn btn-primary" data-act="launch-selected">Launch clip</button>
    </div>
  </section>`;
}

function renderLevels(): string {
  return `<section class="panel">
    <h2>Levels</h2>
    <div class="levels">
      ${project.tracks
        .map(
          (t, i) => `<div class="level-row">
          <div class="level-row-top">
            <strong>${t.name}</strong>
            <div class="level-actions">
              <button type="button" class="chip ${t.muted ? "is-on" : ""}" data-mute="${i}">Mute</button>
              <button type="button" class="chip ${t.solo ? "is-on" : ""}" data-solo="${i}">Solo</button>
            </div>
          </div>
          <input type="range" min="0" max="100" value="${Math.round(t.volume * 100)}" data-vol="${i}" aria-label="${t.name} volume" />
        </div>`,
        )
        .join("")}
    </div>
  </section>`;
}

function escapeAttr(s: string): string {
  return s.replace(/"/g, "&quot;");
}

function closeMenu() {
  menuOpen = false;
}

function bind() {
  root.querySelectorAll<HTMLElement>('[data-act="menu-toggle"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      menuOpen = !menuOpen;
      render();
    });
  });

  root.querySelectorAll<HTMLElement>('[data-act="menu-close"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      closeMenu();
      render();
    });
  });

  root.querySelectorAll<HTMLElement>("[data-tab]").forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      tab = el.getAttribute("data-tab") as TabId;
      closeMenu();
      render();
    });
  });

  root.querySelector<HTMLElement>('[data-act="play"]')?.addEventListener("click", async () => {
    await tap();
    try {
      if (engine.isPlaying) {
        engine.stop();
        setStatus("Stopped.");
      } else {
        // If nothing launched, launch scene 0
        if (!project.tracks.some((t) => t.clips.some((c) => c.playing))) {
          engine.launchScene(0);
        }
        await engine.play();
        setStatus("Playing session…");
      }
      render();
    } catch (e) {
      setStatus(e instanceof Error ? e.message : "Audio failed", true);
      render();
    }
  });

  root.querySelector<HTMLElement>('[data-act="stop"]')?.addEventListener("click", async () => {
    await tap();
    engine.stop();
    setStatus("Stopped.");
    render();
  });

  root.querySelector<HTMLElement>('[data-act="scene-launch"]')?.addEventListener("click", async () => {
    await tap();
    const si = selected?.scene ?? 0;
    engine.launchScene(si);
    setStatus(`Launched scene: ${project.scenes[si]?.name ?? si}`);
    if (!engine.isPlaying) {
      await engine.play();
    }
    render();
  });

  root.querySelectorAll<HTMLElement>('[data-act="bounce"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      try {
        if (!project.tracks.some((t) => t.clips.some((c) => c.playing))) {
          engine.launchScene(selected?.scene ?? 0);
        }
        closeMenu();
        setStatus("Bouncing WAV…");
        render();
        const blob = await engine.bounceWav(8);
        const url = URL.createObjectURL(blob);
        const a = document.createElement("a");
        a.href = url;
        a.download = "neon-signal-bounce.wav";
        a.click();
        URL.revokeObjectURL(url);
        setStatus("Bounce ready — WAV downloaded/shared.");
        render();
      } catch (e) {
        setStatus(e instanceof Error ? e.message : "Bounce failed", true);
        render();
      }
    });
  });

  root.querySelector<HTMLInputElement>('[data-act="tempo"]')?.addEventListener("input", (ev) => {
    const v = Number((ev.target as HTMLInputElement).value);
    project.tempoBpm = v;
    engine.setProject(project);
    const label = root.querySelector("#tempo-val");
    if (label) label.textContent = String(v);
  });

  root.querySelector<HTMLInputElement>('[data-act="master"]')?.addEventListener("input", (ev) => {
    project.masterVolume = Number((ev.target as HTMLInputElement).value) / 100;
    engine.setProject(project);
  });

  root.querySelectorAll<HTMLElement>("[data-launch-scene]").forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      const si = Number(el.getAttribute("data-launch-scene"));
      selected = { track: selected?.track ?? 0, scene: si };
      engine.launchScene(si);
      setStatus(`Scene launched: ${project.scenes[si]?.name}`);
      if (!engine.isPlaying) await engine.play();
      render();
    });
  });

  root.querySelectorAll<HTMLElement>("[data-clip]").forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      const [ti, si] = (el.getAttribute("data-clip") ?? "0:0").split(":").map(Number);
      selected = { track: ti, scene: si };
      engine.launchClip(ti, si);
      setStatus(`Clip: ${project.tracks[ti]?.clips[si]?.name}`);
      render();
    });
  });

  root.querySelectorAll<HTMLElement>('[data-act="add-track"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      addTrack(project, `Track ${project.tracks.length + 1}`, "sine");
      engine.setProject(project);
      setStatus("Track added.");
      closeMenu();
      tab = "session";
      render();
    });
  });

  root.querySelectorAll<HTMLElement>('[data-act="add-scene"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      addScene(project, `Scene ${project.scenes.length + 1}`);
      engine.setProject(project);
      setStatus("Scene added.");
      closeMenu();
      tab = "session";
      render();
    });
  });

  root.querySelectorAll<HTMLElement>('[data-act="reset-demo"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      engine.stop();
      project = createDemoProject();
      engine.setProject(project);
      selected = { track: 0, scene: 0 };
      setStatus("Demo project restored.");
      closeMenu();
      tab = "session";
      render();
    });
  });

  root.querySelectorAll<HTMLElement>("[data-step]").forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      const clip = selectedClip();
      if (!clip || !selected) return;
      const i = Number(el.getAttribute("data-step"));
      // Prefer mono notes editor; clear poly when editing
      if (clip.poly.length) {
        clip.notes = clip.poly.map((p) => p[0] ?? 0);
        clip.poly = [];
      }
      while (clip.notes.length < 8) clip.notes.push(0);
      const scale = [0, 36, 38, 42, 45, 48, 52, 57, 60, 64, 67, 69, 72];
      const cur = clip.notes[i] ?? 0;
      const idx = scale.indexOf(cur);
      clip.notes[i] = scale[(idx + 1) % scale.length] ?? 0;
      clip.kind = clip.notes.some((n) => n > 0) ? "midi" : "empty";
      if (clip.kind === "midi" && clip.name === "Empty") clip.name = "Clip";
      render();
    });
  });

  root.querySelector<HTMLInputElement>('[data-act="clip-name"]')?.addEventListener("change", (ev) => {
    const clip = selectedClip();
    if (clip) clip.name = (ev.target as HTMLInputElement).value || clip.name;
  });

  root.querySelector<HTMLSelectElement>('[data-act="clip-inst"]')?.addEventListener("change", (ev) => {
    const clip = selectedClip();
    const track = selected ? project.tracks[selected.track] : null;
    const val = (ev.target as HTMLSelectElement).value as InstrumentKind;
    if (clip) clip.instrument = val;
    if (track) track.instrument = val;
  });

  root.querySelector<HTMLElement>('[data-act="clear-clip"]')?.addEventListener("click", async () => {
    await tap();
    const clip = selectedClip();
    if (!clip) return;
    clip.notes = [];
    clip.poly = [];
    clip.kind = "empty";
    clip.name = "Empty";
    clip.playing = false;
    render();
  });

  root.querySelector<HTMLElement>('[data-act="launch-selected"]')?.addEventListener("click", async () => {
    await tap();
    if (!selected) return;
    engine.launchClip(selected.track, selected.scene);
    if (!engine.isPlaying) await engine.play();
    setStatus("Clip launched.");
    render();
  });

  root.querySelectorAll<HTMLInputElement>("[data-vol]").forEach((el) => {
    el.addEventListener("input", () => {
      const i = Number(el.getAttribute("data-vol"));
      const t = project.tracks[i];
      if (t) t.volume = Number(el.value) / 100;
      engine.setProject(project);
    });
  });

  root.querySelectorAll<HTMLElement>("[data-mute]").forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      const i = Number(el.getAttribute("data-mute"));
      const t = project.tracks[i];
      if (t) t.muted = !t.muted;
      render();
    });
  });

  root.querySelectorAll<HTMLElement>("[data-solo]").forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      const i = Number(el.getAttribute("data-solo"));
      const t = project.tracks[i];
      if (t) t.solo = !t.solo;
      render();
    });
  });
}

engine.setOnStep((step) => {
  currentStep = step;
  // Light update of step highlight without full re-render when on editor
  if (tab === "editor") {
    root.querySelectorAll<HTMLElement>("[data-step]").forEach((el) => {
      const i = Number(el.getAttribute("data-step"));
      el.classList.toggle("is-now", step % 8 === i);
    });
  }
});

void (async () => {
  try {
    await StatusBar.setStyle({ style: Style.Dark });
    await StatusBar.setBackgroundColor({ color: "#07010f" });
  } catch {
    /* browser */
  }
  try {
    App.addListener("appStateChange", ({ isActive }) => {
      if (!isActive && engine.isPlaying) {
        engine.stop();
        setStatus("Paused in background.");
        render();
      }
    });
  } catch {
    /* browser */
  }
})();

render();
