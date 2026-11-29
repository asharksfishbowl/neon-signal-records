//! Arrangement view stub — timeline markers + scene order.

use egui::{RichText, Ui};
use nsr_core::Project;

use crate::theme::{BRAND_PURPLE_EGUI, NEON_CYAN};

pub fn draw_arrangement_view(ui: &mut Ui, project: &mut Project) {
    ui.label(
        RichText::new("Arrangement")
            .heading()
            .color(BRAND_PURPLE_EGUI),
    );
    ui.label(
        RichText::new("Linear sketch of your set — markers + scene strip (stub).")
            .weak(),
    );
    ui.add_space(10.0);

    ui.label(RichText::new("Scene strip").strong().color(NEON_CYAN));
    ui.horizontal_wrapped(|ui| {
        for (i, scene) in project.scenes.iter().enumerate() {
            ui.group(|ui| {
                ui.label(RichText::new(format!("{}", i + 1)).small().weak());
                ui.label(RichText::new(&scene.name).strong());
            });
        }
    });

    ui.add_space(12.0);
    ui.label(RichText::new("Markers").strong().color(BRAND_PURPLE_EGUI));
    if project.arrangement_markers.is_empty() {
        ui.label(RichText::new("No markers yet.").weak());
    } else {
        for (i, m) in project.arrangement_markers.iter().enumerate() {
            ui.label(format!("▸ {i:02}  {m}"));
        }
    }

    ui.add_space(12.0);
    ui.label(
        RichText::new("Full clip timeline lands in a later pass — use Session for live launch.")
            .small()
            .weak(),
    );
}
