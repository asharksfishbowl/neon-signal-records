//! Settings page — audio, MIDI, Push, and interface options.

use egui::{RichText, Ui};
use nsr_audio::{AudioDeviceInfo, EngineStatus};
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

#[derive(Debug, Clone, Default)]
pub struct SettingsAction {
    pub midi: MidiPortAction,
    pub push_connect: bool,
    pub push_disconnect: bool,
    pub close: bool,
    /// Rescan Core Audio output devices.
    pub audio_refresh: bool,
    /// Switch DAW output to this device name.
    pub audio_select: Option<String>,
    /// Open a prefilled GitHub issue (crash / bug report).
    pub report_bug: bool,
    /// Query GitHub releases/latest.
    pub check_updates: bool,
    /// Download the platform installer for the known newer release.
    pub download_update: bool,
    /// Open the release page in a browser.
    pub open_update_page: bool,
    /// Open the GitHub repository in a browser.
    pub open_repo: bool,
    /// Open the donation / Sponsors page.
    pub open_donate: bool,
}

/// Snapshot of live values the Settings page needs to render.
pub struct SettingsView<'a> {
    pub audio_status: EngineStatus,
    pub sample_rate: f32,
    pub buffer_frames: u32,
    pub latency_ms: f32,
    pub audio_device_name: &'a str,
    pub audio_devices: &'a [AudioDeviceInfo],
    pub midi: &'a MidiHub,
    pub midi_input_index: Option<usize>,
    pub controller_name: Option<&'a str>,
    pub map_pads_to_session: &'a mut bool,
    pub push_label: String,
    pub push_connected: bool,
    pub show_midi_editor: &'a mut bool,
    pub show_virtual_push: &'a mut bool,
    pub show_piano_guide: &'a mut bool,
    pub show_devices: &'a mut bool,
    pub show_levels: &'a mut bool,
    /// Last GitHub update-check result (for About).
    pub update_status: &'a str,
    pub update_available: bool,
    pub update_downloading: bool,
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
        audio_device_name,
        audio_devices,
        midi,
        midi_input_index,
        controller_name,
        map_pads_to_session,
        push_label,
        push_connected,
        show_midi_editor,
        show_virtual_push,
        show_piano_guide,
        show_devices,
        show_levels,
        update_status,
        update_available,
        update_downloading,
    } = view;

    let mut open = state.open;
    egui::Window::new("Settings")
        .id(egui::Id::new("nsr_settings"))
        .open(&mut open)
        .collapsible(true)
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
                            let audio_action = draw_audio_tab(
                                ui,
                                audio_status,
                                sample_rate,
                                buffer_frames,
                                latency_ms,
                                audio_device_name,
                                audio_devices,
                            );
                            action.audio_refresh = audio_action.refresh;
                            action.audio_select = audio_action.select;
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
                                show_piano_guide,
                                show_devices,
                                show_levels,
                            );
                        }
                        SettingsTab::About => {
                            let about = draw_about_tab(
                                ui,
                                update_status,
                                update_available,
                                update_downloading,
                            );
                            action.report_bug = about.report_bug;
                            action.check_updates = about.check_updates;
                            action.download_update = about.download_update;
                            action.open_update_page = about.open_update_page;
                            action.open_repo = about.open_repo;
                            action.open_donate = about.open_donate;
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

#[derive(Debug, Clone, Default)]
struct AudioTabAction {
    refresh: bool,
    select: Option<String>,
}

fn draw_audio_tab(
    ui: &mut Ui,
    audio_status: EngineStatus,
    sample_rate: f32,
    buffer_frames: u32,
    latency_ms: f32,
    device_name: &str,
    devices: &[AudioDeviceInfo],
) -> AudioTabAction {
    let mut action = AudioTabAction::default();

    ui.label(
        RichText::new("Audio")
            .strong()
            .color(BRAND_PURPLE_EGUI),
    );
    ui.label(
        RichText::new(
            "Auto-scans Core Audio outputs and prefers USB interfaces (Scarlett, MOTU, RME, …).",
        )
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
        ui.label("Active device");
        ui.label(
            RichText::new(if device_name.is_empty() {
                "(none)"
            } else {
                device_name
            })
            .strong()
            .color(BRAND_PURPLE_EGUI),
        );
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

    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Output devices").strong());
        if crate::panels::icon_button(
            ui,
            crate::panels::IconKind::Refresh,
            "Rescan",
            crate::theme::NEON_CYAN,
        )
        .clicked()
        {
            action.refresh = true;
        }
    });
    ui.label(
        RichText::new(format!(
            "{} device(s) found — click one to switch. Hardware monitor knob controls listen level on most interfaces.",
            devices.len()
        ))
        .small()
        .weak(),
    );
    ui.add_space(4.0);

    egui::ScrollArea::vertical()
        .max_height(180.0)
        .show(ui, |ui| {
            for d in devices {
                let selected = d.name == device_name;
                let mut label = d.name.clone();
                if d.is_default {
                    label.push_str("  · system default");
                }
                if d.score >= 80 {
                    label.push_str("  · interface");
                }
                if ui.selectable_label(selected, label).clicked() && !selected {
                    action.select = Some(d.name.clone());
                }
            }
            if devices.is_empty() {
                ui.label(RichText::new("No outputs — plug in an interface and Rescan.").weak());
            }
        });

    ui.add_space(8.0);
    ui.label(
        RichText::new(
            "DAW Levels master is software gain before the interface. Use the Scarlett (or other) big knob for speaker/headphone volume once this device is selected.",
        )
        .small()
        .weak(),
    );

    action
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
    show_piano_guide: &mut bool,
    show_devices: &mut bool,
    show_levels: &mut bool,
) {
    ui.label(
        RichText::new("Interface")
            .strong()
            .color(BRAND_PURPLE_EGUI),
    );
    ui.label(
        RichText::new("Show, hide, or collapse panels — same toggles as the status bar.")
            .small()
            .weak(),
    );
    ui.add_space(8.0);

    ui.checkbox(show_devices, "Device Rack (right)");
    ui.checkbox(show_levels, "Levels");
    ui.checkbox(show_piano_guide, "Play guide (88-key board + notes)");
    ui.checkbox(show_virtual_push, "Virtual Push (beside keys)");
    ui.checkbox(show_midi_editor, "MIDI clip editor");
    ui.label(
        RichText::new(
            "Assign instruments from Device Rack. Add/remove tracks in Session or Arrangement.",
        )
        .small()
        .weak(),
    );
}

const REPO_URL: &str = "https://github.com/asharksfishbowl/neon-signal-records";
const DONATE_URL: &str = "https://github.com/sponsors/asharksfishbowl";

#[derive(Debug, Clone, Default)]
struct AboutTabAction {
    report_bug: bool,
    check_updates: bool,
    download_update: bool,
    open_update_page: bool,
    open_repo: bool,
    open_donate: bool,
}

fn draw_about_tab(
    ui: &mut Ui,
    update_status: &str,
    update_available: bool,
    update_downloading: bool,
) -> AboutTabAction {
    let mut action = AboutTabAction::default();
    ui.label(
        RichText::new("Neon Signal Records")
            .strong()
            .color(BRAND_PURPLE_EGUI)
            .heading(),
    );
    ui.label("Desktop music creation + teaching tool");
    ui.add_space(6.0);
    ui.label(
        RichText::new(format!("v{} · MIT", env!("CARGO_PKG_VERSION")))
            .weak(),
    );
    ui.add_space(8.0);
    ui.label(
        RichText::new("Native app — Rust, egui, cpal, midir. Not a web build.")
            .small()
            .weak(),
    );

    ui.add_space(14.0);
    ui.label(
        RichText::new("Updates")
            .strong()
            .color(BRAND_PURPLE_EGUI),
    );
    ui.label(
        RichText::new(
            "The app checks GitHub on launch and every few hours. When a newer release is out, a banner appears with Install & restart (macOS quits briefly so the bundle is not “in use”).",
        )
        .small()
        .weak(),
    );
    ui.add_space(4.0);
    ui.label(RichText::new(update_status).small());
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if ui
            .button("Check for updates")
            .on_hover_text("Reads github.com/…/releases/latest")
            .clicked()
        {
            action.check_updates = true;
        }
        if update_available {
            if ui
                .add_enabled(
                    !update_downloading,
                    egui::Button::new(if update_downloading {
                        "Installing…"
                    } else {
                        "Install & restart"
                    }),
                )
                .on_hover_text("Download, replace this app, then relaunch")
                .clicked()
            {
                action.download_update = true;
            }
            if ui.button("Release notes").clicked() {
                action.open_update_page = true;
            }
        }
    });

    ui.add_space(12.0);
    ui.label(
        RichText::new("Community")
            .strong()
            .color(BRAND_PURPLE_EGUI),
    );
    ui.label(
        RichText::new(
            "Source, issues, and optional support — MIT forever; donations are never required.",
        )
        .small()
        .weak(),
    );
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("View on GitHub")
            .on_hover_text(REPO_URL)
            .clicked()
        {
            action.open_repo = true;
        }
        if ui
            .button("Donate / Sponsor")
            .on_hover_text(DONATE_URL)
            .clicked()
        {
            action.open_donate = true;
        }
        if ui
            .button("Report an issue…")
            .on_hover_text("Opens the feedback form — capture a screenshot, then GitHub")
            .clicked()
        {
            action.report_bug = true;
        }
    });
    action
}
