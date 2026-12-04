use egui::{Color32, RichText, Ui};
use nsr_core::Project;
use nsr_plugins::PluginHost;

use super::dial::{dial, format_pan};
use crate::theme::{BRAND_PURPLE_EGUI, NEON_CYAN, NEON_MAGENTA};

/// Returns `Some(instrument_id)` when the user picks a new instrument for the track.
pub fn draw_device_rack(
    ui: &mut Ui,
    project: &mut Project,
    selected_track: usize,
    host: &mut PluginHost,
) -> Option<nsr_core::InstrumentId> {
    if selected_track >= project.tracks.len() {
        ui.label("No track selected.");
        return None;
    }

    // Scope all widgets to this track so switching tracks remounts the rack cleanly.
    let mut changed = None;
    ui.push_id(selected_track, |ui| {
        changed = draw_device_rack_inner(ui, project, selected_track, host);
    });
    changed
}

fn draw_device_rack_inner(
    ui: &mut Ui,
    project: &mut Project,
    selected_track: usize,
    host: &mut PluginHost,
) -> Option<nsr_core::InstrumentId> {
    let track_name = project.tracks[selected_track].name.clone();
    ui.label(
        RichText::new(format!("Track: {track_name}"))
            .strong()
            .color(NEON_CYAN),
    );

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
    egui::ComboBox::from_id_salt(("track_instrument", selected_track))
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
    let mut changed = None;
    if let Some(id) = assign_id {
        if project.assign_instrument(selected_track, id).is_ok() {
            changed = Some(id);
        }
    }

    let track = &mut project.tracks[selected_track];

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label("Volume");
        ui.add(egui::Slider::new(&mut track.volume, 0.0..=1.0).show_value(true));
        ui.checkbox(&mut track.muted, "Mute");
        ui.checkbox(&mut track.solo, "Solo");
        ui.checkbox(&mut track.armed, "Arm");
    });

    ui.add_space(10.0);
    ui.label(
        RichText::new("Instrument")
            .small()
            .strong()
            .color(NEON_CYAN),
    );
    ui.label(
        RichText::new("Drag dials up/down · double-click to reset")
            .small()
            .weak(),
    );

    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        dial(
            ui,
            "Pan L/R",
            &mut track.controls.pan,
            -1.0..=1.0,
            0.0,
            format_pan,
            BRAND_PURPLE_EGUI,
        );
        dial(
            ui,
            "Tone Gain",
            &mut track.controls.tone_gain,
            0.0..=1.5,
            1.0,
            |v| format!("{:.0}%", v * 100.0),
            NEON_CYAN,
        );
        dial(
            ui,
            "Attack",
            &mut track.controls.attack,
            0.0..=1.0,
            0.35,
            |v| format!("{:.0}", v * 100.0),
            Color32::from_rgb(0xff, 0xb0, 0x4a),
        );
        dial(
            ui,
            "Hardness",
            &mut track.controls.hardness,
            0.0..=1.0,
            0.45,
            |v| format!("{:.0}", v * 100.0),
            NEON_MAGENTA,
        );
        dial(
            ui,
            "Bright",
            &mut track.controls.brightness,
            0.0..=1.0,
            0.55,
            |v| format!("{:.0}", v * 100.0),
            Color32::from_rgb(0x7a, 0xe0, 0xff),
        );
        dial(
            ui,
            "Release",
            &mut track.controls.release,
            0.0..=1.0,
            0.45,
            |v| format!("{:.0}", v * 100.0),
            Color32::from_rgb(0x9a, 0x7a, 0xff),
        );
        dial(
            ui,
            "Cutoff",
            &mut track.controls.cutoff,
            0.0..=1.0,
            0.65,
            |v| format!("{:.0}", v * 100.0),
            Color32::from_rgb(0x4d, 0x7c, 0xff),
        );
        dial(
            ui,
            "Reso",
            &mut track.controls.resonance,
            0.0..=1.0,
            0.15,
            |v| format!("{:.0}", v * 100.0),
            Color32::from_rgb(0xff, 0x6e, 0xc7),
        );
    });

    ui.add_space(8.0);
    ui.label(RichText::new("Plugins").small().strong());

    if track.device_rack.is_empty() {
        ui.label(RichText::new("Empty rack — load a built-in effect.").weak());
    } else {
        for (slot_i, slot) in track.device_rack.iter_mut().enumerate() {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.label(&slot.plugin.name);
                    ui.checkbox(&mut slot.bypassed, "Bypass");
                });
                ui.horizontal_wrapped(|ui| {
                    for (param_i, (name, val)) in slot.params.iter_mut().enumerate() {
                        let accent = plugin_dial_color(slot_i, param_i);
                        dial(
                            ui,
                            name.as_str(),
                            val,
                            0.0..=1.0,
                            0.5,
                            |v| format!("{:.0}", v * 100.0),
                            accent,
                        );
                    }
                });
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

    ui.add_space(8.0);
    ui.collapsing("Automation", |ui| {
        ui.checkbox(&mut track.automation.armed, "Arm automation write")
            .on_hover_text("While Recording, volume/pan moves write breakpoints");
        let vol_pts = track
            .automation
            .lanes
            .iter()
            .find(|l| l.target == nsr_core::AutomationTarget::Volume)
            .map(|l| l.points.len())
            .unwrap_or(0);
        let pan_pts = track
            .automation
            .lanes
            .iter()
            .find(|l| l.target == nsr_core::AutomationTarget::Pan)
            .map(|l| l.points.len())
            .unwrap_or(0);
        ui.label(
            RichText::new(format!("Volume points: {vol_pts} · Pan points: {pan_pts}"))
                .small()
                .weak(),
        );
        if ui.small_button("Clear volume lane").clicked() {
            track
                .automation
                .lane_mut(nsr_core::AutomationTarget::Volume)
                .clear();
        }
        if ui.small_button("Clear pan lane").clicked() {
            track
                .automation
                .lane_mut(nsr_core::AutomationTarget::Pan)
                .clear();
        }
    });

    ui.add_space(6.0);
    ui.collapsing("Sends", |ui| {
        ui.label(
            RichText::new("Send levels also appear on the Levels strip. Add Return tracks to route FX.")
                .small()
                .weak(),
        );
    });

    changed
}

fn plugin_dial_color(slot: usize, param: usize) -> Color32 {
    const PALETTE: [Color32; 6] = [
        Color32::from_rgb(0xb9, 0x67, 0xff),
        Color32::from_rgb(0x00, 0xf0, 0xff),
        Color32::from_rgb(0xff, 0x2b, 0xd6),
        Color32::from_rgb(0xff, 0xb0, 0x4a),
        Color32::from_rgb(0x4d, 0x7c, 0xff),
        Color32::from_rgb(0x7a, 0xe0, 0xff),
    ];
    PALETTE[(slot * 3 + param) % PALETTE.len()]
}
