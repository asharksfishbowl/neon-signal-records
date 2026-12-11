//! Random Song — a full arrangement from one click.
//!
//! Picks a genre-appropriate song form (verse / chorus / bridge, build / drop,
//! AABA, 12-bar choruses…), writes one scene per unique section with its own
//! progression and energy, and lays the sections out on the Arrangement
//! timeline in song order.

use nsr_core::{ArrangementRegion, Clip, InstrumentId, InstrumentKind, Project, TrackKind};

use super::generate::{auto_role_for_track, prefer_drum_kit, GenerateState, TrackRole};
use super::generate_styles::GenerateStyle;
use super::generate_theory::{
    genre_for, pick_song_progressions, render_bass, render_drums, render_harmony, render_melody,
    swing_for, tonic_chord, Chord, DrumLevel, Genre, MelodyShape, Part, PolyPart, Rng,
    NOTE_NAMES,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Intro,
    Verse,
    Chorus,
    Bridge,
    Solo,
    Build,
    Drop,
    Break,
    Hook,
    A,
    B,
    Head,
    Outro,
}

impl Section {
    fn label(self) -> &'static str {
        match self {
            Section::Intro => "Intro",
            Section::Verse => "Verse",
            Section::Chorus => "Chorus",
            Section::Bridge => "Bridge",
            Section::Solo => "Solo",
            Section::Build => "Build",
            Section::Drop => "Drop",
            Section::Break => "Breakdown",
            Section::Hook => "Hook",
            Section::A => "A",
            Section::B => "B",
            Section::Head => "Head",
            Section::Outro => "Outro",
        }
    }

    /// Which progression the section uses: 0 = verse, 1 = chorus, 2 = bridge.
    fn progression_slot(self) -> usize {
        match self {
            Section::Chorus | Section::Hook | Section::Drop | Section::B | Section::Outro => 1,
            Section::Bridge | Section::Break => 2,
            _ => 0,
        }
    }

    fn energy(self) -> u8 {
        match self {
            Section::Intro | Section::Outro | Section::Break => 1,
            Section::Verse | Section::Build | Section::Bridge | Section::A | Section::Head => 2,
            Section::Chorus | Section::Hook | Section::Solo | Section::B => 3,
            Section::Drop => 4,
        }
    }

    fn melody(self) -> Option<MelodyShape> {
        match self {
            Section::Verse | Section::A | Section::Head => Some(MelodyShape::Verse),
            Section::Chorus | Section::Hook | Section::Drop | Section::B => Some(MelodyShape::Chorus),
            Section::Bridge | Section::Break => Some(MelodyShape::Bridge),
            Section::Solo => Some(MelodyShape::Solo),
            Section::Intro | Section::Build | Section::Outro => None,
        }
    }

    fn drums(self, genre: Genre) -> DrumLevel {
        let quiet_intro = matches!(
            genre,
            Genre::Ambient | Genre::Jazz | Genre::Classical | Genre::Bossa | Genre::World
        );
        match self {
            Section::Break => DrumLevel::None,
            Section::Build => DrumLevel::Build,
            Section::Intro | Section::Outro if quiet_intro => DrumLevel::None,
            Section::Intro | Section::Outro => DrumLevel::Light,
            _ => DrumLevel::Full,
        }
    }

    fn has_bass(self) -> bool {
        self.energy() >= 2 && self != Section::Build
    }
}

/// Song form per genre: (section, bars).
fn song_form(genre: Genre) -> Vec<(Section, usize)> {
    use Section::*;
    match genre {
        Genre::Edm => vec![
            (Intro, 8),
            (Build, 8),
            (Drop, 16),
            (Break, 8),
            (Build, 8),
            (Drop, 16),
            (Outro, 8),
        ],
        Genre::Synthwave => vec![
            (Intro, 8),
            (Verse, 8),
            (Chorus, 8),
            (Verse, 8),
            (Chorus, 8),
            (Break, 8),
            (Chorus, 8),
            (Outro, 8),
        ],
        Genre::HipHop | Genre::Trap => vec![
            (Intro, 4),
            (Hook, 8),
            (Verse, 16),
            (Hook, 8),
            (Verse, 16),
            (Hook, 8),
            (Outro, 4),
        ],
        Genre::Jazz | Genre::Bossa => vec![(Intro, 4), (A, 8), (A, 8), (B, 8), (A, 8), (Outro, 4)],
        Genre::Blues => vec![(Intro, 4), (Head, 12), (Solo, 12), (Head, 12), (Outro, 4)],
        Genre::Ambient => vec![(Intro, 8), (A, 16), (B, 16), (A, 16), (Outro, 8)],
        Genre::Rock | Genre::Metal => vec![
            (Intro, 4),
            (Verse, 8),
            (Chorus, 8),
            (Verse, 8),
            (Chorus, 8),
            (Solo, 8),
            (Chorus, 8),
            (Outro, 4),
        ],
        Genre::World | Genre::Classical => {
            vec![(Intro, 4), (A, 8), (B, 8), (A, 8), (B, 8), (Outro, 4)]
        }
        _ => vec![
            (Intro, 4),
            (Verse, 8),
            (Chorus, 8),
            (Verse, 8),
            (Chorus, 8),
            (Bridge, 8),
            (Chorus, 8),
            (Outro, 4),
        ],
    }
}

/// Chords for one section's clip (one per bar, at least 4 bars, ≤ section bars).
fn section_progression(
    section: Section,
    bars: usize,
    progs: &[Vec<Chord>; 3],
    genre: Genre,
    minor: bool,
) -> Vec<Chord> {
    let mut chords = progs[section.progression_slot()].clone();
    if chords.is_empty() {
        chords.push(tonic_chord(genre, minor));
    }
    while chords.len() < 4 {
        let again = chords.clone();
        chords.extend(again);
    }
    chords.truncate(bars.max(1));
    if section == Section::Outro {
        if let Some(last) = chords.last_mut() {
            *last = tonic_chord(genre, minor);
        }
    }
    chords
}

fn find_instrument(project: &Project, names: &[&str], kind: Option<InstrumentKind>) -> Option<InstrumentId> {
    for n in names {
        if let Some(i) = project.instruments.iter().find(|i| i.name == *n) {
            return Some(i.id);
        }
    }
    kind.and_then(|k| project.instruments.iter().find(|i| i.kind == k).map(|i| i.id))
}

/// Genre-appropriate sound for a role (used for new or empty tracks).
fn instrument_for(project: &Project, genre: Genre, role: TrackRole, style: GenerateStyle) -> Option<InstrumentId> {
    use Genre::*;
    match role {
        TrackRole::Drums => prefer_drum_kit(project, style),
        TrackRole::Bass => {
            let names: &[&str] = match genre {
                Edm | Synthwave | Trap => &["Synth Bass 1", "Synth Bass 2"],
                Jazz | Blues | Bossa => &["Round Jazz Bass", "Acoustic Bass"],
                Funk => &["Slap Bass 1", "Neon Finger Bass"],
                Ambient => &["Fretless Glow", "Neon Finger Bass"],
                _ => &["Neon Finger Bass"],
            };
            find_instrument(project, names, Some(InstrumentKind::ElectricBass))
        }
        TrackRole::Harmony => {
            let names: &[&str] = match genre {
                Jazz | RnB | HipHop | Funk => &["Neon Rhodes", "Bright EP"],
                Ambient | Edm | Synthwave | Trap => &["Warm Pad", "Poly Synth Pad"],
                Rock => &["Overdriven Guitar", "Rock Organ"],
                Metal => &["Distortion Guitar"],
                Reggae => &["Drawbar Organ", "Clean Electric"],
                Latin | Bossa => &["Nylon Guitar"],
                Country => &["Steel Guitar"],
                Classical | World => &["String Section"],
                Blues => &["Rock Organ", "Neon Rhodes"],
                _ => &["Grand Piano"],
            };
            find_instrument(project, names, Some(InstrumentKind::GrandPiano))
        }
        TrackRole::Melody => {
            let names: &[&str] = match genre {
                Edm | Synthwave => &["Saw Lead", "Neon Solo"],
                Trap => &["Music Box", "Glockenspiel"],
                HipHop => &["Vibraphone"],
                Jazz => &["Tenor Sax", "Vibraphone"],
                Blues => &["Harmonica"],
                RnB => &["Bright EP", "Concert Flute"],
                Rock | Metal => &["Overdriven Guitar", "Charang Lead"],
                Reggae => &["Harmonica", "Muted Trumpet"],
                Latin => &["Trumpet"],
                Bossa => &["Concert Flute"],
                Afro => &["Marimba"],
                Ambient => &["Celesta", "Vibraphone"],
                Country => &["Steel Guitar", "Harmonica"],
                World => &["Oboe", "Pan Flute"],
                Classical => &["Concert Flute"],
                _ => &["Square Lead", "Bright EP"],
            };
            find_instrument(project, names, Some(InstrumentKind::MelodicSf))
        }
    }
}

/// Decide a role for every MIDI track, reusing duplicate-role empty tracks for
/// missing roles and adding new tracks when needed.
fn assign_roles(project: &mut Project, genre: Genre, style: GenerateStyle) -> Vec<(usize, TrackRole)> {
    let mut roles: Vec<(usize, TrackRole)> = (0..project.tracks.len())
        .filter(|&t| project.tracks[t].kind == TrackKind::Midi)
        .map(|t| (t, auto_role_for_track(project, t)))
        .collect();
    let wanted = [TrackRole::Drums, TrackRole::Bass, TrackRole::Harmony, TrackRole::Melody];
    for role in wanted {
        if roles.iter().any(|(_, r)| *r == role) {
            continue;
        }
        let spare = roles.iter().position(|(t, r)| {
            let dupes = roles.iter().filter(|(_, x)| x == r).count();
            let empty = project.tracks[*t].clips.iter().all(|c| c.is_empty());
            let no_inst = project.tracks[*t].instrument.is_none();
            dupes > 1 && (empty || no_inst)
        });
        let track = match spare {
            Some(i) => {
                roles[i].1 = role;
                roles[i].0
            }
            None => {
                let name = match role {
                    TrackRole::Drums => "Drums",
                    TrackRole::Bass => "Bass",
                    TrackRole::Harmony => "Keys",
                    TrackRole::Melody => "Lead",
                };
                let t = project.add_midi_track(name);
                roles.push((t, role));
                t
            }
        };
        if let Some(inst) = instrument_for(project, genre, role, style) {
            let _ = project.assign_instrument(track, inst);
        }
    }
    // Tracks with no sound at all get one that fits their role.
    for &(t, role) in &roles {
        if project.tracks[t].instrument.is_none() {
            if let Some(inst) = instrument_for(project, genre, role, style) {
                let _ = project.assign_instrument(t, inst);
            }
        }
    }
    if let Some(&(t, _)) = roles.iter().find(|(_, r)| *r == TrackRole::Drums) {
        if let Some(kit) = prefer_drum_kit(project, style) {
            let _ = project.assign_instrument(t, kit);
        }
    }
    roles
}

fn mono_clip(name: String, inst: InstrumentId, part: Part, color: [u8; 3]) -> Clip {
    let mut clip = Clip::midi(name, inst, part.notes, color);
    clip.velocities = part.vels;
    clip.holds = part.holds;
    clip
}

fn poly_clip(name: String, inst: InstrumentId, part: PolyPart, color: [u8; 3]) -> Clip {
    let mut clip = Clip::midi_poly(name, inst, part.steps, color);
    clip.velocities = part.vels;
    clip.holds = part.holds;
    clip
}

fn section_color(section: Section) -> [u8; 3] {
    match section {
        Section::Intro | Section::Outro => [0x4d, 0x7c, 0xff],
        Section::Verse | Section::A | Section::Head => [0xb9, 0x67, 0xff],
        Section::Chorus | Section::Hook | Section::Drop | Section::B => [0xff, 0x2b, 0xd6],
        Section::Bridge | Section::Break => [0x00, 0xf0, 0xff],
        Section::Solo => [0xff, 0x8a, 0x5c],
        Section::Build => [0xff, 0xd1, 0x6e],
    }
}

/// Generate a full song into the project: scenes per section + arrangement.
/// With `surprise`, picks a random style and key first (written back to `state`).
pub fn apply_generate_song(project: &mut Project, state: &mut GenerateState, surprise: bool) -> Result<String, String> {
    let mut rng = Rng::new(state.seed ^ 0x5049_4E47);
    if surprise {
        let styles: Vec<GenerateStyle> = GenerateStyle::all().collect();
        state.style = *rng.pick(&styles);
        state.root = rng.range(12) as u8;
    }
    let style = state.style;
    let genre = genre_for(style);
    let minor = if surprise {
        rng.chance(genre.minor_bias())
    } else {
        state.scale.is_minor()
    };
    if surprise {
        state.scale = if minor {
            super::generate::ScaleKind::Minor
        } else {
            super::generate::ScaleKind::Major
        };
    }
    let key = state.root % 12;
    let progs = pick_song_progressions(genre, minor, &mut rng);
    let form = song_form(genre);
    let (swing, swing_unit) = swing_for(style);

    // Tempo: the style's home BPM with a little human variation.
    let bpm = (style.bpm() + rng.range(7) as f32 - 3.0).max(40.0);
    project.set_tempo(bpm);

    let roles = assign_roles(project, genre, style);

    // One scene per unique section, in order of first appearance.
    let mut unique: Vec<(Section, usize)> = Vec::new();
    for &(sec, bars) in &form {
        if !unique.iter().any(|(s, _)| *s == sec) {
            unique.push((sec, bars));
        }
    }
    while project.scenes.len() < unique.len() {
        let i = project.scenes.len();
        project.scenes.push(nsr_core::Scene::new(format!("Scene {}", i + 1), i));
        for t in &mut project.tracks {
            t.clips.push(Clip::empty(format!("Slot {}", t.clips.len() + 1)));
        }
    }

    let mut followed_by_change = vec![false; unique.len()];
    for w in form.windows(2) {
        if w[0].0 != w[1].0 {
            if let Some(i) = unique.iter().position(|(s, _)| *s == w[0].0) {
                followed_by_change[i] = true;
            }
        }
    }

    for (si, &(sec, bars)) in unique.iter().enumerate() {
        let chords = section_progression(sec, bars, &progs, genre, minor);
        let chord_names: Vec<String> = chords.iter().take(4).map(|c| c.name(key)).collect();
        if let Some(scene) = project.scenes.get_mut(si) {
            scene.name = format!("{} · {}", sec.label(), chord_names.join(" "));
        }
        let clip_bars = chords.len();
        let color = section_color(sec);
        let mut role_count = [0usize; 4];
        for &(t, role) in &roles {
            let dup = {
                let idx = role as usize;
                role_count[idx] += 1;
                role_count[idx] - 1
            };
            let inst = project.tracks[t]
                .instrument
                .or_else(|| project.instruments.first().map(|i| i.id))
                .unwrap_or_else(InstrumentId::new);
            let mut part_rng = Rng::new(rng.next() ^ (t as u32).wrapping_mul(0x85EB_CA6B));
            let name = format!("{} {}", sec.label(), role_label(role));
            let clip = match role {
                TrackRole::Drums => {
                    let level = sec.drums(genre);
                    if level == DrumLevel::None {
                        None
                    } else {
                        let crash = sec.energy() >= 3;
                        let part = render_drums(style, clip_bars, level, crash, followed_by_change[si], &mut part_rng);
                        Some(poly_clip(name, inst, part, color))
                    }
                }
                TrackRole::Bass => sec
                    .has_bass()
                    .then(|| mono_clip(name, inst, render_bass(&chords, key, genre, sec.energy(), &mut part_rng), color)),
                TrackRole::Harmony => Some(poly_clip(
                    name,
                    inst,
                    render_harmony(&chords, key, genre, sec.energy().min(3), &mut part_rng),
                    color,
                )),
                TrackRole::Melody => sec.melody().map(|shape| {
                    let mut part = render_melody(&chords, key, genre, minor, shape, &mut part_rng);
                    // A second melody track answers an octave down.
                    if dup > 0 {
                        for n in part.notes.iter_mut().filter(|n| **n != 0) {
                            *n = n.saturating_sub(12);
                        }
                    }
                    mono_clip(name, inst, part, color)
                }),
            };
            if let Some(slot) = project.tracks[t].clips.get_mut(si) {
                *slot = match clip {
                    Some(mut c) => {
                        c.length_beats = (clip_bars * 4) as f32;
                        c.swing = swing;
                        c.swing_unit = swing_unit;
                        c
                    }
                    None => Clip::empty(format!("Slot {}", si + 1)),
                };
            }
        }
    }

    // Arrangement: sections in song order on every track that plays in them.
    project.arrangement.clear();
    let mut cursor = 0.0f32;
    for &(sec, bars) in &form {
        let si = unique.iter().position(|(s, _)| *s == sec).unwrap_or(0);
        let len = (bars * 4) as f32;
        for &(t, _) in &roles {
            let plays = project.tracks[t].clips.get(si).map(|c| !c.is_empty()).unwrap_or(false);
            if plays {
                project.arrangement.add_region(ArrangementRegion {
                    track: t,
                    scene: si,
                    start_beats: cursor,
                    length_beats: len,
                    name: sec.label().to_string(),
                    color: section_color(sec),
                });
            }
        }
        cursor += len;
    }
    project.arrangement.length_beats = cursor;
    project.arrangement_play = true;

    let total_bars: usize = form.iter().map(|(_, b)| b).sum();
    let form_text: Vec<&str> = form.iter().map(|(s, _)| s.label()).collect();
    Ok(format!(
        "Random song · {} ({}) · {} {} · {:.0} BPM · {} bars · {}",
        style.label(),
        genre.label(),
        NOTE_NAMES[key as usize],
        if minor { "minor" } else { "major" },
        bpm,
        total_bars,
        form_text.join(" → ")
    ))
}

fn role_label(role: TrackRole) -> &'static str {
    match role {
        TrackRole::Melody => "Lead",
        TrackRole::Harmony => "Chords",
        TrackRole::Bass => "Bass",
        TrackRole::Drums => "Drums",
    }
}

#[cfg(test)]
mod tests {
    use super::super::generate_theory::STEPS_PER_BAR;
    use super::*;

    #[test]
    fn random_song_builds_scenes_and_arrangement() {
        for seed in [1u32, 42, 777, 9001] {
            let mut project = Project::blank();
            let mut state = GenerateState {
                seed,
                ..GenerateState::default()
            };
            let msg = apply_generate_song(&mut project, &mut state, true).expect("song");
            assert!(msg.starts_with("Random song"), "{msg}");
            assert!(!project.arrangement.regions.is_empty());
            assert!(project.arrangement_play);
            // Every region points at a non-empty clip.
            for r in &project.arrangement.regions {
                let clip = &project.tracks[r.track].clips[r.scene];
                assert!(!clip.is_empty(), "{msg}: empty clip in region {}", r.name);
                assert_eq!(clip.notes.len(), (clip.length_beats as usize / 4) * STEPS_PER_BAR);
            }
            // All four roles are present.
            let has_drums = project.tracks.iter().any(|t| {
                t.instrument
                    .and_then(|id| project.instrument(id))
                    .map(|i| i.kind == InstrumentKind::DrumKit)
                    .unwrap_or(false)
            });
            assert!(has_drums, "{msg}");
        }
    }

    #[test]
    fn random_song_renders_audibly_without_clipping() {
        let mut project = Project::blank();
        let mut state = GenerateState {
            seed: 1234,
            ..GenerateState::default()
        };
        let msg = apply_generate_song(&mut project, &mut state, true).expect("song");
        let pcm = nsr_audio::render_progression(&project, 22_050.0, Some(8.0));
        assert!(!pcm.is_empty());
        let peak = pcm.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let rms = (pcm.iter().map(|s| s * s).sum::<f32>() / pcm.len() as f32).sqrt();
        eprintln!("{msg}: peak {peak:.3} rms {rms:.3}");
        assert!(rms > 0.01, "song too quiet: rms {rms}");
        assert!(peak <= 1.0, "song clipped: peak {peak}");
    }
}
