//! Workspace tabs: song views, then the full-window editors.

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

/// Draw song-view tabs. Returns true if the user picked Session or Arrangement.
/// `editor_open` keeps those tabs unselected while a Clip / Mixer / Devices page is showing.
pub fn draw_view_switcher(ui: &mut Ui, current: &mut AppView, roomy: bool, editor_open: bool) -> bool {
    let mut changed = false;
    for view in AppView::all() {
        let selected = !editor_open && *current == view;
        let label = match view {
            AppView::Arrangement if !roomy => "Arrange",
            _ => view.label(),
        };
        let mut text = RichText::new(label);
        if selected {
            text = text.strong().color(Color32::WHITE);
        }
        if ui.selectable_label(selected, text).clicked() {
            *current = view;
            changed = true;
        }
    }
    changed
}

/// Editor pages and the bottom Keys / Pads strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockTab {
    Clip,
    Mixer,
    Keys,
    Push,
}

impl DockTab {
    pub fn is_page(self) -> bool {
        matches!(self, Self::Clip | Self::Mixer)
    }
}

impl DockTab {
    pub fn label(self) -> &'static str {
        match self {
            Self::Clip => "Clip",
            Self::Mixer => "Mixer",
            Self::Keys => "Keys",
            Self::Push => "Pads",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Self::Clip => "Edit the notes of the selected clip",
            Self::Mixer => "Levels, pan, mute, solo and sends",
            Self::Keys => "Piano keyboard with the notes to play",
            Self::Push => "8 x 8 pads that launch clips",
        }
    }

    pub fn pages() -> [Self; 2] {
        [Self::Clip, Self::Mixer]
    }

    pub fn bottom() -> [Self; 2] {
        [Self::Keys, Self::Push]
    }
}

fn draw_tab(ui: &mut Ui, tab: DockTab, selected: bool) -> bool {
    let mut text = RichText::new(tab.label());
    if selected {
        text = text.strong().color(Color32::WHITE);
    }
    ui.selectable_label(selected, text)
        .on_hover_text(tab.hint())
        .clicked()
}

/// Full-window Clip / Mixer / Devices tabs. Clicking the open tab returns to the song view.
pub fn draw_page_tabs(ui: &mut Ui, open: &mut Option<DockTab>) {
    for tab in DockTab::pages() {
        let selected = *open == Some(tab);
        if draw_tab(ui, tab, selected) {
            *open = if selected { None } else { Some(tab) };
        }
    }
}

/// Devices opens between the song view and the Keys / Pads strip.
pub fn draw_devices_toggle(ui: &mut Ui, open: bool) -> bool {
    let mut text = RichText::new("Devices");
    if open {
        text = text.strong().color(Color32::WHITE);
    }
    ui.selectable_label(open, text)
        .on_hover_text("Instrument and effects, above Keys and Pads")
        .clicked()
}

/// Keys and Pads stay on the bottom so they can sit under the song or an editor page.
pub fn draw_bottom_tabs(ui: &mut Ui, open: &mut Option<DockTab>) {
    for tab in DockTab::bottom() {
        let selected = *open == Some(tab);
        if draw_tab(ui, tab, selected) {
            *open = if selected { None } else { Some(tab) };
        }
    }
}
