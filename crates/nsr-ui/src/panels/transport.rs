use egui::{RichText, Ui};
use nsr_core::{LaunchQuantize, Project, TransportState};

use super::icons::{icon_button, IconKind};
use crate::theme::{BRAND_PURPLE_EGUI, NEON_CYAN};

pub fn draw_transport(ui: &mut Ui, project: &mut Project) -> TransportAction {
    let mut action = TransportAction::None;

    ui.horizontal(|ui| {
        ui.heading(
            RichText::new("NEON SIGNAL RECORDS")
                .color(BRAND_PURPLE_EGUI)
                .strong(),
        );
        ui.add_space(12.0);
        ui.label(RichText::new(&project.name).weak());

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mut tempo = project.tempo_bpm;
            ui.add(
                egui::DragValue::new(&mut tempo)
                    .speed(0.5)
                    .range(40.0..=300.0)
                    .suffix(" BPM"),
            );
            if (tempo - project.tempo_bpm).abs() > f32::EPSILON {
                project.set_tempo(tempo);
                action = TransportAction::TempoChanged(tempo);
            }
            ui.label("Tempo");

            ui.separator();

            ui.add(
                egui::DragValue::new(&mut project.count_in_bars)
                    .speed(1.0)
                    .range(0..=4u8)
                    .suffix(" bar"),
            )
            .on_hover_text("Count-in bars before Session MIDI record accepts notes");
            ui.label(RichText::new("Count-in").small().weak());

            ui.separator();

            egui::ComboBox::from_id_salt("launch_q")
                .selected_text(project.launch_quantize.label())
                .width(72.0)
                .show_ui(ui, |ui| {
                    for q in LaunchQuantize::all() {
                        ui.selectable_value(&mut project.launch_quantize, q, q.label());
                    }
                });
            ui.label(RichText::new("Quantize").small().weak());

            ui.separator();

            ui.checkbox(&mut project.record_to_arrangement, "Rec→Arr")
                .on_hover_text("Record Session launches onto the Arrangement timeline");
            ui.checkbox(&mut project.arrangement_play, "Arr Play")
                .on_hover_text("Follow Arrangement timeline regions while playing");

            ui.separator();

            if icon_button(ui, IconKind::Generate, "Capture", NEON_CYAN)
                .on_hover_text("Capture recent MIDI into the selected clip (no prior REC needed)")
                .clicked()
            {
                action = TransportAction::CaptureMidi;
            }

            let rec_color = egui::Color32::from_rgb(0xff, 0x55, 0x66);
            let rec = icon_button(ui, IconKind::Record, "REC", rec_color).clicked();
            let stop = icon_button(
                ui,
                IconKind::Stop,
                "Stop",
                egui::Color32::from_rgb(0xc8, 0xb8, 0xd8),
            )
            .clicked();
            let play = icon_button(ui, IconKind::Play, "Play", BRAND_PURPLE_EGUI).clicked();

            if play {
                action = TransportAction::Play;
            } else if stop {
                action = TransportAction::Stop;
            } else if rec {
                action = TransportAction::Record;
            }

            ui.separator();
            let state = match project.transport {
                TransportState::Stopped => "Stopped",
                TransportState::Playing => "Playing",
                TransportState::Recording => "Recording",
            };
            ui.label(RichText::new(state).color(BRAND_PURPLE_EGUI));
        });
    });

    action
}

#[derive(Debug, Clone, Copy)]
pub enum TransportAction {
    None,
    Play,
    Stop,
    Record,
    CaptureMidi,
    TempoChanged(f32),
}
