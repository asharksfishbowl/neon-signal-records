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
    ui.label(
        RichText::new("Keys · Leads · Pads · Bass · Guitars · Brass · Wind · Strings · Choir")
            .small()
            .weak(),
    );
    ui.add_space(4.0);

    egui::ScrollArea::vertical()
        .max_height(220.0)
        .show(ui, |ui| {
            let mut last_cat = String::new();
            for (i, inst) in project.instruments.iter().enumerate() {
                if inst.category != last_cat {
                    ui.add_space(4.0);
                    ui.label(RichText::new(&inst.category).small().strong());
                    last_cat = inst.category.clone();
                }
                let selected_here = *selected == Some(i);
                if ui
                    .selectable_label(
                        selected_here,
                        format!("{}  [{}]", inst.name, inst.kind.short()),
                    )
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
            .selected_text(new_kind.label())
            .show_ui(ui, |ui| {
                for kind in [
                    InstrumentKind::GrandPiano,
                    InstrumentKind::ElectricPiano,
                    InstrumentKind::Organ,
                    InstrumentKind::Clav,
                    InstrumentKind::ElectricBass,
                    InstrumentKind::MelodicSf,
                    InstrumentKind::Brass,
                    InstrumentKind::Strings,
                    InstrumentKind::WindFlute,
                    InstrumentKind::WindReed,
                    InstrumentKind::DrumKit,
                    InstrumentKind::SamplerStub,
                    InstrumentKind::PercussionTuned,
                    InstrumentKind::SineSynth,
                    InstrumentKind::SawSynth,
                ] {
                    ui.selectable_value(new_kind, kind, kind.label());
                }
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

    ui.add_space(4.0);
    if ui
        .add_enabled(selected.is_some(), egui::Button::new("Assign to track"))
        .clicked()
    {
        action.assign_to_track = *selected;
        let _ = selected_track;
    }

    action
}
