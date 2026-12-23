//! Top bar: view switch, transport, position and tempo in one row. Anything used
//! less often lives in the More menu, so the bar fits narrow windows.

use egui::{Color32, RichText, Ui};
use nsr_core::{LaunchQuantize, Project, TransportState};

use super::grid::position_label;
use super::icons::{icon_button, icon_only_button, IconKind};
use super::views::{draw_view_switcher, AppView};
use crate::theme::{dimmed, BRAND_PURPLE_EGUI, NEON_CYAN};

const REC_RED: Color32 = Color32::from_rgb(0xff, 0x55, 0x66);

/// Bar lengths offered in the menu, in quarter notes.
const METERS: [(&str, f32); 5] = [
    ("4/4", 4.0),
    ("3/4", 3.0),
    ("2/4", 2.0),
    ("12/8", 6.0),
    ("3/8", 1.5),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TransportAction {
    None,
    Play,
    Stop,
    Record,
    CaptureMidi,
    TempoChanged(f32),
    Undo,
    Redo,
    ToggleGenerate,
    OpenSettings,
    Report,
    ViewChanged,
}

pub struct TopBar<'a> {
    pub view: &'a mut AppView,
    /// Devices panel toggle; `None` when the window is too narrow for it.
    pub show_devices: Option<&'a mut bool>,
    pub beat: f64,
    pub can_undo: bool,
    pub can_redo: bool,
}

pub fn draw_transport(ui: &mut Ui, project: &mut Project, bar: TopBar<'_>) -> TransportAction {
    let mut action = TransportAction::None;
    let width = ui.available_width();
    let roomy = width >= 760.0;

    if draw_view_switcher(ui, bar.view, roomy) {
        action = TransportAction::ViewChanged;
    }
    ui.separator();

    let rolling = project.transport != TransportState::Stopped;
    let recording = project.transport == TransportState::Recording;
    let dim = Color32::from_rgb(0xc8, 0xb8, 0xd8);
    let play = if rolling && !recording { NEON_CYAN } else { dim };
    if icon_only_button(ui, IconKind::Play, play, "Play (Space)").clicked() {
        action = TransportAction::Play;
    }
    if icon_only_button(ui, IconKind::Stop, dim, "Stop (Space)").clicked() {
        action = TransportAction::Stop;
    }
    let rec = if recording { REC_RED } else { dimmed(REC_RED, 0.7) };
    if icon_only_button(ui, IconKind::Record, rec, "Record what you play into the selected clip").clicked() {
        action = TransportAction::Record;
    }

    ui.add_space(4.0);
    ui.add_sized(
        [58.0, 20.0],
        egui::Label::new(
            RichText::new(position_label(bar.beat, project.beats_per_bar))
                .monospace()
                .color(NEON_CYAN),
        ),
    )
    .on_hover_text("Bar . beat . sixteenth");
    let mut tempo = project.tempo_bpm;
    let tempo_box = egui::DragValue::new(&mut tempo)
        .speed(0.5)
        .range(40.0..=300.0)
        .max_decimals(1)
        .suffix(" BPM");
    if ui.add(tempo_box).on_hover_text("Tempo: drag, or click to type").changed() {
        project.set_tempo(tempo);
        action = TransportAction::TempoChanged(tempo);
    }

    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.menu_button("More", |ui| {
            if let Some(a) = draw_more_menu(ui, project, bar.can_undo, bar.can_redo) {
                action = a;
            }
        });
        if icon_only_button(ui, IconKind::Settings, BRAND_PURPLE_EGUI, "Settings").clicked() {
            action = TransportAction::OpenSettings;
        }
        if let Some(show) = bar.show_devices {
            ui.toggle_value(show, "Devices")
                .on_hover_text("Instrument and effects of the selected track");
        }
        let generate = if roomy {
            icon_button(ui, IconKind::Generate, "Generate", NEON_CYAN)
        } else {
            icon_only_button(ui, IconKind::Generate, NEON_CYAN, "Generate")
        };
        if generate.clicked() {
            action = TransportAction::ToggleGenerate;
        }
        if width >= 860.0 {
            ui.add_space(8.0);
            ui.add(egui::Label::new(RichText::new(&project.name).weak()).truncate());
        }
    });
    action
}

fn draw_more_menu(
    ui: &mut Ui,
    project: &mut Project,
    can_undo: bool,
    can_redo: bool,
) -> Option<TransportAction> {
    let mut action = None;
    ui.set_min_width(230.0);
    let cmd = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };
    let mut item = |ui: &mut Ui, enabled: bool, label: &str, keys: String, a: TransportAction| {
        let button = egui::Button::new(label).shortcut_text(keys);
        if ui.add_enabled(enabled, button).clicked() {
            action = Some(a);
            ui.close_menu();
        }
    };
    item(ui, can_undo, "Undo", format!("{cmd}+Z"), TransportAction::Undo);
    item(ui, can_redo, "Redo", format!("Shift+{cmd}+Z"), TransportAction::Redo);
    ui.separator();
    item(
        ui,
        true,
        "Capture what I just played",
        String::new(),
        TransportAction::CaptureMidi,
    );
    ui.checkbox(&mut project.record_to_arrangement, "Record clip launches to the timeline");
    ui.horizontal(|ui| {
        ui.label("Clips launch on");
        egui::ComboBox::from_id_salt("launch_q")
            .selected_text(project.launch_quantize.label())
            .width(72.0)
            .show_ui(ui, |ui| {
                for q in LaunchQuantize::all() {
                    ui.selectable_value(&mut project.launch_quantize, q, q.label());
                }
            });
    });
    ui.horizontal(|ui| {
        ui.label("Count-in before recording");
        ui.add(
            egui::DragValue::new(&mut project.count_in_bars)
                .range(0..=4u8)
                .suffix(" bars"),
        );
    });
    ui.horizontal(|ui| {
        ui.label("Time signature");
        let now = METERS
            .iter()
            .find(|m| (m.1 - project.beats_per_bar).abs() < 0.01)
            .map_or("Custom", |m| m.0);
        egui::ComboBox::from_id_salt("meter")
            .selected_text(now)
            .width(64.0)
            .show_ui(ui, |ui| {
                for (label, beats) in METERS {
                    ui.selectable_value(&mut project.beats_per_bar, beats, label);
                }
            });
    });
    ui.separator();
    if ui.button("Report an issue").clicked() {
        action = Some(TransportAction::Report);
        ui.close_menu();
    }
    action
}
