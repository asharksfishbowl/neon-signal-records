use eframe::egui;
use nsr_audio::{AudioEngine, ClipLaunch, EngineStatus};
use nsr_core::{ClipKind, InstrumentKind, Project, TransportState};
use nsr_midi::{
    MidiHub, PadColor, PushDevice, PushEvent, PushMidir, PushModel, PushStub,
};
use nsr_plugins::PluginHost;

use crate::panels::{
    draw_browser, draw_device_rack, draw_midi_editor, draw_session_view, draw_teach_mode,
    draw_transport, draw_virtual_push, SessionAction, SessionLaunch, TeachState, TransportAction,
};
use crate::theme::{neon_visuals, BRAND_PURPLE_EGUI};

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
    push: PushBackend,
    midi: MidiHub,
    plugin_host: PluginHost,
    teach: TeachState,
    selected_track: usize,
    selected_instrument: Option<usize>,
    /// Clip open in the MIDI editor (track, scene).
    selected_clip: Option<(usize, usize)>,
    show_teach: bool,
    show_virtual_push: bool,
    show_midi_editor: bool,
    new_track_name: String,
    new_instrument_name: String,
    new_instrument_kind: InstrumentKind,
    status_message: String,
}

impl NeonSignalApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(neon_visuals());

        let project = Project::demo();
        let tracks = project.tracks.len();
        let audio = AudioEngine::start_or_stub(tracks);
        let sample_rate = audio.sample_rate();

        Self {
            project,
            audio,
            push: PushBackend::Stub(PushStub::new(PushModel::Push2)),
            midi: MidiHub::scan_or_empty(),
            plugin_host: PluginHost::new(sample_rate),
            teach: TeachState::default(),
            selected_track: 0,
            selected_instrument: Some(0),
            selected_clip: Some((0, 0)),
            show_teach: false,
            show_virtual_push: true,
            show_midi_editor: true,
            new_track_name: String::new(),
            new_instrument_name: String::new(),
            new_instrument_kind: InstrumentKind::SineSynth,
            status_message: "Ready — add tracks, assign instruments, edit MIDI.".into(),
        }
    }

    fn apply_transport(&mut self, action: TransportAction) {
        match action {
            TransportAction::None => {}
            TransportAction::Play => {
                self.project.play();
                self.audio.set_playing(true);
                self.resync_playing_clips();
                self.status_message = "Playing".into();
            }
            TransportAction::Stop => {
                self.project.stop();
                self.audio.stop_all_clips();
                self.push.as_device().clear_pads();
                self.status_message = "Stopped".into();
            }
            TransportAction::Record => {
                self.project.record();
                self.audio.set_playing(true);
                self.audio.start_record();
                self.resync_playing_clips();
                self.status_message = "Recording…".into();
            }
            TransportAction::TempoChanged(bpm) => {
                self.project.set_tempo(bpm);
                self.audio.set_tempo(bpm);
                self.status_message = format!("Tempo → {bpm:.1} BPM");
            }
        }
    }

    fn clip_launch_for(&self, track: usize, scene: usize) -> Option<ClipLaunch> {
        let track_ref = self.project.tracks.get(track)?;
        let clip = track_ref.clips.get(scene)?;
        if clip.kind == ClipKind::Empty || clip.notes.is_empty() {
            return None;
        }
        let preset = clip
            .instrument
            .or(track_ref.instrument)
            .and_then(|id| self.project.instrument(id));
        let kind = preset.map(|i| i.kind).unwrap_or(InstrumentKind::SineSynth);
        let gain = preset.map(|i| i.gain).unwrap_or(0.35);
        Some(ClipLaunch {
            track,
            notes: clip.notes.clone(),
            length_beats: clip.length_beats,
            kind,
            gain,
        })
    }

    fn resync_playing_clips(&mut self) {
        let mut launches = Vec::new();
        for t in 0..self.project.tracks.len() {
            if let Some(scene) = self.project.tracks[t]
                .clips
                .iter()
                .position(|c| c.is_playing)
            {
                if let Some(launch) = self.clip_launch_for(t, scene) {
                    launches.push(launch);
                }
            }
        }
        for launch in launches {
            self.audio.launch_clip(launch);
        }
    }

    fn on_clip_launch(&mut self, track: usize, scene: usize) {
        self.selected_track = track;
        self.selected_clip = Some((track, scene));
        if let Err(e) = self.project.launch_clip(track, scene) {
            self.status_message = format!("Launch failed: {e}");
            return;
        }

        if let Some(launch) = self.clip_launch_for(track, scene) {
            let name = self.project.tracks[track].clips[scene].name.clone();
            self.audio.launch_clip(launch);
            self.status_message =
                format!("Launched “{name}” (track {}, scene {})", track + 1, scene + 1);
        } else {
            self.audio.stop_track(track);
            self.status_message = format!("Empty slot (track {}, scene {})", track + 1, scene + 1);
            return;
        }

        if let Some(coord) = self.push.as_device().pad_for_clip(track, scene) {
            self.push
                .as_device()
                .set_pad_color(coord, PadColor::NEON_PURPLE);
        }
    }

    fn on_scene_launch(&mut self, scene: usize) {
        let _ = self.project.launch_scene(scene);
        for t in 0..self.project.tracks.len() {
            if let Some(launch) = self.clip_launch_for(t, scene) {
                self.audio.launch_clip(launch);
            } else {
                self.audio.stop_track(t);
            }
        }
        let name = self
            .project
            .scenes
            .get(scene)
            .map(|s| s.name.clone())
            .unwrap_or_else(|| format!("Scene {}", scene + 1));
        self.status_message = format!("Scene “{name}” launched");
    }

    fn handle_pad_coord(&mut self, coord: nsr_midi::PadCoord) {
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
        self.new_track_name.clear();
        self.status_message = format!("Added track “{name}”");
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
                self.status_message = "Track removed".into();
            }
            Err(e) => self.status_message = format!("Remove track: {e}"),
        }
    }
}

impl eframe::App for NeonSignalApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_push_events();

        if self.project.transport == TransportState::Playing
            || self.project.transport == TransportState::Recording
        {
            ctx.request_repaint();
        }

        egui::TopBottomPanel::top("transport").show(ctx, |ui| {
            let action = draw_transport(ui, &mut self.project);
            self.apply_transport(action);
        });

        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status_message);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let audio_label = match self.audio.status() {
                        EngineStatus::Running => "Audio: Running",
                        EngineStatus::Stub => "Audio: Stub",
                        EngineStatus::Error => "Audio: Error",
                    };
                    ui.label(audio_label);

                    ui.separator();

                    let connected = match &self.push {
                        PushBackend::Stub(s) => s.is_connected(),
                        PushBackend::Midir(m) => m.is_connected(),
                    };
                    ui.label(
                        egui::RichText::new(self.push.label()).color(if connected {
                            BRAND_PURPLE_EGUI
                        } else {
                            egui::Color32::GRAY
                        }),
                    );

                    if connected {
                        if ui.button("Disconnect").clicked() {
                            self.push.as_device().disconnect();
                            self.push = PushBackend::Stub(PushStub::new(PushModel::Push2));
                            self.status_message = "Push disconnected".into();
                        }
                    } else if ui.button("Connect").clicked() {
                        self.connect_push();
                    }

                    ui.separator();
                    if ui.button("Export JSON").clicked() {
                        let path = std::env::temp_dir().join("neon-signal-demo.nsrshare.json");
                        match nsr_collab::export_project(&self.project, &path) {
                            Ok(_) => {
                                self.status_message = format!("Exported → {}", path.display());
                            }
                            Err(e) => {
                                self.status_message = format!("Export failed: {e}");
                            }
                        }
                    }
                    ui.checkbox(&mut self.show_midi_editor, "MIDI");
                    ui.checkbox(&mut self.show_virtual_push, "Pads");
                    ui.checkbox(&mut self.show_teach, "Teach");
                });
            });
        });

        let mut pad_press = None;
        let mut stub_simulate = None;
        let mut assign_instrument = None;
        let mut add_track = false;
        let mut remove_track = false;

        egui::SidePanel::left("browser")
            .default_width(220.0)
            .show(ctx, |ui| {
                let browser_action = draw_browser(
                    ui,
                    &mut self.project,
                    &mut self.selected_instrument,
                    self.selected_track,
                    &mut self.new_instrument_name,
                    &mut self.new_instrument_kind,
                );
                if browser_action.assign_to_track.is_some() {
                    assign_instrument = browser_action.assign_to_track;
                }

                ui.add_space(12.0);
                ui.separator();
                ui.label(
                    egui::RichText::new("Tracks")
                        .strong()
                        .color(BRAND_PURPLE_EGUI),
                );
                for (i, track) in self.project.tracks.iter().enumerate() {
                    let inst = track
                        .instrument
                        .and_then(|id| {
                            self.project
                                .instruments
                                .iter()
                                .find(|p| p.id == id)
                                .map(|p| p.name.as_str())
                        })
                        .unwrap_or("—");
                    if ui
                        .selectable_label(
                            self.selected_track == i,
                            format!("{}  ({inst})", track.name),
                        )
                        .clicked()
                    {
                        self.selected_track = i;
                    }
                }

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.new_track_name)
                            .desired_width(100.0)
                            .hint_text("Track name"),
                    );
                    if ui.button("+ Track").clicked() {
                        add_track = true;
                    }
                });
                if ui.small_button("Remove track").clicked() {
                    remove_track = true;
                }

                if self.show_virtual_push {
                    ui.add_space(12.0);
                    ui.separator();
                    let playing = self.playing_cells();
                    if let Some(coord) = draw_virtual_push(ui, &playing) {
                        let stub_connected =
                            matches!(&self.push, PushBackend::Stub(s) if s.is_connected());
                        if stub_connected {
                            stub_simulate = Some(coord);
                        } else {
                            pad_press = Some(coord);
                        }
                    }
                }
            });

        if add_track {
            self.add_track();
        }
        if remove_track {
            self.remove_selected_track();
        }
        if let Some(i) = assign_instrument {
            if let Some(inst) = self.project.instruments.get(i) {
                let id = inst.id;
                let name = inst.name.clone();
                let track = self.selected_track;
                match self.project.assign_instrument(track, id) {
                    Ok(()) => {
                        self.status_message =
                            format!("Assigned “{name}” to track {}", track + 1);
                    }
                    Err(e) => self.status_message = format!("Assign failed: {e}"),
                }
            }
        }

        if let Some(coord) = stub_simulate {
            if let PushBackend::Stub(stub) = &mut self.push {
                stub.simulate_pad(coord, 100);
            }
        }
        if let Some(coord) = pad_press {
            self.handle_pad_coord(coord);
        }

        egui::SidePanel::right("devices")
            .default_width(280.0)
            .show(ctx, |ui| {
                draw_device_rack(
                    ui,
                    &mut self.project,
                    self.selected_track,
                    &mut self.plugin_host,
                );

                if self.show_midi_editor {
                    ui.add_space(12.0);
                    ui.separator();
                    if let Some((t, s)) = self.selected_clip {
                        let dirty = draw_midi_editor(ui, &mut self.project, t, s);
                        if dirty {
                            // If this clip is playing, hot-reload the pattern
                            if self
                                .project
                                .tracks
                                .get(t)
                                .and_then(|tr| tr.clips.get(s))
                                .map(|c| c.is_playing)
                                .unwrap_or(false)
                            {
                                if let Some(launch) = self.clip_launch_for(t, s) {
                                    self.audio.launch_clip(launch);
                                }
                            }
                            self.status_message = format!(
                                "MIDI updated — track {}, scene {}",
                                t + 1,
                                s + 1
                            );
                        }
                    } else {
                        ui.label(
                            egui::RichText::new(
                                "Right-click a clip (or double-click empty) to edit MIDI.",
                            )
                            .weak(),
                        );
                    }
                }

                if self.show_teach {
                    ui.add_space(12.0);
                    ui.separator();
                    draw_teach_mode(ui, &mut self.teach);
                }
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            if let Some(action) = draw_session_view(ui, &mut self.project) {
                match action {
                    SessionAction::Launch(SessionLaunch::Clip { track, scene }) => {
                        self.on_clip_launch(track, scene);
                    }
                    SessionAction::Launch(SessionLaunch::Scene { scene }) => {
                        self.on_scene_launch(scene);
                    }
                    SessionAction::Select { track, scene } => {
                        self.selected_track = track;
                        self.selected_clip = Some((track, scene));
                        self.show_midi_editor = true;
                        self.status_message =
                            format!("Editing clip — track {}, scene {}", track + 1, scene + 1);
                    }
                    SessionAction::CreateAndSelect { track, scene } => {
                        let name = self.project.tracks[track].name.clone();
                        match self.project.ensure_midi_clip(
                            track,
                            scene,
                            format!("{name} Clip"),
                        ) {
                            Ok(()) => {
                                self.selected_track = track;
                                self.selected_clip = Some((track, scene));
                                self.show_midi_editor = true;
                                self.status_message = format!(
                                    "Created MIDI clip — track {}, scene {}",
                                    track + 1,
                                    scene + 1
                                );
                            }
                            Err(e) => {
                                self.status_message = format!("Create clip failed: {e}");
                            }
                        }
                    }
                }
            }
        });
    }
}
