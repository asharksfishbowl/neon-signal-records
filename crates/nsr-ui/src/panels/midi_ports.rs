//! Native MIDI input port picker (midir) — any connected controller.

use egui::{RichText, Ui};
use nsr_midi::MidiHub;

use crate::theme::BRAND_PURPLE_EGUI;

#[derive(Debug, Clone, Copy, Default)]
pub struct MidiPortAction {
    pub refresh: bool,
    pub connect: bool,
    pub disconnect: bool,
    /// Selected input index changed.
    pub select_index: Option<usize>,
}

/// Draw MIDI controller connection controls. Returns user actions.
pub fn draw_midi_ports(
    ui: &mut Ui,
    hub: &MidiHub,
    selected_index: Option<usize>,
    connected_name: Option<&str>,
    map_pads_to_session: &mut bool,
) -> MidiPortAction {
    let mut action = MidiPortAction::default();

    ui.label(
        RichText::new("MIDI Controller")
            .strong()
            .color(BRAND_PURPLE_EGUI),
    );
    ui.label(
        RichText::new("Any USB / Bluetooth MIDI device (native midir)")
            .small()
            .weak(),
    );
    ui.label(
        RichText::new("MiniLab 3: choose “Minilab3 MIDI” (not MCU/HUI).")
            .small()
            .weak(),
    );
    ui.label(
        RichText::new(
            "Donner / USB keys (Windows): pick the MIDIIN… port, then confirm status says Connected — listed ≠ listening.",
        )
        .small()
        .weak(),
    );
    ui.add_space(4.0);

    let selected_label = selected_index
        .and_then(|i| hub.inputs.iter().find(|p| p.index == i))
        .map(|p| p.name.as_str())
        .or(connected_name)
        .unwrap_or(if hub.inputs.is_empty() {
            "No MIDI inputs"
        } else {
            "Select input…"
        });

    egui::ComboBox::from_id_salt("midi_input_port")
        .selected_text(selected_label)
        .width(220.0)
        .show_ui(ui, |ui| {
            if hub.inputs.is_empty() {
                ui.label(RichText::new("Plug in a controller, then Refresh.").weak());
            }
            for port in &hub.inputs {
                let selected = selected_index == Some(port.index);
                let n = port.name.to_lowercase();
                let hint = if n.contains("mcu") || n.contains("hui") {
                    " (DAW control — skip)"
                } else if n.contains("midiout") {
                    " (output — skip)"
                } else if n.contains("donner")
                    || n.contains("midiin")
                    || (n.contains("midi") && !n.contains("thru"))
                {
                    " ← keys/pads"
                } else {
                    ""
                };
                if ui
                    .selectable_label(selected, format!("{}{hint}", port.name))
                    .clicked()
                {
                    action.select_index = Some(port.index);
                }
            }
        });

    ui.horizontal(|ui| {
        if ui.button("Refresh").clicked() {
            action.refresh = true;
        }
        if connected_name.is_some() {
            if ui.button("Disconnect").clicked() {
                action.disconnect = true;
            }
        } else if ui
            .add_enabled(!hub.inputs.is_empty(), egui::Button::new("Connect"))
            .clicked()
        {
            action.connect = true;
        }
    });

    if let Some(name) = connected_name {
        ui.label(
            RichText::new(format!("Connected: {name}"))
                .small()
                .color(BRAND_PURPLE_EGUI),
        );
    }

    ui.checkbox(
        map_pads_to_session,
        "Map pad notes (36–99) to Session clips",
    );
    ui.label(
        RichText::new("Notes always play the selected track’s instrument.")
            .small()
            .weak(),
    );

    action
}
