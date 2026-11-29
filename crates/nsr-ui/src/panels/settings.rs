//! Settings page — audio, MIDI, Push, and interface options.

use egui::{RichText, Ui};
use nsr_audio::EngineStatus;
use nsr_midi::MidiHub;

use crate::panels::midi_ports::{draw_midi_ports, MidiPortAction};
use crate::theme::BRAND_PURPLE_EGUI;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    Audio,
    Midi,
    Push,
    Interface,
    About,
}

impl SettingsTab {
    fn label(self) -> &'static str {
        match self {
            Self::Audio => "Audio",
            Self::Midi => "MIDI",
            Self::Push => "Push",
            Self::Interface => "Interface",
            Self::About => "About",
        }
    }

    fn all() -> [Self; 5] {
        [
            Self::Audio,
            Self::Midi,
            Self::Push,
            Self::Interface,
            Self::About,
        ]
    }
}

#[derive(Debug, Clone)]
pub struct SettingsState {
    pub open: bool,
    pub tab: SettingsTab,
}

impl Default for SettingsState {
    fn default() -> Self {
        Self {
            open: false,
            tab: SettingsTab::Midi,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SettingsAction {
    pub midi: MidiPortAction,
    pub push_connect: bool,
    pub push_disconnect: bool,
    pub close: bool,
}

/// Snapshot of live values the Settings page needs to render.
pub struct SettingsView<'a> {
    pub audio_status: EngineStatus,
    pub sample_rate: f32,
    pub buffer_frames: u32,
    pub latency_ms: f32,
    pub midi: &'a MidiHub,
    pub midi_input_index: Option<usize>,
    pub controller_name: Option<&'a str>,
    pub map_pads_to_session: &'a mut bool,
    pub push_label: String,
    pub push_connected: bool,
    pub show_midi_editor: &'a mut bool,
    pub show_virtual_push: &'a mut bool,
    pub show_teach: &'a mut bool,
}

/// Draw the Settings window. Returns actions for the app to apply.
pub fn draw_settings(
    ctx: &egui::Context,
    state: &mut SettingsState,
    view: SettingsView<'_>,
) -> SettingsAction {
    let mut action = SettingsAction::default();
    if !state.open {
        return action;
    }

    let SettingsView {
        audio_status,
        sample_rate,
        buffer_frames,
        latency_ms,
        midi,
        midi_input_index,
        controller_name,
        map_pads_to_session,
        push_label,
        push_connected,
        show_midi_editor,
        show_virtual_push,
        show_teach,
    } = view;

    let mut open = state.open;
    egui::Window::new("Settings")
        .id(egui::Id::new("nsr_settings"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_size([560.0, 420.0])
        .min_width(420.0)
        .min_height(320.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_min_width(110.0);
                    ui.label(
                        RichText::new("Settings")
                            .strong()
                            .color(BRAND_PURPLE_EGUI),
                    );
                    ui.add_space(8.0);
                    for tab in SettingsTab::all() {
                        let selected = state.tab == tab;
                        if ui.selectable_label(selected, tab.label()).clicked() {
                            state.tab = tab;
                        }
                    }
                });

                ui.separator();

                ui.vertical(|ui| {
                    ui.set_min_width(320.0);
                    match state.tab {
                        SettingsTab::Audio => {
                            draw_audio_tab(ui, audio_status, sample_rate, buffer_frames, latency_ms);
                        }
                        SettingsTab::Midi => {
                            action.midi = draw_midi_ports(
                                ui,
                                midi,
                                midi_input_index,
                                controller_name,
                                map_pads_to_session,
                            );
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(format!(
                                    "{} input(s) · {} output(s) scanned",
                                    midi.inputs.len(),
                                    midi.outputs.len()
                                ))
                                .small()
                                .weak(),
                            );
                        }
                        SettingsTab::Push => {
                            draw_push_tab(ui, &push_label, push_connected, &mut action);
                        }
                        SettingsTab::Interface => {
                            draw_interface_tab(
                                ui,
                                show_midi_editor,
                                show_virtual_push,
                                show_teach,
                            );
                        }
                        SettingsTab::About => {
                            draw_about_tab(ui);
                        }
                    }
                });
            });

            ui.add_space(12.0);
            ui.separator();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Done").clicked() {
                    action.close = true;
                }
            });
        });

    if !open || action.close {
        state.open = false;
        action.close = true;
    }

    action
}

fn draw_audio_tab(
    ui: &mut Ui,
    audio_status: EngineStatus,
    sample_rate: f32,
    buffer_frames: u32,
    latency_ms: f32,
) {
    ui.label(
        RichText::new("Audio")
            .strong()
            .color(BRAND_PURPLE_EGUI),
    );
    ui.label(
        RichText::new("Native output via cpal (Core Audio on macOS).")
            .small()
            .weak(),
    );
    ui.add_space(8.0);

    let (status_label, color) = match audio_status {
        EngineStatus::Running => ("Running", BRAND_PURPLE_EGUI),
        EngineStatus::Stub => ("Stub (no device)", egui::Color32::from_rgb(0xcc, 0xaa, 0x66)),
        EngineStatus::Error => ("Error", egui::Color32::from_rgb(0xff, 0x66, 0x66)),
    };
    ui.horizontal(|ui| {
        ui.label("Engine");
        ui.label(RichText::new(status_label).color(color));
    });
    ui.horizontal(|ui| {
        ui.label("Sample rate");
        ui.label(format!("{:.0} Hz", sample_rate));
    });
    ui.horizontal(|ui| {
        ui.label("Buffer");
        if buffer_frames > 0 {
            ui.label(format!("{buffer_frames} frames"));
        } else {
            ui.label("device default");
        }
    });
    ui.horizontal(|ui| {
        ui.label("Latency");
        if latency_ms > 0.0 {
            ui.label(
                RichText::new(format!("~{latency_ms:.1} ms"))
                    .color(BRAND_PURPLE_EGUI),
            );
        } else {
            ui.label("unknown");
        }
    });
    ui.add_space(8.0);
    ui.label(
        RichText::new(
            "Requests 128→256→512 frame buffers for low MIDI latency. Scarlett / Core Audio usually takes 128 (~2.7 ms @ 48 kHz).",
        )
        .small()
        .weak(),
    );
}

fn draw_push_tab(
    ui: &mut Ui,
    push_label: &str,
    push_connected: bool,
    action: &mut SettingsAction,
) {
    ui.label(
        RichText::new("Ableton Push")
            .strong()
            .color(BRAND_PURPLE_EGUI),
    );
    ui.label(
        RichText::new("Optional Push 2/3 pad grid for session clip launch.")
            .small()
            .weak(),
    );
    ui.add_space(8.0);

    ui.horizontal(|ui| {
        ui.label("Status");
        ui.label(RichText::new(push_label).color(if push_connected {
            BRAND_PURPLE_EGUI
        } else {
            egui::Color32::GRAY
        }));
    });

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if push_connected {
            if ui.button("Disconnect Push").clicked() {
                action.push_disconnect = true;
            }
        } else if ui.button("Connect Push").clicked() {
            action.push_connect = true;
        }
    });

    ui.add_space(8.0);
    ui.label(
        RichText::new("For any other MIDI keyboard or pad controller, use the MIDI tab.")
            .small()
            .weak(),
    );
}

fn draw_interface_tab(
    ui: &mut Ui,
    show_midi_editor: &mut bool,
    show_virtual_push: &mut bool,
    show_teach: &mut bool,
) {
    ui.label(
        RichText::new("Interface")
            .strong()
            .color(BRAND_PURPLE_EGUI),
    );
    ui.label(
        RichText::new("Show or hide secondary panels.")
            .small()
            .weak(),
    );
    ui.add_space(8.0);

    ui.checkbox(show_midi_editor, "MIDI clip editor");
    ui.checkbox(show_virtual_push, "Virtual Push pads");
    ui.checkbox(show_teach, "Teach mode");
    ui.label(
        RichText::new("Use the Levels strip (bottom status → Levels) for track + master faders.")
            .small()
            .weak(),
    );
}

fn draw_about_tab(ui: &mut Ui) {
    ui.label(
        RichText::new("Neon Signal Records")
            .strong()
            .color(BRAND_PURPLE_EGUI)
            .heading(),
    );
    ui.label("Desktop music creation + teaching tool");
    ui.add_space(6.0);
    ui.label(RichText::new("v0.1.0 · MIT").weak());
    ui.add_space(8.0);
    ui.label(
        RichText::new("Native app — Rust, egui, cpal, midir. Not a web build.")
            .small()
            .weak(),
    );
}
