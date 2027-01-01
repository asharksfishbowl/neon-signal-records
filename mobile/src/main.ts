import { App } from "@capacitor/app";
import { Haptics, ImpactStyle } from "@capacitor/haptics";
import { StatusBar, Style } from "@capacitor/status-bar";
import { MobileEngine } from "./audio/engine";
import {
  connectMidi,
  disconnectMidi,
  isMidiSupported,
  listMidiInputs,
  midiConnectedName,
  midiMapPads,
  midiSelectedId,
  midiStatus,
  padCoordFromNote,
  refreshMidiAccess,
  selectMidiInput,
  setMidiHandlers,
  setMidiMapPads,
} from "./audio/midiHub";
import {
  disableSoundfont,
  ensureRealInstruments,
  setSoundfontPreferred,
  soundfontPreferred,
  soundfontReady,
  soundfontStatus,
} from "./audio/soundfont";
import {
  ARP_PATTERNS,
  GENERATE_PRESETS,
  NOTE_NAMES,
  RHYTHMS,
  ROLES,
  SCALES,
  STYLES,
  applyGenerateBand,
  applyGenerateSong,
  applyGenerateTrack,
  applyStyleDefaults,
  buildProgression,
  defaultGenerateState,
  freshSeed,
  styleById,
  styleGenre,
  type ArpPattern,
  type GenerateMode,
  type GenerateState,
  type RhythmFeel,
  type ScaleKind,
  type TrackRole,
} from "./generate";
import {
  addScene,
  addTrack,
  arrangementLengthBars,
  createDemoProject,
  createEmptyProject,
  exportProjectJson,
  importProjectJson,
  instrumentOptionsHtml,
  loadProjectLocal,
  regionAtBar,
  saveProjectLocal,
  type Clip,
  type FollowAction,
  type InstrumentKind,
  type Project,
} from "./project";
import {
  captureAppScreenshot,
  copyBlobToClipboard,
  downloadBlob,
  openFeedbackGithubIssue,
} from "./feedback";
import {
  checkForUpdates,
  formatSemVer,
  openReleasePage,
  openUpdateDownload,
  type UpdateInfo,
} from "./updates";
import { buildMidiBlob } from "./midiExport";
import { THEORY_TOPICS, TUTORIAL_TOPICS, topicById } from "./learnContent";
import { APP_VERSION, DONATE_URL, GITHUB_REPO_URL } from "./version";

const root = document.querySelector<HTMLDivElement>("#app")!;
let project: Project = loadProjectLocal() ?? createDemoProject();
let projectDirty = false;
/** One-step undo snapshot from before the last successful generate. */
let generateUndo: Project | null = null;
const engine = new MobileEngine(project);

type TabId =
  | "session"
  | "arrangement"
  | "editor"
  | "generate"
  | "theory"
  | "tutorial"
  | "piano"
  | "push"
  | "devices"
  | "levels"
  | "settings";

let tab: TabId = "session";
let selected: { track: number; scene: number } | null = { track: 0, scene: 0 };
let currentStep = 0;
let statusMsg = "Neon Signal mobile DAW — same session workflow, phone-first.";
let statusError = false;
let menuOpen = false;
let feedbackOpen = false;
let feedbackNotes = "";
let feedbackIncludeShot = true;
let updateInfo: UpdateInfo | null = null;
/** Tag dismissed via “Later” — show the banner again only for a newer tag. */
let updateDismissedTag: string | null = null;
let updateStatus = `v${APP_VERSION} — checking GitHub…`;
let updateChecking = false;
let gen: GenerateState = defaultGenerateState();
let theoryTopicId = THEORY_TOPICS[0]!.id;
let tutorialTopicId = TUTORIAL_TOPICS[0]!.id;
let pianoOctave = 4; // C of lowest visible octave (MIDI octave number)
let pianoSpan: 1 | 2 = 1;
/** `null` = follow armed / selected track (desktop "Follow playing track"). */
let pianoGuidePin: number | null = null;
let pianoRecord = true;
let pianoHeld: number | null = null;
let settingsQuantize = project.launchQuantize;
let theoryHearToken = 0;

function markDirty() {
  projectDirty = true;
}

function persistProject(download: boolean) {
  saveProjectLocal(project);
  if (download) {
    const blob = new Blob([exportProjectJson(project)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `${project.name.replace(/\s+/g, "-").toLowerCase() || "untitled"}.nsr.json`;
    a.click();
    URL.revokeObjectURL(url);
  }
  projectDirty = false;
}

const TAB_LABEL: Record<TabId, string> = {
  session: "Session",
  arrangement: "Arrangement",
  editor: "Clip",
  generate: "Generate",
  theory: "Theory",
  tutorial: "Tutorial",
  piano: "Piano",
  push: "Push",
  devices: "Devices",
  levels: "Levels",
  settings: "Settings",
};

const NAV_ITEMS: { id: TabId; label: string; group: string }[] = [
  { id: "session", label: "Session", group: "Views" },
  { id: "arrangement", label: "Arrangement", group: "Views" },
  { id: "editor", label: "Clip editor", group: "Views" },
  { id: "generate", label: "Generate", group: "Views" },
  { id: "theory", label: "Music theory", group: "Learn" },
  { id: "tutorial", label: "How it works", group: "Learn" },
  { id: "piano", label: "Piano guide", group: "Play" },
  { id: "push", label: "Virtual Push", group: "Play" },
  { id: "devices", label: "Device rack", group: "Mix" },
  { id: "levels", label: "Levels", group: "Mix" },
  { id: "settings", label: "Settings", group: "Mix" },
];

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

function appContextLine(): string {
  const style = STYLES.find((s) => s.id === gen.styleId);
  return `tab=${tab} · style=${style?.label ?? gen.styleId} · seed=${gen.seed} · root=${gen.root} · chords=${gen.chordCount} · steps=${gen.stepsPerChord} · beats=${gen.lengthBeats} · role=${gen.role} · tracks=${project.tracks.length} · dirty=${projectDirty}`;
}

function openGenerateGithubIssue(kind: string, err: unknown) {
  const detail = err instanceof Error ? `${err.name}: ${err.message}\n${err.stack ?? ""}` : String(err);
  openFeedbackGithubIssue({
    notes: `Generate ${kind} crashed`,
    context: `${appContextLine()}\n\n${detail.slice(0, 2500)}`,
  });
}

function showUpdateBanner(): boolean {
  return !!updateInfo && updateDismissedTag !== updateInfo.tag;
}

async function runUpdateCheck(manual: boolean) {
  if (updateChecking) return;
  updateChecking = true;
  updateStatus = `v${APP_VERSION} — checking GitHub…`;
  if (manual) render();
  const result = await checkForUpdates();
  updateChecking = false;
  if (result.kind === "available") {
    const fresh = updateInfo?.tag !== result.info.tag;
    updateInfo = result.info;
    if (fresh && updateDismissedTag !== result.info.tag) {
      updateDismissedTag = null;
    }
    const mb = result.info.assetBytes / (1024 * 1024);
    updateStatus = `v${APP_VERSION} → ${result.info.tag} available (${result.info.assetName}, ${mb.toFixed(1)} MB)`;
    if (fresh || manual) {
      showToast(`Update ${result.info.tag} available`);
    }
  } else if (result.kind === "up_to_date") {
    updateInfo = null;
    updateDismissedTag = null;
    updateStatus = `v${formatSemVer(result.current)} — up to date (latest ${formatSemVer(result.latest)})`;
    if (manual) showToast("You're on the latest build");
  } else {
    updateStatus = `v${APP_VERSION} — check failed: ${result.error}`;
    if (manual) showToast(result.error, true);
  }
  render();
}

async function submitFeedback() {
  const notes = feedbackNotes.trim() || "Manual feedback from mobile";
  let screenshotFilename: string | undefined;
  let screenshotCopied = false;
  if (feedbackIncludeShot) {
    showToast("Capturing screenshot…");
    const shot = await captureAppScreenshot(root);
    if (shot) {
      downloadBlob(shot.blob, shot.filename);
      screenshotFilename = shot.filename;
      screenshotCopied = await copyBlobToClipboard(shot.blob);
      showToast(
        screenshotCopied
          ? "Screenshot saved + copied — paste into the GitHub issue if you can"
          : `Screenshot saved as ${shot.filename} — attach it on GitHub`,
      );
    } else {
      showToast("Screenshot capture failed — opening issue without it", true);
    }
  }
  openFeedbackGithubIssue({
    notes,
    context: appContextLine(),
    screenshotFilename,
    screenshotCopied,
  });
  feedbackOpen = false;
  feedbackNotes = "";
  render();
}

function snapshotProject(): Project {
  return JSON.parse(exportProjectJson(project)) as Project;
}

async function runGenerateSafe(kind: string, fn: () => void | Promise<void>) {
  const before = snapshotProject();
  try {
    await fn();
    generateUndo = before;
    return true;
  } catch (e) {
    console.error(`Generate ${kind} failed`, e);
    showToast(`Generate ${kind} crashed — opening report…`, true);
    openGenerateGithubIssue(kind, e);
    return false;
  }
}

function showToast(msg: string, error = false) {
  const host = document.getElementById("toast-host") ?? (() => {
    const el = document.createElement("div");
    el.id = "toast-host";
    el.className = "toast-host";
    document.body.appendChild(el);
    return el;
  })();
  const t = document.createElement("div");
  t.className = `toast${error ? " toast-error" : ""}`;
  t.textContent = msg;
  host.appendChild(t);
  requestAnimationFrame(() => t.classList.add("is-on"));
  window.setTimeout(() => {
    t.classList.remove("is-on");
    window.setTimeout(() => t.remove(), 280);
  }, 3200);
}

function setStatus(msg: string, error = false) {
  statusMsg = msg;
  statusError = error;
}

function escapeAttr(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/"/g, "&quot;").replace(/</g, "&lt;");
}

function shortSceneName(name: string): string {
  return name.split(/[—-]/)[0]?.trim() || name;
}

function closeMenu() {
  menuOpen = false;
}

function render() {
  document.body.classList.toggle("menu-open", menuOpen);
  settingsQuantize = project.launchQuantize;
  root.innerHTML = `
    <header class="topbar">
      <div class="topbar-brand">
        <img
          class="brand-logo"
          src="/brand/nsr-logo-40.png"
          srcset="/brand/nsr-logo-40.png 1x, /brand/nsr-logo-80.png 2x, /brand/nsr-logo-120.png 3x"
          alt=""
          width="40"
          height="40"
        />
        <div class="topbar-titles">
          <p class="kicker">Mobile DAW · v${APP_VERSION} · ${TAB_LABEL[tab]}</p>
          <h1>Neon Signal Records</h1>
        </div>
      </div>
      <div class="topbar-actions">
        ${
          updateInfo
            ? `<button type="button" class="btn btn-ghost topbar-btn" data-act="open-update" title="Update available">Update</button>`
            : ""
        }
        <button type="button" class="btn btn-ghost topbar-btn" data-act="open-feedback" title="Report an issue">Report</button>
        <button type="button" class="menu-toggle ${menuOpen ? "is-open" : ""}" data-act="menu-toggle" aria-label="${menuOpen ? "Close menu" : "Open menu"}" aria-expanded="${menuOpen}">
          <span></span><span></span><span></span>
        </button>
      </div>
    </header>
    ${
      showUpdateBanner() && updateInfo
        ? `<div class="update-banner" role="status">
        <div class="update-banner-copy">
          <strong>Update ${escapeAttr(updateInfo.tag)} available</strong>
          <span>${escapeAttr(updateInfo.assetName)} · ${(updateInfo.assetBytes / (1024 * 1024)).toFixed(1)} MB</span>
        </div>
        <div class="update-banner-actions">
          <button type="button" class="btn btn-primary" data-act="download-update">Download</button>
          <button type="button" class="btn btn-ghost" data-act="release-notes">Notes</button>
          <button type="button" class="btn btn-ghost" data-act="dismiss-update">Later</button>
        </div>
      </div>`
        : ""
    }

    <button type="button" class="menu-backdrop ${menuOpen ? "is-open" : ""}" data-act="menu-close" aria-label="Close menu"></button>
    <aside class="drawer drawer-full ${menuOpen ? "is-open" : ""}" aria-hidden="${!menuOpen}">
      <div class="drawer-head">
        <div>
          <p class="kicker">Menu</p>
          <strong>${escapeAttr(project.name)}</strong>
        </div>
        <button type="button" class="btn btn-ghost" data-act="menu-close">Close</button>
      </div>
      ${renderDrawerNav()}
      <div class="drawer-section project-actions">
        <h2>File</h2>
        <button type="button" class="btn btn-ghost" data-act="file-new">New</button>
        <button type="button" class="btn btn-ghost" data-act="file-open">Open…</button>
        <button type="button" class="btn btn-primary" data-act="file-save">Save</button>
        <button type="button" class="btn btn-ghost" data-act="file-save-as">Save As…</button>
        <button type="button" class="btn btn-ghost" data-act="file-export">Export JSON…</button>
        <button type="button" class="btn btn-ghost" data-act="bounce">Export WAV…</button>
        <button type="button" class="btn btn-ghost" data-act="file-export-midi">Export MIDI…</button>
      </div>
      <div class="drawer-section project-actions">
        <h2>Project</h2>
        <button type="button" class="btn btn-ghost" data-act="add-track">Add track</button>
        <button type="button" class="btn btn-ghost" data-act="add-scene">Add scene</button>
        <button type="button" class="btn btn-ghost" data-act="reset-demo">Reset demo</button>
      </div>
      <p class="drawer-note">Session, Arrangement, Generate, Theory, Tutorial, Piano, Push, Devices, Levels, Settings — FluidR3 packaged; Web MIDI for controllers.</p>
    </aside>

    <div class="transport-bar">
      <div class="transport transport-3">
        <button type="button" class="btn ${engine.isPlaying ? "btn-ghost is-on" : "btn-primary"}" data-act="play">${engine.isPlaying ? "Pause" : "Play"}</button>
        <button type="button" class="btn btn-ghost" data-act="stop">Stop</button>
        <button type="button" class="btn ${project.arrangementPlay ? "btn-primary" : "btn-ghost"}" data-act="arr-play-toggle" title="Follow Arrangement timeline">${project.arrangementPlay ? "Arr On" : "Arr Off"}</button>
      </div>
      <div class="transport-meta">
        <label><span>Tempo</span><input type="range" min="60" max="180" value="${project.tempoBpm}" data-act="tempo" /><span id="tempo-val">${project.tempoBpm}</span></label>
        <label><span>Master</span><input type="range" min="0" max="100" value="${Math.round(project.masterVolume * 100)}" data-act="master" /><span>${Math.round(project.masterVolume * 100)}</span></label>
      </div>
      <p class="status ${statusError ? "error" : ""}">${statusMsg}</p>
    </div>

    <main class="main">
      ${tab === "session" ? renderSession() : ""}
      ${tab === "arrangement" ? renderArrangement() : ""}
      ${tab === "editor" ? renderEditor(selectedClip()) : ""}
      ${tab === "generate" ? renderGenerate() : ""}
      ${tab === "theory" ? renderLearn("theory") : ""}
      ${tab === "tutorial" ? renderLearn("tutorial") : ""}
      ${tab === "piano" ? renderPiano() : ""}
      ${tab === "push" ? renderPush() : ""}
      ${tab === "devices" ? renderDevices() : ""}
      ${tab === "levels" ? renderLevels() : ""}
      ${tab === "settings" ? renderSettings() : ""}
    </main>
    ${feedbackOpen ? renderFeedbackModal() : ""}
    <input type="file" accept="application/json,.json,.nsrproj,.nsr.json" data-act="import-file" hidden />
  `;
  bind();
}

function renderFeedbackModal(): string {
  return `<div class="feedback-overlay">
    <button type="button" class="feedback-backdrop" data-act="feedback-cancel" aria-label="Close"></button>
    <div class="feedback-sheet" role="dialog" aria-label="Report an issue">
      <p class="kicker">Feedback</p>
      <h2>Report an issue</h2>
      <p class="kicker">Opens GitHub with details filled in. Screenshots download so you can attach them.</p>
      <label class="field"><span>What happened?</span>
        <textarea data-act="feedback-notes" rows="5" placeholder="Steps, expected vs actual, Generate style/seed…">${escapeAttr(feedbackNotes)}</textarea>
      </label>
      <label class="check"><input type="checkbox" data-act="feedback-shot" ${feedbackIncludeShot ? "checked" : ""} /> Include screenshot</label>
      <div class="row" style="gap:0.5rem;flex-wrap:wrap;margin-top:0.75rem">
        <button type="button" class="btn btn-primary" data-act="feedback-submit">Open GitHub issue</button>
        <button type="button" class="btn btn-ghost" data-act="feedback-cancel">Cancel</button>
      </div>
    </div>
  </div>`;
}

function renderDrawerNav(): string {
  const groups = [...new Set(NAV_ITEMS.map((n) => n.group))];
  return groups
    .map((g) => {
      const items = NAV_ITEMS.filter((n) => n.group === g)
        .map(
          (n) =>
            `<button type="button" class="btn ${tab === n.id ? "btn-primary" : "btn-ghost"}" data-tab="${n.id}">${n.label}</button>`,
        )
        .join("");
      return `<div class="drawer-section"><h2>${g}</h2><nav class="drawer-nav">${items}</nav></div>`;
    })
    .join("");
}

function renderSession(): string {
  const sceneCount = Math.max(1, project.scenes.length);
  const head = `<div class="session-row" style="--scene-count:${sceneCount}">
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
          const sel = selected?.track === ti && selected?.scene === si ? "is-selected" : "";
          const play = clip.playing ? "is-playing" : "";
          const empty = clip.kind === "empty" ? "is-empty" : "";
          const steps = clip.kind === "empty" ? "·" : String(clip.notes.length || clip.poly.length);
          return `<button type="button" class="clip-cell ${play} ${sel} ${empty}" style="--clip:${clip.color}" data-clip="${ti}:${si}" title="${escapeAttr(clip.name)}">
            <strong>${escapeAttr(clip.name)}</strong><span>${steps}</span>
          </button>`;
        })
        .join("");
      return `<div class="session-row" style="--scene-count:${sceneCount}">
        <div class="track-label" title="${escapeAttr(track.name)}"><strong>${escapeAttr(track.name)}</strong>${track.armed ? '<div class="meta">ARM</div>' : ""}</div>
        ${cells}
      </div>`;
    })
    .join("");

  return `<section class="panel session-panel"><h2>Session</h2><div class="session-fit"><div class="session-grid">${head}${rows}</div></div></section>`;
}

function renderArrangement(): string {
  const totalBars = arrangementLengthBars(project);
  const playBar = engine.bar;
  const active = regionAtBar(project, playBar);
  const playheadPct = ((playBar % totalBars) / totalBars) * 100;
  // Label every bar when short; thin out labels so the ruler never overflows.
  const labelEvery = totalBars <= 8 ? 1 : totalBars <= 16 ? 2 : totalBars <= 32 ? 4 : 8;
  const regions = project.arrangement
    .map((r, i) => {
      const scene = project.scenes[r.sceneIndex];
      const left = (r.startBar / totalBars) * 100;
      const width = Math.max(2, (r.lengthBars / totalBars) * 100);
      const on = active?.id === r.id ? "is-active" : "";
      return `<button type="button" class="arr-block ${on}" style="left:${left}%;width:${width}%;--clip:${scene?.color ?? "#b967ff"}" data-arr="${i}" title="${escapeAttr(scene?.name ?? "")}">
        <strong>${escapeAttr(shortSceneName(scene?.name ?? `S${r.sceneIndex}`))}</strong>
        <span>${r.lengthBars}b</span>
      </button>`;
    })
    .join("");

  const list = project.arrangement
    .map((r, i) => {
      const scene = project.scenes[r.sceneIndex];
      const on = active?.id === r.id ? "is-active" : "";
      return `<button type="button" class="arr-list-item ${on}" style="--clip:${scene?.color ?? "#b967ff"}" data-arr="${i}">
        <strong>${escapeAttr(scene?.name ?? `Scene ${r.sceneIndex + 1}`)}</strong>
        <span>bar ${r.startBar + 1} · ${r.lengthBars} bars</span>
      </button>`;
    })
    .join("");

  return `<section class="panel arr-panel">
    <h2>Arrangement</h2>
    <p class="kicker">Arr Play follows the timeline and switches scenes like desktop</p>
    <div class="editor-tools row arr-toggle-row">
      <button type="button" class="btn ${project.arrangementPlay ? "btn-primary" : "btn-ghost"}" data-act="arr-play-toggle" aria-pressed="${project.arrangementPlay}">
        Arr Play · ${project.arrangementPlay ? "On" : "Off"}
      </button>
      <button type="button" class="btn btn-ghost" data-act="arr-from-start">From start</button>
    </div>
    <div class="arr-fit" style="--bars:${totalBars}">
      <div class="arr-ruler" aria-hidden="true">
        ${Array.from({ length: totalBars }, (_, i) => {
          const n = i + 1;
          const show = n === 1 || n === totalBars || n % labelEvery === 0;
          return `<span class="${show ? "" : "is-tick"}">${show ? n : ""}</span>`;
        }).join("")}
      </div>
      <div class="arr-lane">
        ${regions || `<p class="status">No regions — rebuild from scenes.</p>`}
        <div class="arr-playhead" style="left:${playheadPct}%" data-playhead></div>
      </div>
    </div>
    <p class="kicker arr-pos">Bar ${Math.floor(playBar % totalBars) + 1} / ${totalBars}${active ? ` · ${escapeAttr(project.scenes[active.sceneIndex]?.name ?? "")}` : ""}</p>
    <div class="arr-list">${list}</div>
    <div class="editor-tools row">
      <button type="button" class="btn btn-ghost" data-act="arr-add">Append scene block</button>
      <button type="button" class="btn btn-ghost" data-act="arr-rebuild">Rebuild from scenes</button>
    </div>
  </section>`;
}

function renderEditor(clip: Clip | null): string {
  if (!clip || !selected) {
    return `<section class="panel"><h2>Clip editor</h2><p class="status">Select a clip in Session.</p></section>`;
  }
  const track = project.tracks[selected.track]!;
  const stepCount = Math.max(8, clip.poly.length || clip.notes.length || 8);
  const steps = clip.poly.length
    ? clip.poly.map((p) => p[0] ?? 0)
    : [...clip.notes];
  while (steps.length < stepCount) steps.push(0);

  return `<section class="panel">
    <h2>Clip · ${escapeAttr(track.name)} / ${escapeAttr(project.scenes[selected.scene]?.name ?? "")}</h2>
    <div class="editor-tools">
      <input type="text" data-act="clip-name" value="${escapeAttr(clip.name)}" aria-label="Clip name" />
      <select data-act="clip-inst" aria-label="Instrument">
        ${instrumentOptionsHtml(clip.instrument)}
      </select>
      <label class="field"><span>Follow</span>
        <select data-act="clip-follow">
          ${(["none", "next", "prev", "stop"] as FollowAction[]).map((f) => `<option value="${f}" ${clip.followAction === f ? "selected" : ""}>${f}</option>`).join("")}
        </select>
      </label>
      <label class="field"><span>Swing ${Math.round(clip.swing)}</span>
        <input type="range" min="0" max="70" value="${clip.swing}" data-act="clip-swing" />
      </label>
    </div>
    <p class="kicker" style="margin:0.75rem 0 0.4rem">Steps · tap to cycle</p>
    <div class="editor-steps" style="--steps:${stepCount}">
      ${steps
        .slice(0, stepCount)
        .map((n, i) => {
          const now = engine.isPlaying && currentStep % stepCount === i ? "is-now" : "";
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

function renderGenerate(): string {
  const style = styleById(gen.styleId);
  const genre = styleGenre(style);
  const preview = buildProgression(gen);
  const regions = [...new Set(STYLES.map((s) => s.region))];
  const targetName = project.tracks[gen.targetTrack]?.name ?? `Track ${gen.targetTrack + 1}`;

  return `<section class="panel gen-panel">
    <h2>Generate</h2>
    <p class="kicker">Desktop theory + FluidR3 voices · ${STYLES.length} styles · genre <strong>${genre}</strong> · ${soundfontReady() ? "real instruments on" : "will load FluidR3 on Generate (same as desktop)"}</p>

    <div class="editor-tools gen-grid">
      <label class="field"><span>Role</span>
        <select data-act="gen-role">
          ${ROLES.map((r) => `<option value="${r.id}" ${gen.role === r.id ? "selected" : ""}>${r.label}</option>`).join("")}
        </select>
      </label>
      <label class="field"><span>Target track</span>
        <select data-act="gen-target">
          ${project.tracks.map((t, i) => `<option value="${i}" ${gen.targetTrack === i ? "selected" : ""}>${i + 1}. ${escapeAttr(t.name)}</option>`).join("")}
        </select>
      </label>
      <label class="field field-span"><span>Style · ${style.bpm} BPM</span>
        <select data-act="gen-style">
          ${regions
            .map((region) => {
              const opts = STYLES.filter((s) => s.region === region)
                .map((s) => `<option value="${s.id}" ${gen.styleId === s.id ? "selected" : ""}>${s.label}</option>`)
                .join("");
              return `<optgroup label="${region}">${opts}</optgroup>`;
            })
            .join("")}
        </select>
      </label>
    </div>

    <div class="seg-row" role="group" aria-label="Mode">
      <button type="button" class="seg ${gen.mode === "random" ? "is-on" : ""}" data-act="gen-mode" data-val="random">Random in key</button>
      <button type="button" class="seg ${gen.mode === "preset" ? "is-on" : ""}" data-act="gen-mode" data-val="preset">Classic presets</button>
    </div>

    <div class="editor-tools gen-grid">
      <label class="field field-span"><span>Key</span>
        <div class="chip-row" data-act="gen-root-row">
          ${NOTE_NAMES.map((n, i) => `<button type="button" class="chip ${gen.root === i ? "is-on" : ""}" data-act="gen-root" data-val="${i}">${n}</button>`).join("")}
        </div>
      </label>
      <label class="field field-span"><span>Scale</span>
        <select data-act="gen-scale">
          ${SCALES.map((s) => `<option value="${s.id}" ${gen.scale === s.id ? "selected" : ""}>${s.label}</option>`).join("")}
        </select>
      </label>
    </div>

    ${
      gen.mode === "preset"
        ? `<div class="editor-tools">
            <label class="field"><span>Preset</span>
              <select data-act="gen-preset">
                ${GENERATE_PRESETS.map((p) => `<option value="${p.id}" ${gen.preset === p.id ? "selected" : ""}>${p.label}</option>`).join("")}
              </select>
            </label>
            <p class="kicker">Pop / Jazz follow the selected key. Named presets keep absolute roots.</p>
          </div>`
        : `<div class="editor-tools gen-grid">
            <label class="field"><span>Chords</span>
              <select data-act="gen-chords">
                ${[2, 4, 6, 8, 12].map((n) => `<option value="${n}" ${gen.chordCount === n ? "selected" : ""}>${n}</option>`).join("")}
              </select>
            </label>
            <label class="field"><span>Wildness ${Math.round(gen.wildness * 100)}</span>
              <input type="range" min="0" max="100" value="${Math.round(gen.wildness * 100)}" data-act="gen-wild" />
            </label>
            <label class="check"><input type="checkbox" data-act="gen-sevenths" ${gen.includeSevenths ? "checked" : ""} /> Seventh chords</label>
            <label class="check"><input type="checkbox" data-act="gen-borrow" ${gen.borrowChords ? "checked" : ""} /> Borrow / secondary color</label>
            <label class="field"><span>Seed</span>
              <input type="number" data-act="gen-seed" value="${gen.seed}" />
            </label>
            <button type="button" class="btn btn-ghost" data-act="gen-reshuffle">Reshuffle</button>
          </div>`
    }

    <h3 class="subhead">Voicing &amp; rhythm</h3>
    <div class="editor-tools gen-grid">
      <label class="field"><span>Pattern</span>
        <select data-act="gen-pattern">
          ${ARP_PATTERNS.map((p) => `<option value="${p.id}" ${gen.pattern === p.id ? "selected" : ""}>${p.label}</option>`).join("")}
        </select>
      </label>
      <label class="field"><span>Feel</span>
        <select data-act="gen-rhythm">
          ${RHYTHMS.map((r) => `<option value="${r.id}" ${gen.rhythm === r.id ? "selected" : ""}>${r.label}</option>`).join("")}
        </select>
      </label>
      <label class="field"><span>Steps / chord</span>
        <select data-act="gen-steps">
          ${[4, 8, 16].map((n) => `<option value="${n}" ${gen.stepsPerChord === n ? "selected" : ""}>${n}</option>`).join("")}
        </select>
      </label>
      <label class="field"><span>Octave</span>
        <input type="number" min="1" max="5" value="${gen.octave}" data-act="gen-octave" />
      </label>
      <label class="field"><span>Beats</span>
        <input type="number" min="1" max="32" step="0.5" value="${gen.lengthBeats}" data-act="gen-beats" />
      </label>
    </div>

    <div class="gen-preview">
      <p class="kicker">Target · ${escapeAttr(targetName)} · ${NOTE_NAMES[gen.root]} ${SCALES.find((s) => s.id === gen.scale)?.label ?? ""} · ${escapeAttr(style.label)}</p>
      <p class="kicker">Progression preview (Roman-numeral bank)</p>
      <div class="chip-row wrap">
        ${preview.map((c) => `<span class="chip is-preview">${escapeAttr(c.name)}</span>`).join('<span class="preview-arrow">→</span>')}
      </div>
    </div>

    <div class="editor-tools gen-actions">
      <button type="button" class="btn btn-primary" data-act="gen-track">Generate ${ROLES.find((r) => r.id === gen.role)?.label ?? "role"} on track</button>
      <button type="button" class="btn btn-ghost" data-act="gen-band">Random band</button>
      <button type="button" class="btn btn-ghost" data-act="gen-song">Random song</button>
      <button type="button" class="btn btn-ghost" data-act="gen-undo" ${generateUndo ? "" : "disabled"}>Undo generate</button>
      <label class="check"><input type="checkbox" data-act="gen-surprise" ${gen.songSurprise ? "checked" : ""} /> Surprise (random style &amp; key)</label>
    </div>
    <p class="kicker">Tip: Random band / song sizes the ensemble to the style; faders stay at default — or Generate one track. Undo restores the previous project.</p>
  </section>`;
}

function renderLearn(kind: "theory" | "tutorial"): string {
  const topics = kind === "theory" ? THEORY_TOPICS : TUTORIAL_TOPICS;
  const activeId = kind === "theory" ? theoryTopicId : tutorialTopicId;
  const topic = topicById(topics, activeId);
  const title = kind === "theory" ? "Music theory" : "How it works";
  const intro =
    kind === "theory"
      ? "Pitch → intervals → scales → chords → Roman numerals → rhythm → form → catchy songs → song craft → film scoring → Hans Zimmer → Zimmer chords → band roles. Examples use FluidR3 piano when you tap Hear."
      : "Walk through Session, Arrangement, Generate, Play, Mix, and Files — the same workflow as the Mac app, phone-first.";

  return `<section class="panel learn-panel">
    <h2>${title}</h2>
    <p class="kicker">${intro}</p>
    <div class="learn-topics" role="tablist" aria-label="${title} topics">
      ${topics
        .map(
          (t) =>
            `<button type="button" class="chip ${t.id === topic.id ? "is-on" : ""}" data-act="learn-topic" data-kind="${kind}" data-id="${t.id}">${escapeAttr(t.label)}</button>`,
        )
        .join("")}
    </div>
    <div class="learn-topic-head">
      <h3 class="subhead">${escapeAttr(topic.label)}</h3>
      <p class="kicker">${escapeAttr(topic.blurb)}</p>
    </div>
    <div class="learn-blocks">
      ${topic.blocks
        .map((b) => {
          const hearBtn =
            (b.hear && b.hear.length
              ? `<button type="button" class="btn btn-ghost learn-hear" data-act="theory-hear" data-notes="${b.hear.join(",")}">${escapeAttr(b.hearLabel ?? "Hear")}</button>`
              : "") +
            (b.hearSeq && b.hearSeq.length
              ? `<button type="button" class="btn btn-ghost learn-hear" data-act="theory-hear-seq" data-seq="${b.hearSeq.map((c) => c.join(",")).join("|")}" data-ms="${b.hearSeqMs ?? 900}">${escapeAttr(b.hearSeqLabel ?? "Hear progression")}</button>`
              : "");
          return `<article class="learn-block">
            <div class="learn-block-top">
              <h4>${escapeAttr(b.title)}</h4>
              ${hearBtn}
            </div>
            <p>${escapeAttr(b.body)}</p>
          </article>`;
        })
        .join("")}
    </div>
    ${
      kind === "theory"
        ? `<p class="kicker learn-foot">Next: open Tutorial for Session / Arrangement / Generate walkthroughs, or Generate → Random Song to hear these ideas in a full track.</p>`
        : `<p class="kicker learn-foot">Stuck? Theory covers the musical language Generate uses. Settings has FluidR3, MIDI, and update help.</p>`
    }
  </section>`;
}

function guideTrackIndex(): number {
  if (pianoGuidePin != null && project.tracks[pianoGuidePin]) return pianoGuidePin;
  const armed = project.tracks.findIndex((t) => t.armed);
  if (armed >= 0) return armed;
  return selected?.track ?? 0;
}

function guideClipForTrack(ti: number): Clip | null {
  const track = project.tracks[ti];
  if (!track) return null;
  const playing = track.clips.find((c) => c.playing && c.kind === "midi");
  if (playing) return playing;
  if (selected && selected.track === ti) return track.clips[selected.scene] ?? null;
  return track.clips.find((c) => c.kind === "midi") ?? null;
}

function noteLabel(n: number): string {
  if (!n) return "·";
  const names = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
  return `${names[n % 12]}${Math.floor(n / 12) - 1}`;
}

function renderPiano(): string {
  const start = 12 * pianoOctave;
  const noteCount = pianoSpan * 12;
  const whitePcs = [0, 2, 4, 5, 7, 9, 11];
  const whiteNames = ["C", "D", "E", "F", "G", "A", "B"];
  const blackSlots = [1, 3, 6, 8, 10]; // pc → after which white index within octave
  const blackAfterWhite = [0, 1, 3, 4, 5];

  const whites: number[] = [];
  for (let o = 0; o < pianoSpan; o++) {
    for (const pc of whitePcs) whites.push(start + o * 12 + pc);
  }

  const blacks: { note: number; leftPct: number }[] = [];
  const whiteCount = whites.length;
  for (let o = 0; o < pianoSpan; o++) {
    blackSlots.forEach((pc, bi) => {
      const whiteIdx = o * 7 + blackAfterWhite[bi]!;
      const leftPct = ((whiteIdx + 0.68) / whiteCount) * 100;
      blacks.push({ note: start + o * 12 + pc, leftPct });
    });
  }

  const gti = guideTrackIndex();
  const gClip = guideClipForTrack(gti);
  const guideNotes = new Set<number>();
  let nextNote = 0;
  if (gClip) {
    const steps = gClip.poly.length
      ? gClip.poly.map((p) => p[0] ?? 0)
      : [...gClip.notes];
    const len = Math.max(1, steps.length);
    const idx = currentStep % len;
    nextNote = steps[idx] ?? 0;
    for (const n of steps) if (n > 0) guideNotes.add(n);
  }

  const armed = project.tracks.find((t) => t.armed) ?? project.tracks[selected?.track ?? 0];
  const playOct = pianoOctave; // displayed C octave number for label (MIDI: C4 = octave 4 → note 48)

  return `<section class="panel piano-panel">
    <h2>Piano guide</h2>
    <div class="note-guide" aria-live="polite">
      <div class="note-guide-head">
        <strong>Play</strong>
        <span>${escapeAttr(project.tracks[gti]?.name ?? "—")}${gClip ? ` · ${escapeAttr(gClip.name)}` : ""}</span>
      </div>
      <div class="note-guide-steps">
        ${
          gClip
            ? (gClip.poly.length ? gClip.poly.map((p) => p[0] ?? 0) : gClip.notes)
                .slice(0, 16)
                .map((n, i) => {
                  const now =
                    engine.isPlaying &&
                    i === currentStep % Math.max(1, gClip.poly.length || gClip.notes.length);
                  return `<span class="note-chip ${now ? "is-now" : ""} ${n ? "" : "is-empty"}">${noteLabel(n)}</span>`;
                })
                .join("")
            : `<span class="note-chip is-empty">Select or launch a clip</span>`
        }
      </div>
    </div>
    <div class="editor-tools piano-controls">
      <label class="field"><span>Show guide</span>
        <select data-act="piano-guide">
          <option value="follow" ${pianoGuidePin == null ? "selected" : ""}>Follow playing track</option>
          ${project.tracks
            .map(
              (t, i) =>
                `<option value="${i}" ${pianoGuidePin === i ? "selected" : ""}>${i + 1}. ${escapeAttr(t.name)}</option>`,
            )
            .join("")}
        </select>
      </label>
      <label class="field"><span>Instrument (armed)</span>
        <select data-act="piano-inst">
          ${instrumentOptionsHtml(armed?.instrument ?? "piano")}
        </select>
      </label>
      <label class="field"><span>Span</span>
        <select data-act="piano-span">
          <option value="1" ${pianoSpan === 1 ? "selected" : ""}>1 octave</option>
          <option value="2" ${pianoSpan === 2 ? "selected" : ""}>2 octaves</option>
        </select>
      </label>
      <button type="button" class="btn ${pianoRecord ? "btn-primary" : "btn-ghost"}" data-act="piano-record">${pianoRecord ? "Record on" : "Record off"}</button>
    </div>
    <div class="editor-tools row piano-oct-row">
      <button type="button" class="btn btn-ghost" data-act="piano-oct-down">Oct −</button>
      <div class="piano-oct-label">C${playOct - 1}–C${playOct - 1 + pianoSpan}</div>
      <button type="button" class="btn btn-ghost" data-act="piano-oct-up">Oct +</button>
    </div>
    <div class="piano-board" style="--whites:${whiteCount}">
      <div class="piano-whites">
        ${whites
          .map((n) => {
            const pc = n % 12;
            const name = whiteNames[whitePcs.indexOf(pc)] ?? "";
            const guide = guideNotes.has(n) ? "is-guide" : "";
            const next = nextNote === n ? "is-next" : "";
            const held = pianoHeld === n ? "is-held" : "";
            return `<button type="button" class="piano-key is-white ${guide} ${next} ${held}" data-note="${n}" aria-label="${noteLabel(n)}"><span>${name}</span></button>`;
          })
          .join("")}
      </div>
      <div class="piano-blacks" aria-hidden="false">
        ${blacks
          .map(({ note: n, leftPct }) => {
            const guide = guideNotes.has(n) ? "is-guide" : "";
            const next = nextNote === n ? "is-next" : "";
            const held = pianoHeld === n ? "is-held" : "";
            return `<button type="button" class="piano-key is-black ${guide} ${next} ${held}" data-note="${n}" style="left:${leftPct}%" aria-label="${noteLabel(n)}"></button>`;
          })
          .join("")}
      </div>
    </div>
    <p class="kicker piano-hint">Tap keys to play the armed track · gold = guide notes · green = you hit the guide · ${pianoRecord ? "recording into empty clip steps" : "record off"}</p>
  </section>`;
}

function renderPush(): string {
  const pads = Array.from({ length: 64 }, (_, i) => {
    const row = Math.floor(i / 8);
    const col = i % 8;
    const track = col % Math.max(1, project.tracks.length);
    const scene = row % Math.max(1, project.scenes.length);
    const clip = project.tracks[track]?.clips[scene];
    return `<button type="button" class="push-pad ${clip?.playing ? "is-on" : ""}" style="--clip:${clip?.color ?? "#444"}" data-push="${track}:${scene}" title="${escapeAttr(clip?.name ?? "")}"></button>`;
  }).join("");
  return `<section class="panel">
    <h2>Virtual Push</h2>
    <p class="kicker">8×8 pads · row→scene · col→track</p>
    <div class="push-grid">${pads}</div>
  </section>`;
}

function renderDevices(): string {
  const track = selected ? project.tracks[selected.track] : project.tracks[0];
  if (!track) return `<section class="panel"><h2>Devices</h2><p class="status">No track</p></section>`;
  const ti = selected?.track ?? 0;
  return `<section class="panel">
    <h2>Device rack · ${escapeAttr(track.name)}</h2>
    <div class="editor-tools">
      <label class="field"><span>Track</span>
        <select data-act="dev-track">
          ${project.tracks.map((t, i) => `<option value="${i}" ${i === ti ? "selected" : ""}>${escapeAttr(t.name)}</option>`).join("")}
        </select>
      </label>
      <label class="field"><span>Instrument</span>
        <select data-act="dev-inst">
          ${instrumentOptionsHtml(track.instrument)}
        </select>
      </label>
      <label class="field"><span>Gain ${Math.round(track.fxGain * 100)}</span><input type="range" min="0" max="150" value="${Math.round(track.fxGain * 100)}" data-fx="gain" /></label>
      <label class="field"><span>Delay ${Math.round(track.fxDelay * 100)}</span><input type="range" min="0" max="100" value="${Math.round(track.fxDelay * 100)}" data-fx="delay" /></label>
      <label class="field"><span>Reverb ${Math.round(track.fxReverb * 100)}</span><input type="range" min="0" max="100" value="${Math.round(track.fxReverb * 100)}" data-fx="reverb" /></label>
      <label class="field"><span>Pan ${Math.round(track.pan * 100)}</span><input type="range" min="-100" max="100" value="${Math.round(track.pan * 100)}" data-fx="pan" /></label>
      <label class="field"><span>Octave</span>
        <button type="button" class="btn btn-ghost" data-act="oct-down">Down</button>
        <span>${(track.octave ?? 0) > 0 ? "+" : ""}${track.octave ?? 0}</span>
        <button type="button" class="btn btn-ghost" data-act="oct-up">Up</button>
      </label>
      <button type="button" class="btn ${track.armed ? "btn-primary" : "btn-ghost"}" data-act="toggle-arm">Arm for piano input</button>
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
            <strong>${escapeAttr(t.name)}</strong>
            <div class="level-actions">
              <button type="button" class="chip ${t.muted ? "is-on" : ""}" data-mute="${i}">Mute</button>
              <button type="button" class="chip ${t.solo ? "is-on" : ""}" data-solo="${i}">Solo</button>
            </div>
          </div>
          <input type="range" min="0" max="100" value="${Math.round(t.volume * 100)}" data-vol="${i}" aria-label="${escapeAttr(t.name)} volume" />
          <div class="level-actions">
            <button type="button" class="chip" data-oct-down="${i}">Octave down</button>
            <span>${(t.octave ?? 0) > 0 ? "+" : ""}${t.octave ?? 0}</span>
            <button type="button" class="chip" data-oct-up="${i}">Octave up</button>
          </div>
        </div>`,
        )
        .join("")}
    </div>
  </section>`;
}

function renderSettings(): string {
  const sfOn = soundfontReady();
  const midiOk = isMidiSupported();
  const ports = listMidiInputs();
  const connected = midiConnectedName();
  const selected = midiSelectedId();
  return `<section class="panel">
    <h2>Settings</h2>
    <div class="editor-tools">
      <label class="field"><span>Launch quantize</span>
        <select data-act="set-quantize">
          ${(["none", "beat", "bar"] as const).map((q) => `<option value="${q}" ${settingsQuantize === q ? "selected" : ""}>${q}</option>`).join("")}
        </select>
      </label>
      <label class="field"><span>Project name</span>
        <input type="text" data-act="set-name" value="${escapeAttr(project.name)}" />
      </label>
      <div class="about-box">
        <p class="kicker">MIDI Controller</p>
        <p class="kicker">${midiOk ? "USB / Bluetooth MIDI via Web MIDI (same role as desktop midir)." : "Web MIDI is not available in this WebView — try Chrome on Android with USB-OTG, or a desktop browser."}</p>
        <p>${escapeAttr(midiStatus())}</p>
        <label class="field"><span>Input port</span>
          <select data-act="midi-port" ${midiOk ? "" : "disabled"}>
            ${
              ports.length
                ? ports
                    .map((p) => {
                      const n = p.name.toLowerCase();
                      const hint =
                        n.includes("mcu") || n.includes("hui")
                          ? " (DAW control — skip)"
                          : n.includes("midi") && !n.includes("thru")
                            ? " ← keys/pads"
                            : "";
                      return `<option value="${escapeAttr(p.id)}" ${selected === p.id ? "selected" : ""}>${escapeAttr(p.name)}${hint}</option>`;
                    })
                    .join("")
                : `<option value="">${midiOk ? "No MIDI inputs — plug in, then Refresh" : "Unavailable"}</option>`
            }
          </select>
        </label>
        <div class="row" style="gap:0.5rem;flex-wrap:wrap;margin-top:0.5rem">
          <button type="button" class="btn btn-ghost" data-act="midi-refresh" ${midiOk ? "" : "disabled"}>Refresh</button>
          ${
            connected
              ? `<button type="button" class="btn btn-ghost" data-act="midi-disconnect">Disconnect</button>`
              : `<button type="button" class="btn btn-primary" data-act="midi-connect" ${midiOk && ports.length ? "" : "disabled"}>Connect</button>`
          }
        </div>
        ${connected ? `<p class="kicker" style="margin-top:0.4rem">Connected: ${escapeAttr(connected)}</p>` : ""}
        <label class="check" style="margin-top:0.6rem"><input type="checkbox" data-act="midi-pads" ${midiMapPads() ? "checked" : ""} ${midiOk ? "" : "disabled"} /> Map pad notes (36–99) to Session clips</label>
        <p class="kicker">Notes play the armed track’s instrument · Record on (Piano) writes into empty clip steps · CC7 sets track volume.</p>
      </div>
      <div class="about-box">
        <p class="kicker">Real instruments (FluidR3 GM) — desktop default</p>
        <p>${escapeAttr(soundfontStatus())}</p>
        <p class="kicker">Same FluidR3 SoundFont as desktop — packaged in the app (no network fetch). Loads on Play / Generate.</p>
        <div class="row" style="gap:0.5rem;flex-wrap:wrap;margin-top:0.5rem">
          <button type="button" class="btn ${sfOn ? "btn-ghost" : "btn-primary"}" data-act="sf-enable">${sfOn ? "SoundFont active" : soundfontPreferred() ? "Load FluidR3 now" : "Enable FluidR3 (desktop voices)"}</button>
          <button type="button" class="btn btn-ghost" data-act="sf-disable">Thin procedural synth</button>
        </div>
      </div>
      <div class="about-box">
        <p class="kicker">Updates</p>
        <p class="kicker">Checks GitHub on launch, when you return to the app, and every few hours. A banner appears when a newer build is ready to download.</p>
        <p>${escapeAttr(updateStatus)}</p>
        <div class="row" style="gap:0.5rem;flex-wrap:wrap;margin-top:0.5rem">
          <button type="button" class="btn btn-ghost" data-act="check-updates" ${updateChecking ? "disabled" : ""}>${updateChecking ? "Checking…" : "Check for updates"}</button>
          ${
            updateInfo
              ? `<button type="button" class="btn btn-primary" data-act="download-update">Download ${escapeAttr(updateInfo.tag)}</button>
                 <button type="button" class="btn btn-ghost" data-act="release-notes">Release notes</button>`
              : `<button type="button" class="btn btn-ghost" data-act="release-notes">All releases</button>`
          }
        </div>
      </div>
      <div class="about-box">
        <p class="kicker">About</p>
        <p>Neon Signal Records mobile v${APP_VERSION} — Generate uses desktop grooves (clave/house/boom-bap…), motif melodies, voice-led harmony, bass idioms, FluidSynth-timed FluidR3, Web MIDI, Session, Arrangement, Theory, Tutorial, Piano, Push, Devices, Levels.</p>
        <p class="kicker">Desktop-only still: Push midir LED feedback / MCU surfaces beyond Web MIDI note+CC.</p>
        <p class="kicker" style="margin-top:0.65rem">Source is MIT — donations optional via GitHub Sponsors.</p>
        <div class="row" style="gap:0.5rem;flex-wrap:wrap;margin-top:0.75rem">
          <button type="button" class="btn btn-ghost" data-act="open-repo">View on GitHub</button>
          <button type="button" class="btn btn-ghost" data-act="open-donate">Donate / Sponsor</button>
          <button type="button" class="btn btn-ghost" data-act="open-feedback">Report an issue…</button>
        </div>
      </div>
    </div>
  </section>`;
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

  root.querySelectorAll<HTMLElement>('[data-act="learn-topic"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      const kind = el.getAttribute("data-kind");
      const id = el.getAttribute("data-id");
      if (!id) return;
      if (kind === "theory") theoryTopicId = id;
      else if (kind === "tutorial") tutorialTopicId = id;
      render();
    });
  });

  root.querySelectorAll<HTMLElement>('[data-act="theory-hear"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      const raw = el.getAttribute("data-notes") ?? "";
      const notes = raw
        .split(",")
        .map((n) => Number(n.trim()))
        .filter((n) => Number.isFinite(n) && n > 0);
      if (!notes.length) return;
      const token = ++theoryHearToken;
      try {
        await engine.ensure();
        if (soundfontPreferred() && !soundfontReady()) {
          setStatus("Loading FluidR3 for examples…");
          const statusEl = root.querySelector(".status");
          if (statusEl) {
            statusEl.textContent = statusMsg;
            statusEl.classList.toggle("error", false);
          }
          const ctx = await engine.ensure();
          const master = engine.masterNode;
          if (master) {
            const ok = await ensureRealInstruments(ctx, master, () => {
              setStatus(soundfontStatus());
              const s = root.querySelector(".status");
              if (s) s.textContent = statusMsg;
            });
            engine.preferSoundfont = ok;
          }
        } else {
          engine.preferSoundfont = soundfontReady();
        }
        if (token !== theoryHearToken) return;
        const pianoTi = Math.max(
          0,
          project.tracks.findIndex((t) => t.instrument === "piano"),
        );
        const kind: InstrumentKind = "piano";
        const span = Math.max(...notes) - Math.min(...notes);
        const chordal = notes.length <= 4 && span <= 12;
        if (chordal) {
          for (const n of notes) engine.liveNoteOn(kind, n, 100, 0.72, pianoTi);
          await new Promise((r) => setTimeout(r, 700));
          if (token !== theoryHearToken) return;
          for (const n of notes) engine.liveNoteOff(kind, n, pianoTi);
        } else {
          for (const n of notes) {
            if (token !== theoryHearToken) return;
            engine.liveNoteOn(kind, n, 100, 0.72, pianoTi);
            await new Promise((r) => setTimeout(r, 260));
            if (token !== theoryHearToken) return;
            engine.liveNoteOff(kind, n, pianoTi);
            await new Promise((r) => setTimeout(r, 40));
          }
        }
        if (token !== theoryHearToken) return;
        setStatus(
          soundfontReady()
            ? `Heard · FluidR3 · ${notes.length} note${notes.length === 1 ? "" : "s"}`
            : `Heard · ${notes.length} note${notes.length === 1 ? "" : "s"}`,
        );
        const statusEl = root.querySelector(".status");
        if (statusEl) {
          statusEl.textContent = statusMsg;
          statusEl.classList.toggle("error", false);
        }
      } catch (e) {
        setStatus(e instanceof Error ? e.message : "Could not play example", true);
        const statusEl = root.querySelector(".status");
        if (statusEl) {
          statusEl.textContent = statusMsg;
          statusEl.classList.add("error");
        }
      }
    });
  });

  root.querySelectorAll<HTMLElement>('[data-act="theory-hear-seq"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      const steps = (el.getAttribute("data-seq") ?? "")
        .split("|")
        .map((c) =>
          c
            .split(",")
            .map((n) => Number(n.trim()))
            .filter((n) => Number.isFinite(n) && n > 0),
        )
        .filter((c) => c.length);
      if (!steps.length) return;
      const ms = Math.max(200, Number(el.getAttribute("data-ms")) || 900);
      const token = ++theoryHearToken;
      const paint = () => {
        const s = root.querySelector(".status");
        if (s) {
          s.textContent = statusMsg;
          s.classList.toggle("error", statusError);
        }
      };
      try {
        await engine.ensure();
        if (soundfontPreferred() && !soundfontReady()) {
          setStatus("Loading FluidR3 for examples…");
          paint();
          const ctx = await engine.ensure();
          const master = engine.masterNode;
          if (master) {
            engine.preferSoundfont = await ensureRealInstruments(ctx, master, () => {
              setStatus(soundfontStatus());
              paint();
            });
          }
        } else {
          engine.preferSoundfont = soundfontReady();
        }
        const ti = Math.max(
          0,
          project.tracks.findIndex((t) => t.instrument === "piano"),
        );
        const kind: InstrumentKind = "piano";
        for (let i = 0; i < steps.length; i++) {
          if (token !== theoryHearToken) return;
          const chord = steps[i]!;
          for (const n of chord) engine.liveNoteOn(kind, n, 96, 0.72, ti);
          await new Promise((r) => setTimeout(r, ms * 0.92));
          for (const n of chord) engine.liveNoteOff(kind, n, ti);
          await new Promise((r) => setTimeout(r, ms * 0.08));
        }
        if (token !== theoryHearToken) return;
        setStatus(`Heard · ${steps.length}-step example`);
        paint();
      } catch (e) {
        setStatus(e instanceof Error ? e.message : "Could not play example", true);
        paint();
      }
    });
  });

  root.querySelector<HTMLElement>('[data-act="play"]')?.addEventListener("click", async () => {
    await tap();
    try {
      if (engine.isPlaying) {
        engine.stop();
        setStatus("Stopped.");
      } else {
        await ensureDesktopVoices();
        if (!project.tracks.some((t) => t.clips.some((c) => c.playing))) engine.launchScene(0);
        await engine.play();
        setStatus(soundfontReady() ? "Playing · FluidR3 voices" : "Playing…");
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
    setStatus(`Launched: ${project.scenes[si]?.name ?? si}`);
    if (!engine.isPlaying) await engine.play();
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
        setStatus("Bounce ready.");
        render();
      } catch (e) {
        setStatus(e instanceof Error ? e.message : "Bounce failed", true);
        render();
      }
    });
  });

  root.querySelector<HTMLInputElement>('[data-act="tempo"]')?.addEventListener("input", (ev) => {
    project.tempoBpm = Number((ev.target as HTMLInputElement).value);
    engine.setProject(project);
    const label = root.querySelector("#tempo-val");
    if (label) label.textContent = String(project.tempoBpm);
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
      if (!engine.isPlaying) await engine.play();
      setStatus(`Scene: ${project.scenes[si]?.name}`);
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

  root.querySelectorAll<HTMLElement>("[data-arr]").forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      const i = Number(el.getAttribute("data-arr"));
      const region = project.arrangement[i];
      if (!region) return;
      selected = { track: selected?.track ?? 0, scene: region.sceneIndex };
      engine.seekBeats(region.startBar * 4);
      engine.launchScene(region.sceneIndex);
      if (project.arrangementPlay && !engine.isPlaying) await engine.play();
      else if (!project.arrangementPlay && !engine.isPlaying) await engine.play();
      setStatus(
        project.arrangementPlay
          ? `Arr Play → ${project.scenes[region.sceneIndex]?.name}`
          : `Arrangement → ${project.scenes[region.sceneIndex]?.name}`,
      );
      render();
    });
  });

  root.querySelectorAll<HTMLElement>('[data-act="arr-play-toggle"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      project.arrangementPlay = !project.arrangementPlay;
      engine.setProject(project);
      if (project.arrangementPlay) {
        engine.seekBeats(engine.beat);
        if (!engine.isPlaying) await engine.play();
        setStatus("Arr Play on — timeline drives scene switches.");
      } else {
        setStatus("Arr Play off — Session clip launches only.");
      }
      render();
    });
  });

  root.querySelectorAll<HTMLElement>('[data-act="arr-from-start"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      project.arrangementPlay = true;
      engine.setProject(project);
      engine.seekBeats(0);
      if (!engine.isPlaying) await engine.play();
      setStatus("Arr Play from start.");
      render();
    });
  });

  root.querySelectorAll<HTMLElement>('[data-act="add-track"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      addTrack(project, `Track ${project.tracks.length + 1}`, "sine");
      engine.setProject(project);
      closeMenu();
      tab = "session";
      markDirty();
      setStatus("Track added.");
      render();
    });
  });
  root.querySelectorAll<HTMLElement>('[data-act="add-scene"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      addScene(project, `Scene ${project.scenes.length + 1}`);
      engine.setProject(project);
      closeMenu();
      tab = "session";
      markDirty();
      setStatus("Scene added.");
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
      projectDirty = false;
      saveProjectLocal(project);
      closeMenu();
      tab = "session";
      setStatus("Demo restored.");
      render();
    });
  });

  root.querySelectorAll<HTMLElement>('[data-act="file-new"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      if (projectDirty && !confirm("Discard unsaved changes?")) return;
      engine.stop();
      project = createEmptyProject();
      engine.setProject(project);
      selected = { track: 0, scene: 0 };
      projectDirty = false;
      saveProjectLocal(project);
      closeMenu();
      tab = "session";
      showToast("New project");
      setStatus("New project.");
      render();
    });
  });
  root.querySelectorAll<HTMLElement>('[data-act="file-open"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      if (projectDirty && !confirm("Discard unsaved changes?")) return;
      root.querySelector<HTMLInputElement>('[data-act="import-file"]')?.click();
    });
  });
  root.querySelectorAll<HTMLElement>('[data-act="file-save"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      persistProject(false);
      closeMenu();
      showToast(`Saved “${project.name}”`);
      setStatus(`Saved “${project.name}” on this device.`);
      render();
    });
  });
  root.querySelectorAll<HTMLElement>('[data-act="file-save-as"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      const name = prompt("Project name", project.name);
      if (name && name.trim()) project.name = name.trim();
      persistProject(true);
      closeMenu();
      showToast(`Saved “${project.name}”`);
      setStatus(`Saved “${project.name}”.`);
      render();
    });
  });
  root.querySelectorAll<HTMLElement>('[data-act="file-export"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      persistProject(true);
      closeMenu();
      showToast(`Exported “${project.name}”`);
      setStatus(`Exported “${project.name}”.`);
      render();
    });
  });
  root.querySelectorAll<HTMLElement>('[data-act="file-export-midi"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      try {
        const blob = buildMidiBlob(project);
        downloadBlob(blob, `${project.name || "neon-signal"}.mid`);
        closeMenu();
        showToast("MIDI exported");
        setStatus("MIDI exported.");
      } catch (e) {
        showToast(e instanceof Error ? e.message : "MIDI export failed", true);
        setStatus("MIDI export failed", true);
      }
      render();
    });
  });
  root.querySelector<HTMLInputElement>('[data-act="import-file"]')?.addEventListener("change", async (ev) => {
    const file = (ev.target as HTMLInputElement).files?.[0];
    if (!file) return;
    try {
      const text = await file.text();
      project = importProjectJson(text);
      if (!project.name || project.name === "Untitled") {
        project.name = file.name.replace(/\.(nsr\.)?json$/i, "").replace(/\.nsrproj$/i, "") || "Untitled";
      }
      engine.setProject(project);
      selected = { track: 0, scene: 0 };
      projectDirty = false;
      saveProjectLocal(project);
      closeMenu();
      showToast(`Opened ${project.name}`);
      setStatus(`Opened ${project.name}`);
      render();
    } catch (e) {
      const msg = e instanceof Error ? e.message : "Open failed";
      showToast(msg, true);
      setStatus(msg, true);
      render();
    }
    (ev.target as HTMLInputElement).value = "";
  });

  root.querySelectorAll<HTMLElement>("[data-step]").forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      const clip = selectedClip();
      if (!clip) return;
      const i = Number(el.getAttribute("data-step"));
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
  root.querySelector<HTMLSelectElement>('[data-act="clip-follow"]')?.addEventListener("change", (ev) => {
    const clip = selectedClip();
    if (clip) clip.followAction = (ev.target as HTMLSelectElement).value as FollowAction;
  });
  root.querySelector<HTMLInputElement>('[data-act="clip-swing"]')?.addEventListener("input", (ev) => {
    const clip = selectedClip();
    if (clip) clip.swing = Number((ev.target as HTMLInputElement).value);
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

  const afterGenerate = async (msg: string, preferPlayAlong = false) => {
    engine.setProject(project);
    // Match desktop: stop whatever was playing, then audition the new material.
    engine.stop();
    const playAlong = preferPlayAlong
      ? project.tracks.findIndex((t) => t.name === "Play Along")
      : -1;
    const focus =
      playAlong >= 0 ? playAlong : Math.min(gen.targetTrack, project.tracks.length - 1);
    if (focus >= 0) {
      gen.targetTrack = focus;
      selected = { track: focus, scene: 0 };
      project.tracks.forEach((t, i) => {
        t.armed = i === focus;
      });
    } else {
      selected = { track: gen.targetTrack, scene: 0 };
    }
    const ok = await ensureDesktopVoices();
    if (project.arrangementPlay) {
      tab = "arrangement";
      await engine.play();
    } else {
      tab = "session";
      engine.launchScene(0);
      await engine.play();
    }
    setStatus(
      ok
        ? `${msg} — playing · FluidR3 voices (desktop SoundFont)`
        : `${msg} — playing · thin synth fallback — enable FluidR3 in Settings for desktop sound`,
      !ok && soundfontPreferred(),
    );
    render();
  };

  async function ensureDesktopVoices(): Promise<boolean> {
    if (soundfontReady()) {
      engine.preferSoundfont = true;
      return true;
    }
    if (!soundfontPreferred()) {
      engine.preferSoundfont = false;
      return false;
    }
    setStatus("Loading FluidR3 (same voices as desktop)…");
    render();
    const ctx = await engine.ensure();
    const master = engine.masterNode;
    if (!master) return false;
    const ok = await ensureRealInstruments(ctx, master, () => {
      setStatus(soundfontStatus());
    });
    engine.preferSoundfont = ok;
    return ok;
  }

  root.querySelector<HTMLSelectElement>('[data-act="gen-role"]')?.addEventListener("change", (ev) => {
    gen.role = (ev.target as HTMLSelectElement).value as TrackRole;
  });
  root.querySelector<HTMLSelectElement>('[data-act="gen-target"]')?.addEventListener("change", (ev) => {
    gen.targetTrack = Number((ev.target as HTMLSelectElement).value);
    render();
  });
  root.querySelector<HTMLSelectElement>('[data-act="gen-style"]')?.addEventListener("change", (ev) => {
    gen.styleId = (ev.target as HTMLSelectElement).value;
    applyStyleDefaults(gen);
    render();
  });
  root.querySelectorAll<HTMLElement>('[data-act="gen-mode"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      gen.mode = (el.getAttribute("data-val") as GenerateMode) || "random";
      render();
    });
  });
  root.querySelectorAll<HTMLElement>('[data-act="gen-root"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      gen.root = Number(el.getAttribute("data-val"));
      render();
    });
  });
  root.querySelector<HTMLSelectElement>('[data-act="gen-scale"]')?.addEventListener("change", (ev) => {
    gen.scale = (ev.target as HTMLSelectElement).value as ScaleKind;
    render();
  });
  root.querySelector<HTMLSelectElement>('[data-act="gen-preset"]')?.addEventListener("change", (ev) => {
    gen.preset = (ev.target as HTMLSelectElement).value;
    render();
  });
  root.querySelector<HTMLSelectElement>('[data-act="gen-chords"]')?.addEventListener("change", (ev) => {
    gen.chordCount = Number((ev.target as HTMLSelectElement).value);
    render();
  });
  root.querySelector<HTMLInputElement>('[data-act="gen-wild"]')?.addEventListener("input", (ev) => {
    gen.wildness = Number((ev.target as HTMLInputElement).value) / 100;
  });
  root.querySelector<HTMLInputElement>('[data-act="gen-sevenths"]')?.addEventListener("change", (ev) => {
    gen.includeSevenths = (ev.target as HTMLInputElement).checked;
    render();
  });
  root.querySelector<HTMLInputElement>('[data-act="gen-borrow"]')?.addEventListener("change", (ev) => {
    gen.borrowChords = (ev.target as HTMLInputElement).checked;
    render();
  });
  root.querySelector<HTMLInputElement>('[data-act="gen-seed"]')?.addEventListener("change", (ev) => {
    gen.seed = Number((ev.target as HTMLInputElement).value) >>> 0;
    render();
  });
  root.querySelector<HTMLElement>('[data-act="gen-reshuffle"]')?.addEventListener("click", async () => {
    await tap();
    gen.seed = freshSeed();
    render();
  });
  root.querySelector<HTMLSelectElement>('[data-act="gen-pattern"]')?.addEventListener("change", (ev) => {
    gen.pattern = (ev.target as HTMLSelectElement).value as ArpPattern;
  });
  root.querySelector<HTMLSelectElement>('[data-act="gen-rhythm"]')?.addEventListener("change", (ev) => {
    gen.rhythm = (ev.target as HTMLSelectElement).value as RhythmFeel;
  });
  root.querySelector<HTMLSelectElement>('[data-act="gen-steps"]')?.addEventListener("change", (ev) => {
    gen.stepsPerChord = Number((ev.target as HTMLSelectElement).value) as 4 | 8 | 16;
  });
  root.querySelector<HTMLInputElement>('[data-act="gen-octave"]')?.addEventListener("change", (ev) => {
    gen.octave = Math.max(1, Math.min(5, Number((ev.target as HTMLInputElement).value) || 3));
    render();
  });
  root.querySelector<HTMLInputElement>('[data-act="gen-beats"]')?.addEventListener("change", (ev) => {
    gen.lengthBeats = Math.max(1, Math.min(32, Number((ev.target as HTMLInputElement).value) || 4));
  });
  root.querySelector<HTMLInputElement>('[data-act="gen-surprise"]')?.addEventListener("change", (ev) => {
    gen.songSurprise = (ev.target as HTMLInputElement).checked;
  });
  root.querySelector<HTMLElement>('[data-act="gen-track"]')?.addEventListener("click", async () => {
    await tap();
    if (gen.mode === "random") gen.seed = freshSeed();
    if (await runGenerateSafe("track", () => applyGenerateTrack(project, gen))) {
      await afterGenerate(`Generated ${gen.role} on ${project.tracks[gen.targetTrack]?.name ?? "track"}`);
    }
  });
  root.querySelector<HTMLElement>('[data-act="gen-band"]')?.addEventListener("click", async () => {
    await tap();
    gen.seed = freshSeed();
    if (await runGenerateSafe("band", () => applyGenerateBand(project, gen))) {
      await afterGenerate("Random band generated", true);
    }
  });
  root.querySelector<HTMLElement>('[data-act="gen-song"]')?.addEventListener("click", async () => {
    await tap();
    gen.seed = freshSeed();
    showToast("Generating song…");
    let songMsg = "";
    if (
      await runGenerateSafe("song", async () => {
        songMsg = await applyGenerateSong(project, gen);
      })
    ) {
      // Same status line Mac shows from apply_generate_song (style, key, form, Learn…).
      await afterGenerate(songMsg || "Random song", true);
    }
  });
  root.querySelector<HTMLElement>('[data-act="gen-undo"]')?.addEventListener("click", async () => {
    await tap();
    if (!generateUndo) {
      showToast("Nothing to undo", true);
      return;
    }
    project = generateUndo;
    generateUndo = null;
    engine.stop();
    engine.setProject(project);
    selected = { track: 0, scene: 0 };
    showToast("Generate undone");
    setStatus("Restored previous project (generate undo)");
    persistProject(true);
    render();
  });

  root.querySelector<HTMLElement>('[data-act="piano-oct-down"]')?.addEventListener("click", async () => {
    await tap();
    pianoOctave = Math.max(1, pianoOctave - 1);
    render();
  });
  root.querySelector<HTMLElement>('[data-act="piano-oct-up"]')?.addEventListener("click", async () => {
    await tap();
    pianoOctave = Math.min(6, pianoOctave + 1);
    render();
  });
  root.querySelector<HTMLSelectElement>('[data-act="piano-span"]')?.addEventListener("change", (ev) => {
    pianoSpan = Number((ev.target as HTMLSelectElement).value) === 2 ? 2 : 1;
    render();
  });
  root.querySelector<HTMLSelectElement>('[data-act="piano-guide"]')?.addEventListener("change", (ev) => {
    const v = (ev.target as HTMLSelectElement).value;
    pianoGuidePin = v === "follow" ? null : Number(v);
    render();
  });
  root.querySelector<HTMLSelectElement>('[data-act="piano-inst"]')?.addEventListener("change", (ev) => {
    const val = (ev.target as HTMLSelectElement).value as InstrumentKind;
    const armed = project.tracks.find((t) => t.armed) ?? project.tracks[selected?.track ?? 0];
    if (armed) {
      armed.instrument = val;
      for (const c of armed.clips) c.instrument = val;
    }
  });
  root.querySelector<HTMLElement>('[data-act="piano-record"]')?.addEventListener("click", async () => {
    await tap();
    pianoRecord = !pianoRecord;
    render();
  });
  root.querySelectorAll<HTMLElement>("[data-note]").forEach((el) => {
    const play = async () => {
      await tap();
      const note = Number(el.getAttribute("data-note"));
      const armed = project.tracks.find((t) => t.armed) ?? project.tracks[selected?.track ?? 0];
      if (!armed) return;
      pianoHeld = note;
      el.classList.add("is-held");
      await engine.ensure();
      const ti = project.tracks.indexOf(armed);
      engine.liveNoteOn(armed.instrument, note, 100, armed.volume * armed.fxGain, ti);
      recordNoteIntoClip(note);
    };
    const release = () => {
      const note = Number(el.getAttribute("data-note"));
      const armed = project.tracks.find((t) => t.armed) ?? project.tracks[selected?.track ?? 0];
      if (armed) engine.liveNoteOff(armed.instrument, note, project.tracks.indexOf(armed));
      pianoHeld = null;
      el.classList.remove("is-held");
    };
    el.addEventListener("pointerdown", (ev) => {
      ev.preventDefault();
      void play();
    });
    el.addEventListener("pointerup", release);
    el.addEventListener("pointercancel", release);
    el.addEventListener("pointerleave", release);
  });

  root.querySelectorAll<HTMLElement>("[data-push]").forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      const [ti, si] = (el.getAttribute("data-push") ?? "0:0").split(":").map(Number);
      selected = { track: ti, scene: si };
      engine.launchClip(ti, si);
      if (!engine.isPlaying) await engine.play();
      render();
    });
  });

  root.querySelector<HTMLSelectElement>('[data-act="dev-track"]')?.addEventListener("change", (ev) => {
    const ti = Number((ev.target as HTMLSelectElement).value);
    selected = { track: ti, scene: selected?.scene ?? 0 };
    render();
  });
  root.querySelector<HTMLSelectElement>('[data-act="dev-inst"]')?.addEventListener("change", (ev) => {
    const track = selected ? project.tracks[selected.track] : project.tracks[0];
    if (track) track.instrument = (ev.target as HTMLSelectElement).value as InstrumentKind;
  });
  root.querySelectorAll<HTMLInputElement>("[data-fx]").forEach((el) => {
    el.addEventListener("input", () => {
      const track = selected ? project.tracks[selected.track] : project.tracks[0];
      if (!track) return;
      const kind = el.getAttribute("data-fx");
      const v = Number(el.value);
      if (kind === "gain") track.fxGain = v / 100;
      if (kind === "delay") track.fxDelay = v / 100;
      if (kind === "reverb") track.fxReverb = v / 100;
      if (kind === "pan") track.pan = v / 100;
      engine.setProject(project);
    });
  });
  const bumpOctave = (track: (typeof project.tracks)[number] | undefined, delta: number) => {
    if (!track) return;
    track.octave = Math.max(-3, Math.min(3, (track.octave ?? 0) + delta));
    engine.setProject(project);
    render();
  };
  root.querySelector<HTMLElement>('[data-act="oct-down"]')?.addEventListener("click", async () => {
    await tap();
    bumpOctave(selected ? project.tracks[selected.track] : project.tracks[0], -1);
  });
  root.querySelector<HTMLElement>('[data-act="oct-up"]')?.addEventListener("click", async () => {
    await tap();
    bumpOctave(selected ? project.tracks[selected.track] : project.tracks[0], 1);
  });
  root.querySelectorAll<HTMLElement>("[data-oct-down]").forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      bumpOctave(project.tracks[Number(el.getAttribute("data-oct-down"))], -1);
    });
  });
  root.querySelectorAll<HTMLElement>("[data-oct-up]").forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      bumpOctave(project.tracks[Number(el.getAttribute("data-oct-up"))], 1);
    });
  });
  root.querySelector<HTMLElement>('[data-act="toggle-arm"]')?.addEventListener("click", async () => {
    await tap();
    const ti = selected?.track ?? 0;
    project.tracks.forEach((t, i) => {
      t.armed = i === ti ? !t.armed : false;
    });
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

  root.querySelector<HTMLElement>('[data-act="arr-add"]')?.addEventListener("click", async () => {
    await tap();
    const last = project.arrangement[project.arrangement.length - 1];
    const sceneIndex = selected?.scene ?? 0;
    project.arrangement.push({
      id: `arr-${Date.now()}`,
      sceneIndex,
      startBar: last ? last.startBar + last.lengthBars : 0,
      lengthBars: 2,
    });
    render();
  });
  root.querySelector<HTMLElement>('[data-act="arr-rebuild"]')?.addEventListener("click", async () => {
    await tap();
    project.arrangement = project.scenes.map((_, i) => ({
      id: `arr-${i}-${Date.now()}`,
      sceneIndex: i,
      startBar: i * 2,
      lengthBars: 2,
    }));
    setStatus("Arrangement rebuilt from scenes.");
    render();
  });

  root.querySelector<HTMLSelectElement>('[data-act="set-quantize"]')?.addEventListener("change", (ev) => {
    project.launchQuantize = (ev.target as HTMLSelectElement).value as Project["launchQuantize"];
  });
  root.querySelector<HTMLInputElement>('[data-act="set-name"]')?.addEventListener("change", (ev) => {
    project.name = (ev.target as HTMLInputElement).value || project.name;
  });
  root.querySelector<HTMLElement>('[data-act="sf-enable"]')?.addEventListener("click", async () => {
    await tap();
    try {
      setSoundfontPreferred(true);
      const ok = await ensureDesktopVoices();
      setStatus(ok ? "Real instruments enabled (FluidR3 GM)." : soundfontStatus(), !ok);
      render();
    } catch (e) {
      setStatus(e instanceof Error ? e.message : "SoundFont failed", true);
      render();
    }
  });
  root.querySelector<HTMLElement>('[data-act="sf-disable"]')?.addEventListener("click", async () => {
    await tap();
    setSoundfontPreferred(false);
    disableSoundfont();
    engine.preferSoundfont = false;
    setStatus("Thin procedural synth — will sound electronic.");
    render();
  });
  root.querySelectorAll<HTMLElement>('[data-act="open-feedback"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      feedbackOpen = true;
      render();
    });
  });
  root.querySelector<HTMLElement>('[data-act="open-repo"]')?.addEventListener("click", async () => {
    await tap();
    window.open(GITHUB_REPO_URL, "_blank", "noopener,noreferrer");
  });
  root.querySelector<HTMLElement>('[data-act="open-donate"]')?.addEventListener("click", async () => {
    await tap();
    window.open(DONATE_URL, "_blank", "noopener,noreferrer");
  });
  root.querySelectorAll<HTMLElement>('[data-act="feedback-cancel"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      feedbackOpen = false;
      render();
    });
  });
  root.querySelector<HTMLTextAreaElement>('[data-act="feedback-notes"]')?.addEventListener("input", (ev) => {
    feedbackNotes = (ev.target as HTMLTextAreaElement).value;
  });
  root.querySelector<HTMLInputElement>('[data-act="feedback-shot"]')?.addEventListener("change", (ev) => {
    feedbackIncludeShot = (ev.target as HTMLInputElement).checked;
  });
  root.querySelector<HTMLElement>('[data-act="feedback-submit"]')?.addEventListener("click", async () => {
    await tap();
    await submitFeedback();
  });
  root.querySelector<HTMLElement>('[data-act="check-updates"]')?.addEventListener("click", async () => {
    await tap();
    await runUpdateCheck(true);
  });
  root.querySelectorAll<HTMLElement>('[data-act="download-update"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      if (updateInfo) {
        openUpdateDownload(updateInfo);
        showToast(`Downloading ${updateInfo.assetName}…`);
      }
    });
  });
  root.querySelectorAll<HTMLElement>('[data-act="dismiss-update"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      if (updateInfo) {
        updateDismissedTag = updateInfo.tag;
        showToast(`Update ${updateInfo.tag} reminder dismissed — still in Settings`);
        render();
      }
    });
  });
  root.querySelectorAll<HTMLElement>('[data-act="open-update"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      tab = "settings";
      menuOpen = false;
      render();
    });
  });
  root.querySelectorAll<HTMLElement>('[data-act="release-notes"]').forEach((el) => {
    el.addEventListener("click", async () => {
      await tap();
      openReleasePage(updateInfo ?? undefined);
    });
  });

  root.querySelector<HTMLElement>('[data-act="midi-refresh"]')?.addEventListener("click", async () => {
    await tap();
    await refreshMidiAccess();
    setStatus(midiStatus());
    render();
  });
  root.querySelector<HTMLSelectElement>('[data-act="midi-port"]')?.addEventListener("change", (ev) => {
    selectMidiInput((ev.target as HTMLSelectElement).value || null);
  });
  root.querySelector<HTMLElement>('[data-act="midi-connect"]')?.addEventListener("click", async () => {
    await tap();
    await engine.ensure();
    await refreshMidiAccess();
    const ok = connectMidi();
    setStatus(midiStatus(), !ok);
    render();
  });
  root.querySelector<HTMLElement>('[data-act="midi-disconnect"]')?.addEventListener("click", async () => {
    await tap();
    disconnectMidi();
    engine.allNotesOff();
    setStatus(midiStatus());
    render();
  });
  root.querySelector<HTMLInputElement>('[data-act="midi-pads"]')?.addEventListener("change", (ev) => {
    setMidiMapPads((ev.target as HTMLInputElement).checked);
  });
}

function armedTrack() {
  return project.tracks.find((t) => t.armed) ?? project.tracks[selected?.track ?? 0];
}

function recordNoteIntoClip(note: number) {
  if (!pianoRecord) return;
  const clip = selectedClip();
  if (!clip || !selected) return;
  if (clip.poly.length) {
    clip.notes = clip.poly.map((p) => p[0] ?? 0);
    clip.poly = [];
  }
  while (clip.notes.length < 8) clip.notes.push(0);
  const empty = clip.notes.findIndex((n) => n === 0);
  if (empty >= 0) {
    clip.notes[empty] = note;
    clip.kind = "midi";
    if (clip.name === "Empty") clip.name = "Clip";
  }
}

setMidiHandlers({
  onNoteOn: (note, velocity) => {
    void (async () => {
      await engine.ensure();
      const track = armedTrack();
      if (!track) return;
      pianoHeld = note;
      engine.liveNoteOn(
        track.instrument,
        note,
        velocity,
        track.volume * track.fxGain,
        project.tracks.indexOf(track),
      );
      recordNoteIntoClip(note);
      if (midiMapPads()) {
        const coord = padCoordFromNote(note);
        if (coord) {
          const ti = coord.col % Math.max(1, project.tracks.length);
          const si = coord.row % Math.max(1, project.scenes.length);
          selected = { track: ti, scene: si };
          engine.launchClip(ti, si);
          if (!engine.isPlaying) void engine.play();
          if (tab === "session" || tab === "push") render();
        }
      }
      setStatus(`Note ${noteLabel(note)} vel ${velocity} → ${track.name}`);
      if (tab === "piano") {
        root.querySelectorAll<HTMLElement>("[data-note]").forEach((el) => {
          el.classList.toggle("is-held", Number(el.getAttribute("data-note")) === note);
        });
      }
    })();
  },
  onNoteOff: (note) => {
    const track = armedTrack();
    if (track) engine.liveNoteOff(track.instrument, note, project.tracks.indexOf(track));
    if (pianoHeld === note) pianoHeld = null;
    if (tab === "piano") {
      root.querySelectorAll<HTMLElement>("[data-note]").forEach((el) => {
        if (Number(el.getAttribute("data-note")) === note) el.classList.remove("is-held");
      });
    }
  },
  onControlChange: (controller, value) => {
    if (controller === 7) {
      const track = armedTrack();
      if (track) {
        track.volume = value / 127;
        setStatus(`${track.name} volume ${Math.round(track.volume * 100)}`);
      }
    }
  },
  onStatus: (msg, error) => setStatus(msg, !!error),
});

engine.setOnStep((step, beat) => {
  currentStep = step;
  if (tab === "editor") {
    root.querySelectorAll<HTMLElement>("[data-step]").forEach((el) => {
      const i = Number(el.getAttribute("data-step"));
      const count = root.querySelectorAll("[data-step]").length || 8;
      el.classList.toggle("is-now", step % count === i);
    });
  }
  if (tab === "piano") {
    const chips = root.querySelectorAll<HTMLElement>(".note-chip");
    const count = chips.length || 1;
    chips.forEach((el, i) => el.classList.toggle("is-now", step % count === i));
  }
  if (tab === "arrangement") {
    const totalBars = arrangementLengthBars(project);
    const bar = beat / 4;
    const pct = ((bar % totalBars) / totalBars) * 100;
    const head = root.querySelector<HTMLElement>("[data-playhead]");
    if (head) head.style.left = `${pct}%`;
    const active = regionAtBar(project, bar);
    root.querySelectorAll<HTMLElement>("[data-arr]").forEach((el) => {
      const i = Number(el.getAttribute("data-arr"));
      const region = project.arrangement[i];
      el.classList.toggle("is-active", !!active && region?.id === active.id);
    });
    const pos = root.querySelector(".arr-pos");
    if (pos) {
      const name = active ? project.scenes[active.sceneIndex]?.name ?? "" : "";
      pos.textContent = `Bar ${Math.floor(bar % totalBars) + 1} / ${totalBars}${name ? ` · ${name}` : ""}`;
    }
    // Keep session grid clip highlights in sync while Arr Play advances scenes
    if (project.arrangementPlay) {
      // light session-cell refresh only when scene changes would need full paint —
      // clip playing flags already updated by engine.launchScene
    }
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
    // Keep playing when the display sleeps — do NOT stop the engine.
    App.addListener("appStateChange", ({ isActive }) => {
      engine.setBackgrounded(!isActive);
      if (isActive) {
        void engine.ensure(); // resume AudioContext if the OS suspended it
        void runUpdateCheck(false);
      } else if (engine.isPlaying) {
        setStatus("Playing with screen off…");
      }
    });
  } catch {
    /* browser */
  }
  // Browser / WebView: same path when the tab is hidden or the phone locks.
  document.addEventListener("visibilitychange", () => {
    const hidden = document.visibilityState === "hidden";
    engine.setBackgrounded(hidden);
    if (!hidden) void engine.ensure();
  });
  void runUpdateCheck(false);
  // Long sessions: re-check GitHub every 4 hours.
  window.setInterval(() => {
    void runUpdateCheck(false);
  }, 4 * 60 * 60 * 1000);
})();

render();
