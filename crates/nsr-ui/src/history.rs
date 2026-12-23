//! Undo / redo for clip and arrangement edits.

use nsr_core::{Arrangement, Clip, Project, Scene, TrackId};

const MAX_STEPS: usize = 100;

#[derive(Debug, Clone)]
struct Snapshot {
    tracks: Vec<(TrackId, Vec<Clip>)>,
    scenes: Vec<Scene>,
    arrangement: Arrangement,
}

impl Snapshot {
    fn take(project: &Project) -> Self {
        Self {
            tracks: project
                .tracks
                .iter()
                .map(|t| (t.id, t.clips.clone()))
                .collect(),
            scenes: project.scenes.clone(),
            arrangement: project.arrangement.clone(),
        }
    }

    fn restore(self, project: &mut Project) {
        for (id, clips) in self.tracks {
            if let Some(track) = project.tracks.iter_mut().find(|t| t.id == id) {
                let playing = track.clips.iter().position(|c| c.is_playing);
                track.clips = clips;
                for (i, c) in track.clips.iter_mut().enumerate() {
                    c.is_playing = Some(i) == playing;
                }
            }
        }
        project.scenes = self.scenes;
        let playhead = project.arrangement.playhead_beats;
        project.arrangement = self.arrangement;
        project.arrangement.playhead_beats = playhead;
    }
}

/// One undo step covers one gesture: everything between two [`History::settle`]
/// calls that close it (a whole drag, or one click).
#[derive(Debug, Default)]
pub struct History {
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    open: bool,
    changed: bool,
}

impl History {
    /// Call right before changing the project. The first call in a gesture
    /// records the state to come back to.
    pub fn checkpoint(&mut self, project: &Project) {
        self.changed = true;
        if self.open {
            return;
        }
        self.open = true;
        self.undo.push(Snapshot::take(project));
        if self.undo.len() > MAX_STEPS {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Call once per frame. `idle` is true when no drag or text entry is going
    /// on, which ends the gesture. Returns true if something was edited.
    pub fn settle(&mut self, idle: bool) -> bool {
        if idle {
            self.open = false;
        }
        std::mem::take(&mut self.changed)
    }

    pub fn undo(&mut self, project: &mut Project) -> bool {
        self.step(project, true)
    }

    pub fn redo(&mut self, project: &mut Project) -> bool {
        self.step(project, false)
    }

    fn step(&mut self, project: &mut Project, back: bool) -> bool {
        let (from, to) = if back {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        let Some(snap) = from.pop() else {
            return false;
        };
        to.push(Snapshot::take(project));
        snap.restore(project);
        self.open = false;
        true
    }

    /// Forget everything, after the project was replaced or its tracks changed.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nsr_core::ArrangementRegion;

    #[test]
    fn a_drag_is_one_step_and_redo_brings_it_back() {
        let mut p = Project::blank();
        let mut h = History::default();
        p.arrangement
            .add_region(ArrangementRegion::new(0, 0, 0.0, 4.0, "a", [0; 3]));
        for x in 1..=5 {
            h.checkpoint(&p);
            p.arrangement.move_region(0, x as f32);
            h.settle(false);
        }
        h.settle(true);
        assert!(h.undo(&mut p));
        assert_eq!(p.arrangement.regions[0].start_beats, 0.0);
        assert!(!h.can_undo());
        assert!(h.redo(&mut p));
        assert_eq!(p.arrangement.regions[0].start_beats, 5.0);
        h.undo(&mut p);
        h.checkpoint(&p);
        assert!(!h.can_redo(), "a new edit drops the redo branch");
    }
}
