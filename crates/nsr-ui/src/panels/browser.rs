use egui::{RichText, Ui};
use nsr_core::{InstrumentKind, Project};

use crate::theme::BRAND_PURPLE_EGUI;

pub fn draw_browser(ui: &mut Ui, project: &Project, selected: &mut Option<usize>) {
    ui.label(RichText::new("Browser").strong().color(BRAND_PURPLE_EGUI));
    ui.label(RichText::new("Preset instruments").small().weak());
    ui.add_space(4.0);

    egui::ScrollArea::vertical().show(ui, |ui| {
        let mut last_cat = String::new();
        for (i, inst) in project.instruments.iter().enumerate() {
            if inst.category != last_cat {
                ui.add_space(4.0);
                ui.label(RichText::new(&inst.category).small().strong());
                last_cat = inst.category.clone();
            }
            let kind = match inst.kind {
                InstrumentKind::SineSynth => "sine",
                InstrumentKind::SawSynth => "saw",
                InstrumentKind::SamplerStub => "smp",
            };
            let selected_here = *selected == Some(i);
            if ui
                .selectable_label(selected_here, format!("{}  [{}]", inst.name, kind))
                .clicked()
            {
                *selected = Some(i);
            }
        }
    });
}
