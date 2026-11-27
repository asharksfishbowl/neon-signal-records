//! Neon Signal Records — plugin host API + generate/load simple DSP plugins.

mod dsp;
mod host;

pub use dsp::{GainPlugin, SimpleDelay, SoftClip, DspPlugin};
pub use host::{PluginHost, PluginHostError, GeneratedPlugin};
