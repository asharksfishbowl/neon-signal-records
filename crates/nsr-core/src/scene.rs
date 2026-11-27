use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Unique scene identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SceneId(pub Uuid);

impl SceneId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for SceneId {
    fn default() -> Self {
        Self::new()
    }
}

/// A horizontal row in the Session View — launch all clips in this scene.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scene {
    pub id: SceneId,
    pub name: String,
    /// Index in the session grid (top → bottom).
    pub index: usize,
}

impl Scene {
    pub fn new(name: impl Into<String>, index: usize) -> Self {
        Self {
            id: SceneId::new(),
            name: name.into(),
            index,
        }
    }
}
