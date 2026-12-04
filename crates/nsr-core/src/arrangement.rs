//! Linear Arrangement timeline — Session clips placed on a song ruler.

use serde::{Deserialize, Serialize};

/// One clip region on the Arrangement timeline.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArrangementRegion {
    pub track: usize,
    /// Scene index whose clip content is referenced.
    pub scene: usize,
    pub start_beats: f32,
    pub length_beats: f32,
    pub name: String,
    pub color: [u8; 3],
}

impl ArrangementRegion {
    pub fn end_beats(&self) -> f32 {
        self.start_beats + self.length_beats
    }
}

/// Song Arrangement (linear).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Arrangement {
    pub regions: Vec<ArrangementRegion>,
    /// Playback cursor in beats (UI / arrange play).
    #[serde(default)]
    pub playhead_beats: f64,
    /// Total song length hint (beats).
    #[serde(default = "default_song_length")]
    pub length_beats: f32,
}

fn default_song_length() -> f32 {
    64.0
}

impl Arrangement {
    pub fn clear(&mut self) {
        self.regions.clear();
        self.playhead_beats = 0.0;
    }

    pub fn add_region(&mut self, region: ArrangementRegion) {
        self.length_beats = self.length_beats.max(region.end_beats() + 8.0);
        self.regions.push(region);
    }

    /// Append a region at the end of a track’s timeline.
    pub fn append_for_track(
        &mut self,
        track: usize,
        scene: usize,
        length_beats: f32,
        name: impl Into<String>,
        color: [u8; 3],
    ) {
        let start = self
            .regions
            .iter()
            .filter(|r| r.track == track)
            .map(|r| r.end_beats())
            .fold(0.0_f32, f32::max);
        self.add_region(ArrangementRegion {
            track,
            scene,
            start_beats: start,
            length_beats: length_beats.max(0.25),
            name: name.into(),
            color,
        });
    }

    /// Active region on a track at `beat`, if any (loops within `length_beats`).
    pub fn region_at(&self, track: usize, beat: f64) -> Option<&ArrangementRegion> {
        let len = self.length_beats.max(1.0) as f64;
        let b = beat.rem_euclid(len) as f32;
        self.regions.iter().find(|r| {
            r.track == track && b >= r.start_beats && b < r.end_beats()
        })
    }

    pub fn remove_region(&mut self, index: usize) -> Option<ArrangementRegion> {
        if index < self.regions.len() {
            Some(self.regions.remove(index))
        } else {
            None
        }
    }

    pub fn nudge_region(&mut self, index: usize, delta_beats: f32) {
        if let Some(r) = self.regions.get_mut(index) {
            r.start_beats = (r.start_beats + delta_beats).max(0.0);
            self.length_beats = self.length_beats.max(r.end_beats() + 8.0);
        }
    }

    pub fn set_region_length(&mut self, index: usize, length_beats: f32) {
        if let Some(r) = self.regions.get_mut(index) {
            r.length_beats = length_beats.max(0.25);
            self.length_beats = self.length_beats.max(r.end_beats() + 8.0);
        }
    }
}
