use egui::{RichText, Ui};
use nsr_core::Project;
use nsr_plugins::PluginHost;

use crate::theme::BRAND_PURPLE_EGUI;

pub fn draw_device_rack(
    ui: &mut Ui,
    project: &mut Project,
    selected_track: usize,
    host: &mut PluginHost,
) {
    ui.label(
        RichText::new("Device Rack")
            .strong()
            .color(BRAND_PURPLE_EGUI),
    );

    if selected_track >= project.tracks.len() {
        ui.label("No track selected.");
        return;
    }

    let track_name = project.tracks[selected_track].name.clone();
    ui.label(format!("Track: {track_name}"));

    // Instrument picker
    let current_id = project.tracks[selected_track].instrument;
    let current_label = current_id
        .and_then(|id| {
            project
                .instruments
                .iter()
                .find(|i| i.id == id)
                .map(|i| format!("{} ({:?})", i.name, i.kind))
        })
        .unwrap_or_else(|| "No instrument".into());

    let mut assign_id = None;
    egui::ComboBox::from_id_salt("track_instrument")
        .selected_text(current_label)
        .show_ui(ui, |ui| {
            for inst in &project.instruments {
                let selected = current_id == Some(inst.id);
                if ui
                    .selectable_label(selected, format!("{} ({:?})", inst.name, inst.kind))
                    .clicked()
                {
                    assign_id = Some(inst.id);
                }
            }
        });
    if let Some(id) = assign_id {
        let _ = project.assign_instrument(selected_track, id);
    }

    let track = &mut project.tracks[selected_track];

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label("Volume");
        ui.add(egui::Slider::new(&mut track.volume, 0.0..=1.0).show_value(true));
        ui.checkbox(&mut track.muted, "Mute");
        ui.checkbox(&mut track.armed, "Arm");
    });
    ui.label(
        RichText::new("Faders also in the Levels strip (synced to audio).")
            .small()
            .weak(),
    );

    ui.add_space(8.0);
    ui.label(RichText::new("Plugins").small().strong());

    if track.device_rack.is_empty() {
        ui.label(RichText::new("Empty rack — load a built-in effect.").weak());
    } else {
        for slot in &mut track.device_rack {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.label(&slot.plugin.name);
                    ui.checkbox(&mut slot.bypassed, "Bypass");
                });
                for (name, val) in &mut slot.params {
                    ui.horizontal(|ui| {
                        ui.label(name.as_str());
                        ui.add(egui::Slider::new(val, 0.0..=1.0));
                    });
                }
            });
        }
    }

    ui.add_space(6.0);
    ui.label(RichText::new("Add effect").small().weak());
    for name in host.available() {
        if ui.button(format!("+ {name}")).clicked() {
            if host.load(name).is_ok() {
                use nsr_core::{PluginDescriptor, PluginSlot};
                let mut slot = PluginSlot::new(PluginDescriptor::neon(name, "effect"));
                slot.params = match name {
                    "NSR Reverb" => vec![("Mix".into(), 0.28), ("Size".into(), 0.55)],
                    "NSR Chorus" => {
                        vec![
                            ("Mix".into(), 0.35),
                            ("Depth".into(), 0.45),
                            ("Rate".into(), 0.35),
                        ]
                    }
                    "NSR Delay" => vec![("Mix".into(), 0.25), ("Feedback".into(), 0.35)],
                    "NSR Soft Clip" => vec![("Drive".into(), 0.25), ("Mix".into(), 1.0)],
                    "NSR Gain" => vec![("Gain".into(), 1.0)],
                    _ => slot.params,
                };
                track.device_rack.push(slot);
            }
        }
    }
}
