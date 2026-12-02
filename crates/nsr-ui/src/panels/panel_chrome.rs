//! Shared collapsible panel chrome for sidebars and bottom docks.

use egui::{RichText, Ui};

use crate::theme::BRAND_PURPLE_EGUI;

/// Title row with a collapse control. Returns `false` if the user clicked collapse.
pub fn collapsible_panel_header(ui: &mut Ui, title: &str, open: &mut bool) -> bool {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).strong().color(BRAND_PURPLE_EGUI));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .small_button(RichText::new("▾").weak())
                .on_hover_text("Collapse panel")
                .clicked()
            {
                *open = false;
            }
        });
    });
    ui.separator();
    *open
}
