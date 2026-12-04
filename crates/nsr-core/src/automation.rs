//! Per-track automation lanes (volume / pan) with beat-timed breakpoints.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AutomationTarget {
    Volume,
    Pan,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct AutomationPoint {
    pub beat: f64,
    pub value: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutomationLane {
    pub target: AutomationTarget,
    pub points: Vec<AutomationPoint>,
}

impl AutomationLane {
    pub fn new(target: AutomationTarget) -> Self {
        Self {
            target,
            points: Vec::new(),
        }
    }

    pub fn clear(&mut self) {
        self.points.clear();
    }

    /// Insert or replace a point near `beat` (within 1/32 beat).
    pub fn add_point(&mut self, beat: f64, value: f32) {
        let value = match self.target {
            AutomationTarget::Volume => value.clamp(0.0, 1.5),
            AutomationTarget::Pan => value.clamp(-1.0, 1.0),
        };
        if let Some(p) = self
            .points
            .iter_mut()
            .find(|p| (p.beat - beat).abs() < 1.0 / 32.0)
        {
            p.value = value;
            return;
        }
        self.points.push(AutomationPoint { beat, value });
        self.points
            .sort_by(|a, b| a.beat.partial_cmp(&b.beat).unwrap_or(std::cmp::Ordering::Equal));
    }

    /// Linear interpolate at `beat`. Returns `None` if lane empty.
    pub fn value_at(&self, beat: f64) -> Option<f32> {
        if self.points.is_empty() {
            return None;
        }
        if beat <= self.points[0].beat {
            return Some(self.points[0].value);
        }
        let last = self.points.last()?;
        if beat >= last.beat {
            return Some(last.value);
        }
        for w in self.points.windows(2) {
            let a = &w[0];
            let b = &w[1];
            if beat >= a.beat && beat <= b.beat {
                let span = (b.beat - a.beat).max(1e-9);
                let t = ((beat - a.beat) / span) as f32;
                return Some(a.value + (b.value - a.value) * t);
            }
        }
        Some(last.value)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrackAutomation {
    pub lanes: Vec<AutomationLane>,
    /// When true, parameter moves while Recording write into lanes.
    #[serde(default)]
    pub armed: bool,
}

impl TrackAutomation {
    pub fn lane_mut(&mut self, target: AutomationTarget) -> &mut AutomationLane {
        if let Some(i) = self.lanes.iter().position(|l| l.target == target) {
            return &mut self.lanes[i];
        }
        self.lanes.push(AutomationLane::new(target));
        self.lanes.last_mut().unwrap()
    }

    pub fn value_at(&self, target: AutomationTarget, beat: f64) -> Option<f32> {
        self.lanes
            .iter()
            .find(|l| l.target == target)
            .and_then(|l| l.value_at(beat))
    }
}
