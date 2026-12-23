//! Neon Signal Records — core project model.
//!
//! Tracks, clips, scenes, instruments, and plugin slot metadata for the
//! Session View DAW starter.

mod arrangement;
mod automation;
mod clip;
mod instrument;
pub mod instrument_gains;
mod midi_export;
mod plugin;
mod project;
mod scene;
mod track;

pub use arrangement::{Arrangement, ArrangementRegion, MIN_REGION_BEATS};
pub use automation::{AutomationLane, AutomationPoint, AutomationTarget, TrackAutomation};
pub use clip::{Clip, ClipId, ClipKind, FollowAction};
pub use instrument::{InstrumentId, InstrumentKind, InstrumentPreset};
pub use midi_export::{build_smf, export_project_midi};
pub use plugin::{PluginDescriptor, PluginId, PluginSlot};
pub use project::{LaunchQuantize, Project, ProjectError, TransportState};
pub use scene::{Scene, SceneId};
pub use track::{Track, TrackControls, TrackId, TrackKind};

/// Brand accent color (RGB) — Neon Signal purple `#b967ff`.
pub const BRAND_PURPLE: [u8; 3] = [0xb9, 0x67, 0xff];

/// Default project tempo in BPM.
pub const DEFAULT_TEMPO_BPM: f32 = 120.0;

/// Shared track fader default. Instrument *preset* gains carry relative loudness
/// so moving a fader from this position is an intentional mix move.
pub const DEFAULT_TRACK_LEVEL: f32 = 1.0;

/// Shared master fader default — Ableton-style unity (0 dB). Output soft-knee
/// on the mixer catches DAC/export peaks; do not hide gain staging here.
pub const DEFAULT_MASTER_LEVEL: f32 = 1.0;
