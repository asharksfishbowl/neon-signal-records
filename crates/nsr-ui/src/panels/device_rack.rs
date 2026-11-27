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

    let instrument_label = {
        let track = &project.tracks[selected_track];
        track.instrument.and_then(|id| {
            project
                .instruments
                .iter()
                .find(|i| i.id == id)
                .map(|inst| format!("Instrument: {} ({:?})", inst.name, inst.kind))
        })
    };

    let track = &mut project.tracks[selected_track];
    ui.label(format!("Track: {}", track.name));

    if let Some(label) = instrument_label {
        ui.label(label);
    } else {
        ui.label(RichText::new("No instrument").weak());
    }

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label("Volume");
        ui.add(egui::Slider::new(&mut track.volume, 0.0..=1.0));
        ui.checkbox(&mut track.muted, "Mute");
        ui.checkbox(&mut track.armed, "Arm");
    });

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
    ui.horizontal(|ui| {
        for name in host.available() {
            if ui.button(format!("+ {name}")).clicked() {
                if let Ok(_) = host.load(name) {
                    use nsr_core::{PluginDescriptor, PluginSlot};
                    track
                        .device_rack
                        .push(PluginSlot::new(PluginDescriptor::neon(name, "effect")));
                }
            }
        }
    });
}
