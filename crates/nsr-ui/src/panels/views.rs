//! Top-level workspace view switcher.

use egui::{RichText, Ui};

use crate::theme::BRAND_PURPLE_EGUI;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppView {
    #[default]
    Session,
    Arrangement,
    /// Legacy — Generate lives in a floating window now.
    #[allow(dead_code)]
    Generate,
    /// Legacy — note guide lives on Session + Arrangement.
    #[allow(dead_code)]
    Teach,
}

impl AppView {
    pub fn label(self) -> &'static str {
        match self {
            Self::Session | Self::Teach | Self::Generate => "Session",
            Self::Arrangement => "Arrangement",
        }
    }

    pub fn all() -> [Self; 2] {
        [Self::Session, Self::Arrangement]
    }
}

/// Draw view tabs. Returns true if the view changed.
pub fn draw_view_switcher(ui: &mut Ui, current: &mut AppView) -> bool {
    if matches!(*current, AppView::Teach | AppView::Generate) {
        *current = AppView::Session;
    }
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new("View").small().weak());
        for view in AppView::all() {
            let selected = *current == view;
            let text = if selected {
                RichText::new(view.label())
                    .strong()
                    .color(BRAND_PURPLE_EGUI)
            } else {
                RichText::new(view.label())
            };
            if ui.selectable_label(selected, text).clicked() && !selected {
                *current = view;
                changed = true;
            }
        }
    });
    changed
}
