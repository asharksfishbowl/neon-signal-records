use egui::{Color32, RichText, Ui};
use nsr_core::Project;
use nsr_plugins::{catalog, default_params, plugin_info};

use super::dial::{dial, format_pan};
use crate::theme::{BRAND_PURPLE_EGUI, NEON_CYAN, NEON_MAGENTA};

/// Returns `Some(instrument_id)` when the user picks a new instrument for the track.
pub fn draw_device_rack(
    ui: &mut Ui,
    project: &mut Project,
    selected_track: usize,
    fx_meters: &[f32],
) -> Option<nsr_core::InstrumentId> {
    if selected_track >= project.tracks.len() {
        ui.label("No track selected.");
        return None;
    }

    // Scope all widgets to this track so switching tracks remounts the rack cleanly.
    let mut changed = None;
    ui.push_id(selected_track, |ui| {
        changed = draw_device_rack_inner(ui, project, selected_track, fx_meters);
    });
    changed
}

fn draw_device_rack_inner(
    ui: &mut Ui,
    project: &mut Project,
    selected_track: usize,
    fx_meters: &[f32],
) -> Option<nsr_core::InstrumentId> {
    let track_name = project.tracks[selected_track].name.clone();
    ui.label(
        RichText::new(format!("Track: {track_name}"))
            .strong()
            .color(NEON_CYAN),
    );

    // Instrument picker — grouped by category with filter (flat lists hide the bank).
    let current_id = project.tracks[selected_track].instrument;
    let current_label = current_id
        .and_then(|id| {
            project
                .instruments
                .iter()
                .find(|i| i.id == id)
                .map(|i| format!("{} · {}", i.category, i.name))
        })
        .unwrap_or_else(|| "No instrument".into());

    let filter_id = egui::Id::new(("inst_filter", selected_track));
    let mut filter = ui
        .ctx()
        .data_mut(|d| d.get_temp::<String>(filter_id).unwrap_or_default());
    ui.horizontal(|ui| {
        ui.label(RichText::new("Instrument").strong().color(NEON_CYAN));
        ui.label(
            RichText::new(format!("{} in bank", project.instruments.len()))
                .small()
                .weak(),
        );
    });
    ui.add(
        egui::TextEdit::singleline(&mut filter)
            .desired_width(220.0)
            .hint_text("filter: drums, sax, piano…"),
    );
    ui.ctx()
        .data_mut(|d| d.insert_temp(filter_id, filter.clone()));

    let mut assign_id = None;
    egui::ComboBox::from_id_salt(("track_instrument", selected_track))
        .selected_text(&current_label)
        .width(280.0)
        .show_ui(ui, |ui| {
            ui.set_min_width(280.0);
            let filter_l = filter.to_lowercase();
            let mut categories: Vec<String> = Vec::new();
            for inst in &project.instruments {
                if !categories.iter().any(|c| c == &inst.category) {
                    categories.push(inst.category.clone());
                }
            }
            // Put Drums near the top so kits are easy to find.
            categories.sort_by(|a, b| {
                let rank = |c: &str| match c {
                    "Drums" => 0,
                    "Keys" => 1,
                    "Bass" => 2,
                    "Guitars" => 3,
                    _ => 10,
                };
                rank(a).cmp(&rank(b)).then_with(|| a.cmp(b))
            });
            for cat in categories {
                let items: Vec<_> = project
                    .instruments
                    .iter()
                    .filter(|i| i.category == cat)
                    .filter(|i| {
                        filter_l.is_empty()
                            || i.name.to_lowercase().contains(&filter_l)
                            || i.category.to_lowercase().contains(&filter_l)
                    })
                    .collect();
                if items.is_empty() {
                    continue;
                }
                ui.label(
                    RichText::new(format!("{cat} ({})", items.len()))
                        .small()
                        .strong()
                        .color(BRAND_PURPLE_EGUI),
                );
                for inst in items {
                    let selected = current_id == Some(inst.id);
                    if ui.selectable_label(selected, &inst.name).clicked() {
                        assign_id = Some(inst.id);
                    }
                }
                ui.add_space(4.0);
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
    super::levels::draw_octave(ui, &mut track.octave);

    ui.add_space(10.0);
    ui.label(
        RichText::new("Tone · drag dials · double-click to reset")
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
    ui.horizontal(|ui| {
        ui.label(RichText::new("Plugins").small().strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(name) = add_plugin_menu(ui, selected_track) {
                use nsr_core::{PluginDescriptor, PluginSlot};
                let category = plugin_info(name).map(|p| p.category).unwrap_or("effect");
                let mut slot = PluginSlot::new(PluginDescriptor::neon(name, category));
                slot.params = default_params(name);
                track.device_rack.push(slot);
            }
        });
    });

    if track.device_rack.is_empty() {
        ui.label(
            RichText::new("Empty rack. Use Add plugin to insert a compressor, EQ, reverb…")
                .small()
                .weak(),
        );
    }

    let count = track.device_rack.len();
    let mut action: Option<SlotAction> = None;
    for (slot_i, slot) in track.device_rack.iter_mut().enumerate() {
        let info = plugin_info(&slot.plugin.name);
        if let Some(info) = info {
            // Fill in params added since the project was saved.
            for spec in info.params {
                if !slot.params.iter().any(|(n, _)| n == spec.name) {
                    slot.params.push((spec.name.to_string(), spec.default));
                }
            }
        }
        ui.push_id(("fx_slot", slot_i), |ui| {
            egui::Frame::group(ui.style())
                .fill(if slot.bypassed {
                    Color32::from_rgb(0x14, 0x12, 0x1c)
                } else {
                    Color32::from_rgb(0x1a, 0x16, 0x28)
                })
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let mut on = !slot.bypassed;
                        let text = if on { "ON" } else { "OFF" };
                        if ui
                            .toggle_value(&mut on, text)
                            .on_hover_text("Turn this plugin on/off")
                            .changed()
                        {
                            slot.bypassed = !on;
                        }
                        let title = info.map(|i| i.label).unwrap_or(slot.plugin.name.as_str());
                        let color = if slot.bypassed {
                            Color32::GRAY
                        } else {
                            category_color(info.map(|i| i.category).unwrap_or(""))
                        };
                        let resp = ui.label(RichText::new(title).strong().color(color));
                        if let Some(info) = info {
                            resp.on_hover_text(info.about);
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("✕").on_hover_text("Remove plugin").clicked() {
                                action = Some(SlotAction::Remove(slot_i));
                            }
                            if ui
                                .add_enabled(slot_i + 1 < count, egui::Button::new("▼").small())
                                .on_hover_text("Move down (later in chain)")
                                .clicked()
                            {
                                action = Some(SlotAction::Swap(slot_i, slot_i + 1));
                            }
                            if ui
                                .add_enabled(slot_i > 0, egui::Button::new("▲").small())
                                .on_hover_text("Move up (earlier in chain)")
                                .clicked()
                            {
                                action = Some(SlotAction::Swap(slot_i - 1, slot_i));
                            }
                            if info.is_some_and(|i| i.has_meter) {
                                let gr = fx_meters.get(slot_i).copied().unwrap_or(0.0);
                                gain_reduction_meter(ui, if slot.bypassed { 0.0 } else { gr });
                            }
                        });
                    });
                    ui.horizontal_wrapped(|ui| {
                        for (param_i, (name, val)) in slot.params.iter_mut().enumerate() {
                            let accent = plugin_dial_color(slot_i, param_i);
                            let spec = info.and_then(|i| i.params.iter().find(|p| p.name == name.as_str()));
                            match spec {
                                Some(spec) => {
                                    let mut n = spec.to_norm(*val);
                                    let before = n;
                                    let _resp = dial(
                                        ui,
                                        name.as_str(),
                                        &mut n,
                                        0.0..=1.0,
                                        spec.to_norm(spec.default),
                                        |v| spec.format(spec.from_norm(v)),
                                        accent,
                                    );
                                    // Write the dial back whenever the knob moved.
                                    // Relying only on Response::changed() left plugin
                                    // values stuck, so the rack never reached the audio thread.
                                    if (n - before).abs() > 1e-6 {
                                        *val = spec.from_norm(n);
                                    }
                                }
                                None => {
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
                            }
                        }
                    });
                });
        });
    }
    match action {
        Some(SlotAction::Remove(i)) => {
            track.device_rack.remove(i);
        }
        Some(SlotAction::Swap(a, b)) => track.device_rack.swap(a, b),
        None => {}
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

enum SlotAction {
    Remove(usize),
    Swap(usize, usize),
}

/// "Add plugin" dropdown grouped by category; returns the chosen engine name.
fn add_plugin_menu(ui: &mut Ui, track: usize) -> Option<&'static str> {
    let mut picked = None;
    egui::ComboBox::from_id_salt(("add_plugin", track))
        .selected_text("+ Add plugin")
        .width(150.0)
        .show_ui(ui, |ui| {
            let mut last_cat = "";
            for p in catalog() {
                if p.category != last_cat {
                    if !last_cat.is_empty() {
                        ui.separator();
                    }
                    ui.label(RichText::new(p.category).small().color(category_color(p.category)));
                    last_cat = p.category;
                }
                if ui
                    .selectable_label(false, format!("   {}", p.label))
                    .on_hover_text(p.about)
                    .clicked()
                {
                    picked = Some(p.name);
                }
            }
        });
    picked
}

fn category_color(category: &str) -> Color32 {
    match category {
        "Dynamics" => Color32::from_rgb(0xff, 0xb0, 0x4a),
        "EQ & Filter" => Color32::from_rgb(0x00, 0xf0, 0xff),
        "Space" => Color32::from_rgb(0xb9, 0x67, 0xff),
        "Modulation" => Color32::from_rgb(0x7a, 0xe0, 0xff),
        "Distortion" => Color32::from_rgb(0xff, 0x2b, 0xd6),
        _ => Color32::from_rgb(0xc8, 0xc8, 0xd8),
    }
}

/// Horizontal gain-reduction bar (0–24 dB, filling right-to-left like hardware GR meters).
fn gain_reduction_meter(ui: &mut Ui, gr_db: f32) {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(70.0, 12.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 2.0, Color32::from_rgb(0x10, 0x0e, 0x18));
    let frac = (gr_db / 24.0).clamp(0.0, 1.0);
    if frac > 0.0 {
        let mut bar = rect;
        bar.set_left(rect.right() - rect.width() * frac);
        painter.rect_filled(bar, 2.0, Color32::from_rgb(0xff, 0xb0, 0x4a));
    }
    painter.text(
        rect.left_center() + egui::vec2(3.0, 0.0),
        egui::Align2::LEFT_CENTER,
        format!("GR {:.1}", gr_db.max(0.0)),
        egui::FontId::proportional(9.0),
        Color32::WHITE,
    );
    resp.on_hover_text("Gain reduction (dB)");
}
