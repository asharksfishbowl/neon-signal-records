use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Unique plugin instance / descriptor id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PluginId(pub Uuid);

impl PluginId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for PluginId {
    fn default() -> Self {
        Self::new()
    }
}

/// Metadata for a loadable DSP plugin (host-facing).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginDescriptor {
    pub id: PluginId,
    pub name: String,
    pub vendor: String,
    pub version: String,
    /// e.g. "effect", "instrument", "utility"
    pub category: String,
}

impl PluginDescriptor {
    pub fn neon(name: impl Into<String>, category: impl Into<String>) -> Self {
        Self {
            id: PluginId::new(),
            name: name.into(),
            vendor: "Neon Signal Records".into(),
            version: "0.1.0".into(),
            category: category.into(),
        }
    }
}

/// A slot on a track's device rack.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginSlot {
    pub plugin: PluginDescriptor,
    pub bypassed: bool,
    /// Plugin parameters in the units named by the catalog (dB, ms, Hz, 0..1 mix).
    pub params: Vec<(String, f32)>,
}

impl PluginSlot {
    pub fn new(plugin: PluginDescriptor) -> Self {
        Self {
            plugin,
            bypassed: false,
            params: vec![("Mix".into(), 1.0), ("Drive".into(), 0.2)],
        }
    }
}
