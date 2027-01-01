//! Random Song — a full arrangement from one click.
//!
//! Picks a genre-appropriate song form (verse / chorus / bridge, build / drop,
//! AABA, 12-bar choruses…), writes one scene per unique section with its own
//! progression and energy, and lays the sections out on the Arrangement
//! timeline in song order.

use nsr_core::{ArrangementRegion, Clip, InstrumentId, InstrumentKind, Project, TrackKind};

use crate::classical::{compose_piece, piece_for, PieceKind, SectionRole, Voice};
use crate::ensemble::prefer_drum_kit;
use crate::roles::{ScaleKind, SongState, TrackRole};
use crate::styles::GenerateStyle;
use crate::theory::{
    apply_dynamics, cadence_name, dynamics_label, genre_for, pick_song_progressions, render_bass,
    render_drums, render_harmony, render_melody, render_texture, render_timpani, swing_for,
    textures_for, tonic_chord, Chord, DrumLevel, Dynamic, Genre, MelodyShape, Part, PolyPart, Q,
    Rng, Texture, NOTE_NAMES,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Intro,
    Verse,
    Chorus,
    Bridge,
    Solo,
    Build,
    /// Short lift into the chorus: rising drums, held chords, no full groove yet.
    Pre,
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
    /// One pass of a Zimmer-style cathartic ostinato: same module, one more layer each time.
    Pass(u8),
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
            Section::Pre => "Pre-Chorus",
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
            Section::Pass(n) => match n {
                0 => "Layer 1 · piano + pulse",
                1 => "Layer 2 · + strings",
                2 => "Layer 3 · + octave doubling",
                3 => "Layer 4 · + cellos & horns",
                4 => "Layer 5 · + timpani",
                5 => "Layer 6 · + brass",
                6 => "Layer 7 · full orchestra",
                _ => "Layer 8 · peak",
            },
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
            Section::Bridge | Section::Break | Section::Development | Section::Episode | Section::Pre => 2,
            _ => 0,
        }
    }

    fn energy(self) -> u8 {
        match self {
            Section::Intro | Section::Outro | Section::Break => 1,
            Section::Verse | Section::Build | Section::Pre | Section::Bridge | Section::A | Section::Head => 2,
            Section::Exposition | Section::Development | Section::Episode | Section::Coda => 2,
            Section::Chorus | Section::Hook | Section::Solo | Section::B => 3,
            Section::SecondTheme | Section::Recap => 3,
            Section::Drop | Section::Climax => 4,
            Section::Pass(n) => match n {
                0 => 1,
                1 | 2 => 2,
                3..=5 => 3,
                _ => 4,
            },
        }
    }

    /// Stable per-section seed salt (declaration order, as before `Pass` existed).
    fn seed_id(self) -> u32 {
        match self {
            Section::Intro => 0,
            Section::Verse => 1,
            Section::Chorus => 2,
            Section::Bridge => 3,
            Section::Solo => 4,
            Section::Build => 5,
            Section::Pre => 28,
            Section::Drop => 6,
            Section::Break => 7,
            Section::Hook => 8,
            Section::A => 9,
            Section::B => 10,
            Section::Head => 11,
            Section::Outro => 12,
            Section::Exposition => 13,
            Section::SecondTheme => 14,
            Section::Development => 15,
            Section::Recap => 16,
            Section::Episode => 17,
            Section::Climax => 18,
            Section::Coda => 19,
            Section::Pass(n) => 20 + n as u32,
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
            Section::Verse
            | Section::A
            | Section::Head
            | Section::Exposition
            | Section::Recap
            | Section::Pass(_) => Some(MelodyShape::Verse),
            Section::Chorus
            | Section::Hook
            | Section::Drop
            | Section::B
            | Section::SecondTheme
            | Section::Climax => Some(MelodyShape::Chorus),
            Section::Bridge | Section::Break | Section::Development | Section::Episode | Section::Pre => {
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
            Section::Build | Section::Pre => DrumLevel::Build,
            Section::Intro | Section::Outro | Section::Coda if quiet_intro => DrumLevel::None,
            Section::Intro | Section::Outro | Section::Coda => DrumLevel::Light,
            _ => DrumLevel::Full,
        }
    }

    fn has_bass(self) -> bool {
        matches!(self, Section::Pass(_))
            || (self.energy() >= 2 && !matches!(self, Section::Build | Section::Pre))
    }
}

/// Song form per genre: (section, bars) plus a teaching name for the form.
fn song_form(genre: Genre, style: GenerateStyle, rng: &mut Rng) -> (Vec<(Section, usize)>, Option<&'static str>) {
    use Section::*;
    let label = style.label();
    if genre == Genre::Cinematic && label == "Cinematic Ostinato" {
        let mut form: Vec<(Section, usize)> = (0..8u8).map(|n| (Pass(n), 4)).collect();
        form.push((Break, 4));
        form.push((Coda, 4));
        return (form, Some("Cathartic ostinato (one 4-bar loop, a new layer every pass)"));
    }
    let rondo = if label.contains("Rondo") || label.contains("Scherzo") {
        true
    } else if label.contains("Sonata") {
        false
    } else {
        rng.chance(0.5)
    };
    let concert: Option<(Vec<(Section, usize)>, &'static str)> = match genre {
        Genre::Classical if rondo => Some(rng.pick(&[
            (
                vec![(A, 8), (B, 8), (A, 8), (Episode, 8), (A, 8), (Coda, 4)],
                "Rondo form (A B A C A)",
            ),
            (
                vec![(A, 8), (B, 8), (A, 8), (Coda, 4)],
                "Rondo form (A B A)",
            ),
            (
                vec![(Intro, 4), (A, 8), (B, 8), (A, 8), (Episode, 8), (A, 8), (Coda, 4)],
                "Rondo form (A B A C A)",
            ),
        ]).clone()),
        Genre::Classical => Some(rng.pick(&[
            (
                vec![
                    (Exposition, 8),
                    (SecondTheme, 8),
                    (Development, 8),
                    (Recap, 8),
                    (SecondTheme, 8),
                    (Coda, 4),
                ],
                "Sonata form (exposition, development, recapitulation)",
            ),
            (
                vec![
                    (Intro, 4),
                    (Exposition, 8),
                    (SecondTheme, 8),
                    (Development, 8),
                    (Recap, 8),
                    (Coda, 4),
                ],
                "Sonata form (exposition, development, recapitulation)",
            ),
            (
                vec![
                    (Exposition, 8),
                    (SecondTheme, 8),
                    (Development, 16),
                    (Recap, 8),
                    (SecondTheme, 8),
                    (Coda, 8),
                ],
                "Sonata form (exposition, development, recapitulation)",
            ),
        ]).clone()),
        Genre::Baroque => Some(rng.pick(&[
            (vec![(A, 8), (A, 8), (B, 8), (B, 8), (Coda, 4)], "Binary form (A A B B)"),
            (vec![(A, 8), (B, 8), (A, 8), (B, 8), (Coda, 4)], "Binary form (A B A B)"),
            (vec![(Intro, 4), (A, 8), (A, 8), (B, 8), (B, 8), (Coda, 8)], "Binary form (A A B B)"),
        ]).clone()),
        Genre::Romantic | Genre::Impressionist => Some(rng.pick(&[
            (
                vec![(Intro, 4), (A, 8), (B, 8), (A, 8), (Coda, 4)],
                "Ternary form (A B A)",
            ),
            (
                vec![(A, 8), (B, 8), (A, 8), (B, 8), (Coda, 4)],
                "Ternary form (A B A B)",
            ),
            (
                vec![(Intro, 8), (A, 8), (B, 8), (A, 8), (Coda, 8)],
                "Ternary form (A B A)",
            ),
        ]).clone()),
        Genre::Minimalist => Some(rng.pick(&[
            (
                vec![(Intro, 8), (A, 8), (B, 8), (A, 8), (B, 8), (Outro, 8)],
                "Process music (slow gradual change)",
            ),
            (
                vec![(Intro, 8), (A, 16), (B, 8), (A, 8), (Outro, 8)],
                "Process music (slow gradual change)",
            ),
            (
                vec![(A, 8), (A, 8), (B, 8), (B, 8), (A, 8), (Outro, 8)],
                "Process music (slow gradual change)",
            ),
        ]).clone()),
        Genre::Cinematic => Some(rng.pick(&[
            (
                vec![(Intro, 4), (A, 8), (Build, 8), (Climax, 8), (Break, 8), (Climax, 8), (Coda, 8)],
                "Film cue (theme, build, climax)",
            ),
            (
                vec![(Intro, 8), (A, 8), (Build, 8), (Climax, 8), (Coda, 8)],
                "Film cue (theme, build, climax)",
            ),
            (
                vec![(A, 8), (Build, 8), (Climax, 8), (Break, 8), (Climax, 8), (Outro, 4)],
                "Film cue (theme, build, climax)",
            ),
            (
                vec![(Intro, 4), (Build, 8), (A, 8), (Climax, 8), (Break, 4), (Climax, 8), (Coda, 8)],
                "Film cue (build, theme, climax)",
            ),
            (
                vec![(Intro, 4), (A, 8), (Climax, 8), (Break, 8), (Build, 8), (Climax, 8), (Coda, 4)],
                "Film cue (theme, climax, rebuild)",
            ),
        ]).clone()),
        _ => None,
    };
    if let Some((form, name)) = concert {
        return (form, Some(name));
    }
    let options: &[&[(Section, usize)]] = match genre {
        Genre::Edm => &[
            &[(Intro, 8), (Build, 8), (Drop, 16), (Break, 8), (Build, 8), (Drop, 16), (Outro, 8)],
            &[(Intro, 4), (Drop, 16), (Break, 8), (Build, 8), (Drop, 16), (Outro, 4)],
            &[(Intro, 8), (Build, 8), (Drop, 8), (Break, 4), (Build, 8), (Drop, 16), (Drop, 8), (Outro, 8)],
        ],
        Genre::Synthwave => &[
            &[(Intro, 8), (Verse, 8), (Chorus, 8), (Verse, 8), (Chorus, 8), (Break, 8), (Chorus, 8), (Outro, 8)],
            &[(Intro, 8), (Verse, 8), (Pre, 4), (Chorus, 8), (Verse, 8), (Pre, 4), (Chorus, 8), (Outro, 8)],
            &[(Intro, 4), (Chorus, 8), (Verse, 8), (Chorus, 8), (Break, 8), (Chorus, 8), (Outro, 8)],
            &[(Intro, 8), (Verse, 8), (Chorus, 8), (Verse, 8), (Bridge, 8), (Chorus, 8), (Outro, 8)],
        ],
        Genre::HipHop | Genre::Trap => &[
            &[(Intro, 4), (Hook, 8), (Verse, 16), (Hook, 8), (Verse, 16), (Hook, 8), (Outro, 4)],
            &[(Intro, 4), (Verse, 16), (Hook, 8), (Verse, 8), (Hook, 8), (Outro, 4)],
            &[(Hook, 8), (Verse, 16), (Hook, 8), (Bridge, 8), (Hook, 8), (Outro, 4)],
        ],
        Genre::Jazz | Genre::Bossa => &[
            &[(Intro, 4), (A, 8), (A, 8), (B, 8), (A, 8), (Outro, 4)],
            &[(A, 8), (A, 8), (B, 8), (A, 8), (Outro, 4)],
            &[(Intro, 4), (A, 8), (B, 8), (A, 8), (B, 8), (A, 8), (Outro, 4)],
        ],
        Genre::Blues => &[
            &[(Intro, 4), (Head, 12), (Solo, 12), (Head, 12), (Outro, 4)],
            &[(Head, 12), (Head, 12), (Solo, 12), (Head, 12), (Outro, 4)],
            &[(Intro, 4), (Head, 12), (Solo, 12), (Solo, 12), (Head, 12)],
        ],
        Genre::Ambient => &[
            &[(Intro, 8), (A, 16), (B, 16), (A, 16), (Outro, 8)],
            &[(Intro, 8), (A, 16), (A, 16), (B, 16), (Outro, 8)],
            &[(A, 16), (B, 16), (A, 16), (B, 16), (Outro, 8)],
        ],
        Genre::Rock | Genre::Metal | Genre::NuMetal | Genre::Djent | Genre::PercMetal | Genre::ModalMetal => &[
            &[(Intro, 4), (Verse, 8), (Chorus, 8), (Verse, 8), (Chorus, 8), (Solo, 8), (Chorus, 8), (Outro, 8)],
            &[(Intro, 8), (Verse, 8), (Pre, 4), (Chorus, 8), (Verse, 8), (Pre, 4), (Chorus, 8), (Solo, 8), (Chorus, 8), (Outro, 8)],
            &[(Intro, 4), (Chorus, 8), (Verse, 8), (Chorus, 8), (Solo, 8), (Chorus, 8), (Outro, 8)],
            &[(Verse, 8), (Chorus, 8), (Verse, 8), (Bridge, 8), (Chorus, 8), (Outro, 8)],
        ],
        Genre::World | Genre::Classical => &[
            &[(Intro, 4), (A, 8), (B, 8), (A, 8), (B, 8), (Outro, 4)],
            &[(A, 8), (B, 8), (A, 8), (Outro, 4)],
            &[(Intro, 8), (A, 8), (B, 8), (A, 8), (Coda, 4)],
        ],
        _ => &[
            &[(Intro, 4), (Verse, 8), (Chorus, 8), (Verse, 8), (Chorus, 8), (Bridge, 8), (Chorus, 8), (Outro, 8)],
            &[(Intro, 8), (Verse, 8), (Pre, 4), (Chorus, 8), (Verse, 8), (Pre, 4), (Chorus, 8), (Bridge, 8), (Chorus, 8), (Outro, 8)],
            &[(Intro, 4), (Chorus, 8), (Verse, 8), (Chorus, 8), (Bridge, 8), (Chorus, 8), (Outro, 8)],
            &[(Verse, 8), (Chorus, 8), (Verse, 8), (Chorus, 8), (Bridge, 8), (Chorus, 8), (Outro, 8)],
            &[(Intro, 8), (Verse, 8), (Chorus, 8), (Verse, 8), (Chorus, 8), (Outro, 8)],
        ],
    };
    let form = rng.pick(options).iter().copied().collect();
    (form, None)
}

/// Dynamic marking at the start and end of a section (equal = no hairpin).
fn section_dynamics(sec: Section, genre: Genre, statement: u8) -> (Dynamic, Dynamic) {
    use Dynamic::*;
    if !genre.is_orchestral() {
        return match sec {
            Section::Intro => (P, Mp),
            Section::Verse | Section::A | Section::Head => {
                if statement > 0 { (Mp, Mf) } else { (Mp, Mp) }
            }
            Section::Pre | Section::Build => (Mp, F),
            Section::Chorus | Section::Hook | Section::Drop | Section::B | Section::Solo => {
                if statement > 0 { (F, F) } else { (Mf, Mf) }
            }
            Section::Bridge | Section::Break => (Mp, Mp),
            Section::Outro | Section::Coda => (Mf, P),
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
        Section::Pass(n) => match n {
            0 => (Pp, P),
            1 => (P, P),
            2 => (P, Mp),
            3 => (Mp, Mp),
            4 => (Mp, Mf),
            5 => (Mf, Mf),
            6 => (Mf, F),
            _ => (F, Ff),
        },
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
            Section::Pass(0 | 1) => Texture::Sustain,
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

/// Keep section lengths on whole phrases so a chorus cannot collapse to 4 bars
/// while the bridge stretches to 16. Blues heads stay 12. Variety comes from
/// which form is chosen, not from scrambling the bar grid.
fn shape_form_bars(form: Vec<(Section, usize)>, genre: Genre, rng: &mut Rng) -> Vec<(Section, usize)> {
    if form.iter().any(|(s, _)| matches!(s, Section::Pass(_))) {
        return form;
    }
    let long_chorus = !genre.is_orchestral() && rng.chance(0.35);
    form
        .into_iter()
        .map(|(sec, bars)| {
            if genre == Genre::Blues && matches!(sec, Section::Head | Section::Solo) {
                return (sec, 12);
            }
            if matches!(sec, Section::Pre) {
                return (sec, 4);
            }
            if matches!(
                sec,
                Section::Intro | Section::Outro | Section::Coda | Section::Break
            ) {
                let bars = if bars < 4 { 4 } else if bars > 8 { 8 } else { bars };
                return (sec, bars);
            }
            let mut bars = bars.max(8);
            if long_chorus
                && matches!(
                    sec,
                    Section::Chorus | Section::Hook | Section::Drop | Section::Climax
                )
            {
                bars = bars.max(16);
            }
            (sec, bars.min(32))
        })
        .collect()
}

fn statement_label(sec: Section, statement: u8) -> String {
    if statement == 0 {
        sec.label().to_string()
    } else {
        format!("{} {}", sec.label(), statement + 1)
    }
}

/// Band arrangement: verse states the song, later verses add a counter-line,
/// chorus and later returns bring the full band, bridge and breakdown thin out.
fn band_layer_active(sec: Section, role: TrackRole, dup: usize, statement: u8) -> bool {
    match role {
        TrackRole::Drums => true,
        TrackRole::Bass => sec.has_bass(),
        TrackRole::Harmony => {
            dup == 0
                || matches!(
                    sec,
                    Section::Chorus | Section::Hook | Section::Drop | Section::Climax | Section::Solo | Section::B
                )
                || statement > 0
        }
        TrackRole::Melody => {
            if sec.melody().is_none() {
                false
            } else if dup == 0 {
                true
            } else if matches!(sec, Section::Break | Section::Bridge | Section::Pre) {
                false
            } else {
                matches!(
                    sec,
                    Section::Chorus | Section::Hook | Section::Drop | Section::Solo | Section::Climax | Section::B
                ) || statement > 0
            }
        }
    }
}

/// Grow a body section to whole phrases when the progression is longer than the form slot.
fn align_form_to_phrases(
    form: Vec<(Section, usize)>,
    progs: &[Vec<Chord>; 3],
    genre: Genre,
) -> Vec<(Section, usize)> {
    form.into_iter()
        .map(|(sec, bars)| {
            if genre == Genre::Blues && matches!(sec, Section::Head | Section::Solo) {
                return (sec, 12);
            }
            if matches!(
                sec,
                Section::Intro | Section::Outro | Section::Coda | Section::Break | Section::Pre | Section::Pass(_)
            ) {
                return (sec, bars);
            }
            let phrase = progs[sec.progression_slot()].len();
            if phrase >= 8 && bars < phrase {
                (sec, phrase.min(32))
            } else if phrase >= 8 && bars % phrase != 0 {
                let n = bars.div_ceil(phrase).max(1);
                (sec, (n * phrase).min(32))
            } else {
                (sec, bars)
            }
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
    // A short coda keeps the cadence: take the end of the phrase, not the opening loop.
    if chords.len() > want {
        let start = chords.len() - want;
        chords = chords[start..].to_vec();
    } else {
        let phrase = chords.clone();
        while chords.len() < want {
            chords.extend(phrase.iter().copied());
        }
        chords.truncate(want);
    }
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
            } else if has("Metal") || has("Djent") || has("Punk") || has("Rock") {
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
            } else if has("Djent") || has("Modern Metal") {
                &["High-Gain Guitar", "Metal Guitar", "Distortion Guitar", "Crunch Guitar"]
            } else if has("Percussive Metal") || has("Modal Alt Metal") {
                &["High-Gain Guitar", "Distortion Guitar", "Metal Guitar", "Crunch Guitar"]
            } else if has("Nu Metal") || has("Alt Metal") || has("Rap Metal") {
                &["High-Gain Guitar", "Distortion Guitar", "Metal Guitar", "Crunch Guitar"]
            } else if has("Metal") {
                &["High-Gain Guitar", "Distortion Guitar", "Overdriven Guitar", "Metal Guitar"]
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
            } else if has("Djent") || has("Modern Metal") {
                &["High-Gain Guitar", "Metal Guitar", "Distortion Guitar", "Crunch Guitar"]
            } else if has("Percussive Metal") || has("Modal Alt Metal") {
                &["High-Gain Guitar", "Distortion Guitar", "Overdriven Guitar", "Metal Guitar"]
            } else if has("Nu Metal") || has("Alt Metal") || has("Rap Metal") {
                &["High-Gain Guitar", "Distortion Guitar", "Overdriven Guitar", "Metal Guitar"]
            } else if has("Metal") || has("Punk") {
                &["High-Gain Guitar", "Distortion Guitar", "Overdriven Guitar", "Metal Guitar"]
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

/// Lead-voice instrument for the Play Along track: matches the style's melody
/// pool but avoids anything the band already plays, so the jam stands out.
fn play_along_instrument(project: &Project, style: GenerateStyle, seed: u32) -> Option<InstrumentId> {
    let band: Vec<InstrumentId> = project
        .tracks
        .iter()
        .filter(|t| t.kind == TrackKind::Midi && t.name != "Play Along")
        .filter_map(|t| t.instrument)
        .collect();
    let mut rng = Rng::new(seed ^ 0x504C_4159);
    instrument_for(project, genre_for(style), TrackRole::Melody, style, 0, &mut rng, &band)
        .filter(|id| {
            project
                .instrument(*id)
                .map(|i| i.kind != InstrumentKind::DrumKit)
                .unwrap_or(false)
        })
}

/// Name of the instrument on the Play Along track (for status messages).
pub fn play_along_instrument_name(project: &Project) -> Option<String> {
    project
        .tracks
        .iter()
        .find(|t| t.kind == TrackKind::Midi && t.name == "Play Along")
        .and_then(|t| t.instrument)
        .and_then(|id| project.instrument(id))
        .map(|i| i.name.clone())
}

/// Empty armed track so the player can jam over a generated band/song, voiced
/// with a lead instrument that fits `style`.
pub fn ensure_play_along_track(project: &mut Project, style: GenerateStyle, seed: u32) -> usize {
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

    let voice = play_along_instrument(project, style, seed).or_else(|| {
        find_instrument(
            project,
            &["Grand Piano", "Acoustic Grand Piano", "Bright Acoustic Piano"],
            Some(InstrumentKind::GrandPiano),
        )
    });
    if let Some(id) = voice {
        let _ = project.assign_instrument(idx, id);
    }

    for (i, track) in project.tracks.iter_mut().enumerate() {
        track.armed = i == idx;
    }
    if let Some(track) = project.tracks.get_mut(idx) {
        track.muted = false;
        track.solo = false;
        // Sit under the mix so live playing doesn't shove the master into the red.
        track.volume = 0.72;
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
        (TrackRole::Drums, _) => &["Timpani Orch"],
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
        TrackRole::Harmony | TrackRole::Melody if dup == 0 && genre_uses_high_gain(genre) => {
            find_instrument(project, &["High-Gain Guitar"], Some(InstrumentKind::MelodicSf)).or_else(
                || find_instrument(project, &["Distortion Guitar", "Metal Guitar"], Some(InstrumentKind::MelodicSf)),
            )
        }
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
                Rock | Metal | NuMetal | Djent | PercMetal | ModalMetal => {
                    &["Pick Bass", "Neon Finger Bass", "Slap Bass 1"]
                }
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
                Metal | NuMetal | Djent | PercMetal | ModalMetal => &[
                    "High-Gain Guitar",
                    "Distortion Guitar",
                    "Overdriven Guitar",
                    "Metal Guitar",
                    "Crunch Guitar",
                ],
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
                Rock | Metal | NuMetal | Djent | PercMetal | ModalMetal => &[
                    "High-Gain Guitar",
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

/// Starting faders for a generated ensemble. All stay under unity so a full
/// band has mix headroom and the Levels panel is not a wall of 100% faders.
/// Instrument preset gains still carry the base tone balance.
pub const GENERATE_MASTER_LEVEL: f32 = 0.82;

fn generate_track_level(role: TrackRole, dup: usize) -> f32 {
    let base = match role {
        TrackRole::Drums => 0.84,
        TrackRole::Bass => 0.80,
        TrackRole::Melody => 0.76,
        TrackRole::Harmony => 0.70,
    };
    // Extra layers sit a little under the first part of that role.
    (base - 0.04 * dup.min(3) as f32).clamp(0.55, 0.88)
}

fn genre_uses_high_gain(genre: Genre) -> bool {
    matches!(
        genre,
        Genre::Metal | Genre::NuMetal | Genre::Djent | Genre::PercMetal | Genre::ModalMetal
    )
}

/// Dense metal arrangements sit closer to full scale, so leave extra master headroom.
pub fn apply_generate_headroom(project: &mut Project, genre: Genre) {
    if genre_uses_high_gain(genre) {
        project.master_volume = 0.74;
    }
}

/// Scale Surprise writes for a genre once major/minor has been chosen.
fn surprise_scale(genre: Genre, minor: bool, rng: &mut Rng) -> ScaleKind {
    match genre {
        Genre::ModalMetal => {
            if rng.chance(0.4) {
                ScaleKind::PhrygianDominant
            } else {
                ScaleKind::Phrygian
            }
        }
        Genre::PercMetal => {
            if rng.chance(0.55) {
                ScaleKind::Locrian
            } else {
                ScaleKind::Phrygian
            }
        }
        Genre::Metal | Genre::NuMetal | Genre::Djent if minor => {
            *rng.pick(&[ScaleKind::Phrygian, ScaleKind::Minor, ScaleKind::Locrian, ScaleKind::HarmonicMinor])
        }
        Genre::Blues => ScaleKind::Blues,
        Genre::Jazz | Genre::Funk | Genre::RnB => {
            if minor {
                ScaleKind::Dorian
            } else {
                ScaleKind::Mixolydian
            }
        }
        Genre::Impressionist => {
            if minor {
                ScaleKind::Dorian
            } else {
                ScaleKind::Lydian
            }
        }
        Genre::Classical | Genre::Baroque | Genre::Romantic if minor => ScaleKind::HarmonicMinor,
        Genre::World if minor => ScaleKind::PhrygianDominant,
        Genre::Pop | Genre::Afro | Genre::Country | Genre::Trap | Genre::Reggae | Genre::HipHop => {
            if minor {
                ScaleKind::MinorPentatonic
            } else {
                ScaleKind::MajorPentatonic
            }
        }
        _ if minor => ScaleKind::Minor,
        _ => ScaleKind::Major,
    }
}

/// Set generated track faders below max, with a simple role balance.
pub fn balance_ensemble_levels(project: &mut Project, roles: &[(usize, TrackRole)]) {
    project.master_volume = GENERATE_MASTER_LEVEL;

    let mut seen = [0usize; 4];
    for &(t, role) in roles {
        let dup = seen[role as usize];
        seen[role as usize] += 1;
        // Stereo spread only — keep kick/bass centered, fan pads/leads L/R.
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
            track.volume = generate_track_level(role, dup);
            track.controls.pan = pan.clamp(-0.55, 0.55);
            track.controls.tone_gain = 1.0;
            match role {
                TrackRole::Harmony => {
                    track.controls.brightness = 0.40;
                    track.controls.cutoff = 0.45;
                    track.controls.resonance = 0.08;
                }
                TrackRole::Bass => {
                    track.controls.brightness = 0.40;
                    track.controls.cutoff = 0.45;
                    track.controls.resonance = 0.05;
                }
                TrackRole::Melody if dup > 0 => {
                    track.controls.brightness = 0.52;
                    track.controls.cutoff = 0.52;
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
        // Blank sessions park Standard Kit on track 3; role_plan may map that
        // slot to Melody/Harmony — never leave a kit on a non-drums role, and
        // never leave a kit on orchestral drums (timpani only).
        let stray_kit = current_kind == Some(InstrumentKind::DrumKit)
            && (role != TrackRole::Drums || orchestral);
        let wrong_drums = role == TrackRole::Drums
            && (orchestral || current_kind != Some(InstrumentKind::DrumKit));
        if reinstrument || wrong_drums || stray_kit || current_kind.is_none() {
            if let Some(inst) = instrument_for(project, genre, role, style, dup, rng, &used) {
                let _ = project.assign_instrument(t, inst);
                if role != TrackRole::Drums {
                    used.push(inst);
                }
            }
        }
        // Concert styles must never keep a GM drum kit on the drums role.
        if orchestral && role == TrackRole::Drums {
            let still_kit = project.tracks[t]
                .instrument
                .and_then(|id| project.instrument(id))
                .is_some_and(|i| i.kind == InstrumentKind::DrumKit);
            if still_kit {
                if let Some(inst) = pick_named(
                    project,
                    &["Timpani Orch", "Timpani Orch Live", "Timpani"],
                    rng,
                    Some(InstrumentKind::MelodicSf),
                    &[],
                ) {
                    let _ = project.assign_instrument(t, inst);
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
    apply_generate_headroom(project, genre);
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
        Section::Build | Section::Pre => [0xff, 0xd1, 0x6e],
        Section::Pass(n) => {
            let t = (n as u32).min(7);
            [(0x4d + t * 0x1c) as u8, (0x7c - t * 0x0d) as u8, (0xff - t * 0x07) as u8]
        }
    }
}

/// Zimmer "cathartic ostinato": which roles play in each pass. Layers join one by one
/// until the peak; the break and coda strip back to the solo piano theme.
fn layer_active(sec: Section, role: TrackRole, dup: usize) -> bool {
    match sec {
        Section::Pass(n) => {
            let n = n as usize;
            match role {
                TrackRole::Harmony => n >= [0, 1, 3, 5][dup.min(3)],
                TrackRole::Melody => n >= [0, 2, 4][dup.min(2)],
                TrackRole::Bass => n >= if dup == 0 { 0 } else { 4 },
                TrackRole::Drums => n >= 4,
            }
        }
        _ => dup == 0 && matches!(role, TrackRole::Harmony | TrackRole::Melody),
    }
}

/// Generate a full song into the project: scenes per section + arrangement.
/// With `surprise`, picks a random style and key first (written back to `state`).
pub fn apply_generate_song(
    project: &mut Project,
    state: &mut SongState,
    surprise: bool,
) -> Result<String, String> {
    project.merge_factory_instruments();
    let mut rng = Rng::new(state.seed ^ 0x5049_4E47);
    if surprise {
        let styles: Vec<GenerateStyle> = GenerateStyle::all().collect();
        let pieces: Vec<GenerateStyle> =
            styles.iter().copied().filter(|s| piece_for(*s).is_some()).collect();
        // A dozen composed styles among hundreds of grooves would hardly ever come up.
        let pool = if rng.chance(0.2) { &pieces } else { &styles };
        state.style = *rng.pick(pool);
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
        state.scale = surprise_scale(genre, minor, &mut rng);
    }
    let minor = state.scale.is_minor();
    let key = state.root % 12;
    let scale = state.scale;
    if let Some((kind, chamber)) = piece_for(style) {
        return Ok(write_piece(project, state, kind, chamber, key, minor, &mut rng));
    }
    project.beats_per_bar = 4.0;
    let mut progs = pick_song_progressions(genre, minor, &mut rng);
    let (form, form_name) = song_form(genre, style, &mut rng);
    let cathartic = form.iter().any(|(s, _)| matches!(s, Section::Pass(_)));
    let form = if cathartic {
        // One module for the whole cue: every pass, the break and the coda share it.
        let module = progs[0].clone();
        progs = [module.clone(), module.clone(), module];
        let bars = progs[0].len().clamp(4, 8);
        form.into_iter().map(|(s, _)| (s, bars)).collect()
    } else {
        align_form_to_phrases(shape_form_bars(form, genre, &mut rng), &progs, genre)
    };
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

    // One scene per section statement. The first verse and a later verse are
    // different scenes, so the return can add a counter-line instead of looping
    // the identical clip. A returning chorus keeps the hook but decorates it.
    let mut unique: Vec<(Section, usize, u8)> = Vec::new();
    let mut seen = [0u8; 32];
    let mut cues: Vec<(Section, usize, u8)> = Vec::new();
    for &(sec, bars) in &form {
        let idx = sec.seed_id() as usize;
        let restates = matches!(
            sec,
            Section::Verse
                | Section::Chorus
                | Section::Hook
                | Section::Drop
                | Section::A
                | Section::B
                | Section::Head
        );
        let statement = if orchestral || cathartic || !restates {
            0
        } else {
            seen[idx].min(2)
        };
        seen[idx] = seen[idx].saturating_add(1);
        cues.push((sec, bars, statement));
        if !unique.iter().any(|(s, _, st)| *s == sec && *st == statement) {
            unique.push((sec, bars, statement));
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
    for w in cues.windows(2) {
        if w[0].0 != w[1].0 || w[0].2 != w[1].2 {
            if let Some(i) = unique.iter().position(|(s, _, st)| *s == w[0].0 && *st == w[0].2) {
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
    for (si, &(sec, bars, statement)) in unique.iter().enumerate() {
        let chords = section_progression(sec, bars, &progs, genre, minor);
        let chord_names: Vec<String> = chords.iter().take(12).map(|c| c.name(key)).collect();
        let (dyn_start, dyn_end) = if cathartic && sec == Section::Coda {
            (Dynamic::P, Dynamic::Pp)
        } else {
            section_dynamics(sec, genre, statement)
        };
        let crescendo = dyn_end > dyn_start;
        let shaped = true;
        let label = statement_label(sec, statement);
        if let Some(scene) = project.scenes.get_mut(si) {
            scene.name = format!("{} · {} · {}", label, dynamics_label(dyn_start, dyn_end), chord_names.join(" "));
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
            let theme_sec = if cathartic && matches!(sec, Section::Pass(_) | Section::Break | Section::Coda) {
                Section::Pass(0)
            } else {
                sec
            };
            let return_verse = statement > 0 && theme_sec == Section::Verse;
            let material = (match theme_sec {
                Section::Pass(_) => 0x7a55,
                s => s.material().seed_id() + 1,
            })
            .wrapping_mul(0x9E37_79B9)
                ^ if return_verse { 0xA5A5_1234 } else { 0 };
            let mut part_rng = Rng::new(seed_base ^ material ^ (t as u32).wrapping_mul(0x85EB_CA6B));
            let name = format!("{} {}", statement_label(sec, statement), role_label(role, orchestral));
            let active = if cathartic {
                layer_active(sec, role, dup)
            } else if orchestral {
                true
            } else {
                band_layer_active(sec, role, dup, statement)
            };
            let clip = if !active {
                None
            } else {
                match role {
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
                    .then(|| mono_clip(name, inst, render_bass(&chords, key, genre, (sec.energy() + statement.min(1)).min(4), &mut part_rng), color)),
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
                TrackRole::Melody => theme_sec.melody().map(|shape| {
                    let mut part = render_melody(&chords, key, genre, scale, shape, &mut part_rng);
                    if statement > 0 && !return_verse {
                        embellish(&mut part, statement, sec.energy() >= 3, &mut part_rng);
                    }
                    // A second melody track answers an octave down.
                    if dup > 0 {
                        for n in part.notes.iter_mut().filter(|n| **n != 0) {
                            *n = n.saturating_sub(12);
                        }
                    }
                    mono_clip(name, inst, part, color)
                }),
                }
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
    if cathartic {
        learn("tonic pedal bass");
        learn("melody on chord tones, never the root");
        learn("break to solo piano");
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
    for &(sec, bars, statement) in &cues {
        let si = unique
            .iter()
            .position(|(s, _, st)| *s == sec && *st == statement)
            .unwrap_or(0);
        let len = (bars * 4) as f32;
        for &(t, _) in &roles {
            let plays = project.tracks[t].clips.get(si).map(|c| !c.is_empty()).unwrap_or(false);
            if plays {
                project.arrangement.add_region(ArrangementRegion::new(
                    t,
                    si,
                    cursor,
                    len,
                    statement_label(sec, statement),
                    section_color(sec),
                ));
            }
        }
        cursor += len;
    }
    project.arrangement.length_beats = cursor;
    project.arrangement_play = true;

    ensure_play_along_track(project, style, state.seed);
    crate::studio::dress_generated_ensemble(project, style);
    let play_voice = play_along_instrument_name(project).unwrap_or_else(|| "Piano".into());

    let total_bars: usize = form.iter().map(|(_, b)| b).sum();
    let form_text: Vec<String> = cues.iter().map(|(s, _, st)| statement_label(*s, *st)).collect();
    let mut msg = format!(
        "Random song · {} tracks + Play Along ({}) · {} ({}) · {} {} · {:.0} BPM · {} bars · {}",
        roles.len(),
        play_voice,
        style.label(),
        genre.label(),
        NOTE_NAMES[key as usize],
        scale.label(),
        bpm,
        total_bars,
        form_text.join(" - ")
    );
    if !terms.is_empty() {
        msg.push_str(" · Learn: ");
        msg.push_str(&terms.join(", "));
    }
    Ok(msg)
}

/// Vary a tune that comes back: long notes get a pickup into the next one, and
/// the last time round a loud section finishes an octave higher. Borrows only
/// pitches the tune already uses, so it stays in key.
fn embellish(part: &mut Part, statement: u8, loud: bool, rng: &mut Rng) {
    let mut pitches: Vec<u8> = part.notes.iter().copied().filter(|&n| n != 0).collect();
    pitches.sort_unstable();
    pitches.dedup();
    let onsets: Vec<usize> = (0..part.notes.len()).filter(|&i| part.notes[i] != 0).collect();
    for w in onsets.windows(2) {
        let (at, next) = (w[0], w[1]);
        if next - at < 4 || part.holds[at] < 4 || !rng.chance(0.6) {
            continue;
        }
        let (from, to) = (part.notes[at], part.notes[next]);
        let pickup = pitches
            .iter()
            .copied()
            .filter(|&p| p != from && p != to)
            .min_by_key(|&p| p.abs_diff(to) as u32 * 2 + p.abs_diff(from) as u32);
        if let Some(p) = pickup {
            let s = next - 2;
            part.holds[at] = part.holds[at].min((s - at) as u8);
            part.notes[s] = p;
            part.holds[s] = 2;
            part.vels[s] = (part.vels[at] as u32 * 85 / 100) as u8;
        }
    }
    let top = pitches.last().copied().unwrap_or(0);
    if statement >= 2 && loud && top <= 81 {
        let from = part.notes.len() * 3 / 4;
        for n in part.notes[from..].iter_mut().filter(|n| **n != 0) {
            *n += 12;
        }
    }
}

/// Instruments of a composed piece: (track name, sounds to try, level, pan).
type Desk = (&'static str, &'static [&'static str], f32, f32);

const SOLO_PIANO: &[Desk] = &[
    ("Right Hand", &["Grand Piano", "Acoustic Grand Piano"], 0.96, 0.10),
    ("Left Hand", &["Grand Piano", "Acoustic Grand Piano"], 0.76, -0.10),
    ("Left Hand Low", &["Grand Piano", "Acoustic Grand Piano"], 0.84, -0.15),
];
const CHAMBER: &[Desk] = &[
    ("Solo Violin", &["Solo Violin", "Violin"], 0.76, 0.18),
    ("Piano", &["Grand Piano", "Acoustic Grand Piano"], 0.70, -0.20),
    ("Cellos", &["Solo Cello", "Contrabass"], 0.80, 0.0),
    ("Strings", &["String Section", "String Ensemble 1"], 0.60, 0.30),
    ("Timpani Perc", &["Timpani Orch", "Timpani"], 0.72, 0.0),
];
const CHAMBER_WINDS: &[Desk] = &[
    ("Flute", &["Concert Flute", "Flute"], 0.78, 0.18),
    ("Harpsichord", &["Harpsichord", "Grand Piano"], 0.66, -0.20),
    ("Cellos", &["Solo Cello", "Contrabass"], 0.80, 0.0),
    ("Strings", &["String Section", "String Ensemble 1"], 0.60, 0.30),
    ("Timpani Perc", &["Timpani Orch", "Timpani"], 0.72, 0.0),
];

fn voice_clip(name: String, inst: Option<InstrumentId>, voice: &Voice, beats: f32, color: [u8; 3]) -> Clip {
    let mut clip = Clip::midi_poly(
        name,
        inst.unwrap_or_else(InstrumentId::new),
        voice.steps.clone(),
        color,
    );
    clip.velocities = voice.vels.clone();
    clip.holds = voice.holds.clone();
    clip.length_beats = beats;
    clip
}

/// Write a composed classical piece into the project: one scene per section,
/// laid out in order on the arrangement.
fn write_piece(
    project: &mut Project,
    state: &SongState,
    kind: PieceKind,
    chamber: bool,
    key: u8,
    minor: bool,
    rng: &mut Rng,
) -> String {
    let style = state.style;
    let piece = compose_piece(kind, style.bpm(), key, minor, rng);
    project.set_tempo(piece.bpm);
    project.beats_per_bar = piece.beats_per_bar;

    let desks = match (chamber, kind) {
        (false, _) => SOLO_PIANO,
        (true, PieceKind::Minuet) => CHAMBER_WINDS,
        (true, _) if rng.chance(0.5) => CHAMBER,
        (true, _) => CHAMBER_WINDS,
    };
    let is_band = |t: &nsr_core::Track| t.kind == TrackKind::Midi && t.name != "Play Along";
    let band = |p: &Project| -> Vec<usize> { (0..p.tracks.len()).filter(|&i| is_band(&p.tracks[i])).collect() };
    while band(project).len() < desks.len() {
        project.add_midi_track("Piano");
    }
    while band(project).len() > desks.len() {
        let extra = band(project)[desks.len()];
        if project.remove_track(extra).is_err() {
            break;
        }
    }
    let tracks = band(project);
    project.master_volume = GENERATE_MASTER_LEVEL;
    for (&t, &(name, sounds, level, pan)) in tracks.iter().zip(desks) {
        if let Some(inst) = find_instrument(project, sounds, None) {
            let _ = project.assign_instrument(t, inst);
        }
        let track = &mut project.tracks[t];
        track.name = name.into();
        track.volume = level;
        track.muted = false;
        track.solo = false;
        track.controls = Default::default();
        track.controls.pan = pan;
    }

    while project.scenes.len() < piece.sections.len() {
        let i = project.scenes.len();
        project.scenes.push(nsr_core::Scene::new(format!("Scene {}", i + 1), i));
        for t in &mut project.tracks {
            t.clips.push(Clip::empty(format!("Slot {}", t.clips.len() + 1)));
        }
    }
    for t in &tracks {
        for (i, clip) in project.tracks[*t].clips.iter_mut().enumerate() {
            *clip = Clip::empty(format!("Slot {}", i + 1));
        }
    }

    project.arrangement.clear();
    let mut cursor = 0.0f32;
    let mut keys: Vec<&str> = Vec::new();
    for (si, s) in piece.sections.iter().enumerate() {
        let color = match s.role {
            SectionRole::Theme => [0xb9, 0x67, 0xff],
            SectionRole::Contrast => [0xff, 0x2b, 0xd6],
            SectionRole::Develop => [0x00, 0xf0, 0xff],
            SectionRole::Frame => [0x4d, 0x7c, 0xff],
        };
        if !keys.contains(&s.key.as_str()) {
            keys.push(&s.key);
        }
        let names: Vec<String> = s.chords.iter().take(12).map(|c| c.name(s.tonic)).collect();
        project.scenes[si].name = format!(
            "{} · {} · {} · {}",
            s.label,
            s.key,
            dynamics_label(s.dynamics.0, s.dynamics.1),
            names.join(" ")
        );
        let voices = [&s.melody, &s.inner, &s.bass, &s.strings, &s.timpani];
        let parts = ["Melody", "Accompaniment", "Bass", "Strings", "Timpani"];
        for ((&t, voice), part) in tracks.iter().zip(voices).zip(parts) {
            if voice.is_empty() {
                continue;
            }
            let inst = project.tracks[t].instrument;
            let mut clip = voice_clip(format!("{} {part}", s.label), inst, voice, s.beats, color);
            apply_dynamics(&mut clip.velocities, s.dynamics.0, s.dynamics.1);
            // A real pianissimo vanishes next to the other songs, so pull the
            // quiet end up and keep the contrast between sections.
            for v in clip.velocities.iter_mut().filter(|v| **v > 0) {
                *v = (104.0 + (*v as f32 - 104.0) * 0.58).round() as u8;
            }
            project.tracks[t].clips[si] = clip;
            project
                .arrangement
                .add_region(ArrangementRegion::new(t, si, cursor, s.beats, s.label.clone(), color));
        }
        cursor += s.beats;
    }
    project.arrangement.length_beats = cursor;
    project.arrangement_play = true;

    ensure_play_along_track(project, style, state.seed);
    crate::studio::dress_generated_ensemble(project, style);
    let play_voice = play_along_instrument_name(project).unwrap_or_else(|| "Piano".into());
    let labels: Vec<&str> = piece.sections.iter().map(|s| s.label.as_str()).collect();
    let mut learn = vec![piece.form.clone()];
    learn.extend(piece.learn.iter().map(|t| t.to_string()));
    if keys.len() > 1 {
        learn.push(format!("keys visited: {}", keys.join(", ")));
    }
    format!(
        "Random song · {} tracks + Play Along ({}) · {} · {} {} · {:.0} BPM · {:.0} bars · {} · Learn: {}",
        tracks.len(),
        play_voice,
        style.label(),
        NOTE_NAMES[key as usize],
        if minor { "minor" } else { "major" },
        piece.bpm,
        cursor / piece.beats_per_bar,
        labels.join(" - "),
        learn.join(", ")
    )
}

/// True when at least one scene name ends in a chord list from a generated song.
pub fn song_has_chords(project: &Project, key: u8) -> bool {
    project
        .scenes
        .iter()
        .any(|scene| chords_from_scene_name(&scene.name, key).is_some())
}

/// Write one track that follows the song already in the project.
/// Tempo, scene names, other tracks, and this track's instrument stay as they are.
pub fn apply_generate_part(
    project: &mut Project,
    track: usize,
    role: TrackRole,
    state: &SongState,
) -> Result<String, String> {
    if track >= project.tracks.len() {
        return Err("invalid track".into());
    }
    project.merge_factory_instruments();
    let key = state.root % 12;
    if !song_has_chords(project, key) {
        return Err("no song chords".into());
    }
    let genre = genre_for(state.style);
    let orchestral = genre.is_orchestral();
    let (swing, swing_unit) = swing_for(state.style);
    let inst = project.tracks[track]
        .instrument
        .or_else(|| project.instruments.first().map(|i| i.id))
        .unwrap_or_else(InstrumentId::new);
    let floor = guitar_floor(project, track, genre);
    let scenes = project.scenes.len();
    while project.tracks[track].clips.len() < scenes {
        let i = project.tracks[track].clips.len();
        project.tracks[track]
            .clips
            .push(Clip::empty(format!("Slot {}", i + 1)));
    }

    let mut wrote = 0usize;
    for si in 0..scenes {
        let name = project.scenes[si].name.clone();
        let parsed = chords_from_scene_name(&name, key);
        let bars_hint = scene_bars(project, track, si);
        let chords = match parsed {
            Some(mut chords) => {
                let bars = bars_hint.max(chords.len()).max(1);
                fit_chords(&mut chords, bars);
                chords
            }
            None if role == TrackRole::Drums => {
                let bars = bars_hint.max(1);
                vec![Chord { offset: 0, q: Q::Min }; bars]
            }
            None => {
                if let Some(slot) = project.tracks[track].clips.get_mut(si) {
                    *slot = Clip::empty(format!("Slot {}", si + 1));
                }
                continue;
            }
        };
        let energy = scene_energy(&name);
        let shape = scene_shape(&name);
        let mut rng = Rng::new(
            state
                .seed
                .wrapping_add((si as u32).wrapping_mul(0x9E37_79B9))
                ^ (track as u32).wrapping_mul(0x85EB_CA6B),
        );
        let label = format!("{} {}", scene_label(&name), role_label(role, orchestral));
        let color = [0xb9, 0x67, 0xff];
        let clip = match role {
            TrackRole::Drums if orchestral => {
                let part = render_timpani(&chords, key, genre, energy, false, &mut rng);
                Some(poly_clip(label, inst, part, color))
            }
            TrackRole::Drums => {
                let crash = energy >= 3;
                let part = render_drums(state.style, chords.len(), DrumLevel::Full, crash, true, &mut rng);
                Some(poly_clip(label, inst, part, color))
            }
            TrackRole::Bass => {
                let part = render_bass(&chords, key, genre, energy, &mut rng);
                Some(mono_clip(label, inst, part, color))
            }
            TrackRole::Harmony if orchestral => {
                let part = render_texture(&chords, key, Texture::Sustain, energy, &mut rng);
                Some(poly_clip(label, inst, part, color))
            }
            TrackRole::Harmony => {
                let mut part = render_harmony(&chords, key, genre, energy.min(3), &mut rng);
                if let Some(floor) = floor {
                    retune_poly(&mut part, floor);
                }
                Some(poly_clip(label, inst, part, color))
            }
            TrackRole::Melody => {
                let part = render_melody(&chords, key, genre, state.scale, shape, &mut rng);
                Some(mono_clip(label, inst, part, color))
            }
        };
        if let (Some(mut clip), Some(slot)) = (clip, project.tracks[track].clips.get_mut(si)) {
            clip.length_beats = (chords.len() * 4) as f32;
            clip.swing = swing;
            clip.swing_unit = swing_unit;
            *slot = clip;
            wrote += 1;
        }
    }

    place_part_on_arrangement(project, track);
    crate::studio::dress_generated_track(project, track, role, state.style);
    let track_name = project.tracks[track].name.clone();
    Ok(format!(
        "{} on \"{}\", matching the song · {} {} · kept the instrument",
        role.label(),
        track_name,
        NOTE_NAMES[key as usize],
        state.scale.label()
    ) + &format!(" · {wrote} scenes"))
}

fn guitar_floor(project: &Project, track: usize, genre: Genre) -> Option<u8> {
    let inst = project
        .tracks
        .get(track)
        .and_then(|t| t.instrument)
        .and_then(|id| project.instrument(id))?;
    let name = inst.name.to_ascii_lowercase();
    if name.contains("8-string") {
        return Some(30);
    }
    if name.contains("7-string") {
        return Some(35);
    }
    if !(24..=30).contains(&inst.sf_program) && !name.contains("guitar") {
        return None;
    }
    if matches!(genre, Genre::Djent | Genre::PercMetal) {
        Some(30)
    } else if matches!(
        genre,
        Genre::Metal | Genre::NuMetal | Genre::ModalMetal
    ) || name.contains("metal")
        || name.contains("high-gain")
        || name.contains("distortion")
    {
        Some(35)
    } else {
        None
    }
}

fn retune_poly(part: &mut PolyPart, floor: u8) {
    for step in &mut part.steps {
        if step.is_empty() {
            continue;
        }
        let low = *step.iter().min().unwrap();
        let mut shift = 0i16;
        while low as i16 - shift >= floor as i16 + 12 {
            shift += 12;
        }
        while low as i16 - shift < floor as i16 {
            shift -= 12;
        }
        if shift == 0 {
            continue;
        }
        for note in step.iter_mut() {
            let next = *note as i16 - shift;
            *note = next.clamp(1, 127) as u8;
        }
    }
}

fn scene_bars(project: &Project, track: usize, scene: usize) -> usize {
    project
        .tracks
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != track)
        .filter_map(|(_, t)| t.clips.get(scene))
        .filter(|clip| !clip.is_empty())
        .map(|clip| (clip.length_beats / 4.0).round().max(1.0) as usize)
        .max()
        .unwrap_or(1)
}

fn fit_chords(chords: &mut Vec<Chord>, bars: usize) {
    if chords.is_empty() {
        return;
    }
    let source = chords.clone();
    while chords.len() < bars {
        chords.push(source[chords.len() % source.len()]);
    }
}

fn scene_energy(name: &str) -> u8 {
    let n = name.to_ascii_lowercase();
    if n.contains("chorus") || n.contains("drop") || n.contains("hook") || n.contains("solo") {
        3
    } else if n.contains("intro") || n.contains("outro") || n.contains("break") {
        1
    } else {
        2
    }
}

fn scene_shape(name: &str) -> MelodyShape {
    let n = name.to_ascii_lowercase();
    if n.contains("chorus") || n.contains("hook") || n.contains("drop") {
        MelodyShape::Chorus
    } else if n.contains("bridge") || n.contains("break") {
        MelodyShape::Bridge
    } else if n.contains("solo") {
        MelodyShape::Solo
    } else {
        MelodyShape::Verse
    }
}

fn scene_label(name: &str) -> &str {
    name.split(" · ").next().unwrap_or(name)
}

fn place_part_on_arrangement(project: &mut Project, track: usize) {
    if project.arrangement.regions.is_empty() {
        return;
    }
    let mut counts = vec![0usize; project.tracks.len()];
    for region in &project.arrangement.regions {
        if let Some(slot) = counts.get_mut(region.track) {
            *slot += 1;
        }
    }
    let donor = counts
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != track)
        .max_by_key(|(_, n)| *n)
        .map(|(i, _)| i);
    let Some(donor) = donor else {
        return;
    };
    if counts[donor] == 0 {
        return;
    }
    let copied: Vec<ArrangementRegion> = project
        .arrangement
        .regions
        .iter()
        .filter(|region| region.track == donor)
        .cloned()
        .collect();
    project.arrangement.regions.retain(|region| region.track != track);
    for mut region in copied {
        let plays = project
            .tracks
            .get(track)
            .and_then(|t| t.clips.get(region.scene))
            .is_some_and(|clip| !clip.is_empty());
        if plays {
            region.track = track;
            project.arrangement.regions.push(region);
        }
    }
}

fn chords_from_scene_name(name: &str, key: u8) -> Option<Vec<Chord>> {
    let tail = name.rsplit(" · ").next().unwrap_or(name);
    let tail = tail.split(" — ").next().unwrap_or(tail).trim();
    let mut chords = Vec::new();
    for token in tail.split_whitespace() {
        if let Some(chord) = parse_chord_token(token, key) {
            chords.push(chord);
        }
    }
    if chords.is_empty() {
        None
    } else {
        Some(chords)
    }
}

fn parse_chord_token(token: &str, key: u8) -> Option<Chord> {
    let bytes = token.as_bytes();
    let letter = *bytes.first()?;
    let mut pc = match letter.to_ascii_uppercase() {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        _ => return None,
    };
    let mut i = 1;
    if let Some(acc) = bytes.get(i) {
        if *acc == b'#' {
            pc = (pc + 1) % 12;
            i += 1;
        } else if *acc == b'b' {
            pc = (pc + 11) % 12;
            i += 1;
        }
    }
    let suffix = &token[i..];
    let q = match suffix {
        "" => Q::Maj,
        "m" => Q::Min,
        "dim" => Q::Dim,
        "aug" => Q::Aug,
        "sus2" => Q::Sus2,
        "sus4" => Q::Sus4,
        "maj7" => Q::Maj7,
        "m7" => Q::Min7,
        "7" => Q::Dom7,
        "m7b5" => Q::HalfDim,
        "dim7" => Q::Dim7,
        "6" => Q::Maj6,
        "m6" => Q::Min6,
        "add9" => Q::Add9,
        "maj9" => Q::Maj9,
        "m9" => Q::Min9,
        "9" => Q::Dom9,
        "13" => Q::Dom13,
        "7sus4" => Q::Dom7Sus4,
        "7b9" => Q::Dom7b9,
        _ => return None,
    };
    Some(Chord {
        offset: (pc + 12 - key % 12) % 12,
        q,
    })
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
    use crate::theory::STEPS_PER_BAR;
    use super::*;

    #[test]
    fn random_song_builds_scenes_and_arrangement() {
        for seed in [1u32, 42, 777, 9001] {
            let mut project = Project::blank();
            let mut state = SongState {
                seed,
                ..SongState::default()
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
            let solo_piano = matches!(piece_for(state.style), Some((_, false)));
            assert_eq!(has_drums, !solo_piano, "{msg}");
        }
    }

    #[test]
    fn composed_pieces_fill_the_project() {
        for style in GenerateStyle::all().filter(|s| piece_for(*s).is_some()) {
            for seed in [5u32, 6, 7] {
                let mut project = Project::blank();
                let mut state = SongState { seed, style, ..SongState::default() };
                let msg = apply_generate_song(&mut project, &mut state, false).expect("piece");
                let a = &project.arrangement;
                assert!(!a.regions.is_empty(), "{msg}");
                // The mobile timeline is laid out in blocks of four beats.
                assert!(a.regions.iter().all(|r| r.length_beats % 4.0 == 0.0), "{msg}");
                let mut starts: Vec<u32> = a.regions.iter().map(|r| r.start_beats as u32).collect();
                starts.dedup();
                assert!(starts.len() >= 4, "{msg}: too few sections");
                let secs = a.length_beats * 60.0 / project.tempo_bpm;
                assert!((40.0..=420.0).contains(&secs), "{msg}: {secs:.0} s");
                for t in project.tracks.iter().filter(|t| t.name != "Play Along") {
                    assert!(t.clips.iter().any(|c| !c.is_empty()), "{msg}: {} is silent", t.name);
                }
            }
        }
        // The next song in another style is back in 4/4.
        let mut project = Project::blank();
        let waltz = GenerateStyle::all().find(|s| s.label() == "Chopin Waltz").unwrap();
        let mut state = SongState { seed: 3, style: waltz, ..SongState::default() };
        apply_generate_song(&mut project, &mut state, false).unwrap();
        assert_eq!(project.beats_per_bar, 3.0);
        state.style = GenerateStyle::all().find(|s| genre_for(*s) == Genre::Pop).unwrap();
        apply_generate_song(&mut project, &mut state, false).unwrap();
        assert_eq!(project.beats_per_bar, 4.0);
    }

    #[test]
    fn later_choruses_change_the_tune() {
        let style = GenerateStyle::all().find(|s| genre_for(*s) == Genre::Pop).unwrap();
        let (mut returns, mut varied) = (0, 0);
        for seed in 1..=30u32 {
            let mut project = Project::blank();
            let mut state = SongState { seed, style, ..SongState::default() };
            apply_generate_song(&mut project, &mut state, false).unwrap();
            let at = |label: &str| project.scenes.iter().position(|s| s.name.starts_with(label));
            let (Some(first), Some(second)) = (at("Chorus ·"), at("Chorus 2")) else { continue };
            returns += 1;
            varied += project
                .tracks
                .iter()
                .any(|t| t.clips[first].name.contains("Lead") && t.clips[first].notes != t.clips[second].notes)
                as usize;
        }
        assert!(returns >= 5 && varied * 10 >= returns * 8, "{varied} of {returns} returns differ");
    }

    #[test]
    fn no_band_track_stays_silent_all_song() {
        for style in GenerateStyle::all().step_by(5) {
            let mut project = Project::blank();
            let mut state = SongState { seed: 77, style, ..SongState::default() };
            let msg = apply_generate_song(&mut project, &mut state, false).unwrap();
            for t in project.tracks.iter().filter(|t| t.kind == TrackKind::Midi && t.name != "Play Along") {
                // Minimalist and Impressionist scores leave the timpani out on purpose.
                let heard = t.clips.iter().any(|c| !c.is_empty()) || t.name.contains("Timpani");
                assert!(heard, "{msg}: {} is silent", t.name);
            }
        }
    }

    // Audio smoke tests stay in nsr-ui (needs nsr-audio).

    #[test]
    fn play_along_voice_fits_style() {
        let mut voices = std::collections::HashSet::new();
        for style in GenerateStyle::all() {
            let mut project = Project::blank();
            let mut state = SongState {
                seed: 31,
                style,
                ..SongState::default()
            };
            let msg = apply_generate_song(&mut project, &mut state, false).expect("song");
            let play = project
                .tracks
                .iter()
                .find(|t| t.name == "Play Along")
                .expect("Play Along track");
            let inst = play
                .instrument
                .and_then(|id| project.instrument(id))
                .unwrap_or_else(|| panic!("{msg}: Play Along has no instrument"));
            assert_ne!(inst.kind, InstrumentKind::DrumKit, "{msg}: drum kit on Play Along");
            assert!(msg.contains(&format!("Play Along ({})", inst.name)), "{msg}");
            voices.insert(inst.name.clone());
        }
        assert!(voices.len() >= 8, "Play Along voices barely vary: {voices:?}");
    }

    #[test]
    fn song_balances_levels_and_arms_play_along() {
        let mut project = Project::blank();
        let mut state = SongState {
            seed: 77,
            ..SongState::default()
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
            (project.tracks[play].volume - 0.72).abs() < 0.001,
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
                t.volume < 0.95 && t.volume > 0.5,
                "{} volume {} should sit under unity",
                t.name,
                t.volume
            );
        }
        assert!(
            band.iter().any(|t| (t.volume - band[0].volume).abs() > 0.02),
            "generated faders should not all share one level"
        );
        assert!(
            (project.master_volume - GENERATE_MASTER_LEVEL).abs() < 0.001,
            "master {} should be generate level {}",
            project.master_volume,
            GENERATE_MASTER_LEVEL
        );
    }

    #[test]
    fn song_instruments_follow_style_and_vary() {
        // Same seed, different styles → different lead/harmony character.
        let mut jazz = Project::blank();
        let mut jazz_state = SongState {
            seed: 42,
            style: GenerateStyle::named("Swing Jazz").unwrap(),
            ..SongState::default()
        };
        apply_generate_song(&mut jazz, &mut jazz_state, false).expect("jazz");

        let mut edm = Project::blank();
        let mut edm_state = SongState {
            seed: 42,
            style: GenerateStyle::named("Future Bass").unwrap_or_else(|| {
                GenerateStyle::named("House").expect("house")
            }),
            ..SongState::default()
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
        let mut again_state = SongState {
            seed: 99,
            style: edm_state.style,
            ..SongState::default()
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
    fn balance_keeps_all_faders_on_default() {
        let roles: Vec<_> = (0..12)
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

        let mut project = Project::blank();
        while project.tracks.len() < 12 {
            project.add_midi_track(format!("T{}", project.tracks.len()));
        }
        balance_ensemble_levels(&mut project, &roles);

        for (i, t) in project.tracks.iter().enumerate() {
            let role = roles.iter().find(|(idx, _)| *idx == i).map(|(_, r)| *r);
            if let Some(role) = role {
                assert!(t.volume < 0.95, "{} volume {} maxed", t.name, t.volume);
                assert!(t.volume > 0.5, "{} volume {}", t.name, t.volume);
                let _ = role;
            }
        }
        assert!((project.master_volume - GENERATE_MASTER_LEVEL).abs() < 0.001);
        // Stereo spread still fans pads/leads off-center.
        let pans: Vec<_> = project.tracks.iter().map(|t| t.controls.pan).collect();
        assert!(
            pans.iter().any(|p| p.abs() > 0.1),
            "expected some stereo spread, got {pans:?}"
        );
    }

    #[test]
    fn every_concert_style_writes_an_orchestral_song() {
        let concert: Vec<GenerateStyle> = GenerateStyle::all()
            .filter(|s| genre_for(*s).is_orchestral())
            .collect();
        assert!(concert.len() >= 10, "only {} concert styles", concert.len());
        for style in concert {
            let mut project = Project::blank();
            let mut state = SongState {
                seed: 99,
                style,
                ..SongState::default()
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
            if label == "Classical Sonata" {
                assert!(
                    (project.tempo_bpm - 108.0).abs() <= 4.0,
                    "sonata tempo {} should sit near 108, not house tempo",
                    project.tempo_bpm
                );
                let timp = project.tracks.iter().find_map(|t| {
                    t.instrument.and_then(|id| project.instrument(id)).filter(|i| i.name.contains("Timpani"))
                });
                let timp = timp.expect("sonata timpani");
                assert_eq!(timp.kind, InstrumentKind::MelodicSf, "{}", timp.name);
                assert_eq!(timp.sf_program, 47, "{}", timp.name);
            }
        }
    }

    #[test]
    fn concert_song_shapes_dynamics() {
        let mut project = Project::blank();
        let mut state = SongState {
            seed: 7,
            style: GenerateStyle::named("Epic Orchestral").unwrap(),
            ..SongState::default()
        };
        let msg = apply_generate_song(&mut project, &mut state, false).expect("song");
        assert!(msg.contains("crescendo") && msg.contains("ostinato"), "{msg}");
        // The Build scene is marked with a crescendo and gets louder across the clip.
        let si = project
            .scenes
            .iter()
            .position(|s| s.name.contains("cresc."))
            .expect("crescendo scene");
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
    fn cinematic_ostinato_adds_a_layer_each_pass() {
        let mut project = Project::blank();
        let mut state = SongState {
            seed: 21,
            style: GenerateStyle::named("Cinematic Ostinato").unwrap(),
            root: 9,
            scale: crate::ScaleKind::Minor,
            ..SongState::default()
        };
        let msg = apply_generate_song(&mut project, &mut state, false).expect("song");
        assert!(msg.contains("Cathartic ostinato"), "{msg}");
        let layers = |si: usize| project.tracks.iter().filter(|t| !t.clips[si].is_empty()).count();
        let pass_scenes: Vec<usize> = (0..project.scenes.len())
            .filter(|&i| project.scenes[i].name.starts_with("Layer"))
            .collect();
        assert_eq!(pass_scenes.len(), 8, "{msg}");
        let counts: Vec<usize> = pass_scenes.iter().map(|&i| layers(i)).collect();
        assert!(counts.windows(2).all(|w| w[0] <= w[1]), "layers shrink: {counts:?}");
        assert!(counts[7] > counts[0], "no accumulation: {counts:?}");
        let brk = project.scenes.iter().position(|s| s.name.starts_with("Breakdown")).expect("break");
        assert!(layers(brk) < counts[7], "break should strip back");
    }

    #[test]
    fn random_song_changes_form_across_seeds() {
        let style = GenerateStyle::named("Game Orchestral").unwrap();
        let form_of = |seed: u32| {
            let mut project = Project::blank();
            let mut state = SongState {
                seed,
                style,
                ..SongState::default()
            };
            apply_generate_song(&mut project, &mut state, false).expect("song");
            project
                .scenes
                .iter()
                .map(|s| s.name.split('·').next().unwrap_or("").trim().to_string())
                .collect::<Vec<_>>()
        };
        let forms: std::collections::HashSet<Vec<String>> = (1..24).map(form_of).collect();
        assert!(
            forms.len() >= 3,
            "Game Orchestral kept one form across seeds: {forms:?}"
        );
    }

    #[test]
    fn band_songs_keep_phrase_lengths_and_restate_sections() {
        for seed in [1u32, 2, 7, 11, 42] {
            let mut project = Project::blank();
            let mut state = SongState {
                seed,
                style: GenerateStyle::named("Pop").unwrap(),
                ..SongState::default()
            };
            let msg = apply_generate_song(&mut project, &mut state, false).expect("song");
            let mut spans: Vec<(String, i32)> = Vec::new();
            let mut regions = project.arrangement.regions.clone();
            regions.sort_by(|a, b| a.start_beats.partial_cmp(&b.start_beats).unwrap());
            for r in &regions {
                let bars = (r.length_beats / 4.0).round() as i32;
                if spans.last().map(|(n, _)| n != &r.name).unwrap_or(true) {
                    spans.push((r.name.clone(), bars));
                }
            }
            assert!(!spans.is_empty(), "{msg}");
            for (name, bars) in &spans {
                if name.starts_with("Pre-Chorus") {
                    assert_eq!(*bars, 4, "{msg}: {name} should be a 4-bar lift");
                } else if name.starts_with("Intro") || name.starts_with("Outro") {
                    assert!(*bars >= 4, "{msg}: {name} collapsed to {bars} bars");
                } else {
                    assert!(
                        *bars >= 8 && bars % 4 == 0,
                        "{msg}: {name} is {bars} bars, not a whole phrase"
                    );
                }
            }
            let chorus_bars: Vec<i32> = spans
                .iter()
                .filter(|(n, _)| n.starts_with("Chorus"))
                .map(|(_, b)| *b)
                .collect();
            if chorus_bars.len() >= 2 {
                assert!(
                    chorus_bars.iter().all(|b| *b == chorus_bars[0]),
                    "{msg}: chorus lengths drifted: {chorus_bars:?}"
                );
            }
        }

        let mut found = None;
        for seed in 1..40u32 {
            let mut project = Project::blank();
            let mut state = SongState {
                seed,
                style: GenerateStyle::named("Synthwave").unwrap(),
                ..SongState::default()
            };
            let msg = apply_generate_song(&mut project, &mut state, false).expect("song");
            if project.scenes.iter().any(|s| s.name.starts_with("Verse 2")) {
                found = Some((project, msg));
                break;
            }
        }
        let (project, msg) = found.expect("a synthwave seed with a second verse");
        let verse = project
            .scenes
            .iter()
            .position(|s| s.name.starts_with("Verse ·"))
            .expect("verse");
        let verse2 = project
            .scenes
            .iter()
            .position(|s| s.name.starts_with("Verse 2"))
            .expect("verse 2");
        let chorus = project
            .scenes
            .iter()
            .position(|s| s.name.starts_with("Chorus ·"))
            .expect("chorus");
        let lead = project
            .tracks
            .iter()
            .position(|t| t.name != "Play Along" && t.clips[verse].name.contains("Lead"))
            .or_else(|| {
                project.tracks.iter().position(|t| {
                    t.clips.get(verse).map(|c| !c.is_empty() && c.name.contains("Lead")).unwrap_or(false)
                })
            });
        let lead = lead.expect("lead track");
        assert_ne!(
            project.tracks[lead].clips[verse].notes, project.tracks[lead].clips[verse2].notes,
            "{msg}: second verse reused the first verse melody"
        );
        let playing = |si: usize| {
            project
                .tracks
                .iter()
                .filter(|t| t.name != "Play Along")
                .filter(|t| t.clips.get(si).map(|c| !c.is_empty()).unwrap_or(false))
                .count()
        };
        assert!(
            playing(chorus) >= playing(verse),
            "{msg}: chorus dropped parts that the verse kept"
        );
        if project.tracks.iter().filter(|t| t.name != "Play Along").count() > 4 {
            assert!(
                playing(chorus) > playing(verse),
                "{msg}: chorus should bring in more of the band than the verse ({} vs {})",
                playing(chorus),
                playing(verse)
            );
        }
    }

    #[test]
    fn nu_metal_and_djent_songs_generate() {
        for label in [
            "Nu Metal",
            "Alt Metal",
            "Rap Metal",
            "Nu Metal Groove",
            "Djent",
            "Prog Djent",
            "Modern Metal",
            "Percussive Metal",
            "Percussive Metal Drive",
            "Modal Alt Metal",
            "Modal Alt Metal Drive",
        ] {
            let mut project = Project::blank();
            let mut state = SongState {
                seed: 11,
                style: GenerateStyle::named(label).unwrap(),
                ..SongState::default()
            };
            apply_generate_song(&mut project, &mut state, false).unwrap_or_else(|e| panic!("{label}: {e}"));
            assert!(!project.scenes.is_empty(), "{label} wrote no scenes");
            let drum = project.tracks.iter().find(|t| t.name == "Drums").expect("drums");
            let kit = drum
                .instrument
                .and_then(|id| project.instrument(id))
                .map(|i| i.name.as_str())
                .unwrap_or("");
            assert_eq!(kit, "Metal Kit", "{label} drums used {kit}");
            let guitar = project.tracks.iter().find(|t| t.name == "Chords" || t.name.contains("Guitar"));
            let guitar_name = guitar
                .and_then(|t| t.instrument)
                .and_then(|id| project.instrument(id))
                .map(|i| i.name.as_str())
                .unwrap_or("");
            assert_eq!(guitar_name, "High-Gain Guitar", "{label} rhythm guitar used {guitar_name}");
            assert!(
                guitar.is_some_and(|t| {
                    t.device_rack.iter().any(|s| s.plugin.name == "NSR EQ Three")
                        && t.device_rack.iter().any(|s| {
                            s.plugin.name == "NSR Soft Clip"
                                && s.params.iter().any(|(n, v)| n == "Drive" && *v >= 0.4)
                                && s.params.iter().any(|(n, v)| n == "Mix" && *v <= 0.5)
                        })
                }),
                "{label} guitar rack should use a high-gain studio chain"
            );
            let bpm = project.tempo_bpm;
            let home = state.style.bpm();
            assert!(
                (bpm - home).abs() <= 4.0,
                "{label} tempo {bpm} drifted from {home}"
            );
        }
    }

    #[test]
    fn selected_scale_is_written_into_the_song() {
        let mut project = Project::blank();
        let mut state = SongState {
            seed: 21,
            style: GenerateStyle::named("House").unwrap(),
            scale: ScaleKind::Dorian,
            ..SongState::default()
        };
        let msg = apply_generate_song(&mut project, &mut state, false).expect("song");
        assert_eq!(state.scale, ScaleKind::Dorian);
        assert!(msg.contains("Dorian"), "{msg}");
    }

    #[test]
    fn phrygian_melody_uses_the_flat_second() {
        let prog = crate::theory::parse_progression("i bII bVII i");
        let mut saw = false;
        for seed in 1..24 {
            let mut rng = crate::theory::Rng::new(seed);
            let melody = render_melody(
                &prog,
                0,
                Genre::ModalMetal,
                ScaleKind::Phrygian,
                crate::theory::MelodyShape::Chorus,
                &mut rng,
            );
            if melody.notes.iter().any(|&n| n != 0 && n % 12 == 1) {
                saw = true;
                break;
            }
        }
        assert!(saw, "Phrygian melody never used the flat second");
    }

    #[test]
    fn one_track_follows_the_song_and_keeps_its_instrument() {
        let mut project = Project::blank();
        let mut state = SongState {
            seed: 4,
            style: GenerateStyle::named("Djent").unwrap(),
            root: 9,
            scale: ScaleKind::Minor,
        };
        apply_generate_song(&mut project, &mut state, false).expect("song");
        let tempo = project.tempo_bpm;
        let scene_names: Vec<String> = project.scenes.iter().map(|s| s.name.clone()).collect();
        let other_notes = project.tracks[0].clips[0].notes.clone();
        let guitar = project
            .instruments
            .iter()
            .find(|i| i.name == "8-String Guitar")
            .expect("8-string")
            .id;
        let track = project.tracks.len() - 1;
        project.assign_instrument(track, guitar).expect("assign");
        let msg = apply_generate_part(&mut project, track, TrackRole::Harmony, &state).expect("part");
        assert!(msg.contains("matching the song"), "{msg}");
        assert_eq!(project.tempo_bpm, tempo);
        assert_eq!(
            project.scenes.iter().map(|s| s.name.clone()).collect::<Vec<_>>(),
            scene_names
        );
        assert_eq!(project.tracks[track].instrument, Some(guitar));
        assert_eq!(project.tracks[0].clips[0].notes, other_notes);
        let low = project.tracks[track]
            .clips
            .iter()
            .flat_map(|c| c.poly.iter().flatten().copied())
            .filter(|n| *n > 0)
            .min()
            .unwrap_or(127);
        assert!(low <= 42, "8-string part should sit low, got {low}");
    }

    #[test]
    fn metal_harmony_uses_seven_and_eight_string_range() {
        let prog = crate::theory::parse_progression("i bVI bVII i");
        let mut rng = Rng::new(3);
        let seven = render_harmony(&prog, 9, Genre::Metal, 3, &mut rng);
        let eight = render_harmony(&prog, 9, Genre::Djent, 3, &mut rng);
        let low = |part: &PolyPart| {
            part.steps
                .iter()
                .flatten()
                .copied()
                .min()
                .unwrap_or(127)
        };
        assert!(low(&seven) <= 46, "7-string metal low {}", low(&seven));
        assert!(low(&eight) <= 41, "8-string djent low {}", low(&eight));
        assert!(low(&seven) >= 35, "7-string floor {}", low(&seven));
        assert!(low(&eight) >= 30, "8-string floor {}", low(&eight));
    }
}
