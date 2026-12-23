//! Linear Arrangement timeline — Session clips placed on a song ruler.

use serde::{Deserialize, Serialize};

/// One clip region on the Arrangement timeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArrangementRegion {
    pub track: usize,
    /// Scene index whose clip content is referenced.
    pub scene: usize,
    pub start_beats: f32,
    pub length_beats: f32,
    pub name: String,
    pub color: [u8; 3],
    /// Where playback enters the clip, in clip beats. Non-zero after the left
    /// edge was trimmed or the region was split.
    #[serde(default)]
    pub offset_beats: f32,
    /// Time-stretch: 2.0 plays the clip half as fast, 0.5 twice as fast.
    #[serde(default = "default_stretch")]
    pub stretch: f32,
}

fn default_stretch() -> f32 {
    1.0
}

/// Shortest region an edit may leave behind (a 1/16 note).
pub const MIN_REGION_BEATS: f32 = 0.25;
/// Stretch range offered by the editor.
pub const STRETCH_RANGE: (f32, f32) = (0.125, 8.0);

impl ArrangementRegion {
    pub fn new(
        track: usize,
        scene: usize,
        start_beats: f32,
        length_beats: f32,
        name: impl Into<String>,
        color: [u8; 3],
    ) -> Self {
        Self {
            track,
            scene,
            start_beats,
            length_beats,
            name: name.into(),
            color,
            offset_beats: 0.0,
            stretch: 1.0,
        }
    }

    pub fn end_beats(&self) -> f32 {
        self.start_beats + self.length_beats
    }

    /// Stretch factor, guarded against zero or corrupt values in saved files.
    pub fn stretch_factor(&self) -> f32 {
        if self.stretch.is_finite() && self.stretch > 0.0 {
            self.stretch.clamp(STRETCH_RANGE.0, STRETCH_RANGE.1)
        } else {
            1.0
        }
    }

    /// Timeline beat where the clip's step 0 falls (may be before the region).
    pub fn anchor_beats(&self) -> f32 {
        self.start_beats - self.offset_beats * self.stretch_factor()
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
        self.add_region(ArrangementRegion::new(
            track,
            scene,
            start,
            length_beats.max(MIN_REGION_BEATS),
            name,
            color,
        ));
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

    /// Move a region so it starts at `start_beats`.
    pub fn move_region(&mut self, index: usize, start_beats: f32) {
        if let Some(r) = self.regions.get_mut(index) {
            r.start_beats = start_beats.max(0.0);
        }
    }

    /// Drag the left edge: the clip content stays put on the timeline.
    pub fn trim_start(&mut self, index: usize, start_beats: f32) {
        if let Some(r) = self.regions.get_mut(index) {
            let stretch = r.stretch_factor();
            let start = start_beats.clamp(0.0, r.end_beats() - MIN_REGION_BEATS);
            let delta = start - r.start_beats;
            r.offset_beats += delta / stretch;
            r.length_beats -= delta;
            r.start_beats = start;
        }
    }

    /// Drag the right edge. Past the end of the clip, the content loops.
    pub fn trim_end(&mut self, index: usize, end_beats: f32) {
        if let Some(r) = self.regions.get_mut(index) {
            r.length_beats = (end_beats - r.start_beats).max(MIN_REGION_BEATS);
        }
    }

    /// Stretch the region to a new length, scaling the content with it.
    /// `keep_end` anchors the right edge (dragging the left one).
    pub fn stretch_region(&mut self, index: usize, length_beats: f32, keep_end: bool) {
        if let Some(r) = self.regions.get_mut(index) {
            let old = r.length_beats.max(MIN_REGION_BEATS);
            let mut want = length_beats.max(MIN_REGION_BEATS);
            if keep_end {
                want = want.min(r.end_beats());
            }
            let current = r.stretch_factor();
            let stretch = (current * want / old).clamp(STRETCH_RANGE.0, STRETCH_RANGE.1);
            let len = old * stretch / current;
            let end = r.end_beats();
            r.stretch = stretch;
            r.length_beats = len;
            if keep_end {
                r.start_beats = (end - len).max(0.0);
            }
        }
    }

    /// Cut a region in two at `beat`. Returns the index of the right half.
    pub fn split_region(&mut self, index: usize, beat: f32) -> Option<usize> {
        let r = self.regions.get(index)?;
        if beat < r.start_beats + MIN_REGION_BEATS || beat > r.end_beats() - MIN_REGION_BEATS {
            return None;
        }
        let mut right = r.clone();
        right.offset_beats += (beat - r.start_beats) / r.stretch_factor();
        right.length_beats = r.end_beats() - beat;
        right.start_beats = beat;
        self.regions[index].length_beats = beat - self.regions[index].start_beats;
        self.regions.insert(index + 1, right);
        Some(index + 1)
    }

    /// Copy a region directly after itself, replacing what was there.
    /// Returns the index of the copy.
    pub fn duplicate_region(&mut self, index: usize) -> Option<usize> {
        let mut copy = self.regions.get(index)?.clone();
        copy.start_beats = copy.end_beats();
        self.regions.push(copy);
        Some(self.clear_under(self.regions.len() - 1))
    }

    /// Cut away whatever `index` covers on its track, so a track never has two
    /// regions at once. Returns the (possibly shifted) index of that region.
    pub fn clear_under(&mut self, index: usize) -> usize {
        let Some(top) = self.regions.get(index).cloned() else {
            return index;
        };
        let (a, b) = (top.start_beats, top.end_beats());
        let mut out = Vec::with_capacity(self.regions.len() + 1);
        let mut top_at = 0;
        for (i, r) in self.regions.drain(..).enumerate() {
            if i == index {
                top_at = out.len();
                out.push(r);
                continue;
            }
            if r.track != top.track || r.end_beats() <= a + 1e-4 || r.start_beats >= b - 1e-4 {
                out.push(r);
                continue;
            }
            if a - r.start_beats >= MIN_REGION_BEATS {
                let mut left = r.clone();
                left.length_beats = a - left.start_beats;
                out.push(left);
            }
            if r.end_beats() - b >= MIN_REGION_BEATS {
                let mut right = r;
                right.offset_beats += (b - right.start_beats) / right.stretch_factor();
                right.length_beats = right.end_beats() - b;
                right.start_beats = b;
                out.push(right);
            }
        }
        self.regions = out;
        top_at
    }

    /// End of the last region.
    pub fn content_end(&self) -> f32 {
        self.regions.iter().map(|r| r.end_beats()).fold(0.0, f32::max)
    }

    /// Set the song length to the end of the last region, rounded up to a bar.
    pub fn fit_length(&mut self, beats_per_bar: f32) {
        let bar = beats_per_bar.max(0.25);
        let end = self.content_end();
        if end > 0.0 {
            self.length_beats = ((end / bar) - 1e-3).ceil().max(1.0) * bar;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song() -> Arrangement {
        let mut a = Arrangement::default();
        a.add_region(ArrangementRegion::new(0, 0, 0.0, 16.0, "A", [0; 3]));
        a.add_region(ArrangementRegion::new(0, 1, 16.0, 16.0, "B", [0; 3]));
        a.add_region(ArrangementRegion::new(1, 0, 0.0, 32.0, "Bass", [0; 3]));
        a
    }

    #[test]
    fn trimming_the_left_edge_keeps_content_in_place() {
        let mut a = song();
        let anchor = a.regions[1].anchor_beats();
        a.trim_start(1, 20.0);
        assert_eq!(a.regions[1].start_beats, 20.0);
        assert_eq!(a.regions[1].end_beats(), 32.0);
        assert_eq!(a.regions[1].anchor_beats(), anchor);
    }

    #[test]
    fn stretching_scales_content_and_length() {
        let mut a = song();
        a.stretch_region(0, 8.0, false);
        assert_eq!(a.regions[0].length_beats, 8.0);
        assert_eq!(a.regions[0].stretch, 0.5);
        a.stretch_region(1, 8.0, true);
        assert_eq!(a.regions[1].start_beats, 24.0);
        assert_eq!(a.regions[1].end_beats(), 32.0);
    }

    #[test]
    fn split_halves_play_the_same_music() {
        let mut a = song();
        a.stretch_region(0, 8.0, false);
        let anchor = a.regions[0].anchor_beats();
        let right = a.split_region(0, 3.0).unwrap();
        assert_eq!(a.regions[0].end_beats(), 3.0);
        assert_eq!(a.regions[right].start_beats, 3.0);
        assert_eq!(a.regions[right].end_beats(), 8.0);
        assert!((a.regions[right].anchor_beats() - anchor).abs() < 1e-4);
        assert!(a.split_region(0, 0.0).is_none());
    }

    #[test]
    fn moved_region_replaces_what_it_covers() {
        let mut a = song();
        a.trim_end(0, 4.0);
        a.move_region(0, 20.0);
        let top = a.clear_under(0);
        assert_eq!(a.regions[top].name, "A");
        let on_track: Vec<_> = a.regions.iter().filter(|r| r.track == 0).collect();
        assert_eq!(on_track.len(), 3, "B should be cut around the moved clip");
        for beat in [17.0, 21.0, 25.0] {
            let hits = on_track.iter().filter(|r| beat >= r.start_beats && beat < r.end_beats()).count();
            assert_eq!(hits, 1, "beat {beat}");
        }
        assert_eq!(a.regions.iter().filter(|r| r.track == 1).count(), 1);
    }

    #[test]
    fn duplicate_lands_after_the_original() {
        let mut a = song();
        let copy = a.duplicate_region(0).unwrap();
        assert_eq!(a.regions[copy].start_beats, 16.0);
        assert!(!a.regions.iter().any(|r| r.name == "B"));
        a.fit_length(4.0);
        assert_eq!(a.length_beats, 32.0);
    }

    #[test]
    fn older_projects_load_without_offset_or_stretch() {
        let r: ArrangementRegion = serde_json::from_str(
            r#"{"track":0,"scene":0,"start_beats":4.0,"length_beats":8.0,"name":"x","color":[1,2,3]}"#,
        )
        .unwrap();
        assert_eq!(r.anchor_beats(), 4.0);
        assert_eq!(r.stretch_factor(), 1.0);
    }
}
