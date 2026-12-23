//! Workspace view switcher and the tabs of the bottom dock.

use egui::{Color32, RichText, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppView {
    #[default]
    Session,
    Arrangement,
}

impl AppView {
    pub fn label(self) -> &'static str {
        match self {
            Self::Session => "Session",
            Self::Arrangement => "Arrangement",
        }
    }

    pub fn all() -> [Self; 2] {
        [Self::Session, Self::Arrangement]
    }
}

/// Draw view tabs. Returns true if the view changed.
pub fn draw_view_switcher(ui: &mut Ui, current: &mut AppView, roomy: bool) -> bool {
    let mut changed = false;
    for view in AppView::all() {
        let selected = *current == view;
        let label = match view {
            AppView::Arrangement if !roomy => "Arrange",
            _ => view.label(),
        };
        let mut text = RichText::new(label);
        if selected {
            text = text.strong().color(Color32::WHITE);
        }
        if ui
            .selectable_label(selected, text)
            .clicked()
            && !selected
        {
            *current = view;
            changed = true;
        }
    }
    changed
}

/// Panels that share the bottom dock; one is open at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockTab {
    Clip,
    Mixer,
    Keys,
    Push,
    /// Only offered when the window is too narrow for the side panel.
    Devices,
}

impl DockTab {
    pub fn label(self) -> &'static str {
        match self {
            Self::Clip => "Clip",
            Self::Mixer => "Mixer",
            Self::Keys => "Keys",
            Self::Push => "Pads",
            Self::Devices => "Devices",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Self::Clip => "Edit the notes of the selected clip",
            Self::Mixer => "Levels, pan, mute, solo and sends",
            Self::Keys => "Piano keyboard with the notes to play",
            Self::Push => "8 x 8 pads that launch clips",
            Self::Devices => "Instrument and effects of the selected track",
        }
    }
}

/// Tabs that open, switch and (clicked again) close the bottom dock.
pub fn draw_dock_tabs(ui: &mut Ui, open: &mut Option<DockTab>, with_devices: bool) {
    let mut tabs = vec![DockTab::Clip, DockTab::Mixer, DockTab::Keys, DockTab::Push];
    if with_devices {
        tabs.push(DockTab::Devices);
    }
    for tab in tabs {
        let selected = *open == Some(tab);
        let mut text = RichText::new(tab.label());
        if selected {
            text = text.strong().color(Color32::WHITE);
        }
        if ui
            .selectable_label(selected, text)
            .on_hover_text(tab.hint())
            .clicked()
        {
            *open = if selected { None } else { Some(tab) };
        }
    }
}
