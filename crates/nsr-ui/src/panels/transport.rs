use egui::{RichText, Ui};
use nsr_core::{Project, TransportState};

use super::icons::{icon_button, IconKind};
use crate::theme::BRAND_PURPLE_EGUI;

pub fn draw_transport(ui: &mut Ui, project: &mut Project) -> TransportAction {
    let mut action = TransportAction::None;

    ui.horizontal(|ui| {
        ui.heading(
            RichText::new("NEON SIGNAL RECORDS")
                .color(BRAND_PURPLE_EGUI)
                .strong(),
        );
        ui.add_space(16.0);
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
                project.play();
                action = TransportAction::Play;
            } else if stop {
                project.stop();
                action = TransportAction::Stop;
            } else if rec {
                project.record();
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
    TempoChanged(f32),
}
