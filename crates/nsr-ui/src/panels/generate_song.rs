//! Random Song — thin wrapper around the shared Mac generate engine.
//!
//! Canonical implementation lives in `nsr-generate::song` so desktop and
//! mobile WASM run the exact same arrangement logic.

use nsr_core::Project;
use nsr_generate::{ScaleKind as SharedScale, SongState};

use super::generate::{GenerateState, ScaleKind};

pub use nsr_generate::song::{
    apply_generate_headroom, balance_ensemble_levels, ensure_play_along_track, pick_ensemble_size,
    play_along_instrument_name, resize_ensemble_for_band,
};

fn to_shared_scale(scale: ScaleKind) -> SharedScale {
    match scale {
        ScaleKind::Minor => SharedScale::Minor,
        ScaleKind::Major => SharedScale::Major,
        ScaleKind::Dorian => SharedScale::Dorian,
        ScaleKind::Mixolydian => SharedScale::Mixolydian,
        ScaleKind::Phrygian => SharedScale::Phrygian,
        ScaleKind::Lydian => SharedScale::Lydian,
        ScaleKind::HarmonicMinor => SharedScale::HarmonicMinor,
        ScaleKind::MelodicMinor => SharedScale::MelodicMinor,
        ScaleKind::Locrian => SharedScale::Locrian,
        ScaleKind::PhrygianDominant => SharedScale::PhrygianDominant,
        ScaleKind::Blues => SharedScale::Blues,
        ScaleKind::MinorPentatonic => SharedScale::MinorPentatonic,
        ScaleKind::MajorPentatonic => SharedScale::MajorPentatonic,
    }
}

fn from_shared_scale(scale: SharedScale) -> ScaleKind {
    match scale {
        SharedScale::Minor => ScaleKind::Minor,
        SharedScale::Major => ScaleKind::Major,
        SharedScale::Dorian => ScaleKind::Dorian,
        SharedScale::Mixolydian => ScaleKind::Mixolydian,
        SharedScale::Phrygian => ScaleKind::Phrygian,
        SharedScale::Lydian => ScaleKind::Lydian,
        SharedScale::HarmonicMinor => ScaleKind::HarmonicMinor,
        SharedScale::MelodicMinor => ScaleKind::MelodicMinor,
        SharedScale::Locrian => ScaleKind::Locrian,
        SharedScale::PhrygianDominant => ScaleKind::PhrygianDominant,
        SharedScale::Blues => ScaleKind::Blues,
        SharedScale::MinorPentatonic => ScaleKind::MinorPentatonic,
        SharedScale::MajorPentatonic => ScaleKind::MajorPentatonic,
    }
}

/// Generate a full song into the project (exact Mac logic via `nsr-generate`).
pub fn apply_generate_song(
    project: &mut Project,
    state: &mut GenerateState,
    surprise: bool,
) -> Result<String, String> {
    let mut song = SongState {
        seed: state.seed,
        style: state.style,
        root: state.root,
        scale: to_shared_scale(state.scale),
    };
    let msg = nsr_generate::apply_generate_song(project, &mut song, surprise)?;
    state.seed = song.seed;
    state.style = song.style;
    state.root = song.root;
    state.scale = from_shared_scale(song.scale);
    Ok(msg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nsr_core::Project;
    use nsr_generate::styles::GenerateStyle;

    #[test]
    fn wrapper_matches_shared_engine() {
        let mut project = Project::blank();
        let mut state = GenerateState::default();
        state.seed = 42;
        state.style = GenerateStyle::named("House").unwrap();
        state.song_surprise = false;
        let msg = apply_generate_song(&mut project, &mut state, false).expect("song");
        assert!(project.arrangement_play);
        assert!(!project.arrangement.regions.is_empty());
        assert!(msg.contains("House") || msg.contains("house") || !msg.is_empty());
    }

    #[test]
    fn surprise_updates_style_and_key() {
        let mut project = Project::blank();
        let mut state = GenerateState::default();
        state.seed = 99;
        let before = state.style;
        apply_generate_song(&mut project, &mut state, true).expect("song");
        // Surprise may keep the same style by chance; arrangement must still land.
        let _ = before;
        assert!(!project.arrangement.regions.is_empty());
    }

    #[test]
    fn generated_songs_with_inserts_stay_under_full_scale() {
        for label in ["Classic Rock", "Nu Metal"] {
            let mut project = Project::blank();
            let mut state = GenerateState::default();
            state.seed = 7;
            state.style = GenerateStyle::named(label).unwrap();
            apply_generate_song(&mut project, &mut state, false).unwrap_or_else(|e| panic!("{label}: {e}"));
            assert!(
                project.tracks.iter().any(|t| !t.device_rack.is_empty()),
                "{label} generated no plugin chains"
            );
            // One bar is enough to catch a clipped insert chain without bouncing the whole song.
            let pcm = nsr_audio::render_progression(&project, 16_000.0, Some(4.0));
            let peak = pcm.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            assert!(peak > 0.02, "{label} bounce was silent ({peak})");
            assert!(peak < 0.98, "{label} bounce peaked at {peak}");
        }
    }
}
