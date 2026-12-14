//! Random Song — a full arrangement from one click.
//!
//! Picks a genre-appropriate song form (verse / chorus / bridge, build / drop,
//! AABA, 12-bar choruses…), writes one scene per unique section with its own
//! progression and energy, and lays the sections out on the Arrangement
//! timeline in song order.

use nsr_core::{ArrangementRegion, Clip, InstrumentId, InstrumentKind, Project, TrackKind};

use super::generate::{prefer_drum_kit, GenerateState, TrackRole};
use super::generate_styles::GenerateStyle;
use super::generate_theory::{
    apply_dynamics, cadence_name, dynamics_label, genre_for, pick_song_progressions, render_bass,
    render_drums, render_harmony, render_melody, render_texture, render_timpani, swing_for,
    textures_for, tonic_chord, Chord, DrumLevel, Dynamic, Genre, MelodyShape, Part, PolyPart, Rng,
    Texture, NOTE_NAMES,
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
    Exposition,
    SecondTheme,
    Development,
    Recap,
    Episode,
    Climax,
    Coda,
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
            Section::Exposition => "Exposition",
            Section::SecondTheme => "Second Theme",
            Section::Development => "Development",
            Section::Recap => "Recapitulation",
            Section::Episode => "Episode",
            Section::Climax => "Climax",
            Section::Coda => "Coda",
        }
    }

    /// Which progression the section uses: 0 = verse, 1 = chorus, 2 = bridge.
    fn progression_slot(self) -> usize {
        match self {
            Section::Chorus
            | Section::Hook
            | Section::Drop
            | Section::B
            | Section::Outro
            | Section::SecondTheme
            | Section::Climax
            | Section::Coda => 1,
            Section::Bridge | Section::Break | Section::Development | Section::Episode => 2,
            _ => 0,
        }
    }

    fn energy(self) -> u8 {
        match self {
            Section::Intro | Section::Outro | Section::Break => 1,
            Section::Verse | Section::Build | Section::Bridge | Section::A | Section::Head => 2,
            Section::Exposition | Section::Development | Section::Episode | Section::Coda => 2,
            Section::Chorus | Section::Hook | Section::Solo | Section::B => 3,
            Section::SecondTheme | Section::Recap => 3,
            Section::Drop | Section::Climax => 4,
        }
    }

    /// Sections that restate earlier material reuse its seed (the recapitulation
    /// brings back the exposition theme).
    fn material(self) -> Section {
        match self {
            Section::Recap => Section::Exposition,
            s => s,
        }
    }

    fn melody(self) -> Option<MelodyShape> {
        match self {
            Section::Verse | Section::A | Section::Head | Section::Exposition | Section::Recap => {
                Some(MelodyShape::Verse)
            }
            Section::Chorus
            | Section::Hook
            | Section::Drop
            | Section::B
            | Section::SecondTheme
            | Section::Climax => Some(MelodyShape::Chorus),
            Section::Bridge | Section::Break | Section::Development | Section::Episode => {
                Some(MelodyShape::Bridge)
            }
            Section::Solo => Some(MelodyShape::Solo),
            Section::Intro | Section::Build | Section::Outro | Section::Coda => None,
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
            Section::Intro | Section::Outro | Section::Coda if quiet_intro => DrumLevel::None,
            Section::Intro | Section::Outro | Section::Coda => DrumLevel::Light,
            _ => DrumLevel::Full,
        }
    }

    fn has_bass(self) -> bool {
        self.energy() >= 2 && self != Section::Build
    }
}

/// Song form per genre: (section, bars) plus a teaching name for the form.
fn song_form(genre: Genre, style: GenerateStyle, rng: &mut Rng) -> (Vec<(Section, usize)>, Option<&'static str>) {
    use Section::*;
    let label = style.label();
    let rondo = if label.contains("Rondo") || label.contains("Scherzo") {
        true
    } else if label.contains("Sonata") {
        false
    } else {
        rng.chance(0.5)
    };
    let concert = match genre {
        Genre::Classical if rondo => Some((
            vec![(A, 8), (B, 8), (A, 8), (Episode, 8), (A, 8), (Coda, 4)],
            "Rondo form (A B A C A)",
        )),
        Genre::Classical => Some((
            vec![
                (Exposition, 8),
                (SecondTheme, 8),
                (Development, 8),
                (Recap, 8),
                (SecondTheme, 8),
                (Coda, 4),
            ],
            "Sonata form (exposition, development, recapitulation)",
        )),
        Genre::Baroque => Some((vec![(A, 8), (A, 8), (B, 8), (B, 8), (Coda, 4)], "Binary form (A A B B)")),
        Genre::Romantic | Genre::Impressionist => Some((
            vec![(Intro, 4), (A, 8), (B, 8), (A, 8), (Coda, 4)],
            "Ternary form (A B A)",
        )),
        Genre::Minimalist => Some((
            vec![(Intro, 8), (A, 8), (B, 8), (A, 8), (B, 8), (Outro, 8)],
            "Process music (slow gradual change)",
        )),
        Genre::Cinematic => Some((
            vec![(Intro, 4), (A, 8), (Build, 8), (Climax, 8), (Break, 8), (Climax, 8), (Coda, 8)],
            "Film cue (theme, build, climax)",
        )),
        _ => None,
    };
    if let Some((form, name)) = concert {
        return (form, Some(name));
    }
    let form = match genre {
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
    };
    (form, None)
}

/// Dynamic marking at the start and end of a section (equal = no hairpin).
fn section_dynamics(sec: Section, genre: Genre) -> (Dynamic, Dynamic) {
    use Dynamic::*;
    if !genre.is_orchestral() {
        return match sec {
            Section::Build => (Mp, F),
            Section::Outro => (Mf, P),
            _ => (Mf, Mf),
        };
    }
    if genre == Genre::Baroque {
        // Terraced dynamics: sudden loud/soft blocks, no hairpins.
        return match sec {
            Section::B => (P, P),
            Section::Coda | Section::A => (F, F),
            _ => (Mf, Mf),
        };
    }
    if genre == Genre::Minimalist {
        return match sec {
            Section::Intro => (Pp, P),
            Section::A => (P, Mp),
            Section::B => (Mp, Mf),
            _ => (Mf, Pp),
        };
    }
    match sec {
        Section::Intro => (P, Mp),
        Section::A | Section::Exposition => (Mf, Mf),
        Section::B if genre == Genre::Romantic => (Mp, F),
        Section::B | Section::SecondTheme => (F, F),
        Section::Development | Section::Episode => (Mp, F),
        Section::Recap => (F, F),
        Section::Build => (P, F),
        Section::Climax => (Ff, Ff),
        Section::Break => (P, P),
        Section::Coda => (F, Pp),
        Section::Outro => (Mf, Pp),
        _ => (Mf, Mf),
    }
}

/// Accompaniment texture for a concert-music section.
fn section_texture(sec: Section, genre: Genre, main: Texture, alt: Texture) -> Texture {
    if genre == Genre::Cinematic {
        return match sec {
            Section::Intro | Section::Break | Section::Coda => Texture::Sustain,
            Section::Build => Texture::Tremolo,
            _ => main,
        };
    }
    let contrast = matches!(sec, Section::Development | Section::Episode | Section::Break)
        || (sec == Section::B && genre != Genre::Baroque);
    if contrast {
        alt
    } else {
        main
    }
}

/// Whether the timpani plays in a concert section.
fn timpani_plays(sec: Section, genre: Genre, crescendo: bool) -> bool {
    let e = sec.energy();
    match genre {
        Genre::Minimalist | Genre::Impressionist => false,
        Genre::Baroque => e >= 3 || sec == Section::Coda,
        Genre::Classical | Genre::Romantic => e >= 3 || crescendo,
        Genre::Cinematic => e >= 2 || crescendo,
        _ => false,
    }
}

/// Stretch / shrink section lengths so songs aren't locked to the same bar grid.
fn vary_form_bars(form: Vec<(Section, usize)>, rng: &mut Rng) -> Vec<(Section, usize)> {
    form
        .into_iter()
        .map(|(sec, bars)| {
            let bars = bars.max(2);
            let next = if matches!(sec, Section::Intro | Section::Outro | Section::Coda | Section::Break) {
                *rng.pick(&[bars / 2, bars, bars, bars * 2])
            } else {
                *rng.pick(&[bars, bars, bars * 2, (bars * 3) / 2, bars / 2])
            };
            (sec, next.clamp(2, 32))
        })
        .collect()
}

/// Chords for one section's clip (one chord per bar, up to section length).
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
    let want = bars.max(1);
    // Don't force a 4-chord pad when the section is only 2 bars.
    let min_loop = want.min(4).max(1);
    while chords.len() < min_loop {
        let again = chords.clone();
        chords.extend(again);
    }
    while chords.len() < want {
        let again = chords.clone();
        chords.extend(again);
    }
    chords.truncate(want);
    if matches!(section, Section::Outro | Section::Coda) {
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

fn merge_name_pools<'a>(primary: &[&'a str], fallback: &[&'a str]) -> Vec<&'a str> {
    let mut out = Vec::with_capacity(primary.len() + fallback.len());
    for n in primary.iter().chain(fallback.iter()) {
        if !out.iter().any(|x| x == n) {
            out.push(*n);
        }
    }
    out
}

/// Shuffle a style-matched name pool and prefer instruments not already used.
fn pick_named(
    project: &Project,
    names: &[&str],
    rng: &mut Rng,
    kind: Option<InstrumentKind>,
    avoid: &[InstrumentId],
) -> Option<InstrumentId> {
    if names.is_empty() {
        return find_instrument(project, &[], kind)
            .filter(|id| !avoid.contains(id))
            .or_else(|| find_instrument(project, &[], kind));
    }
    let mut order: Vec<usize> = (0..names.len()).collect();
    for i in (1..order.len()).rev() {
        let j = rng.range(i + 1);
        order.swap(i, j);
    }
    for pass_avoid in [true, false] {
        for &i in &order {
            if let Some(id) = find_instrument(project, &[names[i]], None) {
                if !pass_avoid || !avoid.contains(&id) {
                    return Some(id);
                }
            }
        }
    }
    find_instrument(project, &[], kind)
}

/// Style-label hints so a Future Bass song doesn't get the same jazz kit as Boom-Bap.
fn style_role_names(style: GenerateStyle, role: TrackRole) -> &'static [&'static str] {
    let l = style.label();
    let has = |s: &str| l.contains(s);
    match role {
        TrackRole::Bass => {
            if has("Future Bass") || has("Bass House") || has("UK Garage") || has("Dubstep") {
                &["Synth Bass 1", "Synth Bass 2", "Bass + Lead", "Neon Finger Bass"]
            } else if has("Boom-Bap") || has("Lo-Fi") || has("Neo-Soul") || has("Jazz") {
                &["Round Jazz Bass", "Acoustic Bass", "Fretless Bass", "Neon Finger Bass"]
            } else if has("G-Funk") || has("Funk") || has("Phonk") {
                &["Slap Bass 1", "Slap Bass 2", "Synth Bass 1", "Neon Finger Bass"]
            } else if has("Reggae") || has("Dancehall") || has("Dub") {
                &["Finger Bass", "Neon Finger Bass", "Fretless Bass", "Synth Bass 2"]
            } else if has("Metal") || has("Punk") || has("Rock") {
                &["Pick Bass", "Neon Finger Bass", "Slap Bass 1"]
            } else if has("Country") || has("Folk") || has("Bluegrass") {
                &["Acoustic Bass", "Finger Bass", "Neon Finger Bass"]
            } else if has("Techno") || has("House") || has("Trance") || has("Synthwave") {
                &["Synth Bass 1", "Synth Bass 2", "Bass + Lead", "Neon Finger Bass"]
            } else if has("Drum & Bass") || has("Jungle") || has("Neurofunk") || has("DnB") {
                &["Synth Bass 2", "Bass + Lead", "Synth Bass 1", "Neon Finger Bass"]
            } else {
                &[]
            }
        }
        TrackRole::Harmony => {
            if has("Future Bass") || has("Trance") || has("Progressive") {
                &["Poly Synth Pad", "Warm Pad", "Sweep Pad", "New Age Pad", "Choir Pad"]
            } else if has("Lo-Fi") || has("Chill") || has("Downtempo") || has("Vaporwave") {
                &["Neon Rhodes", "Electric Piano 1", "Warm Pad", "New Age Pad", "Vibraphone"]
            } else if has("Boom-Bap") || has("Neo-Soul") || has("Quiet Storm") || has("Slow Jam") {
                &["Neon Rhodes", "Electric Piano 1", "Electric Piano 2", "Bright EP", "Warm Pad"]
            } else if has("G-Funk") || has("Funk") {
                &["Clavinet", "Neon Rhodes", "Drawbar Organ", "Electric Piano 1"]
            } else if has("Shoegaze") || has("Dream Pop") || has("Post-Rock") {
                &["Warm Pad", "Clean Electric Guitar", "String Ensemble 1", "New Age Pad", "Halo Pad"]
            } else if has("House") || has("Disco") || has("City Pop") || has("K-Pop") {
                &["Electric Piano 1", "Neon Rhodes", "Poly Synth Pad", "Bright EP", "Warm Pad"]
            } else if has("Techno") || has("Industrial") {
                &["Poly Synth Pad", "Atmosphere", "Sweep Pad", "Warm Pad"]
            } else if has("Reggae") || has("Ska") || has("Dancehall") {
                &["Drawbar Organ", "Clean Electric Guitar", "Rock Organ", "Neon Rhodes"]
            } else if has("Salsa") || has("Mambo") || has("Latin") || has("Samba") || has("Bossa") {
                &["Acoustic Grand Piano", "Nylon Guitar", "Marimba", "Steel Guitar"]
            } else if has("Country") || has("Folk") || has("Americana") {
                &["Steel Guitar", "Folk Acoustic", "Acoustic Grand Piano", "Harmonica"]
            } else if has("Metal") {
                &["Distortion Guitar", "Overdriven Guitar", "Metal Guitar", "Crunch Guitar"]
            } else if has("Indie") || has("Punk") || has("Rock") {
                &["Clean Electric Guitar", "Overdriven Guitar", "Rock Organ", "Electric Piano 1"]
            } else if has("Nocturne") || has("Piano") || has("Ballad") || has("Singer-Songwriter") {
                &["Grand Piano", "Acoustic Grand Piano", "Bright Acoustic Piano", "Warm Pad"]
            } else if has("Orchestral") || has("Film") || has("Trailer") || has("Cinematic") {
                &["Cinema Strings", "String Section", "Choir Aahs", "Harp", "French Horn"]
            } else if has("Afro") {
                &["Marimba", "Kalimba", "Steel Drums", "Nylon Guitar", "Electric Piano 1"]
            } else {
                &[]
            }
        }
        TrackRole::Melody => {
            if has("Future Bass") || has("Trance") || has("Synthwave") || has("House") {
                &["Saw Lead", "Neon Solo", "Square Lead", "Charang Lead", "Wire Lead", "Calliope Lead"]
            } else if has("Trap") || has("Drill") || has("Phonk") {
                &["Music Box", "Glockenspiel", "Celesta", "Vibraphone", "Crystal", "Saw Lead"]
            } else if has("Boom-Bap") || has("Lo-Fi") || has("Hip-Hop") {
                &["Vibraphone", "Marimba", "Electric Piano 2", "Muted Trumpet", "Flute", "Neon Rhodes"]
            } else if has("G-Funk") || has("Funk") {
                &["Saw Lead", "Clavinet", "Alto Sax", "Muted Trumpet", "Neon Solo"]
            } else if has("Neo-Soul") || has("RnB") || has("R&B") || has("Quiet Storm") {
                &["Bright EP", "Electric Piano 2", "Alto Sax", "Concert Flute", "Voice Oohs"]
            } else if has("Jazz") || has("Bebop") || has("Swing") {
                &["Tenor Sax", "Jazz Tenor Sax", "Alto Sax", "Trumpet", "Vibraphone", "Clarinet"]
            } else if has("Blues") {
                &["Harmonica", "Tenor Sax", "Muted Trumpet", "Overdriven Guitar"]
            } else if has("Metal") || has("Punk") {
                &["Distortion Guitar", "Overdriven Guitar", "Metal Guitar", "Crunch Guitar"]
            } else if has("Rock") || has("Indie") {
                &["Overdriven Guitar", "Clean Electric Guitar", "Charang Lead", "Crunch Guitar"]
            } else if has("Reggae") || has("Dancehall") || has("Ska") {
                &["Harmonica", "Muted Trumpet", "Steel Guitar", "Alto Sax"]
            } else if has("Salsa") || has("Mambo") || has("Merengue") || has("Latin") {
                &["Trumpet", "Solo Trumpet", "Trombone", "Flute", "Nylon Guitar"]
            } else if has("Bossa") || has("Samba") {
                &["Concert Flute", "Nylon Guitar", "Classical Guitar", "Tenor Sax"]
            } else if has("Country") || has("Folk") || has("Bluegrass") {
                &["Steel Guitar", "Folk Acoustic", "Harmonica", "Fiddle", "Banjo"]
            } else if has("Ambient") || has("Shoegaze") || has("Dream") || has("Chill") {
                &["Celesta", "Vibraphone", "Pan Flute", "Warm Pad", "Harp", "New Age Pad"]
            } else if has("Afro") {
                &["Marimba", "Kalimba", "Steel Drums", "Pan Flute", "Trumpet"]
            } else if has("K-Pop") || has("Pop") || has("City Pop") {
                &["Bright EP", "Square Lead", "Clean Electric Guitar", "Concert Flute", "Saw Lead"]
            } else if has("Orchestral") || has("Film") || has("Trailer") || has("Cinematic") {
                &["French Horn", "Solo Violin", "Brass Section", "Concert Flute", "Oboe"]
            } else if has("Nocturne") || has("Piano") {
                &["Grand Piano", "Acoustic Grand Piano", "Bright Acoustic Piano"]
            } else {
                &[]
            }
        }
        TrackRole::Drums => &[],
    }
}

/// Empty armed track so the player can jam over a generated band/song.
pub fn ensure_play_along_track(project: &mut Project) -> usize {
    const NAME: &str = "Play Along";
    let existing = project
        .tracks
        .iter()
        .enumerate()
        .find(|(_, t)| t.kind == TrackKind::Midi && t.name == NAME)
        .map(|(i, _)| i);

    let idx = if let Some(i) = existing {
        i
    } else {
        project.add_midi_track(NAME)
    };

    // Match scene count with empty clips.
    while project.tracks[idx].clips.len() < project.scenes.len() {
        let n = project.tracks[idx].clips.len() + 1;
        project.tracks[idx]
            .clips
            .push(Clip::empty(format!("Play {n}")));
    }
    for (ci, clip) in project.tracks[idx].clips.iter_mut().enumerate() {
        *clip = Clip::empty(format!("Play {}", ci + 1));
    }

    if let Some(piano) = find_instrument(
        project,
        &["Grand Piano", "Acoustic Grand Piano", "Bright Acoustic Piano"],
        Some(InstrumentKind::GrandPiano),
    ) {
        let _ = project.assign_instrument(idx, piano);
    }

    for (i, track) in project.tracks.iter_mut().enumerate() {
        track.armed = i == idx;
    }
    if let Some(track) = project.tracks.get_mut(idx) {
        track.muted = false;
        track.solo = false;
        // Sit under the mix so live playing doesn't shove the master into the red.
        track.volume = 0.48;
        track.controls.pan = 0.0;
        track.name = NAME.into();
    }
    idx
}

/// Concert-music instrumentation per role; `dup` picks an alternate for extra
/// tracks of the same role (second melody, sustained string layer).
fn orchestral_names(genre: Genre, role: TrackRole, dup: usize) -> &'static [&'static str] {
    use Genre::*;
    match (role, dup > 0) {
        (TrackRole::Drums, _) => &["Timpani Orch", "Timpani"],
        (TrackRole::Bass, _) => match genre {
            Baroque | Romantic | Minimalist => &["Solo Cello", "Contrabass"],
            _ => &["Contrabass", "Solo Cello"],
        },
        (TrackRole::Harmony, false) => match genre {
            Baroque => &["Harpsichord", "Grand Piano"],
            Impressionist => &["Harp", "Grand Piano"],
            Minimalist => &["Grand Piano", "Marimba"],
            Cinematic => &["Cinema Strings", "String Section"],
            _ => &["Grand Piano"],
        },
        (TrackRole::Harmony, true) => match genre {
            Cinematic => &["Choir Aahs", "String Section"],
            Impressionist => &["Velvet Ensemble", "String Section"],
            _ => &["String Section"],
        },
        (TrackRole::Melody, false) => match genre {
            Baroque => &["Solo Violin", "Oboe"],
            Romantic => &["Solo Violin", "Clarinet"],
            Impressionist => &["Concert Flute", "Oboe"],
            Minimalist => &["Clarinet", "Concert Flute"],
            Cinematic => &["French Horn", "Brass Section"],
            _ => &["Concert Flute", "Solo Violin"],
        },
        (TrackRole::Melody, true) => match genre {
            Baroque => &["Oboe", "Concert Flute"],
            Cinematic => &["Solo Cello", "Brass Section"],
            Romantic => &["Solo Cello", "Clarinet"],
            _ => &["Oboe", "Clarinet"],
        },
    }
}

/// Genre + style-matched sound for a role — varies with seed and avoids duplicates.
fn instrument_for(
    project: &Project,
    genre: Genre,
    role: TrackRole,
    style: GenerateStyle,
    dup: usize,
    rng: &mut Rng,
    avoid: &[InstrumentId],
) -> Option<InstrumentId> {
    use Genre::*;
    if genre.is_orchestral() {
        let label = style.label();
        let style_hint = style_role_names(style, role);
        let base = match (role, dup) {
            (TrackRole::Harmony, _) if label.contains("Pizzicato") => {
                &["Pizzicato Strings", "Harp", "Orchestral Harp"][..]
            }
            (TrackRole::Melody, _) if label.contains("Nocturne") => {
                &["Grand Piano", "Acoustic Grand Piano", "Bright Acoustic Piano"][..]
            }
            _ => orchestral_names(genre, role, dup),
        };
        let names = merge_name_pools(style_hint, base);
        let kind = match role {
            TrackRole::Drums => None,
            TrackRole::Bass => Some(InstrumentKind::Strings),
            _ => Some(InstrumentKind::GrandPiano),
        };
        return pick_named(project, &names, rng, kind, avoid);
    }
    match role {
        TrackRole::Drums => prefer_drum_kit(project, style),
        TrackRole::Bass => {
            let genre_names: &[&str] = match genre {
                Edm | Synthwave | Trap => &[
                    "Synth Bass 1",
                    "Synth Bass 2",
                    "Bass + Lead",
                    "Neon Finger Bass",
                ],
                Jazz | Blues | Bossa => &[
                    "Round Jazz Bass",
                    "Acoustic Bass",
                    "Fretless Bass",
                    "Finger Bass",
                ],
                Funk => &["Slap Bass 1", "Slap Bass 2", "Neon Finger Bass", "Pick Bass"],
                Ambient => &["Fretless Glow", "Fretless Bass", "Neon Finger Bass", "Warm Pad"],
                Rock | Metal => &["Pick Bass", "Neon Finger Bass", "Slap Bass 1"],
                Country => &["Acoustic Bass", "Finger Bass", "Neon Finger Bass"],
                _ => &[
                    "Neon Finger Bass",
                    "Finger Bass",
                    "Round Jazz Bass",
                    "Acoustic Bass",
                    "Pick Bass",
                ],
            };
            let names = merge_name_pools(style_role_names(style, role), genre_names);
            pick_named(project, &names, rng, Some(InstrumentKind::ElectricBass), avoid)
        }
        TrackRole::Harmony if dup > 0 => {
            let pads: &[&str] = &[
                "Warm Pad",
                "String Ensemble 1",
                "String Section",
                "Choir Pad",
                "New Age Pad",
                "Poly Synth Pad",
                "Synth Strings 1",
                "Halo Pad",
                "Atmosphere",
                "Sweep Pad",
            ];
            let names = merge_name_pools(style_role_names(style, role), pads);
            pick_named(project, &names, rng, Some(InstrumentKind::GrandPiano), avoid)
        }
        TrackRole::Harmony => {
            let genre_names: &[&str] = match genre {
                Jazz | RnB | HipHop | Funk => &[
                    "Neon Rhodes",
                    "Electric Piano 1",
                    "Electric Piano 2",
                    "Bright EP",
                    "Clavinet",
                    "Vibraphone",
                ],
                Ambient | Edm | Synthwave | Trap => &[
                    "Warm Pad",
                    "Poly Synth Pad",
                    "New Age Pad",
                    "Sweep Pad",
                    "Atmosphere",
                    "Choir Pad",
                ],
                Rock => &[
                    "Overdriven Guitar",
                    "Rock Organ",
                    "Clean Electric Guitar",
                    "Electric Piano 1",
                    "Hammond Rock",
                ],
                Metal => &["Distortion Guitar", "Overdriven Guitar", "Metal Guitar", "Crunch Guitar"],
                Reggae => &["Drawbar Organ", "Clean Electric", "Clean Electric Guitar", "Nylon Guitar"],
                Latin | Bossa => &[
                    "Nylon Guitar",
                    "Classical Guitar",
                    "Steel Guitar",
                    "Acoustic Grand Piano",
                    "Marimba",
                ],
                Country => &["Steel Guitar", "Folk Acoustic", "Acoustic Grand Piano", "Harmonica"],
                World => &[
                    "String Ensemble 1",
                    "Sitar",
                    "Koto",
                    "Kalimba",
                    "Pan Flute",
                    "Shamisen",
                ],
                Blues => &["Rock Organ", "Neon Rhodes", "Harmonica", "Electric Piano 1"],
                Afro => &["Marimba", "Kalimba", "Steel Drums", "Nylon Guitar", "Electric Piano 1"],
                _ => &[
                    "Grand Piano",
                    "Acoustic Grand Piano",
                    "Bright Acoustic Piano",
                    "Electric Piano 1",
                    "Warm Pad",
                    "String Ensemble 1",
                ],
            };
            let names = merge_name_pools(style_role_names(style, role), genre_names);
            pick_named(project, &names, rng, Some(InstrumentKind::GrandPiano), avoid)
        }
        TrackRole::Melody => {
            let genre_names: &[&str] = match genre {
                Edm | Synthwave => &[
                    "Saw Lead",
                    "Neon Solo",
                    "Square Lead",
                    "Charang Lead",
                    "Calliope Lead",
                    "Wire Lead",
                ],
                Trap => &["Music Box", "Glockenspiel", "Celesta", "Vibraphone", "Crystal"],
                HipHop => &["Vibraphone", "Marimba", "Electric Piano 2", "Muted Trumpet", "Flute"],
                Jazz => &[
                    "Tenor Sax",
                    "Jazz Tenor Sax",
                    "Alto Sax",
                    "Trumpet",
                    "Vibraphone",
                    "Clarinet",
                ],
                Blues => &["Harmonica", "Tenor Sax", "Muted Trumpet", "Overdriven Guitar"],
                RnB => &[
                    "Bright EP",
                    "Electric Piano 2",
                    "Concert Flute",
                    "Alto Sax",
                    "Voice Oohs",
                ],
                Rock | Metal => &[
                    "Overdriven Guitar",
                    "Distortion Guitar",
                    "Charang Lead",
                    "Crunch Guitar",
                    "Metal Guitar",
                ],
                Reggae => &["Harmonica", "Muted Trumpet", "Steel Guitar", "Alto Sax"],
                Latin => &["Trumpet", "Solo Trumpet", "Trombone", "Flute", "Nylon Guitar"],
                Bossa => &["Concert Flute", "Nylon Guitar", "Classical Guitar", "Tenor Sax"],
                Afro => &["Marimba", "Kalimba", "Steel Drums", "Pan Flute", "Trumpet"],
                Ambient => &[
                    "Celesta",
                    "Vibraphone",
                    "New Age Pad",
                    "Pan Flute",
                    "Warm Pad",
                    "Harp",
                ],
                Country => &["Steel Guitar", "Folk Acoustic", "Harmonica", "Fiddle", "Banjo"],
                World => &[
                    "Oboe",
                    "Pan Flute",
                    "Sitar",
                    "Shakuhachi",
                    "Koto",
                    "Fiddle",
                    "Shamisen",
                ],
                _ => &[
                    "Square Lead",
                    "Bright EP",
                    "Concert Flute",
                    "Alto Sax",
                    "Solo Violin",
                    "Trumpet",
                    "Clean Electric Guitar",
                ],
            };
            let names = merge_name_pools(style_role_names(style, role), genre_names);
            pick_named(project, &names, rng, Some(InstrumentKind::MelodicSf), avoid)
        }
    }
}

fn role_track_name(role: TrackRole, dup: usize, orchestral: bool) -> &'static str {
    match (role, dup > 0, orchestral) {
        (TrackRole::Drums, _, true) => "Timpani Perc",
        (TrackRole::Drums, _, false) => "Drums",
        (TrackRole::Bass, _, true) => "Basses",
        (TrackRole::Bass, _, false) => "Bass",
        (TrackRole::Harmony, true, _) => "String Pad",
        (TrackRole::Harmony, false, _) => "Chords",
        (TrackRole::Melody, _, _) => "Lead",
    }
}

/// Prefer a short instrument name on the track so the session reads like the song.
fn track_name_for_instrument(
    project: &Project,
    role: TrackRole,
    inst: InstrumentId,
    dup: usize,
    orchestral: bool,
) -> String {
    if role == TrackRole::Drums {
        return role_track_name(role, dup, orchestral).to_string();
    }
    let Some(preset) = project.instrument(inst) else {
        return role_track_name(role, dup, orchestral).to_string();
    };
    let short = preset
        .name
        .split_whitespace()
        .take(2)
        .collect::<Vec<_>>()
        .join(" ");
    if dup == 0 {
        short
    } else {
        format!("{short} {}", dup + 1)
    }
}


/// Pick a track count inside the style's comfortable range (avoids muddy overstacking).
pub fn pick_ensemble_size(rng: &mut Rng, genre: Genre) -> usize {
    let (lo, hi) = genre.ensemble_range();
    if hi <= lo {
        return lo.clamp(4, 20);
    }
    // Bias toward the lower half of the range — clearer mixes.
    let span = hi - lo;
    let roll = rng.range(100);
    let offset = if roll < 55 {
        rng.range(span / 2 + 1)
    } else if roll < 88 {
        span / 2 + rng.range(span.saturating_sub(span / 2).max(1))
    } else {
        span // rare top of range
    };
    (lo + offset.min(span)).clamp(4, 20)
}

/// Set track + master levels so stacked generates don't clip or wash out.
///
/// Harmony/pads get the deepest cut and a darker tone — they are the usual
/// mud source when every voice sits loud and centered.
pub fn balance_ensemble_levels(project: &mut Project, roles: &[(usize, TrackRole)]) {
    let n = roles.len().max(1) as f32;
    // Uncorrelated voices grow ~√N; pull faders sooner so mid-size bands stay clean.
    let headroom = (1.75 / n.sqrt()).clamp(0.26, 0.82);
    let master = match roles.len() {
        0..=5 => 0.52,
        6..=8 => 0.44,
        9..=12 => 0.38,
        _ => 0.32,
    };
    project.master_volume = master;

    let mut seen = [0usize; 4];
    for &(t, role) in roles {
        let dup = seen[role as usize];
        seen[role as usize] += 1;
        let base = match role {
            TrackRole::Drums => 0.56,
            TrackRole::Bass => 0.50,
            TrackRole::Harmony => {
                // Pads/chords dominate the midrange — keep them well under the lead.
                if dup == 0 {
                    0.26
                } else {
                    0.16
                }
            }
            TrackRole::Melody => {
                if dup == 0 {
                    0.44
                } else {
                    0.28
                }
            }
        };
        // Stereo spread: keep kick/bass centered, fan pads L/R, lead slightly opposite.
        let pan = match role {
            TrackRole::Drums | TrackRole::Bass => 0.0,
            TrackRole::Harmony => {
                let side = if dup % 2 == 0 { -1.0 } else { 1.0 };
                side * (0.28 + 0.12 * (dup / 2).min(2) as f32)
            }
            TrackRole::Melody => {
                let side = if dup % 2 == 0 { 1.0 } else { -1.0 };
                side * (0.18 + 0.10 * dup.min(2) as f32)
            }
        };
        if let Some(track) = project.tracks.get_mut(t) {
            track.volume = (base * headroom).clamp(0.08, 0.58);
            track.controls.pan = pan.clamp(-0.55, 0.55);
            track.controls.tone_gain = 1.0;
            match role {
                TrackRole::Harmony => {
                    // Darker pads leave headroom for leads and reduce mid mud.
                    track.controls.brightness = 0.32;
                    track.controls.cutoff = 0.38;
                    track.controls.resonance = 0.08;
                }
                TrackRole::Bass => {
                    track.controls.brightness = 0.36;
                    track.controls.cutoff = 0.42;
                    track.controls.resonance = 0.05;
                }
                TrackRole::Melody if dup > 0 => {
                    track.controls.brightness = 0.48;
                    track.controls.cutoff = 0.50;
                }
                TrackRole::Melody => {
                    track.controls.brightness = 0.58;
                    track.controls.cutoff = 0.58;
                }
                TrackRole::Drums => {}
            }
        }
    }
}

fn role_plan(n: usize, rng: &mut Rng, genre: Genre) -> Vec<TrackRole> {
    let (_, hi) = genre.ensemble_range();
    let n = n.clamp(4, hi.min(20));
    let mut roles = vec![
        TrackRole::Drums,
        TrackRole::Bass,
        TrackRole::Harmony,
        TrackRole::Melody,
    ];
    // Non-orchestral styles: favor counter-melodies over stacked pads (mud).
    let extras: &[TrackRole] = if genre.is_orchestral() {
        &[
            TrackRole::Harmony,
            TrackRole::Melody,
            TrackRole::Harmony,
            TrackRole::Melody,
            TrackRole::Bass,
            TrackRole::Melody,
            TrackRole::Harmony,
            TrackRole::Drums,
        ]
    } else {
        &[
            TrackRole::Melody,
            TrackRole::Melody,
            TrackRole::Harmony,
            TrackRole::Melody,
            TrackRole::Bass,
            TrackRole::Melody,
        ]
    };
    while roles.len() < n {
        let mut r = *rng.pick(extras);
        let drums = roles.iter().filter(|x| **x == TrackRole::Drums).count();
        let bass = roles.iter().filter(|x| **x == TrackRole::Bass).count();
        let harm = roles.iter().filter(|x| **x == TrackRole::Harmony).count();
        if r == TrackRole::Drums && drums >= (if genre.is_orchestral() { 2 } else { 1 }) {
            r = TrackRole::Melody;
        }
        if r == TrackRole::Bass && bass >= 2 {
            r = TrackRole::Melody;
        }
        // Cap pad/chord layers hard for electronic / small bands.
        let harm_cap = if genre.is_orchestral() { 5 } else { 2 };
        if r == TrackRole::Harmony && harm >= harm_cap {
            r = TrackRole::Melody;
        }
        roles.push(r);
    }
    // Light shuffle of extras only (keep first four anchors stable).
    if roles.len() > 5 {
        for i in (4..roles.len()).rev() {
            let j = 4 + rng.range(i - 3);
            roles.swap(i, j);
        }
    }
    roles
}

/// Grow / shrink MIDI tracks to `target` (4–20) and return role assignments.
pub fn resize_ensemble_for_band(
    project: &mut Project,
    target: usize,
    genre: Genre,
    style: GenerateStyle,
    rng: &mut Rng,
) -> Vec<(usize, TrackRole)> {
    resize_ensemble(project, target, genre, style, true, rng)
}

fn resize_ensemble(
    project: &mut Project,
    target: usize,
    genre: Genre,
    style: GenerateStyle,
    reinstrument: bool,
    rng: &mut Rng,
) -> Vec<(usize, TrackRole)> {
    let target = target.clamp(4, 20);
    let orchestral = genre.is_orchestral();
    let plan = role_plan(target, rng, genre);

    // MIDI track indices (skip Play Along + non-MIDI returns/groups).
    let is_band_midi = |t: &nsr_core::Track| {
        t.kind == TrackKind::Midi && t.name != "Play Along"
    };
    let mut midi: Vec<usize> = project
        .tracks
        .iter()
        .enumerate()
        .filter(|(_, t)| is_band_midi(t))
        .map(|(i, _)| i)
        .collect();

    while midi.len() < target {
        let dup = midi.len();
        let role = plan[dup.min(plan.len() - 1)];
        let name = role_track_name(role, dup.saturating_sub(4), orchestral);
        let t = project.add_midi_track(name);
        midi.push(t);
    }
    while midi.len() > target {
        let idx = *midi.last().unwrap();
        // Never delete the last track overall.
        if project.tracks.len() <= 1 {
            break;
        }
        let _ = project.remove_track(idx);
        midi.pop();
        // Indices after `idx` shifted — rebuild midi list.
        midi = project
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| is_band_midi(t))
            .map(|(i, _)| i)
            .collect();
    }

    let roles: Vec<(usize, TrackRole)> = midi
        .iter()
        .enumerate()
        .map(|(i, &t)| (t, plan[i.min(plan.len() - 1)]))
        .collect();

    let mut seen = [0usize; 4];
    let mut used: Vec<InstrumentId> = Vec::new();
    for &(t, role) in &roles {
        let dup = seen[role as usize];
        seen[role as usize] += 1;
        let current_kind = project.tracks[t]
            .instrument
            .and_then(|id| project.instrument(id))
            .map(|i| i.kind);
        let wrong_drums = role == TrackRole::Drums
            && (orchestral || current_kind != Some(InstrumentKind::DrumKit));
        if reinstrument || wrong_drums || current_kind.is_none() {
            if let Some(inst) = instrument_for(project, genre, role, style, dup, rng, &used) {
                let _ = project.assign_instrument(t, inst);
                if role != TrackRole::Drums {
                    used.push(inst);
                }
            }
        }
        let name = project.tracks[t]
            .instrument
            .map(|id| track_name_for_instrument(project, role, id, dup, orchestral))
            .unwrap_or_else(|| role_track_name(role, dup, orchestral).to_string());
        project.tracks[t].name = name;
    }
    balance_ensemble_levels(project, &roles);
    roles
}

/// Build a 4–20 track ensemble with mixed roles and genre-fit instruments.
fn assign_roles(
    project: &mut Project,
    genre: Genre,
    style: GenerateStyle,
    reinstrument: bool,
    rng: &mut Rng,
) -> Vec<(usize, TrackRole)> {
    let target = pick_ensemble_size(rng, genre);
    resize_ensemble(project, target, genre, style, reinstrument, rng)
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
        Section::Intro | Section::Outro | Section::Coda => [0x4d, 0x7c, 0xff],
        Section::Verse | Section::A | Section::Head | Section::Exposition | Section::Recap => {
            [0xb9, 0x67, 0xff]
        }
        Section::Chorus
        | Section::Hook
        | Section::Drop
        | Section::B
        | Section::SecondTheme
        | Section::Climax => [0xff, 0x2b, 0xd6],
        Section::Bridge | Section::Break | Section::Development | Section::Episode => {
            [0x00, 0xf0, 0xff]
        }
        Section::Solo => [0xff, 0x8a, 0x5c],
        Section::Build => [0xff, 0xd1, 0x6e],
    }
}

/// Generate a full song into the project: scenes per section + arrangement.
/// With `surprise`, picks a random style and key first (written back to `state`).
pub fn apply_generate_song(project: &mut Project, state: &mut GenerateState, surprise: bool) -> Result<String, String> {
    project.merge_factory_instruments();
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
    let (form, form_name) = song_form(genre, style, &mut rng);
    let form = vary_form_bars(form, &mut rng);
    let (swing, swing_unit) = swing_for(style);
    let orchestral = genre.is_orchestral();
    let (main_tex, alt_tex) = {
        let (main, alt) = textures_for(genre);
        (*rng.pick(main), *rng.pick(alt))
    };

    // Tempo: the style's home BPM with a little human variation.
    let bpm = (style.bpm() + rng.range(7) as f32 - 3.0).max(40.0);
    project.set_tempo(bpm);

    let roles = assign_roles(project, genre, style, surprise, &mut rng);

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

    // Teaching notes: every technique the song actually uses, in order.
    let mut terms: Vec<String> = Vec::new();
    let mut learn = |t: &str| {
        if !terms.iter().any(|x| x == t) {
            terms.push(t.to_string());
        }
    };
    if let Some(name) = form_name {
        learn(name);
    }

    let seed_base = rng.next();
    for (si, &(sec, bars)) in unique.iter().enumerate() {
        let chords = section_progression(sec, bars, &progs, genre, minor);
        let chord_names: Vec<String> = chords.iter().take(4).map(|c| c.name(key)).collect();
        let (dyn_start, dyn_end) = section_dynamics(sec, genre);
        let crescendo = dyn_end > dyn_start;
        let shaped = orchestral || dyn_start != dyn_end;
        if let Some(scene) = project.scenes.get_mut(si) {
            scene.name = if shaped {
                format!("{} · {} · {}", sec.label(), dynamics_label(dyn_start, dyn_end), chord_names.join(" "))
            } else {
                format!("{} · {}", sec.label(), chord_names.join(" "))
            };
        }
        if orchestral {
            if crescendo {
                learn("crescendo");
            } else if dyn_end < dyn_start {
                learn("decrescendo (diminuendo)");
            }
            if let Some(c) = cadence_name(&chords, minor) {
                learn(c);
            }
        }
        let texture = section_texture(sec, genre, main_tex, alt_tex);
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
            let material = (sec.material() as u32 + 1).wrapping_mul(0x9E37_79B9);
            let mut part_rng = Rng::new(seed_base ^ material ^ (t as u32).wrapping_mul(0x85EB_CA6B));
            let name = format!("{} {}", sec.label(), role_label(role, orchestral));
            let clip = match role {
                TrackRole::Drums if orchestral => (timpani_plays(sec, genre, crescendo)
                    && !style.label().contains("Nocturne"))
                .then(|| {
                    let part = render_timpani(&chords, key, genre, sec.energy(), crescendo, &mut part_rng);
                    poly_clip(name, inst, part, color)
                }),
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
                TrackRole::Harmony if dup > 0 => {
                    let layer = if genre == Genre::Baroque { Texture::Chorale } else { Texture::Sustain };
                    let mut part = render_texture(&chords, key, layer, sec.energy(), &mut part_rng);
                    for v in part.vels.iter_mut() {
                        *v = (*v as u32 * 80 / 100) as u8;
                    }
                    Some(poly_clip(format!("{} · {}", sec.label(), layer.label()), inst, part, color))
                }
                TrackRole::Harmony if orchestral => {
                    let part = render_texture(&chords, key, texture, sec.energy(), &mut part_rng);
                    Some(poly_clip(format!("{} · {}", sec.label(), texture.label()), inst, part, color))
                }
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
                        let is_kit = role == TrackRole::Drums && !orchestral;
                        if shaped && !is_kit {
                            apply_dynamics(&mut c.velocities, dyn_start, dyn_end);
                        }
                        if orchestral && role == TrackRole::Harmony && dup == 0 {
                            learn(texture.label());
                        }
                        if orchestral && role == TrackRole::Drums {
                            learn(if matches!(genre, Genre::Baroque | Genre::Classical) {
                                "timpani on tonic & dominant"
                            } else {
                                "timpani"
                            });
                            if crescendo {
                                learn("timpani roll");
                            }
                        }
                        c
                    }
                    None => Clip::empty(format!("Slot {}", si + 1)),
                };
            }
        }
    }
    match genre {
        Genre::Baroque => {
            learn("terraced dynamics");
            learn("basso continuo");
        }
        Genre::Impressionist => {
            learn("pedal point");
            learn(if minor { "Dorian mode" } else { "Lydian mode" });
        }
        Genre::Minimalist => learn("repeating arpeggio patterns"),
        _ => {}
    }
    if minor && matches!(genre, Genre::Baroque | Genre::Classical | Genre::Romantic) {
        learn("harmonic minor (raised leading tone)");
    }
    if form.iter().any(|(s, _)| *s == Section::Recap) {
        learn("recapitulation restates the exposition theme");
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

    ensure_play_along_track(project);

    let total_bars: usize = form.iter().map(|(_, b)| b).sum();
    let form_text: Vec<&str> = form.iter().map(|(s, _)| s.label()).collect();
    let mut msg = format!(
        "Random song · {} tracks + Play Along · {} ({}) · {} {} · {:.0} BPM · {} bars · {}",
        roles.len(),
        style.label(),
        genre.label(),
        NOTE_NAMES[key as usize],
        if minor { "minor" } else { "major" },
        bpm,
        total_bars,
        form_text.join(" → ")
    );
    if !terms.is_empty() {
        msg.push_str(" · Learn: ");
        msg.push_str(&terms.join(", "));
    }
    Ok(msg)
}

fn role_label(role: TrackRole, orchestral: bool) -> &'static str {
    match (role, orchestral) {
        (TrackRole::Melody, true) => "Theme",
        (TrackRole::Melody, false) => "Lead",
        (TrackRole::Harmony, _) => "Chords",
        (TrackRole::Bass, true) => "Basses",
        (TrackRole::Bass, false) => "Bass",
        (TrackRole::Drums, true) => "Timpani",
        (TrackRole::Drums, false) => "Drums",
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
            // A percussion track is present (drum kit, or timpani for concert styles).
            let orchestral = genre_for(state.style).is_orchestral();
            let has_drums = project.tracks.iter().any(|t| {
                t.instrument
                    .and_then(|id| project.instrument(id))
                    .map(|i| {
                        if orchestral {
                            i.name.contains("Timpani")
                        } else {
                            i.kind == InstrumentKind::DrumKit
                        }
                    })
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

    #[test]
    fn song_balances_levels_and_arms_play_along() {
        let mut project = Project::blank();
        let mut state = GenerateState {
            seed: 77,
            ..GenerateState::default()
        };
        apply_generate_song(&mut project, &mut state, true).expect("song");

        let play = project
            .tracks
            .iter()
            .position(|t| t.name == "Play Along")
            .expect("Play Along track");
        assert!(project.tracks[play].armed, "Play Along should be armed");
        assert!(
            project.tracks.iter().enumerate().all(|(i, t)| i == play || !t.armed),
            "only Play Along armed"
        );
        assert!(
            (0.40..=0.55).contains(&project.tracks[play].volume),
            "play along volume {}",
            project.tracks[play].volume
        );

        let band: Vec<_> = project
            .tracks
            .iter()
            .filter(|t| t.kind == TrackKind::Midi && t.name != "Play Along")
            .collect();
        assert!(band.len() >= 4, "ensemble too small");
        for t in &band {
            assert!(
                t.volume <= 0.58,
                "{} volume {} too hot",
                t.name,
                t.volume
            );
        }
        // Pads should sit under leads so the midrange stays clear.
        let harm_max = band
            .iter()
            .filter(|t| {
                t.name.contains("Chord")
                    || t.name.contains("Pad")
                    || t.name.contains("Keys")
                    || t.name.contains("String")
            })
            .map(|t| t.volume)
            .fold(0.0f32, f32::max);
        let lead_max = band
            .iter()
            .filter(|t| {
                t.name.contains("Lead")
                    || t.name.contains("Melody")
                    || t.name.contains("Hook")
                    || t.name.contains("Counter")
                    || t.name.contains("Theme")
            })
            .map(|t| t.volume)
            .fold(0.0f32, f32::max);
        if harm_max > 0.0 && lead_max > 0.0 {
            assert!(
                harm_max < lead_max,
                "harmony {harm_max} should be under lead {lead_max}"
            );
        }
        // Larger bands must pull faders down — √N headroom must actually engage.
        if band.len() >= 8 {
            let max_vol = band.iter().map(|t| t.volume).fold(0.0f32, f32::max);
            assert!(
                max_vol < 0.52,
                "8+ track max volume {max_vol} should leave headroom"
            );
        }
        assert!(
            project.master_volume <= 0.52,
            "master {} too hot",
            project.master_volume
        );
    }

    #[test]
    fn song_instruments_follow_style_and_vary() {
        // Same seed, different styles → different lead/harmony character.
        let mut jazz = Project::blank();
        let mut jazz_state = GenerateState {
            seed: 42,
            style: GenerateStyle::named("Swing Jazz").unwrap(),
            ..GenerateState::default()
        };
        apply_generate_song(&mut jazz, &mut jazz_state, false).expect("jazz");

        let mut edm = Project::blank();
        let mut edm_state = GenerateState {
            seed: 42,
            style: GenerateStyle::named("Future Bass").unwrap_or_else(|| {
                GenerateStyle::named("House").expect("house")
            }),
            ..GenerateState::default()
        };
        apply_generate_song(&mut edm, &mut edm_state, false).expect("edm");

        let names = |p: &Project| -> Vec<String> {
            p.tracks
                .iter()
                .filter(|t| t.name != "Play Along")
                .filter_map(|t| {
                    t.instrument
                        .and_then(|id| p.instrument(id))
                        .map(|i| i.name.clone())
                })
                .collect()
        };
        let jazz_names = names(&jazz);
        let edm_names = names(&edm);
        assert_ne!(
            jazz_names, edm_names,
            "jazz vs electronic should pick different instruments"
        );

        // Regenerating with a new seed should reshuffle within the style pool.
        let mut again = Project::blank();
        let mut again_state = GenerateState {
            seed: 99,
            style: edm_state.style,
            ..GenerateState::default()
        };
        apply_generate_song(&mut again, &mut again_state, false).expect("again");
        let again_names = names(&again);
        assert_ne!(
            edm_names, again_names,
            "new seed should switch up instruments"
        );

        // Melodic tracks shouldn't all share one voice.
        let melodic: Vec<_> = edm
            .tracks
            .iter()
            .filter(|t| t.name != "Play Along" && !t.name.contains("Drum"))
            .filter_map(|t| t.instrument)
            .collect();
        let unique: std::collections::HashSet<_> = melodic.iter().copied().collect();
        assert!(
            unique.len() >= melodic.len().saturating_sub(1).max(2),
            "expected mostly unique instruments, got {unique:?} from {melodic:?}"
        );
    }

    #[test]
    fn balance_headroom_shrinks_with_ensemble_size() {
        let roles_small: Vec<_> = (0..4)
            .map(|i| {
                (
                    i,
                    [
                        TrackRole::Drums,
                        TrackRole::Bass,
                        TrackRole::Harmony,
                        TrackRole::Melody,
                    ][i],
                )
            })
            .collect();
        let roles_big: Vec<_> = (0..12)
            .map(|i| {
                (
                    i,
                    [
                        TrackRole::Drums,
                        TrackRole::Bass,
                        TrackRole::Harmony,
                        TrackRole::Melody,
                    ][i % 4],
                )
            })
            .collect();

        let mut small = Project::blank();
        while small.tracks.len() < 4 {
            small.add_midi_track(format!("T{}", small.tracks.len()));
        }
        balance_ensemble_levels(&mut small, &roles_small);
        let small_avg: f32 =
            small.tracks.iter().map(|t| t.volume).sum::<f32>() / small.tracks.len() as f32;

        let mut big = Project::blank();
        while big.tracks.len() < 12 {
            big.add_midi_track(format!("T{}", big.tracks.len()));
        }
        balance_ensemble_levels(&mut big, &roles_big);
        let big_avg: f32 =
            big.tracks.iter().map(|t| t.volume).sum::<f32>() / big.tracks.len() as f32;

        assert!(
            big_avg < small_avg * 0.85,
            "12-track avg {big_avg} should be quieter than 4-track avg {small_avg}"
        );
        assert!(big.master_volume < small.master_volume);
    }

    #[test]
    fn every_concert_style_writes_an_orchestral_song() {
        let concert: Vec<GenerateStyle> = GenerateStyle::all()
            .filter(|s| genre_for(*s).is_orchestral())
            .collect();
        assert!(concert.len() >= 10, "only {} concert styles", concert.len());
        for style in concert {
            let mut project = Project::blank();
            let mut state = GenerateState {
                seed: 99,
                style,
                ..GenerateState::default()
            };
            let msg = apply_generate_song(&mut project, &mut state, false).expect("song");
            assert!(msg.contains("Learn:"), "{msg}");
            assert!(!project.arrangement.regions.is_empty(), "{msg}");
            for r in &project.arrangement.regions {
                assert!(!project.tracks[r.track].clips[r.scene].is_empty(), "{msg}");
            }
            // Drum role switched to timpani, never left on a kit.
            let kit_with_notes = project.tracks.iter().any(|t| {
                let kit = t
                    .instrument
                    .and_then(|id| project.instrument(id))
                    .map(|i| i.kind == InstrumentKind::DrumKit)
                    .unwrap_or(false);
                kit && t.clips.iter().any(|c| !c.is_empty())
            });
            assert!(!kit_with_notes, "{msg}: drum kit still playing");
            let label = style.label();
            if label.contains("Sonata") {
                assert!(msg.contains("Sonata form") && msg.contains("Recapitulation"), "{msg}");
            }
            if label.contains("Rondo") {
                assert!(msg.contains("Rondo"), "{msg}");
            }
        }
    }

    #[test]
    fn concert_song_shapes_dynamics() {
        let mut project = Project::blank();
        let mut state = GenerateState {
            seed: 7,
            style: GenerateStyle::named("Epic Orchestral").unwrap(),
            ..GenerateState::default()
        };
        let msg = apply_generate_song(&mut project, &mut state, false).expect("song");
        assert!(msg.contains("crescendo") && msg.contains("ostinato"), "{msg}");
        // The Build scene is marked with a crescendo and gets louder across the clip.
        let si = project.scenes.iter().position(|s| s.name.starts_with("Build")).expect("build scene");
        assert!(project.scenes[si].name.contains("cresc."), "{}", project.scenes[si].name);
        let clip = project
            .tracks
            .iter()
            .map(|t| &t.clips[si])
            .find(|c| c.name.contains("tremolo"))
            .expect("tremolo clip");
        let vels: Vec<u8> = clip.velocities.iter().copied().filter(|&v| v > 0).collect();
        let first = vels[..8].iter().map(|&v| v as u32).sum::<u32>();
        let last = vels[vels.len() - 8..].iter().map(|&v| v as u32).sum::<u32>();
        assert!(last > first + 80, "no crescendo: {first} → {last}");
    }

    #[test]
    fn concert_song_renders_audibly_without_clipping() {
        for name in ["Classical Sonata", "Epic Orchestral", "Romantic Nocturne"] {
            let mut project = Project::blank();
            let mut state = GenerateState {
                seed: 4321,
                style: GenerateStyle::named(name).unwrap(),
                ..GenerateState::default()
            };
            let msg = apply_generate_song(&mut project, &mut state, false).expect("song");
            let pcm = nsr_audio::render_progression(&project, 22_050.0, Some(8.0));
            let peak = pcm.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            let rms = (pcm.iter().map(|s| s * s).sum::<f32>() / pcm.len().max(1) as f32).sqrt();
            eprintln!("{msg}: peak {peak:.3} rms {rms:.3}");
            assert!(rms > 0.005, "{name} too quiet: rms {rms}");
            assert!(peak <= 1.0, "{name} clipped: peak {peak}");
        }
    }
}
