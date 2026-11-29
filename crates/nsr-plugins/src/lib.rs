//! Neon Signal Records — plugin host API + generate/load simple DSP plugins.

mod dsp;
mod host;

pub use dsp::{
    GainPlugin, SimpleChorus, SimpleDelay, SimpleReverb, SoftClip, DspPlugin,
};
pub use host::{PluginHost, PluginHostError, GeneratedPlugin};
