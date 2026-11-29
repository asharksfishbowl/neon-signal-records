//! Top-level workspace view switcher.

use egui::{RichText, Ui};

use crate::theme::{BRAND_PURPLE_EGUI, NEON_CYAN, NEON_MAGENTA};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppView {
    #[default]
    Session,
    Arrangement,
    Teach,
    Generate,
}

impl AppView {
    pub fn label(self) -> &'static str {
        match self {
            Self::Session => "Session",
            Self::Arrangement => "Arrangement",
            Self::Teach => "Teach",
            Self::Generate => "Generate",
        }
    }

    pub fn all() -> [Self; 4] {
        [Self::Session, Self::Arrangement, Self::Teach, Self::Generate]
    }
}

/// Draw view tabs. Returns true if the view changed.
pub fn draw_view_switcher(ui: &mut Ui, current: &mut AppView) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new("View").small().weak());
        for view in AppView::all() {
            let selected = *current == view;
            let color = match view {
                AppView::Teach => NEON_MAGENTA,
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
