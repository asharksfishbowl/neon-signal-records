use eframe::egui;
use nsr_audio::{AudioEngine, EngineStatus};
use nsr_core::Project;
use nsr_midi::{MidiHub, PushDevice, PushModel, PushStub};
use nsr_plugins::PluginHost;

use crate::panels::{
    draw_browser, draw_device_rack, draw_session_view, draw_teach_mode, draw_transport, TeachState,
    TransportAction,
};
use crate::theme::{neon_visuals, BRAND_PURPLE_EGUI};

/// Root egui application for Neon Signal Records.
pub struct NeonSignalApp {
    project: Project,
    audio: AudioEngine,
    push: PushStub,
    midi: MidiHub,
    plugin_host: PluginHost,
    teach: TeachState,
    selected_track: usize,
    selected_instrument: Option<usize>,
    show_teach: bool,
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
            push: PushStub::new(PushModel::Push2),
            midi: MidiHub::scan_or_empty(),
            plugin_host: PluginHost::new(sample_rate),
            teach: TeachState::default(),
            selected_track: 0,
            selected_instrument: Some(0),
            show_teach: true,
            status_message: "Ready — launch a clip to begin.".into(),
        }
    }

    fn apply_transport(&mut self, action: TransportAction) {
        match action {
            TransportAction::None => {}
            TransportAction::Play => {
                self.audio.set_playing(true);
                self.audio.set_demo_tone(220.0);
                self.status_message = "Playing".into();
            }
            TransportAction::Stop => {
                self.audio.set_playing(false);
                self.audio.set_demo_tone(0.0);
                self.status_message = "Stopped".into();
            }
            TransportAction::Record => {
                self.audio.set_playing(true);
                self.audio.start_record();
                self.status_message = "Recording into buffer stub…".into();
            }
            TransportAction::TempoChanged(bpm) => {
                self.audio.set_tempo(bpm);
                self.status_message = format!("Tempo → {bpm:.1} BPM");
            }
        }
    }

    fn on_clip_launch(&mut self, track: usize, scene: usize) {
        self.selected_track = track;
        self.audio.set_playing(true);
        // Map clip notes to a simple demo tone (first note)
        let hz = self
            .project
            .tracks
            .get(track)
            .and_then(|t| t.clips.get(scene))
            .and_then(|c| c.notes.first().copied())
            .map(|n| 440.0 * 2f32.powf((n as f32 - 69.0) / 12.0))
            .unwrap_or(220.0);
        self.audio.set_demo_tone(hz);
        let name = self.project.tracks[track].clips[scene].name.clone();
        self.status_message = format!("Launched “{name}” (track {}, scene {})", track + 1, scene + 1);

        // Light Push pad stub if connected
        if let Some(coord) = self.push.pad_for_clip(track, scene) {
            use nsr_midi::PadColor;
            self.push.set_pad_color(coord, PadColor::NEON_PURPLE);
        }
    }
}

impl eframe::App for NeonSignalApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Drain Push stub events
        for ev in self.push.poll() {
            log::debug!("Push event: {ev:?}");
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

                    let push_label = if self.push.is_connected() {
                        format!("Push {:?}: Connected", self.push.model())
                    } else {
                        "Push: Disconnected".into()
                    };
                    ui.label(
                        egui::RichText::new(push_label).color(if self.push.is_connected() {
                            BRAND_PURPLE_EGUI
                        } else {
                            egui::Color32::GRAY
                        }),
                    );

                    if self.push.is_connected() {
                        if ui.button("Disconnect").clicked() {
                            self.push.disconnect();
                            self.status_message = "Push disconnected".into();
                        }
                    } else if ui.button("Connect").clicked() {
                        match self.push.connect() {
                            Ok(()) => {
                                let hint = self
                                    .midi
                                    .find_push_candidate()
                                    .map(|p| format!(" (saw MIDI port: {})", p.name))
                                    .unwrap_or_default();
                                self.status_message =
                                    format!("Push stub connected{hint}");
                            }
                            Err(e) => self.status_message = format!("Push connect failed: {e}"),
                        }
                    }

                    ui.separator();
                    if ui.button("Export JSON").clicked() {
                        let path = std::env::temp_dir().join("neon-signal-demo.nsrshare.json");
                        match nsr_collab::export_project(&self.project, &path) {
                            Ok(_) => {
                                self.status_message =
                                    format!("Exported → {}", path.display());
                            }
                            Err(e) => {
                                self.status_message = format!("Export failed: {e}");
                            }
                        }
                    }
                    ui.checkbox(&mut self.show_teach, "Teach");
                });
            });
        });

        egui::SidePanel::left("browser")
            .default_width(180.0)
            .show(ctx, |ui| {
                draw_browser(ui, &self.project, &mut self.selected_instrument);
                ui.add_space(12.0);
                ui.separator();
                ui.label(
                    egui::RichText::new("Tracks")
                        .strong()
                        .color(BRAND_PURPLE_EGUI),
                );
                for (i, track) in self.project.tracks.iter().enumerate() {
                    if ui
                        .selectable_label(self.selected_track == i, &track.name)
                        .clicked()
                    {
                        self.selected_track = i;
                    }
                }
            });

        egui::SidePanel::right("devices")
            .default_width(260.0)
            .show(ctx, |ui| {
                draw_device_rack(
                    ui,
                    &mut self.project,
                    self.selected_track,
                    &mut self.plugin_host,
                );
                if self.show_teach {
                    ui.add_space(12.0);
                    ui.separator();
                    draw_teach_mode(ui, &mut self.teach);
                }
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            if let Some((t, s)) = draw_session_view(ui, &mut self.project) {
                self.on_clip_launch(t, s);
            }
        });
    }
}
