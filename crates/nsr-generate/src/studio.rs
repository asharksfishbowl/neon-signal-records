//! Conservative insert chains so a Generate lands closer to a finished mix.
//!
//! Levels stay modest on purpose: the previous metal Soft Clip pass clipped,
//! so these chains shape tone and glue without pushing the master into the red.

use nsr_core::{PluginDescriptor, PluginSlot, Project, TrackKind};

use crate::roles::TrackRole;
use crate::styles::GenerateStyle;
use crate::theory::{genre_for, Genre};

/// Replace each generated MIDI track's rack with a role-appropriate chain.
pub fn dress_generated_ensemble(project: &mut Project, style: GenerateStyle) {
    let tracks: Vec<usize> = project
        .tracks
        .iter()
        .enumerate()
        .filter(|(_, t)| t.kind == TrackKind::Midi)
        .map(|(i, _)| i)
        .collect();
    for t in tracks {
        let role = infer_role(project, t);
        dress_track(project, t, role, style);
    }
}

/// Dress one generated track. Other tracks keep whatever the user already built.
pub fn dress_generated_track(project: &mut Project, track: usize, role: TrackRole, style: GenerateStyle) {
    dress_track(project, track, role, style);
}

fn genre_uses_high_gain(genre: Genre) -> bool {
    matches!(
        genre,
        Genre::Metal | Genre::NuMetal | Genre::Djent | Genre::PercMetal | Genre::ModalMetal
    )
}

fn guitar_wants_high_gain(project: &Project, track: usize) -> bool {
    let Some(inst) = project
        .tracks
        .get(track)
        .and_then(|t| t.instrument)
        .and_then(|id| project.instrument(id))
    else {
        return false;
    };
    let name = inst.name.to_ascii_lowercase();
    (29..=30).contains(&inst.sf_program)
        || name.contains("metal")
        || name.contains("high-gain")
        || name.contains("distortion")
        || name.contains("7-string")
        || name.contains("8-string")
        || name.contains("crunch")
        || name.contains("overdrive")
}

/// Put the high-gain guitar chain on an empty rack when a metal guitar is chosen.
pub fn dress_guitar_if_empty(project: &mut Project, track: usize, style: GenerateStyle) {
    let empty = project
        .tracks
        .get(track)
        .is_some_and(|t| t.device_rack.is_empty());
    if empty && is_guitar(project, track) && guitar_wants_high_gain(project, track) {
        dress_track(project, track, TrackRole::Harmony, style);
    }
}

fn dress_track(project: &mut Project, track: usize, role: TrackRole, style: GenerateStyle) {
    let high_gain = genre_uses_high_gain(genre_for(style)) || guitar_wants_high_gain(project, track);
    let guitar = is_guitar(project, track);
    let play_along = project
        .tracks
        .get(track)
        .is_some_and(|t| t.name == "Play Along");
    let rack = if play_along {
        play_along_chain()
    } else if guitar {
        guitar_chain(high_gain)
    } else {
        match role {
            TrackRole::Drums => drum_chain(),
            TrackRole::Bass => bass_chain(),
            TrackRole::Harmony => harmony_chain(),
            TrackRole::Melody => melody_chain(),
        }
    };
    if let Some(slot) = project.tracks.get_mut(track) {
        slot.device_rack = rack;
    }
}

fn infer_role(project: &Project, track: usize) -> TrackRole {
    let Some(t) = project.tracks.get(track) else {
        return TrackRole::Melody;
    };
    let name = t.name.to_ascii_lowercase();
    if name.contains("drum") || name.contains("kit") {
        return TrackRole::Drums;
    }
    if name.contains("bass") {
        return TrackRole::Bass;
    }
    let kind = t.instrument.and_then(|id| project.instrument(id)).map(|i| i.kind);
    match kind {
        Some(nsr_core::InstrumentKind::SamplerStub)
        | Some(nsr_core::InstrumentKind::DrumKit)
        | Some(nsr_core::InstrumentKind::PercussionTuned) => TrackRole::Drums,
        Some(nsr_core::InstrumentKind::ElectricBass) => TrackRole::Bass,
        Some(nsr_core::InstrumentKind::GrandPiano)
        | Some(nsr_core::InstrumentKind::ElectricPiano)
        | Some(nsr_core::InstrumentKind::Organ)
        | Some(nsr_core::InstrumentKind::Strings)
        | Some(nsr_core::InstrumentKind::Brass) => TrackRole::Harmony,
        Some(nsr_core::InstrumentKind::MelodicSf) => {
            let prog = t
                .instrument
                .and_then(|id| project.instrument(id))
                .map(|i| i.sf_program)
                .unwrap_or(80);
            match prog {
                32..=39 => TrackRole::Bass,
                24..=30 | 16..=23 | 48..=55 | 88..=95 => TrackRole::Harmony,
                _ => TrackRole::Melody,
            }
        }
        _ => TrackRole::Melody,
    }
}

fn is_guitar(project: &Project, track: usize) -> bool {
    let Some(t) = project.tracks.get(track) else {
        return false;
    };
    if t.name.to_ascii_lowercase().contains("guitar") {
        return true;
    }
    let Some(inst) = t.instrument.and_then(|id| project.instrument(id)) else {
        return false;
    };
    let name = inst.name.to_ascii_lowercase();
    name.contains("guitar") || (inst.kind == nsr_core::InstrumentKind::MelodicSf && (24..=31).contains(&inst.sf_program))
}

fn slot(name: &str, category: &str, params: &[(&str, f32)]) -> PluginSlot {
    let mut slot = PluginSlot::new(PluginDescriptor::neon(name, category));
    slot.params = params.iter().map(|(k, v)| ((*k).to_string(), *v)).collect();
    slot
}

fn drum_chain() -> Vec<PluginSlot> {
    vec![
        slot(
            "NSR EQ Three",
            "EQ & Filter",
            &[("Low", 2.0), ("Mid", -1.5), ("Mid Freq", 380.0), ("High", 1.2)],
        ),
        slot(
            "NSR Compressor",
            "Dynamics",
            &[
                ("Threshold", -16.0),
                ("Ratio", 3.0),
                ("Attack", 8.0),
                ("Release", 90.0),
                ("Knee", 6.0),
                ("Makeup", 0.5),
                ("Mix", 1.0),
            ],
        ),
    ]
}

fn bass_chain() -> Vec<PluginSlot> {
    vec![
        slot(
            "NSR EQ Three",
            "EQ & Filter",
            &[("Low", 1.6), ("Mid", -2.0), ("Mid Freq", 260.0), ("High", -2.2)],
        ),
        slot(
            "NSR Compressor",
            "Dynamics",
            &[
                ("Threshold", -18.0),
                ("Ratio", 3.4),
                ("Attack", 14.0),
                ("Release", 120.0),
                ("Knee", 6.0),
                ("Makeup", 0.4),
                ("Mix", 1.0),
            ],
        ),
    ]
}

fn guitar_chain(high_gain: bool) -> Vec<PluginSlot> {
    // High gain keeps some low weight and mid bite so 7- and 8-string
    // chugs stay thick. Output stays trimmed so the master does not clip.
    let (low, mid, mid_freq, high, drive, mix, output, reverb) = if high_gain {
        (1.4, 2.2, 850.0, 0.4, 0.48, 0.42, -5.0, 0.04)
    } else {
        (-0.6, 1.4, 1600.0, 0.4, 0.16, 0.22, -2.0, 0.07)
    };
    vec![
        slot(
            "NSR EQ Three",
            "EQ & Filter",
            &[
                ("Low", low),
                ("Mid", mid),
                ("Mid Freq", mid_freq),
                ("High", high),
            ],
        ),
        slot(
            "NSR Soft Clip",
            "Distortion",
            &[("Drive", drive), ("Output", output), ("Mix", mix)],
        ),
        slot(
            "NSR Reverb",
            "Space",
            &[("Size", 0.28), ("Damp", 0.62), ("Mix", reverb)],
        ),
    ]
}

fn harmony_chain() -> Vec<PluginSlot> {
    vec![
        slot(
            "NSR EQ Three",
            "EQ & Filter",
            &[("Low", -1.4), ("Mid", 0.0), ("Mid Freq", 900.0), ("High", 0.8)],
        ),
        slot(
            "NSR Chorus",
            "Modulation",
            &[("Rate", 0.55), ("Depth", 0.32), ("Mix", 0.14)],
        ),
        slot(
            "NSR Reverb",
            "Space",
            &[("Size", 0.48), ("Damp", 0.48), ("Mix", 0.12)],
        ),
    ]
}

fn melody_chain() -> Vec<PluginSlot> {
    vec![
        slot(
            "NSR EQ Three",
            "EQ & Filter",
            &[("Low", -2.0), ("Mid", 0.8), ("Mid Freq", 2200.0), ("High", 1.0)],
        ),
        slot(
            "NSR Delay",
            "Space",
            &[("Time", 280.0), ("Feedback", 0.20), ("Tone", 0.55), ("Mix", 0.09)],
        ),
        slot(
            "NSR Reverb",
            "Space",
            &[("Size", 0.40), ("Damp", 0.50), ("Mix", 0.10)],
        ),
    ]
}

fn play_along_chain() -> Vec<PluginSlot> {
    vec![slot(
        "NSR Reverb",
        "Space",
        &[("Size", 0.36), ("Damp", 0.50), ("Mix", 0.10)],
    )]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song::apply_generate_song;
    use crate::styles::GenerateStyle;
    use crate::SongState;
    use nsr_core::Project;

    #[test]
    fn generated_song_tracks_get_insert_chains() {
        let mut project = Project::blank();
        let mut state = SongState {
            seed: 42,
            style: GenerateStyle::named("Classic Rock").unwrap_or_default(),
            root: 0,
            scale: crate::ScaleKind::Minor,
        };
        apply_generate_song(&mut project, &mut state, false).expect("generate");
        let dressed = project
            .tracks
            .iter()
            .filter(|t| t.kind == TrackKind::Midi && !t.device_rack.is_empty())
            .count();
        assert!(dressed >= 2, "expected insert chains on generated tracks, got {dressed}");
        let drums = project.tracks.iter().find(|t| {
            t.instrument
                .and_then(|id| project.instrument(id))
                .is_some_and(|i| matches!(i.kind, nsr_core::InstrumentKind::DrumKit))
        });
        if let Some(drums) = drums {
            assert!(
                drums.device_rack.iter().any(|s| s.plugin.name == "NSR Compressor"),
                "drum rack should include a compressor"
            );
        }
    }
}
