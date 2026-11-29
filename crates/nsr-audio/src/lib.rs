//! Neon Signal Records — audio engine.
//!
//! Clock, mixer, record buffer, and preset instrument stubs (sine / saw).
//! Uses `cpal` for output when a device is available; otherwise runs in silent stub mode.

mod clock;
mod engine;
mod instruments;
mod live;
mod mixer;
mod piano;
mod record;
mod render;
mod section;
mod sequencer;

pub use clock::TransportClock;
pub use engine::{AudioEngine, AudioError, ClipLaunch, EngineStatus};
pub use instruments::{SawVoice, SineVoice, Voice};
pub use live::{LivePlay, LiveTrackVoice};
pub use mixer::{MeterLevels, Mixer};
pub use piano::{PianoPoly, PianoVoice};
pub use record::RecordBuffer;
pub use render::{
    bounce_project_wav, launches_for_scene, render_progression, write_wav, RenderLaunch,
};
pub use section::{SectionPoly, SectionVoice};
pub use sequencer::{SessionSequencer, TrackClipPlayer};
