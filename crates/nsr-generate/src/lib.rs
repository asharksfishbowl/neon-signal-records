//! Shared Generate engine used by desktop (Mac) and mobile (WASM).
//!
//! Keeping styles / grooves / theory / song in one crate means both surfaces
//! run the **same** arrangement logic — not a reimplemented TypeScript port.

#![allow(clippy::too_many_arguments)]

pub mod classical;
pub mod ensemble;
pub mod grooves;
pub mod progressions;
pub mod roles;
pub mod song;
pub mod studio;
pub mod styles;
pub mod theory;

pub use ensemble::prefer_drum_kit;
pub use roles::{ScaleKind, SongGenerateInput, SongState, TrackRole};
pub use song::{apply_generate_part, apply_generate_song, song_has_chords};
pub use studio::{dress_generated_ensemble, dress_generated_track, dress_guitar_if_empty};

#[cfg(feature = "wasm")]
mod wasm_api;
#[cfg(feature = "wasm")]
pub use wasm_api::*;
