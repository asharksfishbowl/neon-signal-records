//! Neon Signal Records — plugin host API + generate/load simple DSP plugins.

mod catalog;
mod dsp;
mod host;

pub use catalog::{
    catalog, db_to_lin, default_params, lin_to_db, plugin_info, ParamSpec, ParamUnit, PluginInfo,
};
pub use dsp::{
    Arpeggiator, Compressor, DspPlugin, EqThree, Flanger, GainPlugin, Limiter, MidiFxEvent, Phaser,
    SimpleChorus, SimpleDelay, SimpleReverb, SoftClip, SvFilter, Tremolo,
};
pub use host::{PluginHost, PluginHostError, GeneratedPlugin};
