use egui::{RichText, Ui};
use nsr_core::{InstrumentKind, Project};

use crate::theme::BRAND_PURPLE_EGUI;

pub struct BrowserAction {
    pub assign_to_track: Option<usize>,
}

impl Default for BrowserAction {
    fn default() -> Self {
        Self {
            assign_to_track: None,
        }
    }
}

/// Instrument browser with create + assign-to-selected-track.
pub fn draw_browser(
    ui: &mut Ui,
    project: &mut Project,
    selected: &mut Option<usize>,
    selected_track: usize,
    new_name: &mut String,
    new_kind: &mut InstrumentKind,
) -> BrowserAction {
    let mut action = BrowserAction::default();

    ui.label(RichText::new("Browser").strong().color(BRAND_PURPLE_EGUI));
    ui.label(RichText::new("Preset instruments").small().weak());
    ui.add_space(4.0);

    egui::ScrollArea::vertical()
        .max_height(160.0)
        .show(ui, |ui| {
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

    ui.add_space(6.0);
    ui.label(RichText::new("New instrument").small().strong());
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(new_name)
                .desired_width(90.0)
                .hint_text("Name"),
        );
        egui::ComboBox::from_id_salt("new_inst_kind")
            .selected_text(match *new_kind {
                InstrumentKind::SineSynth => "Sine",
                InstrumentKind::SawSynth => "Saw",
                InstrumentKind::SamplerStub => "Sampler",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(new_kind, InstrumentKind::SineSynth, "Sine");
                ui.selectable_value(new_kind, InstrumentKind::SawSynth, "Saw");
                ui.selectable_value(new_kind, InstrumentKind::SamplerStub, "Sampler");
            });
    });
    if ui.button("+ Add instrument").clicked() {
        let name = if new_name.trim().is_empty() {
            "Custom Synth".into()
        } else {
            new_name.trim().to_string()
        };
        let idx = project.add_instrument(name, *new_kind);
        *selected = Some(idx);
        new_name.clear();
    }

    if let Some(i) = *selected {
        if i < project.instruments.len() && selected_track < project.tracks.len() {
            let name = project.instruments[i].name.clone();
            if ui
                .button(format!("Assign “{name}” → track"))
                .on_hover_text("Assign selected instrument to the selected track")
                .clicked()
            {
                action.assign_to_track = Some(i);
            }
        }
    }

    action
}
