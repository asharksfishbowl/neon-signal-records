//! Neon Signal Records — core project model.
//!
//! Tracks, clips, scenes, instruments, and plugin slot metadata for the
//! Session View DAW starter.

mod clip;
mod instrument;
mod plugin;
mod project;
mod scene;
mod track;

pub use clip::{Clip, ClipId, ClipKind};
pub use instrument::{InstrumentId, InstrumentKind, InstrumentPreset};
pub use plugin::{PluginDescriptor, PluginId, PluginSlot};
pub use project::{Project, ProjectError, TransportState};
pub use scene::{Scene, SceneId};
pub use track::{Track, TrackControls, TrackId, TrackKind};

/// Brand accent color (RGB) — Neon Signal purple `#b967ff`.
pub const BRAND_PURPLE: [u8; 3] = [0xb9, 0x67, 0xff];

/// Default project tempo in BPM.
pub const DEFAULT_TEMPO_BPM: f32 = 120.0;
