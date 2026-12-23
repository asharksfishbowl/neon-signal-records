//! Neon Signal Records — egui desktop UI.
//!
//! Session and Arrangement views, clip editor, mixer, device rack, keyboard.

mod app;
mod crash_report;
mod history;
mod panels;
mod theme;
mod update_check;

pub use app::NeonSignalApp;
pub use crash_report::install_panic_hook;
pub use theme::{neon_visuals, BRAND_PURPLE, BRAND_PURPLE_EGUI};
