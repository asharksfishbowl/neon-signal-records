//! Neon Signal Records — audio engine.
//!
//! Clock, mixer, record buffer, and preset instrument stubs (sine / saw).
//! Uses `cpal` for output when a device is available; otherwise runs in silent stub mode.

mod clock;
mod engine;
mod instruments;
mod mixer;
mod record;

pub use clock::TransportClock;
pub use engine::{AudioEngine, AudioError, EngineStatus};
pub use instruments::{SawVoice, SineVoice, Voice};
pub use mixer::Mixer;
pub use record::RecordBuffer;
