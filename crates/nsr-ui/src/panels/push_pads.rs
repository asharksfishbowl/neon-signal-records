use egui::{Color32, RichText, Sense, Ui, Vec2};
use nsr_midi::{PadCoord, PUSH_GRID_SIZE};

use crate::theme::BRAND_PURPLE_EGUI;

/// On-screen Push-style 8×8 pad grid for launching session clips without hardware.
/// Returns a pad press (row=scene, col=track) when clicked.
pub fn draw_virtual_push(ui: &mut Ui, playing: &[(usize, usize)]) -> Option<PadCoord> {
    let mut pressed = None;

    ui.label(
        RichText::new("Virtual Push")
            .strong()
            .color(BRAND_PURPLE_EGUI),
    );
    ui.label(
        RichText::new("Pads map to Session View (row → scene, col → track)")
            .small()
            .weak(),
    );
    ui.add_space(4.0);

    // Show bottom row first to match Push (row 0 at bottom)
    for row in (0..PUSH_GRID_SIZE).rev() {
        ui.horizontal(|ui| {
            for col in 0..PUSH_GRID_SIZE {
                let is_playing = playing
                    .iter()
                    .any(|&(t, s)| t == col && s == row);
                let fill = if is_playing {
                    BRAND_PURPLE_EGUI
                } else {
                    Color32::from_rgb(0x2a, 0x1c, 0x38)
                };
                let size = Vec2::splat(22.0);
                let response = ui.add_sized(
                    size,
                    egui::Button::new(RichText::new(" ").small())
                        .fill(fill)
                        .sense(Sense::click()),
                );
                if response.clicked() {
                    pressed = Some(PadCoord::new(row as u8, col as u8));
                }
                if response.hovered() {
                    response.on_hover_text(format!("Scene {} · Track {}", row + 1, col + 1));
                }
            }
        });
    }

    pressed
}
