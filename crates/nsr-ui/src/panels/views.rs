//! Top-level workspace view switcher.

use egui::{RichText, Ui};

use crate::theme::{BRAND_PURPLE_EGUI, NEON_CYAN};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppView {
    #[default]
    Session,
    Arrangement,
    Generate,
    /// Legacy — redirects to Session (note guide lives on Session + Arrangement).
    Teach,
}

impl AppView {
    pub fn label(self) -> &'static str {
        match self {
            Self::Session | Self::Teach => "Session",
            Self::Arrangement => "Arrangement",
            Self::Generate => "Generate",
        }
    }

    pub fn all() -> [Self; 3] {
        [Self::Session, Self::Arrangement, Self::Generate]
    }
}

/// Draw view tabs. Returns true if the view changed.
pub fn draw_view_switcher(ui: &mut Ui, current: &mut AppView) -> bool {
    if *current == AppView::Teach {
        *current = AppView::Session;
    }
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new("View").small().weak());
        for view in AppView::all() {
            let selected = *current == view;
            let color = match view {
                AppView::Generate => NEON_CYAN,
                _ => BRAND_PURPLE_EGUI,
            };
            let text = if selected {
                RichText::new(view.label()).strong().color(color)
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
