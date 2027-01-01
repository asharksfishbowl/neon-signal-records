use std::panic::{catch_unwind, AssertUnwindSafe};

use eframe::egui;
use nsr_audio::{
    clip_pattern, list_output_devices, load_wav_mono, project_timeline, AudioDeviceInfo,
    AudioEngine, ClipLaunch, EngineStatus, FxSlotSync,
};
use nsr_core::{
    AutomationTarget, Clip, ClipKind, FollowAction, InstrumentKind, LaunchQuantize, Project,
    TrackId, TrackKind, TransportState,
};
use nsr_midi::{
    ControllerEvent, MidiController, MidiHub, PadColor, PadCoord, PushDevice, PushEvent,
    PushMidir, PushModel, PushStub,
};

use crate::crash_report::{
    clear_pending, draw_crash_dialog, draw_feedback_dialog, open_github_issue, open_url,
    panic_payload_message, reveal_path, save_pending, save_screenshot_png, take_pending,
    CrashDialogAction, CrashReport, FeedbackDialogAction, FeedbackState,
};
use crate::update_check::{
    SemVer, UpdateCheckResult, UpdateChecker, UpdateDownloadResult, UpdateEvent, UpdateInfo,
};
use crate::history::History;
use crate::panels::{
    apply_generate, apply_generate_band, apply_generate_song, auto_role_for_track, clamp_piano_low,
    draw_arrangement_view, draw_bottom_tabs, draw_clip_editor, draw_device_rack,
    draw_devices_toggle, draw_file_menu, draw_page_tabs,
    draw_generate_window, draw_levels, draw_note_guide, draw_piano_overlay, draw_session_view,
    draw_settings, draw_transport, draw_update_banner, draw_virtual_push, edit_notes, edit_region,
    ensure_note_visible, glow_from_clip_notes, icon_button, next_from_clip_notes, note_glow_off,
    note_glow_on, pad_glow_on, split_beat, tick_note_glow, tick_pad_glow, AppView,
    ArrangementAction, ClipEditorState, DockTab, FileAction, GenerateAction, GenerateState,
    IconKind, MidiPortAction, NoteEdit, PianoGuide, RegionEdit, SessionAction, SessionLaunch,
    SettingsState, SettingsView, TimelineState, ToastQueue, TopBar, TransportAction,
    UpdateBannerAction, PIANO_DEFAULT_LOW,
};
use crate::theme::{neon_visuals, NEON_CYAN};

/// Session MIDI capture into the selected clip (Ableton-style clip record).
#[derive(Debug, Clone)]
struct MidiClipRecord {
    track: usize,
    scene: usize,
    length_beats: f32,
    notes: Vec<u8>,
    poly: Vec<Vec<u8>>,
    /// Beat position when REC was pressed (count-in starts here).
    armed_at_beat: f64,
    count_in_beats: f64,
}

/// Queued Session launch waiting for launch quantization.
#[derive(Debug, Clone)]
struct PendingLaunch {
    /// `None` = launch entire scene.
    track: Option<usize>,
    scene: usize,
    fire_at_beat: f64,
}

/// Recent MIDI for Capture MIDI (rolling history).
#[derive(Debug, Clone, Copy)]
struct CapturedHit {
    beat: f64,
    note: u8,
    track: usize,
}

/// The arrangement region a track is playing, as shown by playheads and glow.
#[derive(Debug, Clone, Copy, PartialEq)]
struct RegionPlay {
    scene: usize,
    /// Beat on the running clock where the clip's step 0 falls.
    anchor: f64,
    stretch: f64,
}

enum PushBackend {
    Stub(PushStub),
    Midir(PushMidir),
}

impl PushBackend {
    fn as_device(&mut self) -> &mut dyn PushDevice {
        match self {
            Self::Stub(s) => s,
            Self::Midir(m) => m,
        }
    }

    fn label(&self) -> String {
        match self {
            Self::Stub(s) => {
                if s.is_connected() {
                    format!("Push {:?}: Stub", s.model())
                } else {
                    "Push: Disconnected".into()
                }
            }
            Self::Midir(m) => {
                let port = m.port_name().unwrap_or("MIDI");
                format!("Push {:?}: {port}", m.model())
            }
        }
    }
}

/// Root egui application for Neon Signal Records.
pub struct NeonSignalApp {
    project: Project,
    audio: AudioEngine,
    /// Cached Core Audio outputs (auto-scanned; Rescan in Settings → Audio).
    audio_devices: Vec<AudioDeviceInfo>,
    push: PushBackend,
    /// Scanned MIDI ports (refreshed from UI).
    midi: MidiHub,
    /// Generic native MIDI controller (any device).
    controller: MidiController,
    /// Selected MIDI input index in `midi.inputs`.
    midi_input_index: Option<usize>,
    /// Last port scan, so a keyboard plugged in after launch still connects.
    last_midi_scan: std::time::Instant,
    /// User chose Disconnect; do not auto-open the port again until they reconnect.
    midi_user_disconnected: bool,
    /// When true, notes 36–99 also launch session clips (Push-style grid).
    map_pads_to_session: bool,
    selected_track: usize,
    selected_instrument: Option<usize>,
    /// Clip open in the MIDI editor (track, scene).
    selected_clip: Option<(usize, usize)>,
    /// Full-window editor page, or none while Session / Arrangement is showing.
    dock: Option<DockTab>,
    /// Keys or Pads open along the bottom of the window.
    bottom: Option<DockTab>,
    /// Device rack open between the song view and Keys / Pads.
    devices_open: bool,
    /// Device rack collapsed to its header.
    devices_collapsed: bool,
    view: AppView,
    /// Clip copied with Cmd/Ctrl+C, pasted with Cmd/Ctrl+V.
    clip_clipboard: Option<Clip>,
    /// File > Master on export.
    export_master: bool,
    /// File > Sample rate for WAV / MP3 bounce, in Hz.
    export_sample_rate: u32,
    timeline: TimelineState,
    clip_editor: ClipEditorState,
    /// Undo / redo of clip and timeline edits.
    history: History,
    /// The last click was in the clip editor, so shortcuts act on notes.
    notes_focused: bool,
    /// Song beat where playback of the arrangement starts.
    start_beat: f64,
    /// Fingerprint of the arrangement the audio thread is playing.
    timeline_sent: Option<u64>,
    /// Note being previewed from the clip editor: track, note, when to stop.
    audition: Option<(usize, u8, std::time::Instant)>,
    /// Synthwave piano key glow intensities (MIDI note → 0..1).
    note_glow: [f32; 128],
    /// Virtual Push pad glow (row-major 8×8) — mirrors key lighting.
    pad_glow: [f32; 64],
    /// Notes currently held (controller / computer / click) — stay fully lit.
    notes_held: [bool; 128],
    /// Track whose notes the keyboard teaches (None = follow the track you play).
    keyboard_guide: Option<TrackId>,
    /// Guide-track notes sounding now (gold on the keyboard).
    guide_glow: [f32; 128],
    /// Guide-track notes on the next step.
    guide_next: [bool; 128],
    /// Lowest C of the two-octave neon keyboard window.
    piano_low: u8,
    /// Mouse-held key on the neon piano overlay.
    piano_pointer_note: Option<u8>,
    /// Active Session MIDI record into a clip (None when not recording MIDI).
    midi_clip_record: Option<MidiClipRecord>,
    /// Launches waiting for quantize boundary.
    pending_launches: Vec<PendingLaunch>,
    /// Rolling MIDI history for Capture MIDI (~8 bars).
    midi_capture_buf: Vec<CapturedHit>,
    /// Beat when each track's playing clip started (for follow actions).
    clip_started_beat: Vec<f64>,
    /// What each track plays from the arrangement right now.
    region_play: Vec<Option<RegionPlay>>,
    /// Fingerprint of last FX sync (avoid redundant rebuilds from UI side).
    last_fx_fingerprint: u64,
    /// Fingerprint of last mixer/send/tone sync (avoid locking audio every frame).
    last_mixer_fingerprint: u64,
    /// Last volume/pan for automation write detection.
    last_auto_vals: Vec<(f32, f32)>,
    generate: GenerateState,
    generate_open: bool,
    /// One-step undo snapshot taken right before the last successful generate.
    generate_undo: Option<Box<Project>>,
    settings: SettingsState,
    new_track_name: String,
    status_message: String,
    /// Path of the open `.nsrproj`, if saved.
    project_path: Option<std::path::PathBuf>,
    /// True when the session differs from the last save / open / new.
    project_dirty: bool,
    /// Synthwave NSR logo (optional — missing file is fine).
    brand_logo: Option<egui::TextureHandle>,
    pending_window_title: Option<String>,
    /// Deferred so native dialogs run outside egui paint (macOS).
    pending_file_action: Option<FileAction>,
    toasts: ToastQueue,
    /// Splash overlay countdown (seconds). None = done.
    splash_secs_left: Option<f32>,
    /// Pending crash / Generate failure → GitHub issue dialog.
    pending_crash: Option<CrashReport>,
    /// GitHub releases/latest — notify when a newer build is pushed.
    updates: UpdateChecker,
    /// Cached newer release (for Download / Release notes actions).
    pending_update: Option<UpdateInfo>,
    /// Tag the user dismissed via “Later” — show again only for a newer tag.
    update_dismissed_tag: Option<String>,
    /// Quit after macOS helper is armed so the bundle can be replaced.
    quit_for_update: bool,
    /// Always-available Report an issue dialog (+ optional screencap).
    feedback: FeedbackState,
}


impl NeonSignalApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(neon_visuals());
        let brand_logo = load_brand_logo(&cc.egui_ctx);

        let mut project = Project::blank();
        project.merge_factory_instruments();
        let tracks = project.tracks.len();
        let audio = AudioEngine::start_or_stub(tracks);
        let audio_devices = list_output_devices();

        let midi = MidiHub::scan_or_empty();
        let mut midi_input_index = midi.default_input_index(None);

        // Arm first track so live MIDI has a clear target.
        if let Some(t) = project.tracks.get_mut(0) {
            t.armed = true;
        }

        let mut controller = MidiController::new();
        let wake_ctx = cc.egui_ctx.clone();
        controller.set_waker(move || wake_ctx.request_repaint());
        let mut status_message =
            "Ready — play MiniLab keys, or A–K on the computer keyboard.".to_string();
        // AudioEngine::start_or_stub already tried to load/fetch FluidR3.
        let piano_status = audio.sampled_piano_status();
        if audio.sampled_piano_ready() {
            status_message = format!("{status_message} · {piano_status}");
        } else {
            status_message = format!("{status_message} · Piano: {piano_status}");
        }

        // Auto-connect the best playable port (e.g. "Minilab3 MIDI", not MCU/HUI).
        if let Some(port) = midi.best_playable_input() {
            let name = port.name.clone();
            let index = port.index;
            match controller.connect_name(&name) {
                Ok(()) => {
                    midi_input_index = Some(index);
                    let piano = if audio.sampled_piano_ready() {
                        " · Sampled grand ready"
                    } else {
                        ""
                    };
                    status_message = format!(
                        "MIDI auto-connected: {name} — play keys{piano}"
                    );
                }
                Err(e) => {
                    status_message = format!(
                        "MIDI port “{name}” found but open failed: {e}. Open Settings > MIDI."
                    );
                    log::warn!("nsr-ui: auto-connect failed for {name}: {e}");
                }
            }
        } else if midi.inputs.is_empty() {
            status_message =
                "No MIDI inputs — plug in MiniLab 3, then Settings > MIDI > Refresh/Connect."
                    .into();
        }

        Self {
            project,
            audio,
            audio_devices,
            push: PushBackend::Stub(PushStub::new(PushModel::Push2)),
            midi,
            controller,
            midi_input_index,
            last_midi_scan: std::time::Instant::now(),
            midi_user_disconnected: false,
            map_pads_to_session: false,
            selected_track: 0,
            selected_instrument: Some(0),
            selected_clip: Some((0, 0)),
            dock: None,
            bottom: Some(DockTab::Keys),
            devices_open: true,
            devices_collapsed: false,
            view: AppView::Session,
            clip_clipboard: None,
            export_master: true,
            export_sample_rate: crate::panels::file_menu::DEFAULT_EXPORT_SAMPLE_RATE,
            timeline: TimelineState::default(),
            clip_editor: ClipEditorState::default(),
            history: History::default(),
            notes_focused: false,
            start_beat: 0.0,
            timeline_sent: None,
            audition: None,
            note_glow: [0.0; 128],
            keyboard_guide: None,
            guide_glow: [0.0; 128],
            guide_next: [false; 128],
            pad_glow: [0.0; 64],
            notes_held: [false; 128],
            piano_low: PIANO_DEFAULT_LOW,
            piano_pointer_note: None,
            midi_clip_record: None,
            pending_launches: Vec::new(),
            midi_capture_buf: Vec::new(),
            region_play: Vec::new(),
            clip_started_beat: vec![0.0; tracks],
            last_fx_fingerprint: 0,
            last_mixer_fingerprint: 0,
            last_auto_vals: Vec::new(),
            generate: GenerateState::default(),
            generate_open: false,
            generate_undo: None,
            settings: SettingsState::default(),
            new_track_name: String::new(),
            status_message,
            project_path: None,
            project_dirty: false,
            brand_logo,
            pending_window_title: None,
            pending_file_action: None,
            toasts: ToastQueue::default(),
            splash_secs_left: Some(2.0),
            pending_crash: take_pending(),
            updates: {
                let mut u = UpdateChecker::new();
                u.ensure_started();
                u
            },
            pending_update: None,
            update_dismissed_tag: None,
            quit_for_update: false,
            feedback: FeedbackState::default(),
        }
    }

    fn show_update_banner(&self) -> bool {
        match &self.pending_update {
            Some(info) => self.update_dismissed_tag.as_deref() != Some(info.tag.as_str()),
            None => false,
        }
    }

    fn generate_context_line(&self) -> String {
        format!(
            "style={} · region={} · seed={} · root={} · scale={:?} · chords={} · steps={} · beats={:.0} · role={:?} · wildness={:.2} · tracks={}",
            self.generate.style.label(),
            self.generate.style.region(),
            self.generate.seed,
            self.generate.root,
            self.generate.scale,
            self.generate.chord_count,
            self.generate.steps_per_chord,
            self.generate.length_beats,
            self.generate.role,
            self.generate.wildness,
            self.project.tracks.len(),
        )
    }

    fn offer_crash_report(&mut self, report: CrashReport) {
        save_pending(&report);
        self.status_message = report.summary.clone();
        self.toast_err(report.summary.clone());
        self.pending_crash = Some(report);
    }

    fn update_status_line(&self) -> String {
        if self.updates.downloading {
            return "Downloading & installing update…".into();
        }
        match &self.updates.last {
            None => format!("v{} — checking GitHub…", SemVer::current()),
            Some(UpdateCheckResult::UpToDate { current, latest }) => {
                format!("v{current} — up to date (latest {latest})")
            }
            Some(UpdateCheckResult::Available(info)) => {
                let mb = info.asset_bytes as f64 / (1024.0 * 1024.0);
                format!(
                    "v{} installed, {} available ({}, {:.1} MB)",
                    SemVer::current(),
                    info.tag,
                    info.asset_name,
                    mb
                )
            }
            Some(UpdateCheckResult::Failed(e)) => {
                format!("v{} — check failed: {e}", SemVer::current())
            }
        }
    }

    fn poll_screenshot_events(&mut self, ctx: &egui::Context) {
        if !self.feedback.awaiting_screenshot {
            return;
        }
        let events: Vec<egui::Event> = ctx.input(|i| i.raw.events.clone());
        for ev in events {
            let egui::Event::Screenshot { image, .. } = ev else {
                continue;
            };
            self.feedback.awaiting_screenshot = false;
            match save_screenshot_png(&image) {
                Ok(path) => {
                    self.feedback.screenshot_path = Some(path.clone());
                    self.feedback.status =
                        "Screenshot saved — attach it on GitHub after opening the issue.".into();
                    self.toast_ok(format!("Screenshot: {}", path.display()));
                    if self.feedback.submit_after_capture {
                        self.feedback.submit_after_capture = false;
                        self.submit_feedback_issue();
                    }
                }
                Err(e) => {
                    self.feedback.submit_after_capture = false;
                    self.feedback.status = format!("Screenshot failed: {e}");
                    self.toast_err(format!("Screenshot failed: {e}"));
                }
            }
        }
    }

    fn submit_feedback_issue(&mut self) {
        let shot = if self.feedback.include_screenshot {
            self.feedback.screenshot_path.clone()
        } else {
            None
        };
        let report = CrashReport::feedback(
            &self.feedback.notes,
            shot.as_deref(),
            &self.generate_context_line(),
        );
        match open_github_issue(&report) {
            Ok(()) => {
                self.toast_ok(
                    "Opened GitHub issue form — attach the PNG from Downloads if you captured one",
                );
                self.feedback.open = false;
                self.feedback.awaiting_screenshot = false;
                self.feedback.submit_after_capture = false;
            }
            Err(e) => {
                self.feedback.status = format!("Could not open browser: {e}");
                self.toast_err(format!("Could not open browser: {e}"));
            }
        }
    }

    fn handle_feedback_dialog(&mut self, ctx: &egui::Context) {
        match draw_feedback_dialog(ctx, &mut self.feedback) {
            FeedbackDialogAction::CaptureScreenshot => {
                self.feedback.awaiting_screenshot = true;
                self.feedback.submit_after_capture = false;
                self.feedback.status = "Capturing window…".into();
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
            }
            FeedbackDialogAction::Submit => {
                if self.feedback.include_screenshot
                    && self.feedback.screenshot_path.is_none()
                    && !self.feedback.awaiting_screenshot
                {
                    self.feedback.awaiting_screenshot = true;
                    self.feedback.submit_after_capture = true;
                    self.feedback.status = "Capturing screenshot — issue opens next…".into();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
                    return;
                }
                self.submit_feedback_issue();
            }
            FeedbackDialogAction::RevealScreenshot => {
                if let Some(path) = &self.feedback.screenshot_path {
                    if let Err(e) = reveal_path(path) {
                        self.toast_err(e);
                    }
                }
            }
            FeedbackDialogAction::Dismiss => {
                self.feedback.open = false;
                self.feedback.awaiting_screenshot = false;
                self.feedback.submit_after_capture = false;
            }
            FeedbackDialogAction::None => {}
        }
    }

    fn poll_updates(&mut self) {
        self.updates.maybe_recheck();
        let Some(ev) = self.updates.poll() else {
            return;
        };
        match ev {
            UpdateEvent::Check(UpdateCheckResult::Available(info)) => {
                let fresh = self.pending_update.as_ref().map(|p| p.tag.as_str()) != Some(info.tag.as_str());
                self.pending_update = Some(info.clone());
                if fresh {
                    // New tag → clear a prior “Later” so the banner returns.
                    if self.update_dismissed_tag.as_deref() != Some(info.tag.as_str()) {
                        self.update_dismissed_tag = None;
                    }
                    self.toast_ok(format!(
                        "Update {} available — Install from the banner or Settings > About",
                        info.tag
                    ));
                }
                self.status_message = format!("Update {} available", info.tag);
            }
            UpdateEvent::Check(UpdateCheckResult::UpToDate { .. }) => {
                self.pending_update = None;
                self.update_dismissed_tag = None;
                // Silent when already current — About status line still updates.
            }
            UpdateEvent::Check(UpdateCheckResult::Failed(e)) => {
                self.status_message = format!("Update check: {e}");
            }
            UpdateEvent::Download(UpdateDownloadResult::Saved { path, bytes }) => {
                let mb = bytes as f64 / (1024.0 * 1024.0);
                self.toast_ok(format!(
                    "Saved {:.1} MB — install from {}",
                    mb,
                    path.display()
                ));
                self.status_message = format!("Update downloaded to {}", path.display());
            }
            UpdateEvent::Download(UpdateDownloadResult::InstalledAndRelaunching { dest }) => {
                self.toast_ok("Update ready — restarting…");
                self.status_message = format!(
                    "Installing {} — quitting so the app can be replaced",
                    dest.display()
                );
                self.quit_for_update = true;
            }
            UpdateEvent::Download(UpdateDownloadResult::Failed(e)) => {
                self.toast_err(format!("Update failed: {e}"));
                self.status_message = format!("Update failed: {e}");
            }
        }
    }

    fn handle_crash_dialog(&mut self, ctx: &egui::Context) {
        let Some(report) = self.pending_crash.clone() else {
            return;
        };
        match draw_crash_dialog(ctx, &report) {
            CrashDialogAction::Report => match open_github_issue(&report) {
                Ok(()) => {
                    clear_pending();
                    self.pending_crash = None;
                    self.toast_ok("Opened GitHub issue form — submit when ready");
                }
                Err(e) => self.toast_err(format!("Could not open browser: {e}")),
            },
            CrashDialogAction::Dismiss => {
                clear_pending();
                self.pending_crash = None;
            }
            CrashDialogAction::Copied => {
                self.toast_ok("Crash details copied");
            }
            CrashDialogAction::None => {}
        }
    }

    fn apply_midi_port_action(&mut self, action: MidiPortAction) {
        if action.refresh {
            self.midi_user_disconnected = false;
            self.last_midi_scan = std::time::Instant::now();
            self.midi.refresh();
            if self.midi_input_index.is_none() {
                self.midi_input_index = self.midi.default_input_index(None);
            }
            // Listing a port ≠ hearing keys. Auto-open the best playable input after Refresh
            // so Donner / USB class keyboards work without a second Connect click.
            if !self.controller.is_connected() {
                if let Some(port) = self.midi.best_playable_input() {
                    self.midi_input_index = Some(port.index);
                    self.connect_controller();
                    return;
                }
            } else if let Some(want) = self.controller.port_name().map(|s| s.to_string()) {
                // Re-bind after unplug/replug when the same name reappears under a new index.
                if !self.midi.inputs.iter().any(|p| {
                    Some(p.index) == self.midi_input_index && p.name == want
                }) && self.midi.inputs.iter().any(|p| p.name == want)
                {
                    if let Some(p) = self.midi.inputs.iter().find(|p| p.name == want) {
                        self.midi_input_index = Some(p.index);
                    }
                    self.connect_controller();
                    return;
                }
            }
            let best = self
                .midi
                .best_playable_input()
                .map(|p| format!(" — try “{}” then Connect if silent", p.name))
                .unwrap_or_default();
            let linked = if self.controller.is_connected() {
                format!(
                    " · listening on {}",
                    self.controller.port_name().unwrap_or("MIDI")
                )
            } else {
                " · not listening yet — pick a port / Connect".into()
            };
            self.status_message = format!(
                "MIDI ports: {} in / {} out{best}{linked}",
                self.midi.inputs.len(),
                self.midi.outputs.len()
            );
        }
        if let Some(i) = action.select_index {
            // Always open the selected port — dropdown selection used to only store the
            // index when disconnected, so Donner looked “recognized” but keys were mute.
            self.midi_user_disconnected = false;
            self.midi_input_index = Some(i);
            self.audio.live_all_notes_off();
            self.connect_controller();
        }
        if action.connect {
            self.midi_user_disconnected = false;
            self.connect_controller();
        }
        if action.disconnect {
            self.midi_user_disconnected = true;
            self.controller.disconnect();
            self.audio.live_all_notes_off();
            self.status_message = "MIDI controller disconnected".into();
        }
    }

    fn shift_piano_octave(&mut self, delta: i8) {
        if delta == 0 {
            return;
        }
        // Release computer-keyboard / click notes tied to the old window — leave MiniLab alone.
        let old_base = self.piano_low.saturating_add(12);
        for offset in 0..=12u8 {
            let note = old_base.saturating_add(offset).min(127);
            if self.notes_held.get(note as usize).copied().unwrap_or(false) {
                self.handle_live_note_off(note);
            }
        }
        if let Some(n) = self.piano_pointer_note.take() {
            self.handle_live_note_off(n);
        }

        let next = (self.piano_low as i16 + delta as i16 * 12).clamp(12, 96) as u8;
        self.piano_low = clamp_piano_low(next);
        let focus = self.piano_low.saturating_add(12) as i16 / 12 - 1;
        self.status_message = format!("Computer octave: C{focus}");
    }

    /// Computer keyboard → MIDI notes (same live path as the hardware controller).
    fn handle_computer_keyboard(&mut self, ctx: &egui::Context) {
        // Skip when typing into a text field.
        if ctx.wants_keyboard_input() {
            return;
        }

        let mut octave_delta = 0i8;
        ctx.input(|input| {
            for press in key_presses(input).filter(|p| !p.command) {
                match press.key {
                    egui::Key::Z => octave_delta -= 1,
                    egui::Key::X => octave_delta += 1,
                    _ => {}
                }
            }
        });
        if octave_delta != 0 {
            self.shift_piano_octave(octave_delta);
        }

        // A–K map relative to the visible keyboard: A = C one octave above `piano_low`
        // when the window is the default C3–C5 (low=48 → A plays C4=60).
        let base = self.piano_low.saturating_add(12); // C of the upper displayed octave
        let map: &[(egui::Key, u8)] = &[
            (egui::Key::A, 0),  // C
            (egui::Key::W, 1),
            (egui::Key::S, 2),
            (egui::Key::E, 3),
            (egui::Key::D, 4),
            (egui::Key::F, 5),
            (egui::Key::T, 6),
            (egui::Key::G, 7),
            (egui::Key::Y, 8),
            (egui::Key::H, 9),
            (egui::Key::U, 10),
            (egui::Key::J, 11),
            (egui::Key::K, 12), // C + 1oct
        ];
        let mut ons = Vec::new();
        let mut offs = Vec::new();
        ctx.input(|input| {
            for &(key, offset) in map {
                let note = base.saturating_add(offset).min(127);
                if key_presses(input).any(|p| p.key == key && !p.command && !p.repeat) {
                    ons.push(note);
                }
                if input.key_released(key) {
                    offs.push(note);
                }
            }
        });
        for note in ons {
            self.handle_live_note_on(note, 100);
        }
        for note in offs {
            self.handle_live_note_off(note);
        }
    }

    fn apply_transport(&mut self, action: TransportAction) {
        match action {
            TransportAction::None => {}
            TransportAction::Play => {
                if self.view == AppView::Arrangement
                    && !self.project.arrangement.regions.is_empty()
                {
                    self.play_arrangement();
                    self.status_message = "Playing the arrangement".into();
                    return;
                }
                self.leave_arrangement();
                let any_playing = self
                    .project
                    .tracks
                    .iter()
                    .any(|t| t.clips.iter().any(|c| c.is_playing));
                if any_playing {
                    self.project.play();
                    self.audio.set_playing(true);
                    self.resync_playing_clips();
                    self.status_message = "Playing".into();
                } else {
                    let scene = self
                        .selected_clip
                        .map(|(_, s)| s)
                        .unwrap_or(0)
                        .min(self.project.scenes.len().saturating_sub(1));
                    self.on_scene_launch(scene);
                    self.status_message = format!("Playing scene {}", scene + 1);
                }
            }
            TransportAction::Stop => {
                self.finish_midi_clip_record();
                self.pending_launches.clear();
                self.project.stop();
                self.audio.stop_all_clips();
                self.audio.set_playing(false);
                self.region_play.clear();
                self.push.as_device().clear_pads();
                self.status_message = "Stopped".into();
            }
            TransportAction::Record => {
                self.leave_arrangement();
                match self.begin_midi_clip_record() {
                    Ok(msg) => {
                        self.project.record();
                        self.audio.set_playing(true);
                        self.audio.start_record(); // master bus buffer (secondary)
                        self.resync_playing_clips();
                        self.status_message = msg;
                    }
                    Err(e) => {
                        self.status_message = format!("Record failed: {e}");
                    }
                }
            }
            TransportAction::CaptureMidi => {
                self.capture_recent_midi();
            }
            TransportAction::TempoChanged(bpm) => {
                self.project.set_tempo(bpm);
                self.audio.set_tempo(bpm);
                self.status_message = format!("Tempo {bpm:.1} BPM");
            }
            TransportAction::Undo => self.undo_edit(),
            TransportAction::Redo => {
                if self.history.redo(&mut self.project) {
                    self.after_edit();
                    self.status_message = "Redone".into();
                }
            }
            TransportAction::ToggleGenerate => self.generate_open = !self.generate_open,
            TransportAction::OpenSettings => self.settings.open = true,
            TransportAction::Report => self.feedback.open_fresh(),
            TransportAction::ViewChanged => {
                self.dock = None;
            }
        }
    }

    fn rolling(&self) -> bool {
        self.project.transport != TransportState::Stopped
    }

    /// Play the arrangement from the start marker.
    fn play_arrangement(&mut self) {
        self.finish_midi_clip_record();
        self.pending_launches.clear();
        self.project.stop();
        self.audio.stop_all_clips();
        self.region_play.clear();
        self.project.arrangement_play = true;
        self.sync_timeline();
        let len = self.project.arrangement.length_beats.max(1.0) as f64;
        self.audio.seek(self.start_beat.rem_euclid(len));
        self.timeline.resume_follow();
        self.project.play();
        self.audio.set_playing(true);
        self.tick_arrangement_play();
    }

    /// Hand playback back to Session clips. Launching a clip does this, like
    /// Ableton does; Play in the Arrangement view goes back to the song.
    fn leave_arrangement(&mut self) {
        if !self.project.arrangement_play {
            return;
        }
        self.project.arrangement_play = false;
        self.region_play.clear();
        self.sync_timeline();
    }

    /// Give the audio thread the current arrangement if it changed.
    fn sync_timeline(&mut self) {
        if !self.project.arrangement_play {
            if self.timeline_sent.take().is_some() {
                self.audio.set_timeline(None);
            }
            return;
        }
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.project.arrangement.length_beats.to_bits().hash(&mut h);
        for r in &self.project.arrangement.regions {
            (r.track, r.scene).hash(&mut h);
            for v in [r.start_beats, r.length_beats, r.offset_beats, r.stretch] {
                v.to_bits().hash(&mut h);
            }
        }
        for t in &self.project.tracks {
            if let Some(i) = t.instrument.and_then(|id| self.project.instrument(id)) {
                std::mem::discriminant(&i.kind).hash(&mut h);
                (i.gain.to_bits(), i.drum_program, i.sf_program).hash(&mut h);
            }
            t.octave.hash(&mut h);
            for c in &t.clips {
                (&c.notes, &c.poly, &c.velocities, &c.holds).hash(&mut h);
                (c.length_beats.to_bits(), c.swing.to_bits(), c.swing_unit).hash(&mut h);
            }
        }
        let fingerprint = Some(h.finish());
        if self.timeline_sent != fingerprint {
            self.timeline_sent = fingerprint;
            self.audio.set_timeline(Some(project_timeline(&self.project)));
        }
    }

    fn clip_launch_for(&self, track: usize, scene: usize) -> Option<ClipLaunch> {
        let track_ref = self.project.tracks.get(track)?;
        let clip = track_ref.clips.get(scene)?;
        Some(ClipLaunch {
            track,
            pattern: clip_pattern(&self.project, track_ref, clip)?.into(),
        })
    }

    /// Position inside a clip while it sounds, in clip beats.
    fn clip_play_beat(&self, track: usize, scene: usize) -> Option<f32> {
        let clip = self.project.tracks.get(track)?.clips.get(scene)?;
        if !self.rolling() || !clip.is_playing {
            return None;
        }
        let beat = self.audio.beat_position();
        let local = if self.project.arrangement_play {
            let r = self.region_play.get(track).copied().flatten()?;
            (beat - r.anchor) / r.stretch
        } else {
            beat
        };
        Some(local.rem_euclid(clip.length_beats.max(0.25) as f64) as f32)
    }

    /// Beat shown by the position display and the timeline playhead.
    fn shown_beat(&self) -> f64 {
        let len = self.project.arrangement.length_beats.max(1.0) as f64;
        match (self.rolling(), self.project.arrangement_play) {
            (true, true) => self.audio.beat_position().rem_euclid(len),
            (true, false) => self.audio.beat_position(),
            _ if self.view == AppView::Arrangement => self.start_beat,
            _ => 0.0,
        }
    }

    fn undo_edit(&mut self) {
        if self.history.undo(&mut self.project) {
            self.after_edit();
            self.status_message = "Undone".into();
        } else {
            self.undo_last_generate();
        }
    }

    /// Bring sound and selection in line with an edited project.
    fn after_edit(&mut self) {
        self.mark_dirty();
        let scenes = self.project.scenes.len();
        self.selected_clip = self.selected_clip.filter(|&(_, s)| s < scenes);
        if self.project.arrangement_play {
            self.sync_timeline();
            return;
        }
        for (t, s) in self.playing_cells() {
            if let Some(launch) = self.clip_launch_for(t, s) {
                self.audio.update_clip(launch);
            }
        }
    }

    /// Preview a note from the clip editor. Silent while the song is playing.
    fn play_audition(&mut self, track: usize, note: u8) {
        if self.rolling() {
            return;
        }
        self.stop_audition();
        let heard = self.heard_note(track, note);
        self.sound_note(track, heard, 90);
        let until = std::time::Instant::now() + std::time::Duration::from_millis(260);
        self.audition = Some((track, heard, until));
    }

    fn stop_audition(&mut self) {
        if let Some((track, note, _)) = self.audition.take() {
            self.audio.live_note_off(track, note);
        }
    }

    fn shifted_clip_notes(
        &self,
        track: usize,
        clip: &Clip,
    ) -> (f32, Vec<u8>, Vec<Vec<u8>>) {
        let drums = self.track_instrument(track).0 == InstrumentKind::DrumKit;
        let shift = |n: u8| {
            if n == 0 {
                0
            } else {
                self.project
                    .tracks
                    .get(track)
                    .and_then(|t| t.shift_note(n, drums))
                    .unwrap_or(0)
            }
        };
        (
            clip.length_beats,
            clip.notes.iter().copied().map(shift).collect(),
            clip.poly
                .iter()
                .map(|step| step.iter().copied().map(shift).filter(|&n| n != 0).collect())
                .collect(),
        )
    }

    /// Written pitch plus this track's octave. Drums keep the written note.
    fn heard_note(&self, track: usize, note: u8) -> u8 {
        let drums = self.track_instrument(track).0 == InstrumentKind::DrumKit;
        self.project
            .tracks
            .get(track)
            .and_then(|t| t.shift_note(note, drums))
            .unwrap_or(note)
    }

    fn launch_audio_for(&mut self, track: usize, scene: usize) -> bool {
        // Regions may start inside the clip and play it stretched.
        let region = if self.project.arrangement_play {
            self.region_play.get(track).copied().flatten()
        } else {
            None
        };
        let stretch = region.map_or(1.0, |r| r.stretch);
        let into = region.map_or(0.0, |r| self.audio.beat_position() - r.anchor);
        let start_secs = into.max(0.0) * 60.0 / self.project.tempo_bpm.max(1.0) as f64;
        let (path, length, warp_bpm, warp_on, gain) = {
            let track_ref = match self.project.tracks.get(track) {
                Some(t) => t,
                None => return false,
            };
            let clip = match track_ref.clips.get(scene) {
                Some(c) if c.kind == ClipKind::Audio => c,
                _ => return false,
            };
            let path = match &clip.audio_path {
                Some(p) if !p.is_empty() => p.clone(),
                _ => return false,
            };
            (
                path,
                clip.length_beats,
                clip.warp_bpm,
                clip.warp_enabled,
                track_ref.volume,
            )
        };
        match load_wav_mono(std::path::Path::new(&path)) {
            Ok((samples, file_sr)) => {
                let rate = if warp_on && warp_bpm > 1.0 {
                    self.project.tempo_bpm / warp_bpm
                } else {
                    1.0
                };
                self.audio.launch_audio_clip(
                    track,
                    samples,
                    file_sr,
                    rate / stretch as f32,
                    length,
                    gain.clamp(0.1, 1.5),
                    start_secs,
                );
                true
            }
            Err(e) => {
                self.status_message = format!("Audio clip load failed: {e}");
                false
            }
        }
    }

    /// Match audio engine to `is_playing` flags — launch active clips, silence the rest.
    fn resync_playing_clips(&mut self) {
        if self.project.arrangement_play {
            self.sync_timeline();
            return;
        }
        let mut launches = Vec::new();
        let mut audio_launches = Vec::new();
        let mut stops = Vec::new();
        for t in 0..self.project.tracks.len() {
            if let Some(scene) = self.project.tracks[t]
                .clips
                .iter()
                .position(|c| c.is_playing)
            {
                if self.project.tracks[t].clips[scene].kind == ClipKind::Audio {
                    audio_launches.push((t, scene));
                } else if let Some(launch) = self.clip_launch_for(t, scene) {
                    launches.push(launch);
                } else {
                    stops.push(t);
                }
            } else {
                stops.push(t);
            }
        }
        for t in stops {
            self.audio.stop_track(t);
        }
        for launch in launches {
            self.audio.launch_clip(launch);
        }
        for (t, s) in audio_launches {
            let _ = self.launch_audio_for(t, s);
        }
    }

    /// Show which clips the arrangement is playing. The audio thread starts and
    /// stops MIDI regions by itself; audio files are launched from here.
    fn tick_arrangement_play(&mut self) {
        self.sync_timeline();
        if !self.project.arrangement_play || !self.rolling() {
            return;
        }
        let beat = self.audio.beat_position();
        let len = self.project.arrangement.length_beats.max(1.0) as f64;
        let cycle = (beat / len).floor() * len;
        self.region_play.resize(self.project.tracks.len(), None);
        for t in 0..self.project.tracks.len() {
            let now = self
                .project
                .arrangement
                .region_at(t, beat)
                .map(|r| RegionPlay {
                    scene: r.scene,
                    anchor: cycle + r.anchor_beats() as f64,
                    stretch: r.stretch_factor() as f64,
                });
            if now == self.region_play[t] {
                continue;
            }
            self.region_play[t] = now;
            self.audio.stop_audio_track(t);
            let mut audio_scene = None;
            for (s, c) in self.project.tracks[t].clips.iter_mut().enumerate() {
                c.is_playing = now.is_some_and(|r| r.scene == s) && c.kind != ClipKind::Empty;
                if c.is_playing && c.kind == ClipKind::Audio {
                    audio_scene = Some(s);
                }
            }
            if let Some(s) = audio_scene {
                self.launch_audio_for(t, s);
            }
        }
    }

    fn on_clip_launch(&mut self, track: usize, scene: usize) {
        self.leave_arrangement();
        self.focus_track(track);
        self.selected_clip = Some((track, scene));
        self.queue_or_launch_clip(track, scene);
    }

    fn fire_clip_launch(&mut self, track: usize, scene: usize) {
        self.focus_track(track);
        self.selected_clip = Some((track, scene));
        if let Err(e) = self.project.launch_clip(track, scene) {
            self.status_message = format!("Launch failed: {e}");
            return;
        }

        self.resync_playing_clips();
        if self.project.tracks[track].clips[scene].is_playing {
            self.remember_clip_start(track);
            self.append_arrangement_if_recording(track, scene);
            let name = self.project.tracks[track].clips[scene].name.clone();
            self.status_message =
                format!("Launched “{name}” (track {}, scene {})", track + 1, scene + 1);
            if let Some(coord) = self.push.as_device().pad_for_clip(track, scene) {
                self.push
                    .as_device()
                    .set_pad_color(coord, PadColor::NEON_PURPLE);
            }
            if self.project.transport == TransportState::Stopped {
                self.project.play();
                self.audio.set_playing(true);
            }
        } else {
            self.status_message = format!("Empty slot (track {}, scene {})", track + 1, scene + 1);
        }
    }

    fn on_scene_launch(&mut self, scene: usize) {
        self.leave_arrangement();
        self.queue_or_launch_scene(scene);
    }

    fn fire_scene_launch(&mut self, scene: usize) {
        if let Err(e) = self.project.launch_scene(scene) {
            self.status_message = format!("Scene launch failed: {e}");
            return;
        }
        self.selected_clip = Some((self.selected_track, scene));
        self.resync_playing_clips();
        for t in 0..self.project.tracks.len() {
            if self.project.tracks[t]
                .clips
                .get(scene)
                .map(|c| c.is_playing)
                .unwrap_or(false)
            {
                self.remember_clip_start(t);
                self.append_arrangement_if_recording(t, scene);
            }
        }
        let name = self
            .project
            .scenes
            .get(scene)
            .map(|s| s.name.clone())
            .unwrap_or_else(|| format!("Scene {}", scene + 1));
        self.status_message = format!("Scene “{name}” launched");
        if self.project.transport == TransportState::Stopped {
            self.project.play();
            self.audio.set_playing(true);
        }
    }

    fn handle_pad_coord(&mut self, coord: PadCoord) {
        let track = coord.col as usize;
        let scene = coord.row as usize;
        if track < self.project.tracks.len() && scene < self.project.scenes.len() {
            self.on_clip_launch(track, scene);
        } else {
            self.status_message = format!(
                "Pad r{} c{} outside grid ({} scenes × {} tracks)",
                coord.row + 1,
                coord.col + 1,
                self.project.scenes.len(),
                self.project.tracks.len()
            );
        }
    }

    /// Live MIDI / neon keys follow the focused track (Device Rack selection).
    fn live_target_track(&self) -> usize {
        self.selected_track
            .min(self.project.tracks.len().saturating_sub(1))
    }

    fn track_instrument(&self, track: usize) -> (InstrumentKind, f32) {
        let track_ref = self.project.tracks.get(track);
        let preset = track_ref
            .and_then(|t| t.instrument)
            .and_then(|id| self.project.instrument(id));
        (
            preset.map(|i| i.kind).unwrap_or(InstrumentKind::SineSynth),
            preset.map(|i| i.gain).unwrap_or(0.35),
        )
    }

    fn sync_mixer_levels(&mut self) {
        self.project.sync_send_slots();
        let beat = self.audio.beat_position();
        let playing = matches!(
            self.project.transport,
            TransportState::Playing | TransportState::Recording
        );

        // Group solo cascades to children.
        let mut solo_mask: Vec<bool> = self.project.tracks.iter().map(|t| t.solo).collect();
        for (i, t) in self.project.tracks.iter().enumerate() {
            if t.kind == TrackKind::Group && t.solo {
                for &c in &t.child_indices {
                    if let Some(s) = solo_mask.get_mut(c) {
                        *s = true;
                    }
                }
            }
            let _ = i;
        }
        let any_solo = solo_mask.iter().any(|s| *s);

        let levels: Vec<(f32, bool, f32)> = self
            .project
            .tracks
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let mut vol = t.volume;
                let mut pan = t.controls.pan;
                if playing {
                    if let Some(v) = t.automation.value_at(AutomationTarget::Volume, beat) {
                        vol = v;
                    }
                    if let Some(p) = t.automation.value_at(AutomationTarget::Pan, beat) {
                        pan = p;
                    }
                }
                let muted = self.project.effective_mute(i)
                    || (any_solo && !solo_mask.get(i).copied().unwrap_or(false));
                // Groups don't contribute audio.
                let muted = muted || t.kind == TrackKind::Group;
                (vol, muted, pan)
            })
            .collect();

        // Sends → returns
        let returns = self.project.return_track_indices();
        let matrix: Vec<Vec<(usize, f32)>> = self
            .project
            .tracks
            .iter()
            .map(|t| {
                t.sends
                    .iter()
                    .enumerate()
                    .filter_map(|(si, &amt)| {
                        returns.get(si).copied().map(|ri| (ri, amt))
                    })
                    .collect()
            })
            .collect();

        let fingerprint = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            self.project.master_volume.to_bits().hash(&mut h);
            for &(v, m, p) in &levels {
                v.to_bits().hash(&mut h);
                m.hash(&mut h);
                p.to_bits().hash(&mut h);
            }
            returns.hash(&mut h);
            for row in &matrix {
                for &(ri, amt) in row {
                    ri.hash(&mut h);
                    amt.to_bits().hash(&mut h);
                }
            }
            for t in &self.project.tracks {
                let c = &t.controls;
                c.attack.to_bits().hash(&mut h);
                c.hardness.to_bits().hash(&mut h);
                c.brightness.to_bits().hash(&mut h);
                c.release.to_bits().hash(&mut h);
                c.cutoff.to_bits().hash(&mut h);
                c.resonance.to_bits().hash(&mut h);
                c.tone_gain.to_bits().hash(&mut h);
            }
            h.finish()
        };

        if fingerprint != self.last_mixer_fingerprint {
            self.last_mixer_fingerprint = fingerprint;
            self.audio
                .sync_levels(&levels, self.project.master_volume);
            self.audio.sync_sends(matrix, returns);

            // Instrument dials → each track's own SoundFont channel. Every track keeps
            // its own tone, so selecting a track never changes how the others sound.
            for (track, t) in self.project.tracks.iter().enumerate() {
                let c = &t.controls;
                self.audio.sync_tone(
                    track,
                    c.attack,
                    c.hardness,
                    c.brightness,
                    c.release,
                    c.cutoff,
                    c.resonance,
                    c.tone_gain,
                );
            }
        }

        self.sync_track_fx();
        self.tick_automation_write();
    }

    fn tick_automation_write(&mut self) {
        if self.project.transport != TransportState::Recording {
            self.last_auto_vals = self
                .project
                .tracks
                .iter()
                .map(|t| (t.volume, t.controls.pan))
                .collect();
            return;
        }
        let beat = self.audio.beat_position();
        if self.last_auto_vals.len() != self.project.tracks.len() {
            self.last_auto_vals = self
                .project
                .tracks
                .iter()
                .map(|t| (t.volume, t.controls.pan))
                .collect();
            return;
        }
        for (i, t) in self.project.tracks.iter_mut().enumerate() {
            if !t.automation.armed {
                if let Some(slot) = self.last_auto_vals.get_mut(i) {
                    *slot = (t.volume, t.controls.pan);
                }
                continue;
            }
            let (prev_v, prev_p) = self.last_auto_vals.get(i).copied().unwrap_or((t.volume, t.controls.pan));
            if (t.volume - prev_v).abs() > 0.001 {
                t.automation
                    .lane_mut(AutomationTarget::Volume)
                    .add_point(beat, t.volume);
            }
            if (t.controls.pan - prev_p).abs() > 0.001 {
                t.automation
                    .lane_mut(AutomationTarget::Pan)
                    .add_point(beat, t.controls.pan);
            }
            if let Some(slot) = self.last_auto_vals.get_mut(i) {
                *slot = (t.volume, t.controls.pan);
            }
        }
    }

    fn fx_fingerprint(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for track in &self.project.tracks {
            track.device_rack.len().hash(&mut h);
            for slot in &track.device_rack {
                slot.plugin.name.hash(&mut h);
                slot.bypassed.hash(&mut h);
                for (name, val) in &slot.params {
                    name.hash(&mut h);
                    val.to_bits().hash(&mut h);
                }
            }
        }
        h.finish()
    }

    fn sync_track_fx(&mut self) {
        let fingerprint = self.fx_fingerprint();
        if fingerprint == self.last_fx_fingerprint {
            return;
        }
        self.last_fx_fingerprint = fingerprint;
        let racks: Vec<Vec<FxSlotSync>> = self
            .project
            .tracks
            .iter()
            .map(|track| {
                track
                    .device_rack
                    .iter()
                    .map(|slot| FxSlotSync {
                        name: slot.plugin.name.clone(),
                        bypassed: slot.bypassed,
                        params: slot.params.clone(),
                    })
                    .collect()
            })
            .collect();
        self.audio.sync_track_fx(&racks);
    }

    fn quantize_fire_beat(&self) -> f64 {
        let q = self.project.launch_quantize.beats();
        let now = self.audio.beat_position();
        if q <= 0.0 {
            return now;
        }
        let next = ((now / q).floor() + 1.0) * q;
        // If we're extremely close to a boundary, fire on the next one still.
        if (next - now).abs() < 1e-6 {
            next + q
        } else {
            next
        }
    }

    fn queue_or_launch_clip(&mut self, track: usize, scene: usize) {
        if self.project.launch_quantize == LaunchQuantize::None
            || self.project.transport == TransportState::Stopped
        {
            self.fire_clip_launch(track, scene);
            return;
        }
        let fire_at = self.quantize_fire_beat();
        self.pending_launches.retain(|p| p.track != Some(track));
        self.pending_launches.push(PendingLaunch {
            track: Some(track),
            scene,
            fire_at_beat: fire_at,
        });
        self.status_message = format!(
            "Queued clip T{} S{} @ beat {:.2} ({})",
            track + 1,
            scene + 1,
            fire_at,
            self.project.launch_quantize.label()
        );
        // Ensure transport is rolling so the queue can fire.
        if self.project.transport == TransportState::Stopped {
            self.project.play();
            self.audio.set_playing(true);
        }
    }

    fn queue_or_launch_scene(&mut self, scene: usize) {
        if self.project.launch_quantize == LaunchQuantize::None
            || self.project.transport == TransportState::Stopped
        {
            self.fire_scene_launch(scene);
            return;
        }
        let fire_at = self.quantize_fire_beat();
        self.pending_launches.clear();
        self.pending_launches.push(PendingLaunch {
            track: None,
            scene,
            fire_at_beat: fire_at,
        });
        self.status_message = format!(
            "Queued scene {} @ beat {:.2} ({})",
            scene + 1,
            fire_at,
            self.project.launch_quantize.label()
        );
        if self.project.transport == TransportState::Stopped {
            self.project.play();
            self.audio.set_playing(true);
        }
    }

    fn tick_pending_launches(&mut self) {
        if self.pending_launches.is_empty() {
            return;
        }
        let now = self.audio.beat_position();
        let due: Vec<PendingLaunch> = self
            .pending_launches
            .iter()
            .filter(|p| now + 1e-4 >= p.fire_at_beat)
            .cloned()
            .collect();
        self.pending_launches
            .retain(|p| now + 1e-4 < p.fire_at_beat);
        for p in due {
            match p.track {
                Some(track) => self.fire_clip_launch(track, p.scene),
                None => self.fire_scene_launch(p.scene),
            }
        }
    }

    fn remember_clip_start(&mut self, track: usize) {
        if self.clip_started_beat.len() <= track {
            self.clip_started_beat.resize(track + 1, 0.0);
        }
        self.clip_started_beat[track] = self.audio.beat_position();
    }

    fn append_arrangement_if_recording(&mut self, track: usize, scene: usize) {
        if !self.project.record_to_arrangement {
            return;
        }
        let Some(clip) = self
            .project
            .tracks
            .get(track)
            .and_then(|t| t.clips.get(scene))
        else {
            return;
        };
        if !clip.is_playing || clip.kind == ClipKind::Empty {
            return;
        }
        let name = clip.name.clone();
        let color = clip.color;
        let len = clip.length_beats.max(0.25);
        let start = self.audio.beat_position() as f32;
        let region =
            nsr_core::ArrangementRegion::new(track, scene, start, len, name.clone(), color);
        self.project.arrangement.add_region(region);
        let last = self.project.arrangement.regions.len() - 1;
        self.project.arrangement.clear_under(last);
        self.project
            .arrangement_markers
            .push(format!("{name} @ {start:.1}"));
    }

    fn tick_follow_actions(&mut self) {
        if self.project.transport == TransportState::Stopped {
            return;
        }
        let now = self.audio.beat_position();
        let mut launches: Vec<(usize, usize)> = Vec::new();
        let mut stops: Vec<usize> = Vec::new();

        for (t, track) in self.project.tracks.iter().enumerate() {
            let Some((scene, clip)) = track
                .clips
                .iter()
                .enumerate()
                .find(|(_, c)| c.is_playing)
            else {
                continue;
            };
            if clip.follow_action == FollowAction::None {
                continue;
            }
            let started = self.clip_started_beat.get(t).copied().unwrap_or(now);
            let wait = if clip.follow_time_beats > 0.0 {
                clip.follow_time_beats as f64
            } else {
                clip.length_beats.max(0.25) as f64
            };
            if now - started + 1e-4 < wait {
                continue;
            }
            match clip.follow_action {
                FollowAction::None => {}
                FollowAction::Stop => stops.push(t),
                FollowAction::Next => {
                    let next = (scene + 1) % track.clips.len().max(1);
                    launches.push((t, next));
                }
                FollowAction::Prev => {
                    let prev = if scene == 0 {
                        track.clips.len().saturating_sub(1)
                    } else {
                        scene - 1
                    };
                    launches.push((t, prev));
                }
                FollowAction::Random => {
                    let candidates: Vec<usize> = track
                        .clips
                        .iter()
                        .enumerate()
                        .filter(|(i, c)| *i != scene && c.kind != ClipKind::Empty)
                        .map(|(i, _)| i)
                        .collect();
                    if let Some(&pick) = candidates.first() {
                        // Cheap deterministic pick from beat position.
                        let idx = (now.floor() as usize) % candidates.len();
                        launches.push((t, candidates.get(idx).copied().unwrap_or(pick)));
                    }
                }
            }
        }

        for t in stops {
            if let Some(track) = self.project.tracks.get_mut(t) {
                for c in &mut track.clips {
                    c.is_playing = false;
                }
            }
            self.audio.stop_track(t);
            self.status_message = format!("Follow: stop track {}", t + 1);
        }
        for (t, s) in launches {
            self.fire_clip_launch(t, s);
        }
    }

    fn push_capture_hit(&mut self, note: u8) {
        if note == 0 {
            return;
        }
        let beat = self.audio.beat_position();
        let track = self.live_target_track();
        self.midi_capture_buf.push(CapturedHit { beat, note, track });
        // Keep ~8 bars at current tempo (32 beats).
        let cutoff = beat - 32.0;
        self.midi_capture_buf.retain(|h| h.beat >= cutoff);
    }

    fn capture_recent_midi(&mut self) {
        let track = self.live_target_track();
        let scene = self
            .selected_clip
            .map(|(_, s)| s)
            .unwrap_or(0)
            .min(self.project.scenes.len().saturating_sub(1));
        let hits: Vec<CapturedHit> = self
            .midi_capture_buf
            .iter()
            .copied()
            .filter(|h| h.track == track)
            .collect();
        if hits.is_empty() {
            self.status_message = "Capture MIDI — nothing recent on this track".into();
            return;
        }

        let instrument = self
            .project
            .tracks
            .get(track)
            .and_then(|t| t.instrument)
            .or_else(|| self.project.instruments.first().map(|i| i.id));
        let Some(instrument) = instrument else {
            self.status_message = "Capture MIDI — no instrument".into();
            return;
        };

        let track_name = self
            .project
            .tracks
            .get(track)
            .map(|t| t.name.clone())
            .unwrap_or_else(|| "Track".into());

        let start = hits.iter().map(|h| h.beat).fold(f64::INFINITY, f64::min);
        let end = hits.iter().map(|h| h.beat).fold(f64::NEG_INFINITY, f64::max);
        let span = (end - start).max(1.0);
        let length_beats = ((span / 4.0).ceil() * 4.0).clamp(4.0, 32.0) as f32;
        let steps = 16usize;
        let mut notes = vec![0u8; steps];
        let mut poly = vec![Vec::new(); steps];
        for h in &hits {
            let local = (h.beat - start).rem_euclid(length_beats as f64);
            let step = ((local / length_beats as f64) * steps as f64).floor() as usize % steps;
            if notes[step] == 0 {
                notes[step] = h.note;
            } else if notes[step] != h.note && !poly[step].contains(&h.note) {
                poly[step].push(h.note);
            }
        }

        if let Some(clip) = self
            .project
            .tracks
            .get_mut(track)
            .and_then(|t| t.clips.get_mut(scene))
        {
            if clip.kind == ClipKind::Empty {
                clip.become_midi(
                    format!("{track_name} Capture"),
                    instrument,
                    notes.clone(),
                    [0x00, 0xf0, 0xff],
                );
            } else {
                clip.notes = notes;
                clip.kind = ClipKind::Midi;
            }
            clip.poly = poly;
            clip.length_beats = length_beats;
            if clip.instrument.is_none() {
                clip.instrument = Some(instrument);
            }
        }
        self.selected_clip = Some((track, scene));
        let count = hits.len();
        self.status_message = format!(
            "Captured {count} hits to track {} · scene {} ({length_beats:.0} beats)",
            track + 1,
            scene + 1
        );
        self.resync_playing_clips();
    }

    fn handle_live_note_on(&mut self, note: u8, velocity: u8) {
        if let Some(slot) = self.notes_held.get_mut(note as usize) {
            *slot = true;
        }
        note_glow_on(&mut self.note_glow, note);
        ensure_note_visible(&mut self.piano_low, note);
        let track = self.live_target_track();
        self.push_capture_hit(note);
        if self.project.transport == TransportState::Recording {
            self.capture_midi_record_note(note);
        }
        let heard = self.heard_note(track, note);
        self.sound_note(track, heard, velocity);

        let track_name = self
            .project
            .tracks
            .get(track)
            .map(|t| t.name.as_str())
            .unwrap_or("?");
        self.status_message = format!(
            "Note {} vel {velocity} on {track_name}",
            midi_note_label(note)
        );

        if self.map_pads_to_session {
            if let Some(coord) = PadCoord::from_note(note) {
                self.handle_pad_coord(coord);
            }
        }
    }

    /// Play a note live with a track's instrument.
    fn sound_note(&mut self, track: usize, note: u8, velocity: u8) {
        let (kind, gain) = self.track_instrument(track);
        let preset = self
            .project
            .tracks
            .get(track)
            .and_then(|t| t.instrument)
            .and_then(|id| self.project.instrument(id));
        let drum_program = preset.map(|p| p.drum_program).unwrap_or(0);
        let sf_program = preset
            .map(|p| p.resolved_sf_program())
            .unwrap_or_else(|| kind.default_sf_program());
        let ctrl = self
            .project
            .tracks
            .get(track)
            .map(|t| t.controls.clone())
            .unwrap_or_default();
        let vel = ((velocity as f32 / 127.0).max(0.2)
            * (0.55 + ctrl.hardness * 0.45)
            * ctrl.tone_gain.clamp(0.2, 1.5))
        .clamp(0.05, 1.0);
        match kind {
            InstrumentKind::DrumKit => {
                self.audio
                    .live_drum_on(track, note, vel, gain, drum_program);
            }
            InstrumentKind::Strings
            | InstrumentKind::MelodicSf
            | InstrumentKind::Brass
            | InstrumentKind::WindFlute
            | InstrumentKind::WindReed
            | InstrumentKind::Organ
            | InstrumentKind::Clav => {
                // Program 0 is Acoustic Grand. Factory presets store the real program.
                let prog = sf_program;
                self.audio
                    .live_melodic_on(track, note, vel, gain, prog);
            }
            InstrumentKind::GrandPiano | InstrumentKind::ElectricPiano => {
                let prog = if kind == InstrumentKind::GrandPiano {
                    0
                } else if sf_program != 0 {
                    sf_program
                } else {
                    kind.default_sf_program()
                };
                self.audio
                    .live_melodic_on(track, note, vel, gain, prog);
            }
            InstrumentKind::ElectricBass => {
                // Real Yamaha RBX samples (finger/pick); modeled pluck if bank missing.
                let prog = if sf_program != 0 {
                    sf_program
                } else {
                    kind.default_sf_program()
                };
                self.audio.live_bass_on(track, note, vel, gain, prog);
            }
            _ => {
                self.audio.live_note_on(track, note, vel, kind, gain);
            }
        }
    }

    fn handle_live_note_off(&mut self, note: u8) {
        if let Some(slot) = self.notes_held.get_mut(note as usize) {
            *slot = false;
        }
        note_glow_off(&mut self.note_glow, note);
        let track = self.live_target_track();
        let heard = self.heard_note(track, note);
        self.audio.live_note_off(track, heard);
    }

    fn handle_controller_events(&mut self) {
        let events = self.controller.poll();
        for ev in events {
            match ev {
                ControllerEvent::NoteOn {
                    note, velocity, ..
                } => {
                    self.handle_live_note_on(note, velocity);
                }
                ControllerEvent::NoteOff { note, .. } => {
                    self.handle_live_note_off(note);
                }
                ControllerEvent::ControlChange {
                    controller,
                    value,
                    ..
                } => {
                    // CC7 → selected track volume (basic DAW convention).
                    if controller == 7 {
                        let track = self.live_target_track();
                        if let Some(t) = self.project.tracks.get_mut(track) {
                            t.volume = value as f32 / 127.0;
                        }
                    }
                }
                ControllerEvent::Connected => {
                    let name = self.controller.port_name().unwrap_or("MIDI");
                    self.status_message = format!("MIDI controller connected ({name})");
                }
                ControllerEvent::Disconnected => {
                    self.audio.live_all_notes_off();
                    self.status_message = "MIDI controller disconnected".into();
                }
            }
        }
    }

    /// Re-scan when nothing is listening, and open the playable port if one appears.
    fn tick_midi_reconnect(&mut self, ctx: &egui::Context) {
        if self.controller.is_connected() || self.midi_user_disconnected {
            return;
        }
        let wait = std::time::Duration::from_millis(1200);
        if self.last_midi_scan.elapsed() < wait {
            ctx.request_repaint_after(wait.saturating_sub(self.last_midi_scan.elapsed()));
            return;
        }
        self.last_midi_scan = std::time::Instant::now();
        self.midi.refresh();
        let Some(port) = self.midi.best_playable_input() else {
            ctx.request_repaint_after(wait);
            return;
        };
        let name = port.name.clone();
        self.midi_input_index = Some(port.index);
        match self.controller.connect_name(&name) {
            Ok(()) => {
                self.status_message = format!("MIDI auto-connected: {name} — play keys");
            }
            Err(e) => {
                self.status_message = format!("MIDI port “{name}” found but open failed: {e}");
                ctx.request_repaint_after(wait);
            }
        }
    }

    fn connect_controller(&mut self) {
        self.midi.refresh();
        let index = self
            .midi_input_index
            .or_else(|| self.midi.default_input_index(None));
        let Some(index) = index else {
            self.status_message = "No MIDI inputs — plug in a controller and Refresh.".into();
            return;
        };
        self.midi_input_index = Some(index);

        let result = if let Some(name) = self.midi.input_name(index).map(|s| s.to_string()) {
            self.controller.connect_name(&name)
        } else {
            self.controller.connect_index(index)
        };

        match result {
            Ok(()) => {
                let name = self.controller.port_name().unwrap_or("MIDI").to_string();
                let warn = if name.to_lowercase().contains("mcu")
                    || name.to_lowercase().contains("hui")
                {
                    " — warning: MCU/HUI won’t play keys; pick “Minilab3 MIDI”"
                } else {
                    ""
                };
                self.status_message = format!("MIDI connected: {name}{warn}");
            }
            Err(e) => {
                self.status_message = format!("MIDI connect failed: {e}");
            }
        }
    }

    fn handle_push_events(&mut self) {
        let events = self.push.as_device().poll();
        for ev in events {
            match ev {
                PushEvent::PadPressed { coord, velocity: _ } => {
                    self.handle_pad_coord(coord);
                }
                PushEvent::Connected => {
                    self.status_message = "Push connected".into();
                }
                PushEvent::Disconnected => {
                    self.status_message = "Push disconnected".into();
                }
                other => log::debug!("Push event: {other:?}"),
            }
        }
    }

    fn connect_push(&mut self) {
        let mut midir = PushMidir::new(PushModel::Push2);
        match midir.connect() {
            Ok(()) => {
                let hint = midir.port_name().unwrap_or("MIDI").to_string();
                self.push = PushBackend::Midir(midir);
                self.status_message = format!("Push MIDI connected ({hint})");
            }
            Err(e) => {
                let mut stub = PushStub::new(PushModel::Push2);
                match stub.connect() {
                    Ok(()) => {
                        let cand = self
                            .midi
                            .find_push_candidate()
                            .map(|p| format!(" — saw port “{}” but open failed: {e}", p.name))
                            .unwrap_or_else(|| format!(" — no Push MIDI ({e}); using stub"));
                        self.push = PushBackend::Stub(stub);
                        self.status_message = format!("Push stub connected{cand}");
                    }
                    Err(se) => self.status_message = format!("Push connect failed: {se}"),
                }
            }
        }
    }

    fn playing_cells(&self) -> Vec<(usize, usize)> {
        let mut cells = Vec::new();
        for (t, track) in self.project.tracks.iter().enumerate() {
            for (s, clip) in track.clips.iter().enumerate() {
                if clip.is_playing {
                    cells.push((t, s));
                }
            }
        }
        cells
    }

    /// Track the keyboard teaches: the pinned guide track, else the one you play.
    fn guide_track(&self) -> usize {
        self.keyboard_guide
            .and_then(|id| self.project.tracks.iter().position(|t| t.id == id))
            .unwrap_or_else(|| self.live_target_track())
    }

    /// Light the guide track's playing clip in gold (your own keys glow separately).
    fn sync_clip_note_glow(&mut self) {
        self.guide_next = [false; 128];
        if self.project.transport != TransportState::Playing
            && self.project.transport != TransportState::Recording
        {
            return;
        }
        let track = self.guide_track();
        let beat = self.audio.beat_position();
        for (t, s) in self.playing_cells() {
            let Some(at) = self.clip_play_beat(t, s).filter(|_| t == track) else {
                continue;
            };
            let clip = &self.project.tracks[t].clips[s];
            if clip.notes.is_empty() {
                continue;
            }
            let notes = self.shifted_clip_notes(t, clip);
            glow_from_clip_notes(&mut self.guide_glow, at as f64, std::iter::once(notes.clone()));
            next_from_clip_notes(&mut self.guide_next, at as f64, std::iter::once(notes));
        }

        if let Some(rec) = &self.midi_clip_record {
            if rec.track == track && !rec.notes.is_empty() {
                glow_from_clip_notes(
                    &mut self.guide_glow,
                    beat,
                    std::iter::once((rec.length_beats, rec.notes.clone(), rec.poly.clone())),
                );
            }
        }
    }

    /// Start Session MIDI record into the selected track/scene clip.
    fn begin_midi_clip_record(&mut self) -> Result<String, String> {
        let track = self.live_target_track();
        if track >= self.project.tracks.len() {
            return Err("no track".into());
        }
        let scene = self
            .selected_clip
            .map(|(_, s)| s)
            .unwrap_or(0)
            .min(self.project.scenes.len().saturating_sub(1));
        self.focus_track(track);
        self.selected_clip = Some((track, scene));

        let track_name = self.project.tracks[track].name.clone();
        let instrument = self.project.tracks[track]
            .instrument
            .or_else(|| self.project.instruments.first().map(|i| i.id))
            .ok_or_else(|| "no instrument".to_string())?;

        // Ensure a MIDI clip exists in the slot.
        let (length_beats, existing_notes, existing_poly) = {
            let clip = self
                .project
                .tracks
                .get_mut(track)
                .and_then(|t| t.clips.get_mut(scene))
                .ok_or_else(|| "invalid clip slot".to_string())?;
            if clip.kind == ClipKind::Empty || clip.notes.is_empty() {
                let steps = 16usize;
                clip.become_midi(
                    format!("{track_name} Rec"),
                    instrument,
                    vec![0u8; steps],
                    [0xff, 0x55, 0x66],
                );
                clip.length_beats = 8.0;
                (8.0_f32, vec![0u8; steps], vec![Vec::new(); steps])
            } else {
                // Overdub into existing pattern.
                let steps = clip.notes.len().max(1);
                let mut poly = clip.poly.clone();
                while poly.len() < steps {
                    poly.push(Vec::new());
                }
                (clip.length_beats.max(1.0), clip.notes.clone(), poly)
            }
        };

        // Mark this clip playing so the step grid advances while recording.
        let _ = self.project.launch_clip(track, scene);
        if let Some(clip) = self
            .project
            .tracks
            .get_mut(track)
            .and_then(|t| t.clips.get_mut(scene))
        {
            // Keep a silent looping placeholder so the metronomic step advances.
            if clip.notes.iter().all(|&n| n == 0) && clip.poly.iter().all(|p| p.is_empty()) {
                // still fine — empty rests
            }
            clip.is_playing = true;
        }

        let armed_at = self.audio.beat_position();
        let count_in_beats = (self.project.count_in_bars as f64) * 4.0;
        self.midi_clip_record = Some(MidiClipRecord {
            track,
            scene,
            length_beats,
            notes: existing_notes,
            poly: existing_poly,
            armed_at_beat: armed_at,
            count_in_beats,
        });

        if count_in_beats > 0.0 {
            Ok(format!(
                "Recording MIDI to {track_name} · scene {} · count-in {:.0} beats, then play",
                scene + 1,
                count_in_beats
            ))
        } else {
            Ok(format!(
                "Recording MIDI to {track_name} · scene {} · play keys, Stop to finish",
                scene + 1
            ))
        }
    }

    fn capture_midi_record_note(&mut self, note: u8) {
        let Some(rec) = self.midi_clip_record.as_mut() else {
            return;
        };
        if note == 0 || rec.notes.is_empty() {
            return;
        }
        let beat = self.audio.beat_position();
        if beat + 1e-4 < rec.armed_at_beat + rec.count_in_beats {
            return; // still in count-in
        }
        let len = rec.length_beats.max(0.25) as f64;
        // Time relative to end of count-in so step 0 lands on first bar of the take.
        let record_origin = rec.armed_at_beat + rec.count_in_beats;
        let local = (beat - record_origin).rem_euclid(len);
        let steps = rec.notes.len();
        // Quantize to nearest step (Ableton-style grid snap on note-on).
        let step_f = (local / len) * steps as f64;
        let step = step_f.round() as usize % steps;

        // Primary slot empty → fill it; else layer into poly (drums / chords).
        if rec.notes[step] == 0 {
            rec.notes[step] = note;
        } else if rec.notes[step] != note {
            if rec.poly.len() <= step {
                rec.poly.resize(step + 1, Vec::new());
            }
            if !rec.poly[step].contains(&note) {
                rec.poly[step].push(note);
            }
        }

        // Live preview on the clip so piano / arrangement update while recording.
        if let Some(clip) = self
            .project
            .tracks
            .get_mut(rec.track)
            .and_then(|t| t.clips.get_mut(rec.scene))
        {
            clip.notes = rec.notes.clone();
            clip.poly = rec.poly.clone();
            clip.kind = ClipKind::Midi;
        }
    }

    fn finish_midi_clip_record(&mut self) {
        let Some(rec) = self.midi_clip_record.take() else {
            return;
        };
        let hits = rec
            .notes
            .iter()
            .filter(|&&n| n != 0)
            .count()
            + rec.poly.iter().map(|p| p.len()).sum::<usize>();
        if let Some(clip) = self
            .project
            .tracks
            .get_mut(rec.track)
            .and_then(|t| t.clips.get_mut(rec.scene))
        {
            clip.notes = rec.notes;
            clip.poly = rec.poly;
            clip.length_beats = rec.length_beats;
            clip.kind = ClipKind::Midi;
            clip.is_playing = false;
        }
        self.selected_clip = Some((rec.track, rec.scene));
        self.status_message = if hits == 0 {
            "Record stopped — no notes captured".into()
        } else {
            format!(
                "Recorded {hits} hits to track {} · scene {}",
                rec.track + 1,
                rec.scene + 1
            )
        };
    }

    /// Focus a track so Device Rack, Levels, note guide, and MIDI input follow it.
    fn focus_track(&mut self, track: usize) {
        if track >= self.project.tracks.len() {
            return;
        }
        let prev = self.selected_track;
        self.selected_track = track;
        // Exclusive arm — controller plays this track's instrument (Ableton-style).
        for (i, t) in self.project.tracks.iter_mut().enumerate() {
            t.armed = i == track;
        }
        let scene = self
            .selected_clip
            .map(|(_, s)| s)
            .unwrap_or(0)
            .min(self.project.scenes.len().saturating_sub(1));
        self.selected_clip = Some((track, scene));
        if prev != track {
            self.audio.live_all_notes_off();
            self.clear_live_note_state();
            // Suggest a generate role that matches this track.
            self.generate.role = auto_role_for_track(&self.project, track);
        }
        let name = self.project.tracks[track].name.clone();
        self.status_message = format!("Selected {name}");
    }

    fn clear_live_note_state(&mut self) {
        self.piano_pointer_note = None;
        self.notes_held = [false; 128];
        // Soft-fade any remaining glow rather than hard-cutting.
        for g in self.note_glow.iter_mut() {
            *g *= 0.35;
        }
    }

    fn on_instrument_changed(&mut self, id: nsr_core::InstrumentId) {
        self.audio.live_all_notes_off();
        self.clear_live_note_state();
        self.resync_playing_clips();
        let name = self
            .project
            .instrument(id)
            .map(|i| i.name.as_str())
            .unwrap_or("?");
        let kind = self
            .project
            .instrument(id)
            .map(|i| i.kind.label())
            .unwrap_or("?");
        self.status_message = format!("Instrument: {name} ({kind})");
        let track = self.selected_track;
        let style = self.generate.style;
        nsr_generate::dress_guitar_if_empty(&mut self.project, track, style);
    }

    /// Stop transport, reset the clock, then audition what Generate just wrote.
    fn stop_and_play_after_generate(&mut self, song: bool) {
        self.finish_midi_clip_record();
        self.pending_launches.clear();
        self.project.stop();
        self.audio.stop_all_clips();
        self.audio.set_playing(false); // also resets the beat clock
        self.clip_started_beat = vec![0.0; self.project.tracks.len()];
        self.region_play.clear();
        self.push.as_device().clear_pads();
        self.audio.set_tempo(self.project.tempo_bpm);
        self.history.clear();
        self.clip_editor.refit();

        if song || self.project.arrangement_play {
            self.view = AppView::Arrangement;
            self.dock = None;
            self.start_beat = 0.0;
            self.timeline.selected = None;
            self.timeline.fit();
            self.play_arrangement();
        } else {
            let scene = self
                .selected_clip
                .map(|(_, s)| s)
                .unwrap_or(0)
                .min(self.project.scenes.len().saturating_sub(1));
            self.fire_scene_launch(scene);
        }
    }

    fn run_generate_action(&mut self, action: GenerateAction) {
        if action.undo {
            self.undo_last_generate();
            return;
        }
        if !(action.apply_song || action.apply_all || action.apply) {
            return;
        }

        let kind = if action.apply_song {
            "song"
        } else if action.apply_all {
            "band"
        } else {
            "track"
        };
        let context = self.generate_context_line();
        let surprise = self.generate.song_surprise;
        let track = self.selected_track;

        // Clone so a panic leaves the live project untouched.
        let mut project = self.project.clone();
        let mut generate = self.generate.clone();

        let outcome = catch_unwind(AssertUnwindSafe(|| {
            if action.apply_song {
                apply_generate_song(&mut project, &mut generate, surprise)
            } else if action.apply_all {
                apply_generate_band(&mut project, &mut generate)
            } else {
                apply_generate(&mut project, track, &generate)
            }
        }));

        match outcome {
            Ok(Ok(msg)) => {
                // Keep one step of undo for the generate that is about to land.
                self.generate_undo = Some(Box::new(self.project.clone()));
                self.project = project;
                self.generate = generate;
                self.last_mixer_fingerprint = 0;
                self.last_fx_fingerprint = 0;
                let arrangement = action.apply_song;
                self.stop_and_play_after_generate(arrangement);
                // Band / song always leave a Play Along track — focus it so the
                // piano / MIDI input is ready to jam over the generate.
                if action.apply_song || action.apply_all {
                    if let Some(idx) = self
                        .project
                        .tracks
                        .iter()
                        .position(|t| t.name == "Play Along")
                    {
                        self.focus_track(idx);
                    }
                }
                // Play Along starts empty, so show a clip the song plays.
                if arrangement {
                    let regions = &self.project.arrangement.regions;
                    let tune = regions.iter().find(|r| r.track > 0).or(regions.first());
                    self.selected_clip = tune.map(|r| (r.track, r.scene));
                }
                self.mark_dirty();
                self.status_message = format!("{msg} — playing");
            }
            Ok(Err(e)) => {
                // Soft failure — still offer a GitHub report with context.
                let report = CrashReport::soft_failure(kind, &context, &e);
                self.offer_crash_report(report);
            }
            Err(payload) => {
                let panic_msg = panic_payload_message(payload);
                log::error!("Generate {kind} panicked: {panic_msg}");
                let report = CrashReport::generate_panic(kind, &context, &panic_msg);
                self.offer_crash_report(report);
            }
        }
    }

    fn add_track(&mut self) {
        let name = if self.new_track_name.trim().is_empty() {
            format!("Track {}", self.project.tracks.len() + 1)
        } else {
            self.new_track_name.trim().to_string()
        };
        let idx = self.project.add_midi_track(&name);
        if let Some(i) = self.selected_instrument {
            if let Some(inst) = self.project.instruments.get(i) {
                let id = inst.id;
                let _ = self.project.assign_instrument(idx, id);
            }
        }
        self.selected_track = idx;
        self.clip_started_beat.resize(self.project.tracks.len(), 0.0);
        self.new_track_name.clear();
        self.status_message = format!("Added track “{name}”");
    }

    fn add_return_track(&mut self) {
        let n = self
            .project
            .tracks
            .iter()
            .filter(|t| t.kind == nsr_core::TrackKind::Return)
            .count()
            + 1;
        let name = format!("Return {n}");
        let idx = self.project.add_return_track(&name);
        self.selected_track = idx;
        self.clip_started_beat.resize(self.project.tracks.len(), 0.0);
        self.status_message =
            format!("Added return “{name}” — stub for send FX (route from Device Rack later)");
    }

    fn mark_dirty(&mut self) {
        if !self.project_dirty {
            self.project_dirty = true;
            self.refresh_window_title();
        } else {
            self.project_dirty = true;
        }
    }

    fn toast_ok(&mut self, msg: impl Into<String>) {
        self.toasts.push_ok(msg);
    }

    fn toast_err(&mut self, msg: impl Into<String>) {
        self.toasts.push_err(msg);
    }

    fn apply_file_action(&mut self, action: FileAction) {
        match action {
            FileAction::None => {}
            FileAction::New => self.file_new(),
            FileAction::Open => self.file_open(),
            FileAction::Save => self.file_save(false),
            FileAction::SaveAs => self.file_save(true),
            FileAction::Export => self.file_export(),
            FileAction::ExportWav => self.file_export_wav(),
            FileAction::ExportMp3 => self.file_export_mp3(),
            FileAction::ExportMidi => self.file_export_midi(),
        }
    }

    fn confirm_discard_if_dirty(&self) -> bool {
        if !self.project_dirty {
            return true;
        }
        crate::panels::file_menu::confirm_discard_unsaved()
    }

    fn file_new(&mut self) {
        if !self.confirm_discard_if_dirty() {
            return;
        }
        self.stop_for_project_swap();
        self.project = Project::blank();
        self.generate_undo = None;
        if let Some(t) = self.project.tracks.get_mut(0) {
            t.armed = true;
        }
        self.reset_ui_after_project_load();
        self.project_path = None;
        self.project_dirty = false;
        self.toast_ok("New project");
        self.refresh_window_title();
    }

    fn file_open(&mut self) {
        if !self.confirm_discard_if_dirty() {
            return;
        }
        let Some(path) = crate::panels::file_menu::pick_open_path() else {
            self.toast_ok("Open cancelled");
            return;
        };
        match std::fs::read_to_string(&path) {
            Ok(json) => match Project::from_json(&json) {
                Ok(project) => {
                    self.stop_for_project_swap();
                    self.project = project;
                    self.generate_undo = None;
                    self.reset_ui_after_project_load();
                    self.project_path = Some(path.clone());
                    self.project_dirty = false;
                    self.toast_ok(format!("Opened {}", path.display()));
                    self.refresh_window_title();
                }
                Err(e) => self.toast_err(format!("Open failed: {e}")),
            },
            Err(e) => self.toast_err(format!("Open failed: {e}")),
        }
    }

    fn file_save(&mut self, save_as: bool) {
        let path = if save_as || self.project_path.is_none() {
            match crate::panels::file_menu::pick_save_path(self.project_path.as_deref()) {
                Some(p) => p,
                None => {
                    self.toast_ok("Save cancelled");
                    return;
                }
            }
        } else {
            self.project_path.clone().unwrap()
        };
        // Keep project name in sync with the file stem.
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            if !stem.is_empty() {
                self.project.name = stem.to_string();
            }
        }
        match self.project.to_json() {
            Ok(json) => match std::fs::write(&path, json) {
                Ok(()) => {
                    self.project_path = Some(path.clone());
                    self.project_dirty = false;
                    self.toast_ok(format!("Saved {}", path.display()));
                    self.refresh_window_title();
                }
                Err(e) => self.toast_err(format!("Save failed: {e}")),
            },
            Err(e) => self.toast_err(format!("Save failed: {e}")),
        }
    }

    fn file_export(&mut self) {
        let Some(path) = crate::panels::file_menu::pick_export_path(&self.project.name) else {
            self.toast_ok("Export cancelled");
            return;
        };
        match nsr_collab::export_project(&self.project, &path) {
            Ok(_) => self.toast_ok(format!("Exported {}", path.display())),
            Err(e) => self.toast_err(format!("Export failed: {e}")),
        }
    }

    fn file_export_wav(&mut self) {
        let Some(path) = crate::panels::file_menu::pick_export_wav_path(&self.project.name) else {
            self.toast_ok("WAV export cancelled");
            return;
        };
        self.status_message = "Bouncing WAV…".into();
        let sample_rate = self.export_sample_rate as f32;
        match nsr_audio::bounce_project_wav_mastered(
            &self.project,
            &path,
            sample_rate,
            self.export_master,
        ) {
            Ok(samples) => {
                let secs = samples as f32 / sample_rate;
                let master = if self.export_master { " mastered" } else { "" };
                let rate = crate::panels::file_menu::export_rate_label(self.export_sample_rate);
                self.toast_ok(format!(
                    "Exported{master} WAV ({secs:.1}s, {rate}) to {}",
                    path.display()
                ));
                self.status_message = format!("WAV exported ({secs:.1}s, {rate})");
            }
            Err(e) => {
                self.toast_err(format!("WAV export failed: {e}"));
                self.status_message = format!("WAV export failed: {e}");
            }
        }
    }

    fn file_export_mp3(&mut self) {
        let Some(path) = crate::panels::file_menu::pick_export_mp3_path(&self.project.name) else {
            self.toast_ok("MP3 export cancelled");
            return;
        };
        self.status_message = "Bouncing MP3…".into();
        let mp3_rate = crate::panels::file_menu::mp3_export_rate(self.export_sample_rate);
        let sample_rate = mp3_rate as f32;
        match nsr_audio::bounce_project_mp3(&self.project, &path, sample_rate, self.export_master) {
            Ok(samples) => {
                let secs = samples as f32 / sample_rate;
                let master = if self.export_master { " mastered" } else { "" };
                let rate = crate::panels::file_menu::export_rate_label(mp3_rate);
                self.toast_ok(format!(
                    "Exported{master} MP3 ({secs:.1}s, {rate}) to {}",
                    path.display()
                ));
                self.status_message = format!("MP3 exported ({secs:.1}s, {rate})");
            }
            Err(e) => {
                self.toast_err(format!("MP3 export failed: {e}"));
                self.status_message = format!("MP3 export failed: {e}");
            }
        }
    }

    fn file_export_midi(&mut self) {
        let Some(path) = crate::panels::file_menu::pick_export_midi_path(&self.project.name) else {
            self.toast_ok("MIDI export cancelled");
            return;
        };
        match nsr_core::export_project_midi(&self.project, &path) {
            Ok(bytes) => {
                self.toast_ok(format!("Exported MIDI ({bytes} bytes) to {}", path.display()));
                self.status_message = format!("MIDI exported to {}", path.display());
            }
            Err(e) => {
                self.toast_err(format!("MIDI export failed: {e}"));
                self.status_message = format!("MIDI export failed: {e}");
            }
        }
    }

    fn undo_last_generate(&mut self) {
        let Some(prev) = self.generate_undo.take() else {
            self.status_message = "Nothing to undo".into();
            return;
        };
        self.finish_midi_clip_record();
        self.pending_launches.clear();
        self.audio.stop_all_clips();
        self.audio.set_playing(false);
        self.project = *prev;
        self.selected_track = self
            .selected_track
            .min(self.project.tracks.len().saturating_sub(1));
        self.clip_started_beat = vec![0.0; self.project.tracks.len()];
        self.region_play.clear();
        self.history.clear();
        self.timeline = TimelineState::default();
        self.clip_editor.refit();
        self.start_beat = 0.0;
        self.last_mixer_fingerprint = 0;
        self.last_fx_fingerprint = 0;
        self.mark_dirty();
        self.toast_ok("Generate undone");
        self.status_message = "Restored previous project (generate undo)".into();
    }

    fn stop_for_project_swap(&mut self) {
        self.finish_midi_clip_record();
        self.pending_launches.clear();
        self.project.stop();
        self.audio.stop_all_clips();
        self.audio.set_playing(false);
        self.push.as_device().clear_pads();
    }

    fn reset_ui_after_project_load(&mut self) {
        let n = self.project.tracks.len();
        self.selected_track = 0;
        self.selected_clip = None;
        self.history.clear();
        self.timeline = TimelineState::default();
        self.clip_editor.refit();
        self.start_beat = 0.0;
        self.selected_instrument = None;
        self.clip_started_beat = vec![0.0; n];
        self.region_play.clear();
        self.last_fx_fingerprint = 0;
        self.last_mixer_fingerprint = 0;
        self.last_auto_vals = Vec::new();
        self.audio.set_tempo(self.project.tempo_bpm);
        self.sync_mixer_levels();
        self.sync_track_fx();
    }

    fn refresh_window_title(&mut self) {
        let dirty = if self.project_dirty { " •" } else { "" };
        let title = match &self.project_path {
            Some(p) => format!(
                "Neon Signal Records — {}{}{}",
                self.project.name,
                dirty,
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| format!(" ({n})"))
                    .unwrap_or_default()
            ),
            None => format!("Neon Signal Records — {}{dirty}", self.project.name),
        };
        self.pending_window_title = Some(title);
    }

    fn handle_file_shortcuts(&mut self, ctx: &egui::Context) {
        let mut action = FileAction::None;
        ctx.input(|input| {
            for press in key_presses(input).filter(|p| p.command) {
                action = match (press.key, press.shift) {
                    (egui::Key::N, _) => FileAction::New,
                    (egui::Key::O, _) => FileAction::Open,
                    (egui::Key::S, true) => FileAction::SaveAs,
                    (egui::Key::S, false) => FileAction::Save,
                    (egui::Key::E, true) => FileAction::Export,
                    _ => continue,
                };
            }
        });
        if action != FileAction::None {
            self.pending_file_action = Some(action);
        }
    }

    /// Undo, clip and note editing, and play/stop keys.
    fn handle_edit_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        use egui::Key;
        #[derive(Clone, Copy)]
        enum Cmd {
            Undo,
            Redo,
            Split,
            Duplicate,
            Copy,
            Paste,
            SelectAll,
            Delete,
            Arrow(i32, i32),
            PlayStop,
            Draw,
        }
        let cmd = ctx.input(|i| {
            key_presses(i).find_map(|p| {
                let octave = if p.shift { 12 } else { 1 };
                Some(match (p.key, p.command) {
                    (Key::Z, true) if p.shift => Cmd::Redo,
                    (Key::Y, true) => Cmd::Redo,
                    (Key::Z, true) => Cmd::Undo,
                    (Key::E, true) if !p.shift => Cmd::Split,
                    (Key::D, true) => Cmd::Duplicate,
                    (Key::C, true) => Cmd::Copy,
                    (Key::V, true) => Cmd::Paste,
                    (Key::A, true) => Cmd::SelectAll,
                    (Key::Delete | Key::Backspace, _) => Cmd::Delete,
                    (Key::ArrowLeft, _) => Cmd::Arrow(-1, 0),
                    (Key::ArrowRight, _) => Cmd::Arrow(1, 0),
                    (Key::ArrowUp, _) => Cmd::Arrow(0, octave),
                    (Key::ArrowDown, _) => Cmd::Arrow(0, -octave),
                    (Key::Space, false) if !p.repeat => Cmd::PlayStop,
                    (Key::B, false) if !p.repeat => Cmd::Draw,
                    _ => return None,
                })
            })
        });
        let Some(cmd) = cmd else {
            return;
        };
        if matches!(cmd, Cmd::Copy) {
            self.copy_selected_clip();
            return;
        }
        if matches!(cmd, Cmd::Paste) {
            self.paste_clip();
            return;
        }
        let clip = self
            .selected_clip
            .filter(|_| self.dock == Some(DockTab::Clip) && self.notes_focused);
        let note_edit = match cmd {
            Cmd::SelectAll => Some(NoteEdit::SelectAll),
            Cmd::Delete => Some(NoteEdit::Delete),
            Cmd::Duplicate => Some(NoteEdit::Duplicate),
            Cmd::Arrow(x, y) => Some(NoteEdit::Move(x, y)),
            _ => None,
        };
        if let (Some(edit), Some(at)) = (note_edit, clip) {
            if edit == NoteEdit::SelectAll || self.clip_editor.has_selection() {
                edit_notes(&mut self.project, &mut self.history, &mut self.clip_editor, at, edit);
                return;
            }
        }
        let region = self
            .timeline
            .selected
            .filter(|_| self.view == AppView::Arrangement)
            .and_then(|i| self.project.arrangement.regions.get(i).cloned());
        let bpb = self.project.beats_per_bar;
        let edit = match (cmd, region) {
            (Cmd::Undo, _) => return self.undo_edit(),
            (Cmd::Redo, _) => return self.apply_transport(TransportAction::Redo),
            (Cmd::PlayStop, _) => {
                return self.apply_transport(if self.rolling() {
                    TransportAction::Stop
                } else {
                    TransportAction::Play
                })
            }
            (Cmd::Draw, _) => return self.clip_editor.toggle_draw(),
            (Cmd::Split, Some(r)) => {
                RegionEdit::SplitAt(split_beat(&r, self.shown_beat() as f32, bpb))
            }
            (Cmd::Duplicate, Some(_)) => RegionEdit::Duplicate,
            (Cmd::Delete, Some(_)) => RegionEdit::Delete,
            (Cmd::Arrow(x, 0), Some(_)) => RegionEdit::Nudge(x as f32 * self.timeline.grid(bpb)),
            _ => return,
        };
        edit_region(&mut self.project, &mut self.history, &mut self.timeline, edit);
    }

    fn remove_selected_track(&mut self) {
        let idx = self.selected_track;
        match self.project.remove_track(idx) {
            Ok(()) => {
                self.audio.stop_track(idx);
                if self.selected_track >= self.project.tracks.len() {
                    self.selected_track = self.project.tracks.len().saturating_sub(1);
                }
                if let Some((t, _)) = self.selected_clip {
                    if t == idx {
                        self.selected_clip = None;
                    } else if t > idx {
                        self.selected_clip = self.selected_clip.map(|(_, s)| (t - 1, s));
                    }
                }
                self.history.clear();
                self.timeline.selected = None;
                self.region_play.clear();
                self.status_message = "Track removed".into();
            }
            Err(e) => self.status_message = format!("Remove track: {e}"),
        }
    }
}

fn midi_note_label(note: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let name = NAMES[(note % 12) as usize];
    let octave = (note as i16 / 12) - 1;
    format!("{name}{octave}")
}

impl eframe::App for NeonSignalApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(title) = self.pending_window_title.take() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        }
        if let Some(action) = self.pending_file_action.take() {
            self.apply_file_action(action);
        }
        self.handle_controller_events();
        self.tick_midi_reconnect(ctx);
        self.handle_push_events();
        self.poll_updates();
        // Keep painting while a check is outstanding so the banner/toast appears
        // without waiting for a mouse move.
        if self.updates.last.is_none() || self.show_update_banner() || self.updates.downloading {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        if self.quit_for_update {
            // Helper is waiting on our PID — close so it can replace the .app.
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.poll_screenshot_events(ctx);
        self.handle_computer_keyboard(ctx);
        self.handle_file_shortcuts(ctx);
        self.handle_edit_shortcuts(ctx);
        if self.audition.is_some_and(|a| a.2 <= std::time::Instant::now()) {
            self.stop_audition();
        } else if self.audition.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
        self.sync_mixer_levels();
        self.tick_pending_launches();
        self.tick_follow_actions();
        self.tick_arrangement_play();
        self.project.arrangement.playhead_beats = self.shown_beat();

        // Count-in status while recording.
        if let Some(rec) = &self.midi_clip_record {
            let now = self.audio.beat_position();
            let remaining = (rec.armed_at_beat + rec.count_in_beats) - now;
            if remaining > 0.05 {
                self.status_message = format!(
                    "Count-in… {:.1} beats — then recording track {} · scene {}",
                    remaining,
                    rec.track + 1,
                    rec.scene + 1
                );
            }
        }

        let dt = ctx.input(|i| i.stable_dt).clamp(1.0 / 120.0, 0.05);
        self.toasts.tick(dt);
        tick_note_glow(&mut self.note_glow, &self.notes_held, dt);
        tick_note_glow(&mut self.guide_glow, &[false; 128], dt * 2.0);
        self.sync_clip_note_glow();
        let playing = self.playing_cells();
        tick_pad_glow(&mut self.pad_glow, &playing, dt);

        let push_hw_connected = matches!(&self.push, PushBackend::Midir(m) if m.is_connected());
        let meters_decaying = self.dock == Some(DockTab::Mixer) && self.audio.meters_active();
        let animating = self.project.transport == TransportState::Playing
            || self.project.transport == TransportState::Recording
            || !self.pending_launches.is_empty()
            || self.controller.has_pending_events()
            || self.toasts.has_active()
            || meters_decaying
            || self.note_glow.iter().any(|g| *g > 0.01)
            || self.guide_glow.iter().any(|g| *g > 0.01)
            || self.pad_glow.iter().any(|g| *g > 0.01);

        if animating {
            // Never use 0-ms `request_repaint()` here: when unfocused or occluded on
            // macOS, unthrottled redraws spin at hundreds of FPS and can wedge
            // WindowServer. Audio runs on its own realtime thread regardless.
            let focused = ctx.input(|i| i.focused);
            let frame_ms = if focused { 16 } else { 100 };
            ctx.request_repaint_after(std::time::Duration::from_millis(frame_ms));
        } else if push_hw_connected {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }

        if self.show_update_banner() {
            if let Some(info) = self.pending_update.clone() {
                match draw_update_banner(ctx, &info, self.updates.downloading) {
                    UpdateBannerAction::Install => {
                        if !self.updates.downloading {
                            self.status_message =
                                format!("Downloading & installing {}…", info.tag);
                            self.toast_ok(format!("Installing {}…", info.tag));
                            self.updates.start_download(info);
                        }
                    }
                    UpdateBannerAction::Notes => {
                        self.updates.open_release_page(&info);
                    }
                    UpdateBannerAction::Later => {
                        self.update_dismissed_tag = Some(info.tag.clone());
                        self.status_message =
                            format!("Update {} reminder dismissed — still in Settings > About", info.tag);
                    }
                    UpdateBannerAction::None => {}
                }
            }
        }

        self.draw_top_bar(ctx);
        self.draw_status_bar(ctx);

        self.toasts.draw(ctx);
        self.handle_crash_dialog(ctx);
        self.handle_feedback_dialog(ctx);
        self.draw_splash(ctx, dt);

        let push_connected = match &self.push {
            PushBackend::Stub(s) => s.is_connected(),
            PushBackend::Midir(m) => m.is_connected(),
        };
        let push_label = self.push.label();
        let can_undo = self.generate_undo.is_some();
        let gen_action = draw_generate_window(
            ctx,
            &mut self.generate_open,
            &self.project,
            self.selected_track,
            &mut self.generate,
            can_undo,
        );
        self.run_generate_action(gen_action);

        let update_status = self.update_status_line();
        let mut ui_scale = ctx.zoom_factor();
        let settings_action = draw_settings(
            ctx,
            &mut self.settings,
            SettingsView {
                audio_status: self.audio.status(),
                sample_rate: self.audio.sample_rate(),
                buffer_frames: self.audio.buffer_frames(),
                latency_ms: self.audio.latency_ms(),
                audio_device_name: self.audio.device_name(),
                audio_devices: &self.audio_devices,
                midi: &self.midi,
                midi_input_index: self.midi_input_index,
                controller_name: self.controller.port_name(),
                map_pads_to_session: &mut self.map_pads_to_session,
                push_label,
                push_connected,
                ui_scale: &mut ui_scale,
                update_status: &update_status,
                update_available: self.pending_update.is_some(),
                update_downloading: self.updates.downloading,
            },
        );
        if ui_scale != ctx.zoom_factor() {
            ctx.set_zoom_factor(ui_scale);
        }
        self.apply_midi_port_action(settings_action.midi);
        if settings_action.report_bug {
            self.feedback.open_fresh();
        }
        if settings_action.check_updates {
            self.status_message = "Checking GitHub for a newer build…".into();
            self.updates.start_check();
        }
        if settings_action.download_update {
            if let Some(info) = self.pending_update.clone() {
                self.status_message = format!("Downloading & installing {}…", info.asset_name);
                self.toast_ok(format!("Installing {}…", info.tag));
                self.updates.start_download(info);
            }
        }
        if settings_action.open_update_page {
            if let Some(info) = &self.pending_update {
                self.updates.open_release_page(info);
            } else {
                UpdateChecker::open_releases_list();
            }
        }
        if settings_action.open_repo {
            if let Err(e) = open_url("https://github.com/asharksfishbowl/neon-signal-records") {
                self.toast_err(format!("Could not open browser: {e}"));
            }
        }
        if settings_action.open_donate {
            if let Err(e) = open_url("https://github.com/sponsors/asharksfishbowl") {
                self.toast_err(format!("Could not open browser: {e}"));
            }
        }
        if settings_action.audio_refresh {
            self.audio_devices = list_output_devices();
            self.status_message = format!(
                "Audio rescan — {} output(s)",
                self.audio_devices.len()
            );
        }
        if let Some(name) = settings_action.audio_select {
            match self.audio.set_output_device(Some(&name)) {
                Ok(()) => {
                    self.audio_devices = list_output_devices();
                    self.last_mixer_fingerprint = 0;
                    self.last_fx_fingerprint = 0;
                    self.status_message = format!(
                        "Audio output: {} · use interface monitor knob for listen volume",
                        self.audio.device_name()
                    );
                }
                Err(e) => {
                    self.status_message = format!("Audio device switch failed: {e}");
                }
            }
        }
        if settings_action.push_connect {
            self.connect_push();
        }
        if settings_action.push_disconnect {
            self.push.as_device().disconnect();
            self.push = PushBackend::Stub(PushStub::new(PushModel::Push2));
            self.status_message = "Push disconnected".into();
        }

        if self.bottom != Some(DockTab::Keys) {
            if let Some(prev) = self.piano_pointer_note.take() {
                self.handle_live_note_off(prev);
            }
        }

        if let Some(tab) = self.bottom {
            let h = ctx.screen_rect().height();
            let want = match tab {
                DockTab::Keys => 168.0,
                _ => 270.0,
            };
            egui::TopBottomPanel::bottom(egui::Id::new(("bottom", tab.label())))
                .resizable(true)
                .default_height(f32::min(want, h * 0.42))
                .height_range(110.0..=(h * 0.55).max(120.0))
                .show(ctx, |ui| {
                    ui.add_space(3.0);
                    let rect = ui.available_rect_before_wrap();
                    ui.allocate_rect(rect, egui::Sense::hover());
                    let mut content = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                    content.set_clip_rect(rect.intersect(ui.clip_rect()));
                    self.draw_dock(&mut content, tab);
                });
        }

        // Devices sits above Keys / Pads and below Session / Arrangement.
        if self.devices_open {
            let h = ctx.screen_rect().height();
            // Separate ids so collapsing does not leave the open strip stuck at header height.
            let panel = if self.devices_collapsed {
                egui::TopBottomPanel::bottom("devices-strip-collapsed").exact_height(28.0)
            } else {
                egui::TopBottomPanel::bottom("devices-strip")
                    .resizable(true)
                    .default_height(f32::min(210.0, h * 0.32))
                    .height_range(96.0..=(h * 0.45).max(120.0))
            };
            panel.show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let label = if self.devices_collapsed {
                        "Devices"
                    } else {
                        "Hide devices"
                    };
                    if ui.button(label).clicked() {
                        self.devices_collapsed = !self.devices_collapsed;
                    }
                    if !self.devices_collapsed {
                        let name = self
                            .project
                            .tracks
                            .get(self.selected_track)
                            .map(|t| t.name.as_str())
                            .unwrap_or("track");
                        ui.label(
                            egui::RichText::new(format!("Instrument and effects for {name}"))
                                .small()
                                .weak(),
                        );
                    }
                });
                if !self.devices_collapsed {
                    let rect = ui.available_rect_before_wrap();
                    ui.allocate_rect(rect, egui::Sense::hover());
                    let mut content = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                    content.set_clip_rect(rect.intersect(ui.clip_rect()));
                    self.draw_devices(&mut content);
                }
            });
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            if let Some(tab) = self.dock.filter(|tab| tab.is_page()) {
                self.draw_dock(ui, tab);
            } else {
                match self.view {
                    AppView::Session => self.draw_session(ui),
                    AppView::Arrangement => self.draw_arrangement(ui),
                }
            }
        });
        // Plugin dials and mixer moves happen while drawing, after the frame's
        // first sync. Push them now so the next audio block hears the change.
        self.sync_mixer_levels();

        let idle = !ctx.input(|i| i.pointer.any_down()) && !ctx.wants_keyboard_input();
        if self.history.settle(idle) {
            self.after_edit();
        }
    }
}

impl NeonSignalApp {
    fn draw_top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("transport").show(ctx, |ui| {
            ui.add_space(3.0);
            ui.horizontal(|ui| {
                let side = 26.0;
                if let Some(tex) = &self.brand_logo {
                    ui.add(
                        egui::Image::new(tex)
                            .fit_to_exact_size(egui::vec2(side, side))
                            .rounding(5.0),
                    )
                    .on_hover_text("Neon Signal Records");
                } else {
                    paint_nsr_monogram(ui, side);
                }
                let file = draw_file_menu(
                    ui,
                    self.project_path.as_deref(),
                    self.project_dirty,
                    &mut self.export_master,
                    &mut self.export_sample_rate,
                );
                if file != FileAction::None {
                    self.pending_file_action = Some(file);
                }
                let bar = TopBar {
                    beat: self.shown_beat(),
                    can_undo: self.history.can_undo() || self.generate_undo.is_some(),
                    can_redo: self.history.can_redo(),
                    view: &mut self.view,
                    editor_open: self.dock.is_some(),
                };
                let action = draw_transport(ui, &mut self.project, bar);
                self.apply_transport(action);
            });
            ui.add_space(2.0);
        });
    }

    fn draw_status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                draw_page_tabs(ui, &mut self.dock);
                ui.separator();
                if draw_devices_toggle(ui, self.devices_open) {
                    self.devices_open = !self.devices_open;
                    if self.devices_open {
                        self.devices_collapsed = false;
                    }
                }
                ui.separator();
                draw_bottom_tabs(ui, &mut self.bottom);
                ui.separator();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let ok = egui::Color32::from_rgb(0x4a, 0xe0, 0x8a);
                    let (audio, color) = match self.audio.status() {
                        EngineStatus::Running => {
                            (format!("Playing through {}", self.audio.device_name()), ok)
                        }
                        EngineStatus::Stub => (
                            "No audio output found. Pick one in Settings.".into(),
                            egui::Color32::from_rgb(0xff, 0xb0, 0x4a),
                        ),
                        EngineStatus::Error => (
                            "The audio output failed. Pick another in Settings.".into(),
                            egui::Color32::from_rgb(0xff, 0x55, 0x66),
                        ),
                    };
                    status_light(ui, "Audio", color, &audio);
                    let (midi, color) = match self.controller.port_name() {
                        Some(name) => (format!("Connected to {name}"), ok),
                        None if self.midi.inputs.is_empty() => (
                            "No MIDI input found".into(),
                            egui::Color32::from_gray(0x70),
                        ),
                        None => (
                            format!(
                                "{} MIDI input(s) found, not listening yet",
                                self.midi.inputs.len()
                            ),
                            egui::Color32::from_rgb(0xff, 0xb0, 0x4a),
                        ),
                    };
                    status_light(ui, "MIDI", color, &midi);
                    if let Some(info) = self.pending_update.clone() {
                        let tip = "Install the newer release and restart";
                        if icon_button(ui, IconKind::Refresh, "Update", NEON_CYAN)
                            .on_hover_text(tip)
                            .clicked()
                            && !self.updates.downloading
                        {
                            self.status_message = format!("Downloading {}", info.tag);
                            self.toast_ok(format!("Installing {}", info.tag));
                            self.updates.start_download(info);
                        }
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let text = egui::RichText::new(&self.status_message).small().weak();
                        ui.add(egui::Label::new(text).truncate())
                            .on_hover_text(&self.status_message);
                    });
                });
            });
        });
    }

    fn draw_devices(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        let before = self.fx_fingerprint();
        let meters = self.audio.fx_meters(self.selected_track);
        let picked = egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                draw_device_rack(ui, &mut self.project, self.selected_track, &meters)
            })
            .inner;
        if let Some(id) = picked {
            self.on_instrument_changed(id);
        }
        if self.fx_fingerprint() != before {
            self.mark_dirty();
        }
    }

    fn draw_dock(&mut self, ui: &mut egui::Ui, tab: DockTab) {
        match tab {
            DockTab::Clip => {
                let clip = self.selected_clip;
                let play = clip.and_then(|(t, s)| self.clip_play_beat(t, s));
                let out = draw_clip_editor(
                    ui,
                    &mut self.project,
                    &mut self.history,
                    &mut self.clip_editor,
                    clip,
                    self.timeline.selected,
                    play,
                );
                if out.focused {
                    self.notes_focused = true;
                }
                if let Some(m) = out.message {
                    self.status_message = m;
                }
                if let (Some(note), Some((t, _))) = (out.audition, clip) {
                    self.play_audition(t, note);
                }
            }
            DockTab::Mixer => {
                let meters = self.audio.meter_snapshot();
                let picked = egui::ScrollArea::both()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        draw_levels(ui, &mut self.project, self.selected_track, &meters)
                    })
                    .inner;
                if let Some(t) = picked {
                    self.focus_track(t);
                }
            }
            DockTab::Keys => {
                self.draw_keys(ui);
            }
            DockTab::Push => {
                if let Some(coord) = draw_virtual_push(ui, &self.pad_glow) {
                    pad_glow_on(&mut self.pad_glow, coord);
                    match &mut self.push {
                        PushBackend::Stub(stub) if stub.is_connected() => {
                            stub.simulate_pad(coord, 100);
                        }
                        _ => self.handle_pad_coord(coord),
                    }
                }
            }
        }
    }

    fn draw_keys(&mut self, ui: &mut egui::Ui) {
        let guide_track = self.guide_track();
        let playing = self
            .playing_cells()
            .into_iter()
            .find(|c| c.0 == guide_track)
            .and_then(|(t, s)| self.clip_play_beat(t, s));
        draw_note_guide(
            ui,
            &self.project,
            guide_track,
            self.selected_clip.filter(|(t, _)| *t == guide_track),
            playing,
        );
        ui.add_space(4.0);
        let track_names: Vec<String> =
            self.project.tracks.iter().map(|t| t.name.clone()).collect();
        let track_name = track_names
            .get(self.live_target_track())
            .cloned()
            .unwrap_or_default();
        let pinned = self
            .keyboard_guide
            .and_then(|id| self.project.tracks.iter().position(|t| t.id == id));
        let guide = PianoGuide {
            glow: &self.guide_glow,
            next: &self.guide_next,
            track_names: &track_names,
            pinned,
        };
        let piano = draw_piano_overlay(ui, &self.note_glow, &guide, self.piano_low, &track_name);
        if let Some(pick) = piano.guide_pick {
            self.keyboard_guide = pick.and_then(|i| self.project.tracks.get(i).map(|t| t.id));
            self.guide_glow = [0.0; 128];
        }
        if piano.octave_delta != 0 {
            self.shift_piano_octave(piano.octave_delta);
        }
        if self.piano_pointer_note != piano.held {
            if let Some(prev) = self.piano_pointer_note.take() {
                self.handle_live_note_off(prev);
            }
            if let Some(note) = piano.held {
                self.handle_live_note_on(note, 100);
                self.piano_pointer_note = Some(note);
            }
        }
    }

    fn draw_session(&mut self, ui: &mut egui::Ui) {
        let Some(action) =
            draw_session_view(ui, &self.project, self.selected_clip, self.selected_track)
        else {
            return;
        };
        self.notes_focused = false;
        match action {
            SessionAction::Launch(SessionLaunch::Clip { track, scene }) => {
                self.on_clip_launch(track, scene);
            }
            SessionAction::Launch(SessionLaunch::Scene { scene }) => self.on_scene_launch(scene),
            SessionAction::Select { track, scene } => self.open_clip(track, scene),
            SessionAction::SelectTrack { track } => self.focus_track(track),
            SessionAction::Octave { track, delta } => {
                if let Some(t) = self.project.tracks.get_mut(track) {
                    t.octave = (t.octave + delta).clamp(-3, 3);
                    let oct = t.octave;
                    let name = t.name.clone();
                    self.mark_dirty();
                    self.after_edit();
                    self.status_message = format!("{name} octave {oct}");
                }
            }
            SessionAction::CreateAndSelect { track, scene } => {
                self.history.checkpoint(&self.project);
                let name = format!("{} clip", self.project.tracks[track].name);
                match self.project.ensure_midi_clip(track, scene, name) {
                    Ok(()) => self.open_clip(track, scene),
                    Err(e) => self.status_message = format!("Create clip failed: {e}"),
                }
            }
            SessionAction::AddTrack => self.add_track(),
            SessionAction::AddReturn => self.add_return_track(),
            SessionAction::RemoveTrack => self.remove_selected_track(),
        }
    }

    fn draw_arrangement(&mut self, ui: &mut egui::Ui) {
        let playing = self.rolling() && self.project.arrangement_play;
        let playhead = if playing { self.shown_beat() } else { self.start_beat };
        let actions = draw_arrangement_view(
            ui,
            &mut self.project,
            &mut self.history,
            &mut self.timeline,
            self.selected_track,
            playhead as f32,
            playing,
        );
        for action in actions {
            self.notes_focused = false;
            match action {
                ArrangementAction::AddTrack => self.add_track(),
                ArrangementAction::AddReturn => self.add_return_track(),
                ArrangementAction::RemoveTrack => self.remove_selected_track(),
                ArrangementAction::SelectTrack(t) => self.focus_track(t),
                ArrangementAction::SelectClip { track, scene } => self.select_clip(track, scene),
                ArrangementAction::OpenClip { track, scene } => self.open_clip(track, scene),
                ArrangementAction::Seek(beat) => {
                    self.start_beat = beat;
                    if playing {
                        self.audio.seek(beat);
                        self.region_play.clear();
                        self.timeline.resume_follow();
                    }
                }
                ArrangementAction::Generate => self.generate_open = true,
                ArrangementAction::Octave { track, delta } => {
                    if let Some(t) = self.project.tracks.get_mut(track) {
                        t.octave = (t.octave + delta).clamp(-3, 3);
                        let oct = t.octave;
                        let name = t.name.clone();
                        self.mark_dirty();
                        self.after_edit();
                        self.status_message = format!("{name} octave {oct}");
                    }
                }
            }
        }
    }

    fn select_clip(&mut self, track: usize, scene: usize) {
        self.focus_track(track);
        self.selected_clip = Some((track, scene));
    }

    fn open_clip(&mut self, track: usize, scene: usize) {
        self.select_clip(track, scene);
        self.dock = Some(DockTab::Clip);
    }

    fn clip_to_copy(&self) -> Option<(usize, usize)> {
        if self.view == AppView::Arrangement {
            if let Some(i) = self.timeline.selected {
                if let Some(region) = self.project.arrangement.regions.get(i) {
                    return Some((region.track, region.scene));
                }
            }
        }
        self.selected_clip
    }

    fn copy_selected_clip(&mut self) {
        let Some((track, scene)) = self.clip_to_copy() else {
            self.status_message = "Select a clip to copy".into();
            return;
        };
        let Some(clip) = self
            .project
            .tracks
            .get(track)
            .and_then(|t| t.clips.get(scene))
            .cloned()
        else {
            self.status_message = "Select a clip to copy".into();
            return;
        };
        if clip.is_empty() {
            self.status_message = "That slot is empty".into();
            return;
        }
        self.status_message = format!("Copied “{}”", clip.name);
        self.clip_clipboard = Some(clip);
    }

    fn paste_clip(&mut self) {
        let Some(src) = self.clip_clipboard.clone() else {
            self.status_message = "Copy a clip first".into();
            return;
        };
        let Some((track, scene)) = self.clip_to_copy().or_else(|| {
            let scene = self.selected_clip.map(|(_, s)| s).unwrap_or(0);
            Some((self.selected_track, scene))
        }) else {
            return;
        };
        if track >= self.project.tracks.len()
            || scene >= self.project.tracks[track].clips.len()
        {
            self.status_message = "Select a clip slot to paste into".into();
            return;
        }
        self.history.checkpoint(&self.project);
        let mut clip = src;
        clip.id = nsr_core::ClipId::new();
        clip.is_playing = false;
        let name = clip.name.clone();
        self.project.tracks[track].clips[scene] = clip;
        if let Some(i) = self.timeline.selected {
            if let Some(region) = self.project.arrangement.regions.get_mut(i) {
                if region.track == track && region.scene == scene {
                    region.name = name.clone();
                }
            }
        }
        self.selected_clip = Some((track, scene));
        self.after_edit();
        self.status_message = format!("Pasted “{name}”");
    }
}

struct KeyPress {
    key: egui::Key,
    command: bool,
    shift: bool,
    repeat: bool,
}

/// Keys pressed this frame, each with the modifiers it was pressed with.
/// `InputState::modifiers` is the state at the end of the frame, which is wrong
/// when a quick Cmd+Z starts and ends within one slow frame.
fn key_presses(input: &egui::InputState) -> impl Iterator<Item = KeyPress> + '_ {
    input.events.iter().filter_map(|e| match e {
        egui::Event::Key { key, pressed: true, repeat, modifiers, .. } => Some(KeyPress {
            key: *key,
            command: modifiers.command || modifiers.ctrl,
            shift: modifiers.shift,
            repeat: *repeat,
        }),
        _ => None,
    })
}

fn status_light(ui: &mut egui::Ui, label: &str, color: egui::Color32, tip: &str) {
    ui.label(egui::RichText::new(label).small().weak())
        .on_hover_text(tip);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.5, color);
    resp.on_hover_text(tip);
}

fn brand_logo_candidates() -> Vec<std::path::PathBuf> {
    let mut paths = vec![
        // Full art first — hot bar + splash look best with the synthwave master.
        std::path::PathBuf::from("assets/brand/nsr-logo-synthwave.png"),
        std::path::PathBuf::from("assets/brand/nsr-logo-1024.png"),
        std::path::PathBuf::from("assets/brand/nsr-icon-512.png"),
        std::path::PathBuf::from("assets/brand/nsr-icon-256.png"),
        std::path::PathBuf::from("assets/brand/nsr-icon-128.png"),
    ];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(macos) = exe.parent() {
            if let Some(contents) = macos.parent() {
                let brand = contents.join("Resources/assets/brand");
                for name in [
                    "nsr-logo-synthwave.png",
                    "nsr-logo-1024.png",
                    "nsr-icon-512.png",
                    "nsr-icon-256.png",
                ] {
                    paths.push(brand.join(name));
                }
            }
            paths.push(macos.join("assets/brand/nsr-logo-synthwave.png"));
        }
    }
    if let Ok(dir) = std::env::var("NSR_ASSETS_DIR") {
        let brand = std::path::PathBuf::from(dir).join("brand");
        paths.push(brand.join("nsr-logo-synthwave.png"));
        paths.push(brand.join("nsr-icon-256.png"));
    }
    paths
}

impl NeonSignalApp {
    fn draw_splash(&mut self, ctx: &egui::Context, dt: f32) {
        let Some(left) = self.splash_secs_left else {
            return;
        };
        let next = left - dt;
        if next <= 0.0 {
            self.splash_secs_left = None;
            return;
        }
        self.splash_secs_left = Some(next);
        ctx.request_repaint_after(std::time::Duration::from_millis(16));

        let total = 2.0_f32;
        let t = (next / total).clamp(0.0, 1.0);
        // Fade in first 20%, hold, fade out last 35%.
        let alpha = if t > 0.8 {
            ((1.0 - t) / 0.2).clamp(0.0, 1.0)
        } else if t < 0.35 {
            (t / 0.35).clamp(0.0, 1.0)
        } else {
            1.0
        };

        egui::Area::new(egui::Id::new("nsr_splash"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(0.0, 0.0))
            .interactable(false)
            .show(ctx, |ui| {
                let screen = ctx.screen_rect();
                ui.set_min_size(screen.size());
                let painter = ui.painter();
                let bg = egui::Color32::from_rgba_unmultiplied(7, 1, 15, (245.0 * alpha) as u8);
                painter.rect_filled(screen, 0.0, bg);

                // Soft neon wash
                let glow = egui::Color32::from_rgba_unmultiplied(185, 103, 255, (40.0 * alpha) as u8);
                painter.circle_filled(screen.center(), screen.height() * 0.28, glow);

                let logo_side = (screen.height() * 0.42).clamp(180.0, 360.0);
                let logo_rect = egui::Rect::from_center_size(
                    screen.center() - egui::vec2(0.0, 24.0),
                    egui::vec2(logo_side, logo_side),
                );
                if let Some(tex) = &self.brand_logo {
                    let tint = egui::Color32::from_rgba_unmultiplied(255, 255, 255, (255.0 * alpha) as u8);
                    egui::Image::new(tex)
                        .fit_to_exact_size(logo_rect.size())
                        .tint(tint)
                        .paint_at(ui, logo_rect);
                }

                let title_alpha = (alpha * 255.0) as u8;
                painter.text(
                    screen.center() + egui::vec2(0.0, logo_side * 0.58),
                    egui::Align2::CENTER_CENTER,
                    "NEON SIGNAL RECORDS",
                    egui::FontId::proportional(22.0),
                    egui::Color32::from_rgba_unmultiplied(244, 236, 255, title_alpha),
                );
                painter.text(
                    screen.center() + egui::vec2(0.0, logo_side * 0.58 + 26.0),
                    egui::Align2::CENTER_CENTER,
                    format!("v{}", env!("CARGO_PKG_VERSION")),
                    egui::FontId::proportional(13.0),
                    egui::Color32::from_rgba_unmultiplied(45, 226, 230, title_alpha),
                );
            });
    }
}

fn load_brand_logo(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    for path in brand_logo_candidates() {
        let Ok(bytes) = std::fs::read(&path) else { continue };
        let Ok(img) = image::load_from_memory(&bytes) else { continue };
        let rgba = img.to_rgba8();
        let size = [rgba.width() as usize, rgba.height() as usize];
        let color = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
        return Some(ctx.load_texture("nsr-brand-logo", color, Default::default()));
    }
    None
}

fn paint_nsr_monogram(ui: &mut egui::Ui, size: f32) {
    let (rect, _resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 6.0, egui::Color32::from_rgb(0x10, 0x08, 0x18));
    let letters = ["N", "S", "R"];
    let colors = [
        egui::Color32::from_rgb(0x00, 0xf0, 0xff),
        egui::Color32::from_rgb(0xff, 0x2b, 0xd6),
        egui::Color32::from_rgb(0xb9, 0x67, 0xff),
    ];
    for (i, (letter, color)) in letters.iter().zip(colors).enumerate() {
        let y = rect.top() + size * (0.18 + i as f32 * 0.28);
        painter.text(
            egui::pos2(rect.center().x, y),
            egui::Align2::CENTER_CENTER,
            *letter,
            egui::FontId::proportional(size * 0.32),
            color,
        );
    }
}
