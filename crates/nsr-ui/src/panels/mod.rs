mod arrangement;
#[allow(dead_code)] // kept for reference; instruments assign from Device Rack now
mod browser;
mod device_rack;
mod dial;
pub mod file_menu;
mod toast;
mod generate;
mod generate_grooves;
mod generate_song;
mod generate_styles;
mod generate_theory;
mod icons;
mod levels;
mod midi_editor;
mod midi_ports;
mod note_guide;
mod panel_chrome;
mod piano_overlay;
mod push_pads;
mod session;
mod settings;
mod transport;
mod update_banner;
mod views;

pub use arrangement::{draw_arrangement_view, ArrangementAction};
pub use device_rack::draw_device_rack;
pub use file_menu::{draw_file_menu, draw_save_button, FileAction};
pub use toast::ToastQueue;
pub use generate_song::apply_generate_song;
#[allow(unused_imports)]
pub use generate_song::ensure_play_along_track;
pub use generate::{
    apply_generate, apply_generate_band, auto_role_for_track, draw_generate_window,
    GenerateAction, GenerateState,
};
pub use icons::{icon_button, IconKind};
pub use levels::draw_levels;
pub use midi_editor::draw_midi_editor;
pub use midi_ports::MidiPortAction;
pub use note_guide::draw_note_guide;
pub use panel_chrome::collapsible_panel_header;
pub use piano_overlay::{
    clamp_piano_low, clip_step_at, draw_piano_overlay, ensure_note_visible,
    glow_from_clip_notes, next_from_clip_notes, note_glow_off, note_glow_on, tick_note_glow,
    PianoGuide, PIANO_DEFAULT_LOW,
};
pub use push_pads::{draw_virtual_push, pad_glow_on, tick_pad_glow};
pub use session::{draw_session_view, SessionAction, SessionLaunch};
pub use settings::{draw_settings, SettingsState, SettingsTab, SettingsView};
pub use transport::{draw_transport, TransportAction};
pub use update_banner::{draw_update_banner, UpdateBannerAction};
pub use views::{draw_view_switcher, AppView};
