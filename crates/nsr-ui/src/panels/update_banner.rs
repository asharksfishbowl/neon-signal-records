//! Sticky in-app banner when a newer GitHub release is available.

use egui::{Color32, RichText};

use crate::theme::{BRAND_PURPLE_EGUI, NEON_CYAN};
use crate::update_check::UpdateInfo;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UpdateBannerAction {
    #[default]
    None,
    Install,
    Notes,
    Later,
}

/// Persistent top strip — stays until Install / Later (unlike a toast).
pub fn draw_update_banner(
    ctx: &egui::Context,
    info: &UpdateInfo,
    downloading: bool,
) -> UpdateBannerAction {
    let mut action = UpdateBannerAction::None;
    let mb = info.asset_bytes as f64 / (1024.0 * 1024.0);
    egui::TopBottomPanel::top("nsr_update_banner")
        .exact_height(40.0)
        .frame(
            egui::Frame::none()
                .fill(Color32::from_rgb(12, 28, 42))
                .stroke(egui::Stroke::new(1.0_f32, NEON_CYAN))
                .inner_margin(egui::Margin::symmetric(12.0, 6.0)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "Update {} available — {:.1} MB · {}",
                        info.tag, mb, info.asset_name
                    ))
                    .strong()
                    .color(Color32::from_rgb(230, 250, 255)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(!downloading, egui::Button::new("Later"))
                        .on_hover_text("Hide until the next release")
                        .clicked()
                    {
                        action = UpdateBannerAction::Later;
                    }
                    if ui
                        .button(RichText::new("Notes").color(BRAND_PURPLE_EGUI))
                        .on_hover_text("Open release notes on GitHub")
                        .clicked()
                    {
                        action = UpdateBannerAction::Notes;
                    }
                    if ui
                        .add_enabled(
                            !downloading,
                            egui::Button::new(if downloading {
                                RichText::new("Installing…").strong()
                            } else {
                                RichText::new("Install & restart").strong().color(NEON_CYAN)
                            }),
                        )
                        .on_hover_text("Download this release and replace the running app")
                        .clicked()
                    {
                        action = UpdateBannerAction::Install;
                    }
                });
            });
        });
    action
}
