use nsr_core::{PluginDescriptor, PluginSlot};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    catalog, Arpeggiator, Compressor, DspPlugin, EqThree, Flanger, GainPlugin, Limiter, Phaser,
    SimpleChorus, SimpleDelay, SimpleReverb, SoftClip, SvFilter, Tremolo,
};

#[derive(Debug, Error)]
pub enum PluginHostError {
    #[error("unknown plugin: {0}")]
    Unknown(String),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
}

/// Serialized stub for generating / loading a plugin definition from disk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedPlugin {
    pub name: String,
    pub category: String,
    pub params: Vec<(String, f32)>,
}

impl GeneratedPlugin {
    pub fn soft_clip_preset() -> Self {
        Self {
            name: "NSR Soft Clip".into(),
            category: "effect".into(),
            params: vec![("Drive".into(), 0.3), ("Mix".into(), 1.0)],
        }
    }

    pub fn to_slot(&self) -> PluginSlot {
        let mut slot = PluginSlot::new(PluginDescriptor::neon(&self.name, &self.category));
        slot.params = self.params.clone();
        slot
    }

    pub fn save_json(&self, path: &std::path::Path) -> Result<(), PluginHostError> {
        let s = serde_json::to_string_pretty(self)?;
        std::fs::write(path, s)?;
        Ok(())
    }

    pub fn load_json(path: &std::path::Path) -> Result<Self, PluginHostError> {
        let s = std::fs::read_to_string(path)?;
        Ok(serde_json::from_str(&s)?)
    }
}

/// In-process plugin host — instantiates built-in DSP stubs by name.
pub struct PluginHost {
    pub sample_rate: f32,
    instances: Vec<Box<dyn DspPlugin>>,
}

impl PluginHost {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            instances: Vec::new(),
        }
    }

    pub fn available(&self) -> Vec<&'static str> {
        catalog().iter().map(|p| p.name).collect()
    }

    pub fn load(&mut self, name: &str) -> Result<usize, PluginHostError> {
        let plugin = Self::create(name, self.sample_rate)?;
        self.instances.push(plugin);
        Ok(self.instances.len() - 1)
    }

    /// Instantiate a built-in plugin by engine name.
    pub fn create(name: &str, sample_rate: f32) -> Result<Box<dyn DspPlugin>, PluginHostError> {
        Ok(match name {
            "NSR Gain" => Box::new(GainPlugin::new()),
            "NSR Soft Clip" => Box::new(SoftClip::new()),
            "NSR Delay" => Box::new(SimpleDelay::new(sample_rate)),
            "NSR Reverb" => Box::new(SimpleReverb::new(sample_rate)),
            "NSR Chorus" => Box::new(SimpleChorus::new(sample_rate)),
            "NSR Compressor" => Box::new(Compressor::new(sample_rate)),
            "NSR Limiter" => Box::new(Limiter::new(sample_rate)),
            "NSR EQ Three" => Box::new(EqThree::new(sample_rate)),
            "NSR Filter" => Box::new(SvFilter::new(sample_rate)),
            "NSR Arpeggiator" => Box::new(Arpeggiator::new()),
            "NSR Phaser" => Box::new(Phaser::new(sample_rate)),
            "NSR Flanger" => Box::new(Flanger::new(sample_rate)),
            "NSR Tremolo" => Box::new(Tremolo::new(sample_rate)),
            other => return Err(PluginHostError::Unknown(other.into())),
        })
    }

    pub fn load_generated(&mut self, gen: &GeneratedPlugin) -> Result<usize, PluginHostError> {
        let idx = self.load(&gen.name).or_else(|_| self.load("NSR Soft Clip"))?;
        if let Some(p) = self.instances.get_mut(idx) {
            for (k, v) in &gen.params {
                p.set_param(k, *v);
            }
        }
        Ok(idx)
    }

    pub fn get_mut(&mut self, index: usize) -> Option<&mut Box<dyn DspPlugin>> {
        self.instances.get_mut(index)
    }

    pub fn get(&self, index: usize) -> Option<&dyn DspPlugin> {
        self.instances.get(index).map(|p| p.as_ref())
    }

    pub fn process_chain(&mut self, buffer: &mut [f32]) {
        for p in &mut self.instances {
            p.process(buffer);
        }
    }

    pub fn len(&self) -> usize {
        self.instances.len()
    }

    pub fn is_empty(&self) -> bool {
        self.instances.is_empty()
    }
}
