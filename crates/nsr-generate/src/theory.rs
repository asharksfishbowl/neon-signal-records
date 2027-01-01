//! Music-theory toolkit for generation.
//!
//! Progressions come from genre banks written in Roman numerals (borrowed and
//! extended chords included), harmony is voice-led, melodies are built from
//! repeated motifs that land chord tones on strong beats, bass lines follow
//! genre idioms with approach notes, and drums get accents, ghost notes, fills
//! and per-style swing. See `research/notes/music-generation-theory.md`.

use crate::grooves::{groove_bar, CLAP, CRASH, HAT_C, HAT_O, KICK, SNARE, TOM_H, TOM_L, TOM_M};
use crate::progressions::{answer_phrase, is_vamp_genre, wide_progression};
use crate::roles::ScaleKind;
use crate::styles::{GenerateStyle, GrooveFamily};

pub const STEPS_PER_BAR: usize = 16;

/// Small deterministic RNG (xorshift) so a seed always gives the same song.
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9) | 1)
    }

    pub fn next(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    pub fn f(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1u32 << 24) as f32
    }

    pub fn range(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() as usize) % n
        }
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.range(items.len())]
    }
}

// ───────────────────────────── Chords ─────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Q {
    Maj,
    Min,
    Dim,
    Aug,
    Sus2,
    Sus4,
    Maj7,
    Min7,
    Dom7,
    HalfDim,
    Dim7,
    Maj6,
    Min6,
    Add9,
    Maj9,
    Min9,
    Dom9,
    Dom13,
    Dom7Sus4,
    Dom7b9,
}

impl Q {
    pub fn intervals(self) -> &'static [u8] {
        match self {
            Q::Maj => &[0, 4, 7],
            Q::Min => &[0, 3, 7],
            Q::Dim => &[0, 3, 6],
            Q::Aug => &[0, 4, 8],
            Q::Sus2 => &[0, 2, 7],
            Q::Sus4 => &[0, 5, 7],
            Q::Maj7 => &[0, 4, 7, 11],
            Q::Min7 => &[0, 3, 7, 10],
            Q::Dom7 => &[0, 4, 7, 10],
            Q::HalfDim => &[0, 3, 6, 10],
            Q::Dim7 => &[0, 3, 6, 9],
            Q::Maj6 => &[0, 4, 7, 9],
            Q::Min6 => &[0, 3, 7, 9],
            Q::Add9 => &[0, 4, 7, 14],
            Q::Maj9 => &[0, 4, 7, 11, 14],
            Q::Min9 => &[0, 3, 7, 10, 14],
            Q::Dom9 => &[0, 4, 7, 10, 14],
            Q::Dom13 => &[0, 4, 10, 14, 21],
            Q::Dom7Sus4 => &[0, 5, 7, 10],
            Q::Dom7b9 => &[0, 4, 7, 10, 13],
        }
    }

    pub fn suffix(self) -> &'static str {
        match self {
            Q::Maj => "",
            Q::Min => "m",
            Q::Dim => "dim",
            Q::Aug => "aug",
            Q::Sus2 => "sus2",
            Q::Sus4 => "sus4",
            Q::Maj7 => "maj7",
            Q::Min7 => "m7",
            Q::Dom7 => "7",
            Q::HalfDim => "m7b5",
            Q::Dim7 => "dim7",
            Q::Maj6 => "6",
            Q::Min6 => "m6",
            Q::Add9 => "add9",
            Q::Maj9 => "maj9",
            Q::Min9 => "m9",
            Q::Dom9 => "9",
            Q::Dom13 => "13",
            Q::Dom7Sus4 => "7sus4",
            Q::Dom7b9 => "7b9",
        }
    }

    pub fn is_minor(self) -> bool {
        self.intervals().get(1) == Some(&3)
    }
}

/// A chord relative to the key: `offset` semitones above the tonic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chord {
    pub offset: u8,
    pub q: Q,
}

pub const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];

impl Chord {
    pub fn root_pc(&self, key: u8) -> u8 {
        (key + self.offset) % 12
    }

    pub fn name(&self, key: u8) -> String {
        format!("{}{}", NOTE_NAMES[self.root_pc(key) as usize], self.q.suffix())
    }

    /// Core chord tones (root, 3rd, 5th, 7th) as pitch classes.
    pub fn core_pcs(&self, key: u8) -> Vec<u8> {
        let r = self.root_pc(key);
        self.q
            .intervals()
            .iter()
            .filter(|&&i| i < 12)
            .map(|&i| (r + i) % 12)
            .collect()
    }

    pub fn third_interval(&self) -> u8 {
        match self.q {
            Q::Sus2 => 2,
            Q::Sus4 | Q::Dom7Sus4 => 5,
            q if q.is_minor() => 3,
            Q::Dim | Q::HalfDim | Q::Dim7 => 3,
            _ => 4,
        }
    }
}

/// Parse a Roman-numeral chord like `bVImaj7`, `ii7`, `V7b9`, `iiø`, `IVadd9`.
/// Uppercase numerals are major-based, lowercase minor-based; accidentals move
/// the root (so `bVII` in a major key is a borrowed chord).
pub fn parse_chord(token: &str) -> Option<Chord> {
    let mut s = token;
    let mut acc: i8 = 0;
    loop {
        if let Some(r) = s.strip_prefix('b') {
            acc -= 1;
            s = r;
        } else if let Some(r) = s.strip_prefix('#') {
            acc += 1;
            s = r;
        } else {
            break;
        }
    }
    const NUMERALS: [(&str, i8); 7] = [
        ("VII", 11),
        ("III", 4),
        ("IV", 5),
        ("VI", 9),
        ("II", 2),
        ("V", 7),
        ("I", 0),
    ];
    for (num, semis) in NUMERALS {
        let Some(head) = s.get(..num.len()) else {
            continue;
        };
        if !head.eq_ignore_ascii_case(num) {
            continue;
        }
        let upper = head.starts_with(|c: char| c.is_ascii_uppercase());
        let q = quality_from_suffix(&s[num.len()..], upper)?;
        return Some(Chord {
            offset: (semis + acc).rem_euclid(12) as u8,
            q,
        });
    }
    None
}

fn quality_from_suffix(suffix: &str, upper: bool) -> Option<Q> {
    Some(match suffix {
        "" => {
            if upper {
                Q::Maj
            } else {
                Q::Min
            }
        }
        "7" => {
            if upper {
                Q::Dom7
            } else {
                Q::Min7
            }
        }
        "9" => {
            if upper {
                Q::Dom9
            } else {
                Q::Min9
            }
        }
        "6" => {
            if upper {
                Q::Maj6
            } else {
                Q::Min6
            }
        }
        "maj7" => Q::Maj7,
        "maj9" => Q::Maj9,
        "add9" => {
            if upper {
                Q::Add9
            } else {
                Q::Min9
            }
        }
        "sus2" => Q::Sus2,
        "sus4" => Q::Sus4,
        "7sus4" => Q::Dom7Sus4,
        "ø" | "m7b5" => Q::HalfDim,
        "o" | "dim" => Q::Dim,
        "o7" => Q::Dim7,
        "+" => Q::Aug,
        "13" => Q::Dom13,
        "7b9" => Q::Dom7b9,
        _ => return None,
    })
}

pub fn parse_progression(text: &str) -> Vec<Chord> {
    text.split_whitespace().filter_map(parse_chord).collect()
}

// ───────────────────────────── Genres ─────────────────────────────

/// Broad songwriting family used to pick progressions, forms and parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Genre {
    Pop,
    Edm,
    Synthwave,
    HipHop,
    Trap,
    RnB,
    Funk,
    Rock,
    Metal,
    NuMetal,
    Djent,
    PercMetal,
    ModalMetal,
    Jazz,
    Blues,
    Reggae,
    Latin,
    Bossa,
    Afro,
    Ambient,
    Country,
    World,
    Classical,
    Baroque,
    Romantic,
    Impressionist,
    Minimalist,
    Cinematic,
}

impl Genre {
    pub fn label(self) -> &'static str {
        match self {
            Genre::Pop => "Pop",
            Genre::Edm => "EDM",
            Genre::Synthwave => "Synthwave",
            Genre::HipHop => "Hip-Hop",
            Genre::Trap => "Trap",
            Genre::RnB => "R&B",
            Genre::Funk => "Funk",
            Genre::Rock => "Rock",
            Genre::Metal => "Metal",
            Genre::NuMetal => "Nu Metal",
            Genre::Djent => "Djent",
            Genre::PercMetal => "Percussive Metal",
            Genre::ModalMetal => "Modal Alt Metal",
            Genre::Jazz => "Jazz",
            Genre::Blues => "Blues",
            Genre::Reggae => "Reggae",
            Genre::Latin => "Latin",
            Genre::Bossa => "Bossa",
            Genre::Afro => "Afro",
            Genre::Ambient => "Ambient",
            Genre::Country => "Country",
            Genre::World => "World",
            Genre::Classical => "Classical",
            Genre::Baroque => "Baroque",
            Genre::Romantic => "Romantic",
            Genre::Impressionist => "Impressionist",
            Genre::Minimalist => "Minimalist",
            Genre::Cinematic => "Cinematic",
        }
    }

    /// How often this genre is written in a minor key (0..1).
    pub fn minor_bias(self) -> f32 {
        match self {
            Genre::Trap
            | Genre::Metal
            | Genre::NuMetal
            | Genre::Djent
            | Genre::PercMetal
            | Genre::ModalMetal
            | Genre::Synthwave => 0.9,
            Genre::Edm | Genre::World => 0.7,
            Genre::HipHop | Genre::RnB | Genre::Latin => 0.55,
            Genre::Ambient | Genre::Funk | Genre::Afro => 0.45,
            Genre::Rock | Genre::Pop | Genre::Jazz | Genre::Bossa | Genre::Classical => 0.35,
            Genre::Reggae => 0.4,
            Genre::Blues | Genre::Country => 0.15,
            Genre::Baroque | Genre::Minimalist => 0.45,
            Genre::Romantic => 0.6,
            Genre::Impressionist => 0.3,
            Genre::Cinematic => 0.75,
        }
    }

    /// Concert-music genres: orchestral instruments, textures, dynamics and forms.
    pub fn is_orchestral(self) -> bool {
        matches!(
            self,
            Genre::Classical
                | Genre::Baroque
                | Genre::Romantic
                | Genre::Impressionist
                | Genre::Minimalist
                | Genre::Cinematic
        )
    }

    /// Inclusive (min, max) MIDI track count that fits the style without over-stacking.
    pub fn ensemble_range(self) -> (usize, usize) {
        match self {
            // Sparse / intimate
            Genre::Jazz | Genre::Blues | Genre::Bossa | Genre::Ambient | Genre::Minimalist => (4, 6),
            Genre::HipHop | Genre::Trap | Genre::RnB | Genre::Funk | Genre::Reggae | Genre::Country => {
                (4, 7)
            }
            // Typical band / electronic stack
            Genre::Pop | Genre::Synthwave | Genre::Edm => (5, 8),
            Genre::Rock
            | Genre::Metal
            | Genre::NuMetal
            | Genre::Djent
            | Genre::PercMetal
            | Genre::ModalMetal
            | Genre::Latin
            | Genre::Afro
            | Genre::World => (5, 9),
            // Concert chamber → mid orchestra
            Genre::Classical | Genre::Baroque | Genre::Impressionist => (6, 12),
            // Big score — only here do we climb toward the high teens
            Genre::Romantic | Genre::Cinematic => (8, 16),
        }
    }
}

pub fn genre_for(style: GenerateStyle) -> Genre {
    let label = style.label();
    let has = |s: &str| label.contains(s);
    if has("Synthwave") {
        return Genre::Synthwave;
    }
    if has("Neo-Soul") || has("UK Garage") || has("Quiet Storm") || has("Slow Jam") || has("New Jack") {
        return Genre::RnB;
    }
    if has("Lo-Fi") || has("Boom-Bap") || has("East Coast") || has("West Coast") {
        return Genre::HipHop;
    }
    if has("Dubstep") || has("Future Bass") || has("Grime") || has("Jersey Club") || has("Footwork") {
        return Genre::Edm;
    }
    if has("Disco")
        || has("City Pop")
        || has("K-Pop")
        || has("J-Pop")
        || has("Bollywood")
        || has("Synth Pop")
        || has("Electropop")
        || has("Dance Pop")
        || has("Hyperpop")
        || has("Eurodance")
    {
        return Genre::Pop;
    }
    if has("Amapiano") || has("Gqom") {
        return Genre::Afro;
    }
    if has("Ballad") {
        return Genre::Pop;
    }
    if has("Baroque") || has("Renaissance") || has("Gregorian") {
        return Genre::Baroque;
    }
    if has("Sonata")
        || has("Scherzo")
        || has("Rondo")
        || has("Classical")
        || has("Minuet")
        || has("Quartet")
        || has("Étude")
        || has("Etude")
        || label == "Choir Hymn"
        || has("Fanfare")
        || label == "March"
        || label == "Waltz"
    {
        return Genre::Classical;
    }
    if has("Opera") {
        return Genre::Romantic;
    }
    if has("Nocturne") || has("Romantic") || has("Chopin") || has("Moonlight") {
        return Genre::Romantic;
    }
    if has("Impressionist") {
        return Genre::Impressionist;
    }
    if has("Minimalist") {
        return Genre::Minimalist;
    }
    if has("Orchestral") || has("Film Score") || has("Cinematic") {
        return Genre::Cinematic;
    }
    if has("Bachata") || has("Merengue") || has("Tango") || has("Reggaeton") || has("Soca") {
        return Genre::Latin;
    }
    if has("Second Line") {
        return Genre::Jazz;
    }
    if has("G-Funk") {
        return Genre::Funk;
    }
    if has("Djent") || label == "Modern Metal" {
        return Genre::Djent;
    }
    if has("Percussive Metal") {
        return Genre::PercMetal;
    }
    if has("Modal Alt Metal") {
        return Genre::ModalMetal;
    }
    if has("Nu Metal") || has("Alt Metal") || has("Rap Metal") {
        return Genre::NuMetal;
    }
    if has("Pop") {
        return Genre::Pop;
    }
    match style.family() {
        GrooveFamily::FourOnFloor
        | GrooveFamily::Techno
        | GrooveFamily::Trance
        | GrooveFamily::DnB
        | GrooveFamily::Breakbeat => Genre::Edm,
        GrooveFamily::Disco => Genre::Pop,
        GrooveFamily::BoomBap => Genre::HipHop,
        GrooveFamily::Trap => Genre::Trap,
        GrooveFamily::Funk => Genre::Funk,
        GrooveFamily::Rock => Genre::Rock,
        GrooveFamily::Metal => Genre::Metal,
        GrooveFamily::Country | GrooveFamily::Polka => Genre::Country,
        GrooveFamily::JazzSwing => Genre::Jazz,
        GrooveFamily::Blues => Genre::Blues,
        GrooveFamily::OneDrop | GrooveFamily::Ska => Genre::Reggae,
        GrooveFamily::Clave32 | GrooveFamily::Clave23 | GrooveFamily::Cumbia => Genre::Latin,
        GrooveFamily::Bossa | GrooveFamily::Samba => Genre::Bossa,
        GrooveFamily::Afrobeat | GrooveFamily::Highlife => Genre::Afro,
        GrooveFamily::Ambient => Genre::Ambient,
        GrooveFamily::March | GrooveFamily::Waltz if label == "March" || label == "Waltz" => {
            Genre::Classical
        }
        GrooveFamily::March | GrooveFamily::Waltz => Genre::World,
        GrooveFamily::Maqsum
        | GrooveFamily::Bhangra
        | GrooveFamily::Aksak7
        | GrooveFamily::Triplet68
        | GrooveFamily::Taiko
        | GrooveFamily::Powwow => Genre::World,
    }
}

/// Swing percent and unit (1 = 16ths, 2 = 8ths) for a style.
/// Values follow common MPC / DAW groove settings: house ~52–54 %, boom-bap
/// ~58–62 %, jazz and shuffle ~64–66 % on 8ths, trap and techno straight.
pub fn swing_for(style: GenerateStyle) -> (f32, u8) {
    let label = style.label();
    let has = |s: &str| label.contains(s);
    if has("Deep House") {
        return (55.0, 1);
    }
    if has("Amapiano") {
        return (56.0, 1);
    }
    if has("UK Garage") {
        return (59.0, 1);
    }
    if has("Neo-Soul") {
        return (60.0, 1);
    }
    if has("G-Funk") {
        return (56.0, 1);
    }
    if has("Bebop") || has("Gypsy") {
        return (62.0, 2);
    }
    match style.family() {
        GrooveFamily::BoomBap => (58.0, 1),
        GrooveFamily::Funk => (54.0, 1),
        GrooveFamily::JazzSwing => (65.0, 2),
        GrooveFamily::Blues => (66.0, 2),
        GrooveFamily::Triplet68 => (64.0, 2),
        GrooveFamily::OneDrop => (56.0, 1),
        GrooveFamily::FourOnFloor => (52.0, 1),
        GrooveFamily::Disco => (51.0, 1),
        GrooveFamily::Afrobeat => (55.0, 1),
        GrooveFamily::Highlife => (54.0, 1),
        GrooveFamily::Samba | GrooveFamily::Bossa => (53.0, 1),
        GrooveFamily::Breakbeat => (53.0, 1),
        GrooveFamily::Country => (52.0, 1),
        _ => (50.0, 1),
    }
}

/// Progression banks per genre: (major-key, minor-key). One chord per bar.
fn banks(genre: Genre) -> (&'static [&'static str], &'static [&'static str]) {
    match genre {
        Genre::Pop => (
            &[
                "I V vi IV",
                "vi IV I V",
                "I vi IV V",
                "I IV vi V",
                "IV I V vi",
                "I V vi iii IV I IV V",
                "I iii IV V",
                "Iadd9 V vi7 IVmaj7",
                "IV V iii vi",
                "I V vi iii",
                "I vi ii V I",
                "I IV I V vi IV V I",
                "I iii vi IV I V I I",
            ],
            &[
                "i bVI bIII bVII",
                "i bVII bVI bVII",
                "i iv bVI bVII",
                "i bIII bVII iv",
                "i bVI iv V",
                "bVI bVII i i",
                "i iv V i",
                "i bVI bVII i bIII bVI iv V",
                "i bIII iv bVI",
                "i iv i V",
                "i bVII iv i",
                "bVI iv i V",
            ],
        ),
        Genre::Edm => (
            &[
                "vi IV I V",
                "IV I V vi",
                "I V vi IV I V IV IV",
                "vi vi IV IV I I V V",
                "I IV vi V",
                "ii IV I V",
                "I V IV vi I V IV IV",
                "vi IV ii V I V IV IV",
                "I I IV IV vi vi V V",
            ],
            &[
                "i bVI bIII bVII",
                "i bVII bVI bVII",
                "bVI bVII i i",
                "i v bVI iv",
                "i bIII bVII bVI",
                "i bVI bVII V",
                "i i bVI bVI bIII bIII bVII bVII",
                "i bVI iv bVII i bVI bVII i",
                "i i bVII bVII bVI bVI V V",
            ],
        ),
        Genre::Synthwave => (
            &[
                "I bVII IV IV",
                "vi IV I V",
                "I bVII vi IV",
                "I V bVII IV",
                "I bIII bVII IV",
                "vi bVII I V",
                "I bVI bVII IV I bVII IV I",
                "I V bVI bVII I V IV IV",
            ],
            &[
                "i bVI bIII bVII",
                "i bVII bVI V",
                "i bVImaj7 bIIImaj7 bVII",
                "i iv bVII bIII",
                "i bVI iv bVII",
                "i bIII IV bVI",
                "i bVII i bVI",
                "i bVI i bVII i iv bVII i",
                "i bVI bVII bIII",
                "i iv bVI i",
                "i bIII bVI bVII",
                "i bVII bIII bVI",
            ],
        ),
        Genre::HipHop => (
            &[
                "ii7 V7 Imaj7 vi7",
                "Imaj7 IVmaj7",
                "IVmaj7 iii7 ii7 Imaj7",
                "ii9 V9 Imaj9 Imaj9",
                "vi7 ii7 V7 Imaj7",
                "Imaj7 vi7 IV7 V7",
                "ii7 ii7 V7 V7 Imaj7 Imaj7 vi7 vi7",
                "Imaj7 iii7 vi7 IVmaj7 ii7 V7 Imaj7 Imaj7",
            ],
            &[
                "i7 iv7",
                "i9 iv9 bVIImaj7 bIIImaj7",
                "i7 bVImaj7 v7 iv7",
                "i7 i7 bVImaj7 V7",
                "iiø V7b9 i7 i7",
                "i7 bVII7 bVImaj7 V7",
                "i7 iv7 i7 V7",
                "i7 i7 iv7 iv7 V7 V7 i7 i7",
            ],
        ),
        Genre::Trap => (
            &[
                "vi IV",
                "vi IV I V",
                "I vi",
                "vi bVII",
                "I V vi IV",
                "vi IV vi V",
                "I bVII",
                "vi bVI",
                "I vi IV IV",
            ],
            &[
                "i bVI",
                "i iv",
                "i bII",
                "i bVI iv V",
                "i v",
                "i bVII",
                "i i bVI bVII",
                "i bVI i bII",
                "i i bII bII",
                "i bVII i iv",
            ],
        ),
        Genre::RnB => (
            &[
                "Imaj9 vi9 ii9 V13",
                "IVmaj9 iii7 ii9 Imaj9",
                "ii9 V13 Imaj9 Imaj9",
                "Imaj7 iii7 IVmaj7 V7sus4",
                "vi9 ii9 V7sus4 Imaj9",
                "Imaj9 iii7 vi9 ii9 V13 Imaj9",
                "IVmaj7 V7 iii7 vi7 ii7 V7 Imaj7 Imaj7",
                "Imaj9 Imaj9 IVmaj9 V13",
            ],
            &[
                "i9 iv9",
                "i9 bVImaj7 iv9 V7b9",
                "i9 bVIImaj7 bVImaj7 V7",
                "i9 iv9 V7b9 i9",
                "iiø V7b9 i9 iv9",
                "i9 bVImaj7 bVII7 V7b9",
                "i9 i9 iv9 iv9 V7b9 V7b9 i9 i9",
                "i9 bVIImaj7 iv9 V7b9",
            ],
        ),
        Genre::Funk => (
            &[
                "I7 I7 IV7 I7",
                "I9 IV9",
                "I7 bVII7 IV7 I7",
                "I7 I7 I7 IV7",
                "I9 bVII9 IV9 I9",
                "I7 IV7 I7 V7",
                "I7 I7 bVII7 bVII7 IV7 IV7 I7 I7",
                "I9 I9",
                "I7 bIII7 IV7 I7",
            ],
            &[
                "i7 IV7",
                "i9 IV9",
                "i7 i7 IV7 bVII7",
                "i7 bIII7 IV7 i7",
                "i7 i7 bVII7 IV7",
                "i9 i9 IV9 bVII9",
                "i7 IV7 i7 IV7",
                "i7 i7 bVII7 bVII7 IV7 IV7 i7 i7",
            ],
        ),
        Genre::Rock => (
            &[
                "I bVII IV I",
                "I IV V IV",
                "I V IV IV",
                "I bIII IV I",
                "I IV I V",
                "I bVII bVI bVII",
                "I IV bVII I",
                "I V bVII IV I",
                "I IV bVI bVII",
            ],
            &[
                "i bVII bVI bVII",
                "i bVI bVII i",
                "i iv bVII bIII",
                "i bIII bVII IV",
                "i bVII i IV",
                "i iv i V",
                "i bVI IV i",
                "i bVII IV i i bVI bVII i",
            ],
        ),
        Genre::Metal => (
            &[
                "i bVI bVII i",
                "i bII i bVII",
                "i bVI bIII bVII",
                "i i bII bVI",
                "i bII bIII bII",
                "i V bVI bVII",
                "i bII bVI bII i i bVII i",
                "i i bVI bII",
            ],
            &[
                "i bVI bVII i",
                "i bII i bVII",
                "i bVI bIII bVII",
                "i iv bVI V",
                "i i bII bVI",
                "i bII iv bVII",
                "i V bVI iv bII i",
                "i bIII bII i",
            ],
        ),
        Genre::NuMetal => (
            &[
                "i i bVII i",
                "i bVII i IV",
                "i bVI i bII",
                "i iv bVII i",
                "i bII i i",
                "i bVI bVII i",
                "i i iv bVII",
                "i bVII bVI i",
            ],
            &[
                "i i bVII i",
                "i bVII i IV",
                "i bVI i bII",
                "i iv bVII i",
                "i bII i i",
                "i bVI bVII i",
                "i i iv bVII",
                "i bVII bVI i",
            ],
        ),
        Genre::Djent => (
            &[
                "i bII i i",
                "i i bVI bII",
                "i bII bIII bII",
                "i iv bII i",
                "i bVI i bVII",
                "i i bVII bII",
                "i bII iv i",
                "i bIII bII i",
            ],
            &[
                "i bII i i",
                "i i bVI bII",
                "i bII bIII bII",
                "i iv bII i",
                "i bVI i bVII",
                "i i bVII bII",
                "i bII iv i",
                "i bIII bII i",
            ],
        ),
        Genre::PercMetal => (
            &[
                "i i bII i",
                "i bII i bV",
                "i i i bII",
                "i bV i i",
                "i bII bV i",
                "i i bV bII",
                "i bII i i",
                "i bV bII i",
            ],
            &[
                "i i bII i",
                "i bII i bV",
                "i i i bII",
                "i bV i i",
                "i bII bV i",
                "i i bV bII",
                "i bII i i",
                "i bV bII i",
            ],
        ),
        Genre::ModalMetal => (
            &[
                "i bII i bII",
                "i bII III bII",
                "i bVI bII i",
                "i iv bII V",
                "i bII iv i",
                "i III bII i",
                "i bII bVI i",
                "i iv III bII",
            ],
            &[
                "i bII i bII",
                "i bII III bII",
                "i bVI bII i",
                "i iv bII V",
                "i bII iv i",
                "i III bII i",
                "i bII bVI i",
                "i iv III bII",
            ],
        ),
        Genre::Jazz => (
            &[
                "Imaj7 VI7 ii7 V7 iii7 VI7 ii7 V7",
                "iii7 VI7 ii7 V7 Imaj7 VI7 ii7 V7",
                "ii7 V7 Imaj7 VI7 ii7 V7 Imaj7 Imaj7",
                "Imaj7 Imaj7 ii7 V7 iii7 VI7 ii7 V7",
                "Imaj7 VI7 ii7 V7 iii7 VI7 ii7 V7 Imaj7 Imaj7 IV7 IV7",
                "ii7 V7 iii7 VI7 ii7 V7 Imaj7 VI7",
                "Imaj7 IV7 iii7 VI7 ii7 V7 Imaj7 Imaj7",
                "Imaj7 vi7 ii7 V7 iii7 VI7 ii7 V7",
                "iii7 VI7 ii7 V7 Imaj7 IVmaj7 V7 Imaj7",
            ],
            &[
                "iiø V7b9 i7 i7 iiø V7b9 i7 i7",
                "i7 iv7 bVII7 bIIImaj7 bVImaj7 iiø V7b9 i7",
                "i6 i6 iiø V7b9 i6 VI7 iiø V7b9",
                "i7 VI7 iiø V7b9 i7 iv7 V7b9 i7",
                "iiø V7b9 i7 VI7 iiø V7b9 i7 i7",
                "i7 iv7 V7b9 i7 iiø V7b9 i7 i7",
                "i7 VI7 iiø V7b9 i7 iv7 iiø V7b9",
                "i7 i7 iv7 V7b9 i7 VI7 iiø V7b9",
            ],
        ),
        Genre::Blues => (
            &[
                "I7 I7 I7 I7 IV7 IV7 I7 I7 V7 IV7 I7 V7",
                "I7 IV7 I7 I7 IV7 IV7 I7 I7 V7 IV7 I7 V7",
                "I7 IV7 I7 I7 IV7 IV7 I7 VI7 ii7 V7 I7 V7",
                "I7 I7 I7 I7 IV7 IV7 I7 I7 V7 IV7 I7 I7",
                "I7 IV7 I7 I7 IV7 IV7 I7 I7 V7 IV7 I7 IV7",
                "I7 I7 IV7 IV7 I7 I7 V7 IV7 I7 V7 I7 I7",
                "I7 I7 I7 I7 IV7 IV7 I7 I7 V7 V7 I7 I7",
                "I7 IV7 I7 V7 IV7 IV7 I7 I7 V7 IV7 I7 V7",
            ],
            &[
                "i7 i7 i7 i7 iv7 iv7 i7 i7 bVI7 V7 i7 V7",
                "i7 iv7 i7 i7 iv7 iv7 i7 i7 V7 iv7 i7 V7",
                "i7 i7 i7 i7 iv7 iv7 i7 VI7 iiø V7 i7 V7",
                "i7 iv7 i7 i7 iv7 iv7 i7 i7 bVI7 V7 i7 i7",
                "i7 i7 iv7 iv7 i7 i7 V7 iv7 i7 V7 i7 i7",
                "i7 IV7 i7 i7 IV7 IV7 i7 i7 V7 IV7 i7 V7",
                "i7 i7 i7 i7 iv7 iv7 i7 i7 V7 V7 i7 i7",
                "i7 iv7 i7 i7 iv7 iv7 i7 i7 V7 iv7 i7 i7",
            ],
        ),
        Genre::Reggae => (
            &[
                "I IV",
                "I V",
                "IV V I I",
                "I vi IV V",
                "I IV I V",
                "ii V I IV",
                "I V IV I",
            ],
            &[
                "i iv",
                "i bVII",
                "i bVII bVI bVII",
                "i iv bVII i",
                "i bVI bVII i",
                "i iv i V",
                "i bVI",
                "i V",
                "i iv bVII V",
            ],
        ),
        Genre::Latin => (
            &[
                "I IV V IV",
                "I V7 V7 I",
                "I IV V7 I",
                "I IV I V7",
                "ii7 V7 I I",
                "I vi ii V7",
                "I IV V7 I IV V7 I I",
                "I I IV V7",
            ],
            &[
                "i iv V7 i",
                "i bVII bVI V7",
                "iv V7 i i",
                "i iv i V7",
                "i bVI V7 i",
                "iiø V7 i i",
                "i iv V7 V7 i i iv V7",
                "i bVII i V7",
            ],
        ),
        Genre::Bossa => (
            &[
                "Imaj7 II7 ii7 V7",
                "Imaj7 Imaj7 II7 II7 ii7 V7 Imaj7 V7",
                "ii7 V7 Imaj7 VI7 ii7 V7 Imaj7 Imaj7",
                "Imaj7 bVII7 Imaj7 bVII7",
                "Imaj7 iv7 Imaj7 V7",
                "iii7 VI7 ii7 V7 Imaj7 VI7 ii7 V7",
                "Imaj7 VI7 ii7 V7 Imaj7 Imaj7",
                "Imaj7 iv7 bVII7 Imaj7 ii7 V7 Imaj7 Imaj7",
            ],
            &[
                "i7 iv7 iiø V7b9",
                "i6 i6 iv7 V7b9",
                "i7 VI7 iiø V7b9 i7 i7 i7",
                "i7 iv7 V7b9 i7",
                "iiø V7b9 i6 VI7",
                "i7 bVImaj7 iiø V7b9",
                "i7 iv7 iiø V7b9 i7 i7 i7 i7",
                "i6 VI7 iiø V7b9 i6 i6 i6",
            ],
        ),
        Genre::Afro => (
            &[
                "I IV I V",
                "I bVII IV I",
                "I IV V IV",
                "I vi IV V",
                "I IV I IV",
                "ii V I IV",
                "I V IV V",
                "I IV vi V I IV V I",
            ],
            &[
                "i7 iv7",
                "i bVII IV i",
                "i iv i V",
                "i bVII i IV",
                "i iv bVII i",
                "i7 IV7 i7 bVII7",
                "i iv V i i iv i V",
                "i bVII IV V",
            ],
        ),
        Genre::Ambient => (
            &[
                "Imaj7 IVmaj7",
                "Isus2 IVmaj7",
                "Iadd9 IVmaj7",
                "Imaj7 iii7 IVmaj7",
                "I II I II",
                "Imaj7 vi7 IVmaj7 Imaj7",
                "Isus2 vi7 IVmaj7 IVmaj7",
                "Imaj7 Imaj7 IVmaj7 IVmaj7",
            ],
            &[
                "i9 bVImaj7",
                "i9 iv9",
                "i bVImaj7 bIIImaj7 bVII",
                "i9 i9 iv9 bVImaj7",
                "i9 bVII i9 bVImaj7",
                "iadd9 bVImaj7",
                "i9 i9 i9 bVImaj7",
                "i9 iv9 i9 bVImaj7",
            ],
        ),
        Genre::Country => (
            &[
                "I IV I V",
                "I V IV I",
                "I IV V I",
                "I I IV IV V V I I",
                "I IV V IV",
                "I V I IV",
                "I IV I IV I V I I",
            ],
            &[
                "i bVII i V",
                "i iv i V",
                "i bVII bVI V",
                "i iv V i",
                "i i iv iv V V i i",
                "i bVII i iv",
                "i V i IV",
                "i iv i iv i V i i",
            ],
        ),
        Genre::World => (
            &[
                "I bII I bVII",
                "I bII I iv",
                "I IV V I",
                "I bVII I IV",
                "I bII bVII I",
                "I iv I V",
                "I bII I bII I IV V I",
            ],
            &[
                "i bII i bII",
                "i bII bIII bII",
                "i bVII bVI V",
                "i iv V7 i",
                "i bII iv i",
                "i bVII i bII",
                "i bII i iv i bVII i i",
                "i iv i bII",
            ],
        ),
        Genre::Classical => (
            &[
                "I IV V I I IV V I",
                "I vi ii V I IV V I",
                "I V vi iii IV I IV V",
                "I ii V7 I I IV V I",
                "I IV ii V I vi V I",
                "I V I IV ii V I I",
                "I iii IV V I ii V I",
                "I IV I V I vi ii V",
                "I V vi iii ii V I I",
            ],
            &[
                "i iv V i i iv V i",
                "i VI iv V i iv V i",
                "i bVI iiø V i iv V i",
                "i iv i V i VI V i",
                "i v iv V i iv V i",
                "i VI III VII i iv V i",
                "i iv bVI V i iv V i",
                "i VI iv iio V i V i",
            ],
        ),
        Genre::Baroque => (
            &[
                "I V vi iii IV I IV V",
                "I IV viio iii vi ii V I",
                "I IV V I vi IV V I",
                "I ii V I IV V I I",
                "I vi ii V I IV V I",
                "I V I IV ii V I I",
                "I IV I V vi ii V I",
                "I vi IV V I ii V I",
                "I V viio I IV ii V I",
            ],
            &[
                "i iv V i i iv V i",
                "i iv bVII III bVI iiø V i",
                "i v bVI III iv i V i",
                "i VI III VII i iv V i",
                "i iv i V i VI V i",
                "i bVII VI V i iv V i",
                "i V i iv iiø V i i",
                "i iv VI iiø V i V i",
            ],
        ),
        Genre::Romantic => (
            &[
                "I vi IV V7 I iii IV V7",
                "I iii IV iv I IV V7 I",
                "I bVI IV V7 I vi V7 I",
                "I vi ii V7 I IV V7 I",
                "I III7 vi IV I ii V7 I",
                "I IV iv I V7 I IV I",
                "I bIII IV V7 I vi V7 I",
                "I viio vi IV I ii V7 I",
                "I III vi IV iv I V7 I",
            ],
            &[
                "i iv V7 i i VI iv V7",
                "i bVI iv V7 i iv V7 i",
                "i bII V7 i i iv V7 i",
                "i bVI bIII V7 i iv V7 i",
                "i iv bVI V7 i bII V7 i",
                "i III iv V7 i VI V7 i",
                "i bVI III V7 i iv V7 i",
                "i iv i V7 i bVI V7 i",
            ],
        ),
        Genre::Impressionist => (
            &[
                "Imaj7 IImaj7 Imaj7 IImaj7",
                "Imaj9 IVmaj9 Imaj9 IVmaj9",
                "Iadd9 IImaj7 Iadd9 IImaj7",
                "Imaj7 bVIImaj7 IVmaj7 Imaj7",
                "vi9 IVmaj7 Imaj7 V7sus4",
                "Imaj7 IIImaj7 VImaj7 IVmaj7",
                "Imaj9 iii7 VImaj7 IVmaj7",
                "Imaj7 IImaj7 VImaj7 IVmaj7",
            ],
            &[
                "i9 IV9 i9 IV9",
                "i9 bVIImaj7 bVImaj7 bVIImaj7",
                "i9 i9 IV7 IV7",
                "i9 bIIImaj7 bVImaj7 i9",
                "i9 IV9 bVIImaj7 i9",
                "i9 v7 bVImaj7 IV9",
                "i9 bVImaj7 IV9 i9",
                "i9 IV9 v7 bVImaj7",
            ],
        ),
        Genre::Minimalist => (
            &[
                "I I IV IV",
                "Isus2 Isus2 IVmaj7 IVmaj7",
                "I V I V",
                "I IV I IV",
                "I I I IV",
                "vi IV vi IV",
                "Iadd9 Iadd9 IVmaj7 IVmaj7",
                "I IV V IV",
            ],
            &[
                "i i bVI bVII",
                "i bVII i bVII",
                "i i iv iv",
                "i bVI i bVI",
                "i i i bVII",
                "i v i v",
                "i bVII i bVII i i i i",
                "i i iv iv i i bVII bVII",
            ],
        ),
        // Epic film harmony: modal mixture and minor-key loops.
        Genre::Cinematic => (
            &[
                "I bVI bVII I",
                "I iii IV iv",
                // Gladiator "Now We Are Free": a Lydian-ish II chord rising to iii and back.
                "I II iii II",
                // Lion King / Planet Earth II: plagal sway and the I–V–vi–IV loop with a sus turn.
                "I IV I vi V",
                "I V vi IV I V IV IV",
                // Modal mixture: borrowed bVI / bVII lift a major key with minor-key colour.
                "I bVII bVI bVII",
                "I bVI bIII bVII",
                "I bVI IV I I bVII IV I",
                "I V bVI bVII I IV I I",
                "I iii bVI bVII I V I I",
            ],
            &[
                "i bVI bIII bVII",
                "i bVI bVII i",
                "i iv bVI V",
                "i bVI iv bVII",
                "i bIII bVII iv",
                // Inception "Time" (Am Em G D): two relative minor/major pairs, no clear tonic.
                "i v bVII IV",
                // Same four chords read from Em (A Em G D): IV i bIII bVII.
                "IV i bIII bVII",
                "iv bVImaj7 bIII bVII",
                // Interstellar "Cornfield Chase" / "Day One": VI–VII–i–VII, rising steps to the tonic.
                "bVImaj7 bVII6 i bVII",
                "bVImaj7 v i v",
                // Dark Knight "Why So Serious": Dm Bb C Am Bb Dm C G — cyclic, a G chord hints at C.
                "i bVI bVII v bVI i bVII IV",
                // Dark Knight long-chord bed: i VI VII v VI i VII i.
                "i bVI bVII v bVI i bVII i",
                // Da Vinci Code "Chevaliers de Sangreal": i III VII v, two bars per chord.
                "i i bIII bIII bVII bVII v v",
                // Pirates "He's a Pirate": Dm Bb Am Dm Bb F C … ending on a delayed dominant.
                "i bVI v i bVI bIII bVII V",
                // Man of Steel: Phrygian bII over the tonic.
                "i bII i bVII",
                "i i bVI bVII",
            ],
        ),
    }
}

/// Contrasting B-section (bridge) material per genre.
fn bridge_bank(genre: Genre, minor: bool) -> &'static [&'static str] {
    match (genre, minor) {
        (Genre::Jazz, false) => &["III7 III7 VI7 VI7 II7 II7 V7 V7", "iv7 bVII7 Imaj7 Imaj7"],
        (Genre::Jazz, true) => &["bVImaj7 bVImaj7 iiø V7b9", "iv7 iv7 bVII7 bIIImaj7"],
        (Genre::Blues, _) => &["IV7 IV7 I7 I7 V7 V7 I7 I7"],
        // Development: secondary dominants and sequences that wander from home.
        (
            Genre::Classical | Genre::Baroque | Genre::Romantic,
            false,
        ) => &["vi ii V I", "iii vi ii V", "I7 IV iv I", "IV ii V vi"],
        (Genre::Classical | Genre::Baroque | Genre::Romantic, true) => {
            &["bVI iv V i", "iv bVII bIII bVI", "bII V i i", "iv V i bVI"]
        }
        (Genre::Pop, false) => &["IV V iii vi", "ii V I vi", "IV iv I I", "vi ii V I"],
        (Genre::Pop, true) => &["bVI bVII i i", "iv V i i", "bIII bVII i V", "iv iv V V"],
        (Genre::Edm, false) => &["IV IV V V", "vi IV V V", "ii IV I V"],
        (Genre::Edm, true) => &["bVI bVII i i", "iv bVI bVII V", "bIII bVII i i"],
        (Genre::Synthwave, false) => &["bVII IV I I", "vi bVII IV V", "I bVI bVII I"],
        (Genre::Synthwave, true) => &["bVI bVII i i", "iv bVII i i", "bIII bVI bVII i"],
        (Genre::HipHop, false) => &["IVmaj7 V7 iii7 vi7", "ii7 V7 Imaj7 Imaj7", "vi7 IV7 ii7 V7"],
        (Genre::HipHop, true) => &["iv7 V7 i7 i7", "bVImaj7 V7 i7 i7", "iiø V7b9 i7 i7"],
        (Genre::Trap, false) => &["IV V vi vi", "vi IV V V", "I bVII vi vi"],
        (Genre::Trap, true) => &["bVI bVII i i", "iv bII i i", "bVI iv V V"],
        (Genre::RnB, false) => &["IVmaj9 V13 iii7 vi9", "ii9 V13 Imaj9 Imaj9", "vi9 IV9 ii9 V13"],
        (Genre::RnB, true) => &["iv9 V7b9 i9 i9", "bVImaj7 V7b9 i9 i9", "iiø V7b9 i9 iv9"],
        (Genre::Funk, false) => &["IV9 IV9 I9 I9", "I7 IV7 bVII7 I7", "V7 IV7 I7 I7"],
        (Genre::Funk, true) => &["IV7 IV7 i7 i7", "i7 bVII7 IV7 i7", "iv7 V7 i7 i7"],
        (Genre::Rock, false) => &["IV IV I I", "bVII IV I I", "V IV I I"],
        (Genre::Rock, true) => &["bVII bVI i i", "iv bVII i i", "bVI bVII i V"],
        (Genre::Metal, false) | (Genre::Metal, true) => &["bII bVII i i", "bVI iv i i", "bII bVI bVII i"],
        (Genre::NuMetal, false) | (Genre::NuMetal, true) => &["i bVII i i", "bVI i bII i", "iv bVII i i"],
        (Genre::Djent, false) | (Genre::Djent, true) => &["i bII i i", "bVI bII i i", "i bVII bII i"],
        (Genre::PercMetal, false) | (Genre::PercMetal, true) => &["i bII i i", "i bV i i", "bII bV i i"],
        (Genre::ModalMetal, false) | (Genre::ModalMetal, true) => &["i bII i i", "III bII i i", "bVI bII i i"],
        (Genre::Reggae, false) => &["IV IV I I", "V IV I I", "ii V I I"],
        (Genre::Reggae, true) => &["iv iv i i", "bVII iv i i", "bVI V i i"],
        (Genre::Latin, false) => &["IV V7 I I", "ii7 V7 I I", "IV IV V7 I"],
        (Genre::Latin, true) => &["iv V7 i i", "bVI V7 i i", "iiø V7 i i"],
        (Genre::Bossa, false) => &["II7 V7 Imaj7 Imaj7", "iii7 VI7 ii7 V7", "IVmaj7 V7 Imaj7 Imaj7"],
        (Genre::Bossa, true) => &["iv7 V7b9 i7 i7", "iiø V7b9 i7 i7", "VI7 iiø V7b9 i7"],
        (Genre::Afro, false) => &["IV V I I", "I IV V IV", "ii V I IV"],
        (Genre::Afro, true) => &["iv V i i", "bVII IV i i", "iv iv V i"],
        (Genre::Ambient, false) => &["IVmaj7 Imaj7", "ii7 V7 Imaj7 Imaj7", "vi7 IVmaj7"],
        (Genre::Ambient, true) => &["bVImaj7 i9", "iv9 i9", "bVII i9"],
        (Genre::Country, false) => &["IV IV V V", "I IV V I", "V IV I I"],
        (Genre::Country, true) => &["iv iv V V", "i iv V i", "bVII IV i i"],
        (Genre::World, false) => &["bII V I I", "iv V I I", "bVII IV I I"],
        (Genre::World, true) => &["bII V i i", "iv V i i", "bVII bII i i"],
        (Genre::Impressionist, false) => &["IImaj7 V7sus4 Imaj7 Imaj7", "bVIImaj7 IVmaj7 Imaj7 Imaj7"],
        (Genre::Impressionist, true) => &["IV9 V7 i9 i9", "bVIImaj7 bVImaj7 i9 i9"],
        (Genre::Minimalist, false) => &["IV IV I I", "V V I I", "IV V I I"],
        (Genre::Minimalist, true) => &["bVII bVII i i", "iv iv i i", "bVI bVII i i"],
        (Genre::Cinematic, false) => &["bVI bVII I I", "IV iv I I", "ii V I I"],
        (Genre::Cinematic, true) => &["bVI bVII i i", "iv V i i", "bII V i i"],
    }
}

/// Pick verse (A), chorus (B) and bridge (C) progressions for a song.
///
/// Most songs get at least one section on five to seven different roots, and
/// short loops grow into an eight-chord phrase with its own answer. Styles
/// built on a vamp keep it.
pub fn pick_song_progressions(genre: Genre, minor: bool, rng: &mut Rng) -> [Vec<Chord>; 3] {
    let (maj, min) = banks(genre);
    let bank = if minor { min } else { maj };
    let a_idx = rng.range(bank.len());
    let mut b_idx = rng.range(bank.len());
    if bank.len() > 1 {
        while b_idx == a_idx {
            b_idx = rng.range(bank.len());
        }
    }
    let mut out = [
        parse_progression(bank[a_idx]),
        parse_progression(bank[b_idx]),
        parse_progression(rng.pick(bridge_bank(genre, minor))),
    ];
    // Blues keeps its twelve bars, concert music its written phrases.
    if genre == Genre::Blues || genre.is_orchestral() {
        return out;
    }
    if is_vamp_genre(genre) {
        if rng.chance(0.3) {
            out[1] = wide_progression(genre, minor, 5, rng);
        }
        return out;
    }
    let lead = if rng.chance(0.92) { rng.range(3) } else { 3 };
    for (i, prog) in out.iter_mut().enumerate() {
        if i == lead || rng.chance(0.35) {
            let roots = *rng.pick(&[5, 5, 6, 6, 7]);
            *prog = wide_progression(genre, minor, roots, rng);
        } else if rng.chance(0.7) {
            *prog = answer_phrase(prog, minor, genre, rng);
        }
    }
    out
}

pub fn tonic_chord(genre: Genre, minor: bool) -> Chord {
    let q = match (genre, minor) {
        (Genre::Blues, false) => Q::Dom7,
        (Genre::Jazz | Genre::RnB | Genre::Bossa | Genre::HipHop, false) => Q::Maj7,
        (Genre::Jazz | Genre::RnB | Genre::Bossa | Genre::HipHop, true) => Q::Min7,
        (Genre::Impressionist, false) => Q::Maj7,
        (Genre::Impressionist, true) => Q::Min9,
        (_, true) => Q::Min,
        (_, false) => Q::Maj,
    };
    Chord { offset: 0, q }
}

// ───────────────────────────── Parts ─────────────────────────────

/// A monophonic part (melody / bass): `notes[i]` 0 = rest.
#[derive(Debug, Clone, Default)]
pub struct Part {
    pub notes: Vec<u8>,
    pub holds: Vec<u8>,
    pub vels: Vec<u8>,
}

/// A polyphonic part (harmony / drums).
#[derive(Debug, Clone, Default)]
pub struct PolyPart {
    pub steps: Vec<Vec<u8>>,
    pub holds: Vec<u8>,
    pub vels: Vec<u8>,
}

impl Part {
    fn silent(steps: usize) -> Self {
        Self {
            notes: vec![0; steps],
            holds: vec![1; steps],
            vels: vec![0; steps],
        }
    }

    fn put(&mut self, step: usize, note: u8, hold: usize, vel: u8) {
        if step < self.notes.len() {
            self.notes[step] = note;
            self.holds[step] = hold.clamp(1, 64) as u8;
            self.vels[step] = vel.clamp(1, 127);
        }
    }
}

impl PolyPart {
    fn silent(steps: usize) -> Self {
        Self {
            steps: vec![Vec::new(); steps],
            holds: vec![1; steps],
            vels: vec![0; steps],
        }
    }
}

fn humanize(rng: &mut Rng, vel: i32, amount: i32) -> u8 {
    let jitter = rng.range((amount * 2 + 1) as usize) as i32 - amount;
    (vel + jitter).clamp(1, 127) as u8
}

/// Which section of a song a part is written for (shapes register and density).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MelodyShape {
    Verse,
    Chorus,
    Bridge,
    Solo,
}

fn is_legato(genre: Genre) -> bool {
    matches!(
        genre,
        Genre::Pop
            | Genre::Ambient
            | Genre::RnB
            | Genre::Edm
            | Genre::Synthwave
            | Genre::Classical
            | Genre::Baroque
            | Genre::Romantic
            | Genre::Impressionist
            | Genre::Minimalist
            | Genre::Cinematic
            | Genre::Jazz
            | Genre::Country
            | Genre::Rock
            | Genre::Metal
            | Genre::NuMetal
            | Genre::Djent
            | Genre::PercMetal
            | Genre::ModalMetal
            | Genre::Bossa
            | Genre::Blues
    )
}

fn syncopation(genre: Genre) -> f32 {
    match genre {
        Genre::HipHop | Genre::Funk | Genre::Afro | Genre::Latin | Genre::RnB | Genre::Trap => 1.7,
        Genre::Reggae | Genre::Bossa | Genre::Pop | Genre::Edm => 1.1,
        _ => 0.7,
    }
}

/// Scale the melody draws passing tones from.
///
/// A specific mode or pentatonic is honored as chosen. Natural minor and major
/// keep the genre's home colour (blues scale, Phrygian metal, Dorian jazz).
fn key_scale(genre: Genre, scale: ScaleKind) -> &'static [u8] {
    match scale {
        ScaleKind::Major | ScaleKind::Minor => match (genre, scale.is_minor()) {
            (Genre::Blues, _) => ScaleKind::Blues.intervals(),
            (Genre::Pop | Genre::Afro | Genre::Country | Genre::Trap | Genre::Reggae, false) => {
                ScaleKind::MajorPentatonic.intervals()
            }
            (Genre::Pop | Genre::Afro | Genre::Trap | Genre::Reggae | Genre::HipHop, true) => {
                ScaleKind::MinorPentatonic.intervals()
            }
            (Genre::World, true) => ScaleKind::PhrygianDominant.intervals(),
            // Phrygian: the b2 is the hook.
            (Genre::ModalMetal, _) => ScaleKind::Phrygian.intervals(),
            // Locrian-ish colour for tritones and chromatic chugs.
            (Genre::PercMetal, _) => &[0, 1, 3, 5, 6, 7, 10],
            // Lydian (raised 4th) and Dorian colour.
            (Genre::Impressionist, false) => ScaleKind::Lydian.intervals(),
            (Genre::Impressionist, true) => ScaleKind::Dorian.intervals(),
            // Harmonic minor: the raised 7th is the leading tone.
            (Genre::Baroque | Genre::Classical | Genre::Romantic, true) => {
                ScaleKind::HarmonicMinor.intervals()
            }
            (_, false) => ScaleKind::Major.intervals(),
            (Genre::Funk | Genre::RnB | Genre::Jazz, true) => ScaleKind::Dorian.intervals(),
            (_, true) => ScaleKind::Minor.intervals(),
        },
        other => other.intervals(),
    }
}

/// Melody pitch classes over a chord: chord tones plus scale tones that aren't
/// "avoid notes" (a half step above a chord tone).
fn melody_pcs(chord: &Chord, key: u8, genre: Genre, scale: ScaleKind) -> Vec<u8> {
    let chord_pcs = chord.core_pcs(key);
    let mut out = chord_pcs.clone();
    for &iv in key_scale(genre, scale) {
        let pc = (key + iv) % 12;
        let avoid = chord_pcs.iter().any(|&c| (c + 1) % 12 == pc);
        if !avoid && !out.contains(&pc) {
            out.push(pc);
        }
    }
    out
}

fn pitches_in(pcs: &[u8], lo: u8, hi: u8) -> Vec<u8> {
    (lo..=hi).filter(|n| pcs.contains(&(n % 12))).collect()
}

fn nearest(cands: &[u8], target: i32) -> u8 {
    *cands
        .iter()
        .min_by_key(|&&c| (c as i32 - target).abs())
        .unwrap_or(&(target.clamp(0, 127) as u8))
}

/// Weighted onset pattern for one bar (strong beats favored, syncopation per genre).
fn rhythm_motif(count: usize, genre: Genre, rng: &mut Rng) -> Vec<usize> {
    let sync = syncopation(genre);
    let mut weights: Vec<f32> = (0..STEPS_PER_BAR)
        .map(|s| match s % 4 {
            0 => 3.0,
            2 => 2.0,
            _ => sync,
        })
        .collect();
    let mut out = Vec::new();
    // Phrases start near the downbeat so the hook is easy to hear.
    let first = *rng.pick(&[0usize, 0, 2, 1]);
    out.push(first);
    weights[first] = 0.0;
    while out.len() < count.min(STEPS_PER_BAR) {
        let total: f32 = weights.iter().sum();
        if total <= 0.0 {
            break;
        }
        let mut r = rng.f() * total;
        let mut pick = 0;
        for (i, w) in weights.iter().enumerate() {
            if r < *w {
                pick = i;
                break;
            }
            r -= *w;
        }
        out.push(pick);
        weights[pick] = 0.0;
    }
    out.sort_unstable();
    out
}

/// Motif-based melody across the progression (one chord per bar).
///
/// Phrases follow A A' B A-cadence: the motif rhythm repeats and its contour is
/// re-fit to each chord (chord tones on strong beats, stepwise passing tones,
/// leaps recover by step), and the phrase ends on a held root or third.
pub fn render_melody(
    prog: &[Chord],
    key: u8,
    genre: Genre,
    scale: ScaleKind,
    shape: MelodyShape,
    rng: &mut Rng,
) -> Part {
    let bars = prog.len().max(1);
    let mut part = Part::silent(bars * STEPS_PER_BAR);
    let (lo, hi, base_density) = match shape {
        MelodyShape::Verse => (60u8, 74u8, 5usize),
        MelodyShape::Chorus => (65, 81, 6),
        MelodyShape::Bridge => (62, 77, 5),
        MelodyShape::Solo => (60, 84, 11),
    };
    let density_adj: i32 = match genre {
        Genre::HipHop | Genre::Funk | Genre::Afro | Genre::Latin | Genre::Jazz | Genre::ModalMetal => 1,
        Genre::PercMetal => 2,
        Genre::Ambient | Genre::Classical | Genre::Impressionist | Genre::Cinematic => -2,
        Genre::Trap | Genre::Romantic => -1,
        Genre::Minimalist => -3,
        Genre::Baroque => 1,
        _ => 0,
    };
    let density = (base_density as i32 + density_adj).clamp(2, 14) as usize;
    let legato = is_legato(genre) && shape != MelodyShape::Solo;

    let motif_a = rhythm_motif(density, genre, rng);
    let motif_b = rhythm_motif((density + 1).min(14), genre, rng);
    // Contour of motif A as semitone steps, captured the first time it plays.
    let mut contour_a: Option<Vec<i32>> = None;
    let mut cur: i32 = ((lo as i32 + hi as i32) / 2) - 2;

    for bar in 0..bars {
        let chord = &prog[bar];
        let mut chord_pitches = pitches_in(&chord.core_pcs(key), lo, hi);
        if genre == Genre::Cinematic {
            // Zimmer's "Time": the theme uses only chord tones and never the chord root,
            // which keeps the tonal centre ambiguous.
            let root = chord.root_pc(key);
            let rootless: Vec<u8> = chord_pitches.iter().copied().filter(|p| p % 12 != root).collect();
            if rootless.len() >= 2 {
                chord_pitches = rootless;
            }
        }
        let scale_pitches = pitches_in(&melody_pcs(chord, key, genre, scale), lo, hi);
        let last_bar = bar + 1 == bars;
        let slot = bar % 4;
        let cadence = last_bar || (slot == 3 && bars > 4 && bar % 8 == 7);
        let (onsets, reuse) = match slot {
            0 => (motif_a.clone(), contour_a.is_some()),
            1 => {
                // A': same rhythm, sometimes drop or move the last hit.
                let mut m = motif_a.clone();
                if m.len() > 2 && rng.chance(0.5) {
                    m.pop();
                }
                (m, true)
            }
            2 => (motif_b.clone(), false),
            _ => {
                let mut m: Vec<usize> = motif_a.iter().copied().filter(|&s| s < 10).collect();
                if m.is_empty() {
                    m.push(0);
                }
                (m, true)
            }
        };
        let onsets = if cadence {
            let mut m: Vec<usize> = onsets.iter().copied().filter(|&s| s < 9).collect();
            if m.is_empty() {
                m.push(0);
            }
            m
        } else {
            onsets
        };

        let mut prev_interval = 0i32;
        let mut pitches: Vec<i32> = Vec::with_capacity(onsets.len());
        for (i, &s) in onsets.iter().enumerate() {
            let strong = s % 8 == 0 || i == 0;
            let is_last = i + 1 == onsets.len();
            let target = if cadence && is_last {
                // Resolve to the chord root or third.
                let r = chord.root_pc(key);
                let t = (r + chord.third_interval()) % 12;
                let landing: [u8; 2] = if genre == Genre::Cinematic { [t, (r + 7) % 12] } else { [r, t] };
                nearest(&pitches_in(&landing, lo, hi), cur) as i32
            } else if reuse && contour_a.as_ref().map(|c| i < c.len()).unwrap_or(false) {
                let step = contour_a.as_ref().unwrap()[i];
                let want = cur + step;
                let pool = if strong { &chord_pitches } else { &scale_pitches };
                nearest(pool, want) as i32
            } else if strong {
                // Chord tone near the current pitch, nudged by a gentle arch.
                let bias = if bar % 4 < 2 { 2 } else { -2 };
                nearest(&chord_pitches, cur + bias) as i32
            } else {
                let idx = scale_pitches
                    .iter()
                    .position(|&p| p as i32 >= cur)
                    .unwrap_or(scale_pitches.len().saturating_sub(1)) as i32;
                let mut delta: i32 = if genre == Genre::ModalMetal {
                    if rng.chance(0.45) {
                        *rng.pick(&[-1, 1, -2, 2])
                    } else {
                        *rng.pick(&[-5, 5, 7, -7, 4, -4])
                    }
                } else if rng.chance(0.8) {
                    *rng.pick(&[-1, 1, 1, -2, 2])
                } else {
                    *rng.pick(&[-3, 3, 4, -4])
                };
                // After a leap, step back the other way.
                if prev_interval.abs() > 4 {
                    delta = -prev_interval.signum();
                }
                let j = (idx + delta).clamp(0, scale_pitches.len() as i32 - 1) as usize;
                scale_pitches.get(j).copied().unwrap_or(cur as u8) as i32
            };
            prev_interval = target - cur;
            cur = target.clamp(lo as i32, hi as i32);
            pitches.push(cur);
        }
        if slot == 0 && contour_a.is_none() {
            let mut c = Vec::with_capacity(pitches.len());
            let mut last = pitches.first().copied().unwrap_or(cur);
            for (i, &p) in pitches.iter().enumerate() {
                c.push(if i == 0 { 0 } else { p - last });
                last = p;
            }
            contour_a = Some(c);
        }

        for (i, &s) in onsets.iter().enumerate() {
            let next = onsets.get(i + 1).copied().unwrap_or(STEPS_PER_BAR);
            let gap = next - s;
            let hold = if cadence && i + 1 == onsets.len() {
                STEPS_PER_BAR - s
            } else if legato {
                gap
            } else {
                gap.min(2)
            };
            let strong = s % 4 == 0;
            let arc = if slot == 2 { 6 } else { 0 };
            let base = if strong { 104 } else { 88 } + arc;
            let vel = humanize(rng, base, 6);
            part.put(bar * STEPS_PER_BAR + s, pitches[i] as u8, hold, vel);
        }
    }
    part
}

/// Voice a chord close to the previous voicing (smallest total motion).
pub fn voice_lead(chord: &Chord, key: u8, prev: &[u8], lo: u8, hi: u8) -> Vec<u8> {
    let mut ivs: Vec<u8> = chord.q.intervals().to_vec();
    // Five-note chords: drop the fifth so voicings stay clear.
    if ivs.len() > 4 {
        ivs.retain(|&i| i != 7);
    }
    let root_pc = chord.root_pc(key);
    let mut best: Option<(f32, Vec<u8>)> = None;
    for base in [36u8, 48, 60] {
        let root = base + root_pc;
        let stack: Vec<u8> = ivs.iter().map(|&i| root + i).collect();
        for inv in 0..stack.len() {
            let mut v = stack.clone();
            for _ in 0..inv {
                let low = v.remove(0);
                v.push(low + 12);
            }
            for shift in [-12i32, 0, 12] {
                let cand: Vec<u8> = v.iter().map(|&n| (n as i32 + shift) as u8).collect();
                if cand.iter().any(|&n| n < lo || n > hi) {
                    continue;
                }
                let mean = cand.iter().map(|&n| n as f32).sum::<f32>() / cand.len() as f32;
                let center = (lo as f32 + hi as f32) / 2.0;
                let motion = if prev.is_empty() {
                    0.0
                } else {
                    cand.iter()
                        .enumerate()
                        .map(|(i, &n)| {
                            let p = prev[i.min(prev.len() - 1)];
                            (n as f32 - p as f32).abs()
                        })
                        .sum::<f32>()
                };
                let cost = motion + (mean - center).abs() * 0.4;
                if best.as_ref().map(|b| cost < b.0).unwrap_or(true) {
                    best = Some((cost, cand));
                }
            }
        }
    }
    best.map(|b| b.1).unwrap_or_default()
}

/// Comping rhythm for a bar: (step, hold).
fn comp_pattern(genre: Genre, energy: u8, bar: usize, rng: &mut Rng) -> Vec<(usize, usize)> {
    if energy <= 1 && !matches!(genre, Genre::Reggae | Genre::Classical) {
        return vec![(0, 16)];
    }
    match genre {
        Genre::Ambient | Genre::Trap | Genre::Synthwave => vec![(0, 16)],
        Genre::RnB => {
            if rng.chance(0.5) {
                vec![(0, 16)]
            } else {
                vec![(0, 10), (10, 6)]
            }
        }
        Genre::Edm => {
            if energy >= 3 {
                vec![(2, 1), (6, 1), (10, 1), (14, 1)]
            } else {
                vec![(0, 8), (8, 8)]
            }
        }
        Genre::Pop | Genre::Afro => {
            if energy >= 3 {
                vec![(0, 3), (3, 3), (6, 2), (8, 3), (11, 3), (14, 2)]
            } else {
                vec![(0, 6), (6, 2), (8, 8)]
            }
        }
        Genre::Rock => (0..8).map(|i| (i * 2, 2)).collect(),
        // Short gates read as palm-muted chugs on a low 7-string.
        Genre::Metal => (0..8).map(|i| (i * 2, 1)).collect(),
        Genre::NuMetal => {
            if energy >= 3 {
                vec![(0, 3), (3, 2), (6, 2), (8, 4), (12, 3), (15, 1)]
            } else {
                vec![(0, 4), (6, 2), (8, 6), (14, 2)]
            }
        }
        Genre::Djent => {
            if bar % 2 == 0 {
                vec![(0, 1), (3, 1), (6, 1), (10, 1), (13, 1)]
            } else {
                vec![(0, 1), (2, 1), (5, 1), (8, 1), (11, 1), (14, 1)]
            }
        }
        Genre::PercMetal => {
            if energy >= 3 {
                (0..16).map(|i| (i, 1)).collect()
            } else {
                vec![(0, 2), (2, 2), (4, 2), (6, 2), (8, 2), (10, 2), (12, 2), (14, 2)]
            }
        }
        Genre::ModalMetal => {
            if bar % 2 == 0 {
                vec![(0, 2), (3, 1), (6, 2), (10, 2), (13, 1)]
            } else {
                vec![(0, 2), (3, 1), (6, 2), (10, 3)]
            }
        }
        Genre::Reggae => vec![(2, 1), (6, 1), (10, 1), (14, 1)],
        Genre::Funk => vec![(0, 1), (3, 1), (6, 1), (10, 1), (12, 1), (14, 1)],
        Genre::Jazz => match (bar + rng.range(3)) % 3 {
            0 => vec![(0, 3), (6, 2)],
            1 => vec![(4, 2), (10, 4)],
            _ => vec![(2, 2), (8, 3), (14, 2)],
        },
        Genre::Blues => vec![(0, 3), (4, 3), (8, 3), (12, 3)],
        Genre::Bossa => vec![(0, 2), (3, 2), (6, 2), (10, 2), (12, 2)],
        Genre::Latin => vec![(0, 2), (3, 1), (4, 2), (6, 1), (8, 2), (11, 1), (12, 2), (14, 1)],
        Genre::Country => vec![(4, 2), (12, 2)],
        Genre::HipHop => vec![(0, 6), (10, 6)],
        Genre::World => vec![(0, 4), (6, 2), (8, 4), (12, 4)],
        Genre::Classical
        | Genre::Baroque
        | Genre::Romantic
        | Genre::Impressionist
        | Genre::Minimalist
        | Genre::Cinematic => Vec::new(),
    }
}

/// Voice-led harmony with genre comping. Classical gets an Alberti figure.
pub fn render_harmony(
    prog: &[Chord],
    key: u8,
    genre: Genre,
    energy: u8,
    rng: &mut Rng,
) -> PolyPart {
    if genre.is_orchestral() {
        return render_texture(prog, key, Texture::Alberti, energy, rng);
    }
    let bars = prog.len().max(1);
    let mut part = PolyPart::silent(bars * STEPS_PER_BAR);
    let (lo, hi) = match genre {
        // 7-string low B is MIDI 35; 8-string low F# is MIDI 30.
        Genre::Metal | Genre::NuMetal | Genre::ModalMetal => (35, 59),
        Genre::Djent | Genre::PercMetal => (30, 54),
        Genre::Rock => (48, 72),
        _ => (50, 76),
    };
    let mut prev: Vec<u8> = Vec::new();
    for (bar, chord) in prog.iter().enumerate() {
        let voicing = if matches!(
            genre,
            Genre::Metal | Genre::NuMetal | Genre::Djent | Genre::PercMetal | Genre::ModalMetal
        ) {
            let floor = if matches!(genre, Genre::Djent | Genre::PercMetal) {
                30
            } else {
                35
            };
            let r = floor + (chord.root_pc(key) + 8) % 12;
            if genre == Genre::Djent {
                vec![r, r + 7] // tight 8-string fifths, no extra octave
            } else if genre == Genre::NuMetal {
                vec![r, r + 5, r + 12] // dropped fourth-ish colour
            } else if genre == Genre::PercMetal {
                vec![r, r + 6, r + 12] // tritone colour over a low root
            } else {
                vec![r, r + 7, r + 12]
            }
        } else {
            voice_lead(chord, key, &prev, lo, hi)
        };
        if voicing.is_empty() {
            continue;
        }
        prev = voicing.clone();
        let base = bar * STEPS_PER_BAR;
        let pattern = comp_pattern(genre, energy, bar, rng);
        if pattern.is_empty() {
            // Alberti: low, high, middle, high in 8ths.
            let low = voicing[0];
            let mid = voicing[voicing.len() / 2];
            let high = *voicing.last().unwrap();
            for (i, n) in [low, high, mid, high, low, high, mid, high].iter().enumerate() {
                let s = base + i * 2;
                part.steps[s] = vec![*n];
                part.holds[s] = 2;
                part.vels[s] = humanize(rng, if i % 4 == 0 { 92 } else { 76 }, 5);
            }
            continue;
        }
        for (s, hold) in pattern {
            let idx = base + s;
            part.steps[idx] = voicing.clone();
            part.holds[idx] = hold as u8;
            let accent = if s % 4 == 0 { 96 } else { 84 };
            let lift = if energy >= 3 { 6 } else { 0 };
            part.vels[idx] = humanize(rng, accent + lift, 5);
        }
    }
    part
}

#[derive(Clone, Copy)]
enum B {
    Root,
    Fifth,
    Octave,
    Third,
    Sixth,
    Seventh,
    FifthBelow,
    Approach,
    Pedal,
}

/// Idiomatic bass lines: walking (jazz), boogie (blues), tumbao (latin),
/// octave disco, offbeat house, 808 holds (trap) — with approach notes into
/// the next chord at higher energy.
pub fn render_bass(prog: &[Chord], key: u8, genre: Genre, energy: u8, rng: &mut Rng) -> Part {
    use B::*;
    let bars = prog.len().max(1);
    let mut part = Part::silent(bars * STEPS_PER_BAR);
    for bar in 0..bars {
        let chord = &prog[bar];
        let next = &prog[(bar + 1) % bars];
        let mut root = 36 + chord.root_pc(key);
        if root > 45 {
            root -= 12;
        }
        let mut next_root = 36 + next.root_pc(key);
        if next_root > 45 {
            next_root -= 12;
        }
        let third = root + chord.third_interval();
        let seventh = root
            + match chord.q {
                Q::Maj7 | Q::Maj9 => 11,
                Q::Maj | Q::Maj6 | Q::Add9 | Q::Sus2 | Q::Sus4 => 9,
                _ => 10,
            };
        let note_of = |b: B, rng: &mut Rng| -> u8 {
            match b {
                Root => root,
                Fifth => root + 7,
                Octave => root + 12,
                Third => third,
                Sixth => root + 9,
                Seventh => seventh,
                FifthBelow => root.saturating_sub(5),
                Pedal => 36 + key % 12 - if key % 12 > 9 { 12 } else { 0 },
                Approach => {
                    if next_root == root {
                        root + 7
                    } else if rng.chance(0.5) {
                        next_root.saturating_sub(1)
                    } else {
                        next_root + 1
                    }
                }
            }
        };
        let pat: Vec<(usize, B, usize)> = match genre {
            Genre::Jazz => {
                let mid = *rng.pick(&[Third, Fifth, Sixth]);
                vec![(0, Root, 4), (4, mid, 4), (8, Fifth, 4), (12, Approach, 4)]
            }
            Genre::Blues => [Root, Third, Fifth, Sixth, Seventh, Sixth, Fifth, Third]
                .into_iter()
                .enumerate()
                .map(|(i, b)| (i * 2, b, 2))
                .collect(),
            Genre::Edm => {
                if energy >= 3 {
                    vec![(2, Root, 2), (6, Root, 2), (10, Root, 2), (14, Octave, 2)]
                } else {
                    vec![(0, Root, 8), (8, Root, 8)]
                }
            }
            Genre::Synthwave => (0..8).map(|i| (i * 2, Root, 1)).collect(),
            Genre::Pop if energy >= 3 => {
                vec![(0, Root, 3), (3, Root, 3), (6, Fifth, 2), (8, Root, 3), (11, Root, 3), (14, Approach, 2)]
            }
            Genre::Pop => vec![(0, Root, 6), (6, Root, 2), (8, Fifth, 6), (14, Approach, 2)],
            Genre::HipHop => vec![(0, Root, 3), (7, Root, 1), (10, Fifth, 3), (14, Approach, 2)],
            Genre::Trap => {
                let mut v = vec![(0, Root, 6), (10, Root, 4)];
                if rng.chance(0.5) {
                    v.push((7, Octave, 2));
                }
                v
            }
            Genre::RnB => vec![(0, Root, 4), (6, Fifth, 2), (8, Root, 4), (14, Approach, 2)],
            Genre::Funk => vec![
                (0, Root, 1),
                (3, Octave, 1),
                (6, Root, 1),
                (7, Fifth, 1),
                (10, Root, 1),
                (12, Octave, 1),
                (14, Seventh, 1),
                (15, Approach, 1),
            ],
            Genre::Rock => (0..8).map(|i| (i * 2, Root, 2)).collect(),
            Genre::Metal => (0..16).map(|i| (i, Root, 1)).collect(),
            Genre::NuMetal => vec![
                (0, Root, 3),
                (3, Root, 2),
                (6, Fifth, 2),
                (8, Root, 3),
                (11, Root, 2),
                (14, Octave, 2),
            ],
            Genre::Djent => vec![
                (0, Root, 1),
                (3, Root, 1),
                (6, Root, 1),
                (8, Fifth, 1),
                (10, Root, 1),
                (13, Root, 1),
                (15, Approach, 1),
            ],
            Genre::PercMetal => (0..16)
                .map(|i| (i, if i % 8 == 6 { Octave } else { Root }, 1))
                .collect(),
            Genre::ModalMetal => vec![
                (0, Root, 2),
                (2, Octave, 2),
                (4, Root, 2),
                (6, Fifth, 2),
                (8, Root, 2),
                (10, Octave, 2),
                (12, Root, 2),
            ],
            Genre::Country => vec![(0, Root, 4), (8, FifthBelow, 4), (12, Approach, 4)],
            Genre::Reggae => vec![(2, Root, 2), (4, Third, 2), (6, Fifth, 4), (12, Sixth, 2), (14, Approach, 2)],
            Genre::Latin => vec![(0, Root, 3), (6, Fifth, 6), (12, Approach, 4)],
            Genre::Bossa => vec![(0, Root, 6), (6, Root, 2), (8, Fifth, 6), (14, Fifth, 2)],
            Genre::Afro => vec![(0, Root, 2), (3, Octave, 2), (6, Root, 2), (10, Fifth, 3), (13, Root, 3)],
            Genre::Ambient => vec![(0, Root, 16)],
            Genre::World => vec![(0, Root, 4), (6, Fifth, 2), (8, Root, 4), (12, Fifth, 4)],
            Genre::Classical => vec![(0, Root, 8), (8, Fifth, 8)],
            // Basso continuo: steady walking eighths.
            Genre::Baroque => vec![
                (0, Root, 2),
                (2, Fifth, 2),
                (4, Octave, 2),
                (6, Fifth, 2),
                (8, Third, 2),
                (10, Fifth, 2),
                (12, Root, 2),
                (14, Approach, 2),
            ],
            Genre::Romantic if energy >= 3 => vec![(0, Root, 8), (8, Fifth, 8)],
            Genre::Romantic | Genre::Minimalist => vec![(0, Root, 16)],
            // Pedal point: the tonic sustains under changing harmony.
            Genre::Impressionist => vec![(0, Pedal, 16)],
            // Zimmer-style pedal: the tonic holds (or pulses) while the chords change above it.
            Genre::Cinematic if energy >= 2 => (0..8).map(|i| (i * 2, Pedal, 2)).collect(),
            Genre::Cinematic => vec![(0, Pedal, 16)],
        };
        for (s, b, hold) in pat {
            let strong = s % 8 == 0;
            let vel = humanize(rng, if strong { 108 } else { 92 }, 6);
            let n = note_of(b, rng);
            part.put(bar * STEPS_PER_BAR + s, n, hold, vel);
        }
        // Energy: pickup into the next bar when the line leaves room.
        if energy >= 3 && part.notes[bar * STEPS_PER_BAR + 15] == 0 && rng.chance(0.4) {
            let n = note_of(Approach, rng);
            let v = humanize(rng, 84, 5);
            part.put(bar * STEPS_PER_BAR + 15, n, 1, v);
        }
    }
    part
}

/// Drum intensity for a section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrumLevel {
    None,
    Light,
    Full,
    Build,
}

fn ghost_family(f: GrooveFamily) -> bool {
    matches!(
        f,
        GrooveFamily::BoomBap
            | GrooveFamily::Funk
            | GrooveFamily::JazzSwing
            | GrooveFamily::Breakbeat
            | GrooveFamily::Rock
            | GrooveFamily::Blues
            | GrooveFamily::OneDrop
    )
}

/// Per-step drum velocity: kick/snare accents, 3-level hat accents, ghosts.
pub fn drum_velocity(hits: &[u8], step: usize, ghost: bool, rng: &mut Rng) -> u8 {
    let s = step % STEPS_PER_BAR;
    let has_kick = hits.contains(&KICK);
    let has_back = hits.contains(&SNARE) || hits.contains(&CLAP);
    let base = if ghost {
        42
    } else if has_kick && (s == 0 || s == 8) {
        118
    } else if has_back && (s == 4 || s == 12) {
        108
    } else if has_kick || has_back {
        98
    } else if s % 4 == 0 {
        100
    } else if s % 2 == 0 {
        84
    } else {
        62
    };
    humanize(rng, base, if ghost { 4 } else { 5 })
}

/// Drums for a section: groove per bar, then energy shaping, ghost notes,
/// crash on the downbeat of big sections, and a fill into the next section.
pub fn render_drums(
    style: GenerateStyle,
    bars: usize,
    level: DrumLevel,
    crash: bool,
    fill: bool,
    rng: &mut Rng,
) -> PolyPart {
    let bars = bars.max(1);
    let mut part = PolyPart::silent(bars * STEPS_PER_BAR);
    if level == DrumLevel::None {
        return part;
    }
    let family = style.family();
    // Two seeds alternate so bars feel like a consistent 2-bar phrase.
    let seeds = [rng.next(), rng.next()];
    for bar in 0..bars {
        let mut seed = seeds[bar % 2];
        let mut groove = groove_bar(style, bar, &mut seed, 0.3);
        let mut ghosts = [false; STEPS_PER_BAR];
        match level {
            DrumLevel::Light => {
                for (s, step) in groove.iter_mut().enumerate() {
                    step.retain(|&n| n == HAT_C || n == HAT_O || (n == KICK && s % 8 == 0));
                }
            }
            DrumLevel::Build => {
                // Riser: kick on quarters, snare density doubles each quarter of the section.
                for step in groove.iter_mut() {
                    step.clear();
                }
                let progress = (bar as f32 + 0.5) / bars as f32;
                let every = if progress < 0.5 {
                    4
                } else if progress < 0.75 {
                    2
                } else {
                    1
                };
                for s in 0..STEPS_PER_BAR {
                    if s % 4 == 0 {
                        groove[s].push(KICK);
                    }
                    if s % every == 0 {
                        groove[s].push(SNARE);
                    }
                }
            }
            DrumLevel::Full | DrumLevel::None => {}
        }
        if level == DrumLevel::Full && ghost_family(family) {
            let slots = [3usize, 7, 9, 11, 13, 15];
            for _ in 0..2 {
                let s = *rng.pick(&slots);
                if !groove[s].contains(&SNARE) && !groove[s].contains(&KICK) && rng.chance(0.7) {
                    groove[s].push(SNARE);
                    ghosts[s] = true;
                }
            }
        }
        if crash && bar == 0 && level != DrumLevel::Light {
            if !groove[0].contains(&CRASH) {
                groove[0].push(CRASH);
            }
        }
        let is_fill_bar = fill && bar + 1 == bars && level == DrumLevel::Full;
        if is_fill_bar {
            let fill_notes = [SNARE, SNARE, TOM_H, TOM_M, SNARE, TOM_M, TOM_L, TOM_L];
            let start = if rng.chance(0.5) { 12 } else { 8 };
            for (i, s) in (start..STEPS_PER_BAR).enumerate() {
                groove[s].retain(|&n| n == KICK);
                groove[s].push(fill_notes[(i + 8 - (STEPS_PER_BAR - start)) % fill_notes.len()]);
            }
        }
        for s in 0..STEPS_PER_BAR {
            let idx = bar * STEPS_PER_BAR + s;
            let hits = std::mem::take(&mut groove[s]);
            if hits.is_empty() {
                continue;
            }
            let mut vel = drum_velocity(&hits, s, ghosts[s], rng) as i32;
            if level == DrumLevel::Build {
                let progress = (bar * STEPS_PER_BAR + s) as f32 / (bars * STEPS_PER_BAR) as f32;
                vel = (55.0 + progress * 65.0) as i32;
            } else if is_fill_bar && s >= 8 && hits.iter().any(|&n| n != KICK && n != HAT_C) {
                // Fills crescendo into the next downbeat.
                vel = 78 + (s as i32 - 8) * 5;
            } else if level == DrumLevel::Light {
                vel = vel * 85 / 100;
            }
            part.steps[idx] = hits;
            part.vels[idx] = vel.clamp(1, 127) as u8;
        }
    }
    part
}

/// Generic accent curve for one-off melodic clips (no explicit velocities).
pub fn accent_velocities(notes: &[u8], steps_per_bar: usize, seed: u32) -> Vec<u8> {
    let mut rng = Rng::new(seed);
    let per_beat = (steps_per_bar / 4).max(1);
    notes
        .iter()
        .enumerate()
        .map(|(i, &n)| {
            if n == 0 {
                return 0;
            }
            let pos = i % steps_per_bar.max(1);
            let base = if pos == 0 {
                108
            } else if pos % per_beat == 0 {
                98
            } else if per_beat >= 2 && pos % (per_beat / 2).max(1) == 0 {
                86
            } else {
                74
            };
            humanize(&mut rng, base, 5)
        })
        .collect()
}

/// Velocities for an existing drum grid (used by one-off Generate).
pub fn drum_velocities(steps: &[Vec<u8>], seed: u32) -> Vec<u8> {
    let mut rng = Rng::new(seed);
    let n = steps.len().max(1);
    steps
        .iter()
        .enumerate()
        .map(|(i, hits)| {
            if hits.is_empty() {
                return 0;
            }
            let s16 = i * STEPS_PER_BAR / n;
            drum_velocity(hits, s16, false, &mut rng)
        })
        .collect()
}

// ─────────────────────── Concert-music toolkit ───────────────────────

/// Accompaniment texture: how a chord is spread out in time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Texture {
    /// Low–high–middle–high eighths (Mozart, Haydn).
    Alberti,
    /// Bach Prelude in C: bass, then a rising figure repeated per half bar.
    BrokenChord,
    /// Wide left-hand arpeggio over two octaves (Chopin nocturnes).
    Nocturne,
    /// Chord notes played bottom-to-top like a harp strum.
    Rolled,
    ArpUp,
    ArpUpDown,
    /// Repeating galloping string figure (film scores).
    Ostinato,
    /// Fast repeated chords (string tremolo).
    Tremolo,
    /// Block chords moving together (hymn / Bach chorale).
    Chorale,
    /// Long held chords (legato strings).
    Sustain,
}

impl Texture {
    pub fn label(self) -> &'static str {
        match self {
            Texture::Alberti => "Alberti bass",
            Texture::BrokenChord => "broken-chord arpeggio",
            Texture::Nocturne => "nocturne arpeggio",
            Texture::Rolled => "rolled chords (arpeggiando)",
            Texture::ArpUp => "ascending arpeggio",
            Texture::ArpUpDown => "up-and-down arpeggio",
            Texture::Ostinato => "galloping ostinato",
            Texture::Tremolo => "string tremolo",
            Texture::Chorale => "chorale texture",
            Texture::Sustain => "sustained strings (legato)",
        }
    }
}

/// (main textures, contrasting textures) for a concert genre.
pub fn textures_for(genre: Genre) -> (&'static [Texture], &'static [Texture]) {
    use Texture::*;
    match genre {
        Genre::Baroque => (&[BrokenChord, ArpUp], &[Chorale]),
        Genre::Classical => (&[Alberti], &[ArpUpDown, Chorale]),
        Genre::Romantic => (&[Nocturne], &[Rolled, Tremolo]),
        Genre::Impressionist => (&[Rolled, ArpUpDown], &[Sustain, Rolled]),
        Genre::Minimalist => (&[ArpUpDown, ArpUp], &[ArpUp, Ostinato]),
        Genre::Cinematic => (&[Ostinato], &[Tremolo, Sustain]),
        _ => (&[Sustain], &[Sustain]),
    }
}

/// Render an accompaniment texture across the progression (one chord per bar).
pub fn render_texture(prog: &[Chord], key: u8, texture: Texture, energy: u8, rng: &mut Rng) -> PolyPart {
    let bars = prog.len().max(1);
    let mut part = PolyPart::silent(bars * STEPS_PER_BAR);
    let mut prev: Vec<u8> = Vec::new();
    for (bar, chord) in prog.iter().enumerate() {
        let v = voice_lead(chord, key, &prev, 52, 76);
        if v.is_empty() {
            continue;
        }
        prev = v.clone();
        let mut bass = 36 + chord.root_pc(key);
        if bass > 47 {
            bass -= 12;
        }
        let top = v.get(3).copied().unwrap_or(v[0] + 12);
        let base = bar * STEPS_PER_BAR;
        let put = |part: &mut PolyPart, step: usize, notes: Vec<u8>, hold: usize, vel: i32, rng: &mut Rng| {
            let idx = base + step;
            if step < STEPS_PER_BAR {
                part.steps[idx] = notes;
                part.holds[idx] = hold.clamp(1, 64) as u8;
                part.vels[idx] = humanize(rng, vel, 4);
            }
        };
        match texture {
            Texture::Alberti => {
                let (low, mid, high) = (v[0], v[v.len() / 2], *v.last().unwrap());
                for (i, n) in [low, high, mid, high, low, high, mid, high].iter().enumerate() {
                    put(&mut part, i * 2, vec![*n], 2, if i % 4 == 0 { 92 } else { 76 }, rng);
                }
            }
            Texture::BrokenChord => {
                let n = [bass, v[0], v[1.min(v.len() - 1)], v[2.min(v.len() - 1)], top];
                for half in 0..2 {
                    for (i, &(idx, hold)) in [(0, 8), (1, 7), (2, 1), (3, 1), (4, 1), (2, 1), (3, 1), (4, 1)]
                        .iter()
                        .enumerate()
                    {
                        let vel = if i == 0 { 90 } else { 74 };
                        put(&mut part, half * 8 + i, vec![n[idx]], hold, vel, rng);
                    }
                }
            }
            Texture::Nocturne => {
                let t = chord.third_interval();
                let notes = [bass, bass + 7, bass + 12, bass + 12 + t, bass + 19, bass + 12 + t, bass + 12, bass + 7];
                for (i, n) in notes.iter().enumerate() {
                    put(&mut part, i * 2, vec![*n], 4, if i == 0 { 90 } else { 72 }, rng);
                }
            }
            Texture::Rolled => {
                let mut notes = vec![bass];
                notes.extend(v.iter().copied());
                let rolls: &[usize] = if energy >= 2 { &[0, 8] } else { &[0] };
                for &start in rolls {
                    let len = if rolls.len() == 2 { 8 } else { 16 };
                    for (j, n) in notes.iter().enumerate() {
                        let s = start + j;
                        put(&mut part, s, vec![*n], len - j, 80 - j as i32 * 2, rng);
                    }
                }
            }
            Texture::ArpUp | Texture::ArpUpDown => {
                let mut up: Vec<u8> = v.clone();
                up.push(v[0] + 12);
                let cycle: Vec<u8> = if texture == Texture::ArpUp {
                    up
                } else {
                    let mut c = up.clone();
                    c.extend(up.iter().rev().skip(1).take(up.len().saturating_sub(2)));
                    c
                };
                let step = if energy >= 3 || texture == Texture::ArpUp { 1 } else { 2 };
                for (i, s) in (0..STEPS_PER_BAR).step_by(step).enumerate() {
                    let vel = if s % 4 == 0 { 86 } else { 70 };
                    put(&mut part, s, vec![cycle[i % cycle.len()]], step + 1, vel, rng);
                }
            }
            Texture::Ostinato => {
                let low = 48 + chord.root_pc(key);
                let dyad = vec![low, low + 7];
                let steps: &[usize] = if energy >= 3 {
                    &[0, 2, 3, 4, 6, 7, 8, 10, 11, 12, 14, 15]
                } else {
                    &[0, 4, 8, 12]
                };
                for &s in steps {
                    let vel = if s % 4 == 0 { 96 } else { 74 };
                    put(&mut part, s, dyad.clone(), 1, vel, rng);
                }
            }
            Texture::Tremolo => {
                for s in 0..STEPS_PER_BAR {
                    put(&mut part, s, v.clone(), 1, if s % 4 == 0 { 78 } else { 66 }, rng);
                }
            }
            Texture::Chorale => {
                let mut notes = vec![bass + 12];
                notes.extend(v.iter().copied().filter(|&n| n > bass + 14));
                put(&mut part, 0, notes.clone(), 8, 88, rng);
                put(&mut part, 8, notes, 8, 80, rng);
            }
            Texture::Sustain => put(&mut part, 0, v.clone(), 16, 80, rng),
        }
    }
    part
}

/// Dynamic markings from pianissimo to fortissimo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Dynamic {
    Pp,
    P,
    Mp,
    Mf,
    F,
    Ff,
}

impl Dynamic {
    pub fn label(self) -> &'static str {
        match self {
            Dynamic::Pp => "pp",
            Dynamic::P => "p",
            Dynamic::Mp => "mp",
            Dynamic::Mf => "mf",
            Dynamic::F => "f",
            Dynamic::Ff => "ff",
        }
    }

    fn velocity(self) -> f32 {
        match self {
            Dynamic::Pp => 42.0,
            Dynamic::P => 56.0,
            Dynamic::Mp => 70.0,
            Dynamic::Mf => 86.0,
            Dynamic::F => 102.0,
            Dynamic::Ff => 118.0,
        }
    }
}

/// "mf", "p cresc. → f" or "f dim. → pp".
pub fn dynamics_label(start: Dynamic, end: Dynamic) -> String {
    match start.cmp(&end) {
        std::cmp::Ordering::Equal => start.label().to_string(),
        std::cmp::Ordering::Less => format!("{} cresc. to {}", start.label(), end.label()),
        std::cmp::Ordering::Greater => format!("{} dim. to {}", start.label(), end.label()),
    }
}

/// Scale velocities to a dynamic level, ramping start → end across the clip
/// (crescendo / decrescendo). Accents inside the part are kept relative.
pub fn apply_dynamics(vels: &mut [u8], start: Dynamic, end: Dynamic) {
    let n = vels.len().max(1) as f32;
    let (a, b) = (start.velocity(), end.velocity());
    for (i, v) in vels.iter_mut().enumerate() {
        if *v == 0 {
            continue;
        }
        let level = a + (b - a) * (i as f32 / n);
        *v = ((*v as f32) * level / 96.0).round().clamp(1.0, 127.0) as u8;
    }
}

/// Timpani pitch in the classical sweet spot (about F2–F3). The lower drum
/// takes the dominant, the upper drum the tonic — standard two-drum tuning.
fn timpani_note(pc: u8, tonic: u8) -> u8 {
    let pc = pc % 12;
    let tonic = tonic % 12;
    // Place the tonic on C3–B3 (48–59), dominant a fifth below when that stays >= F2.
    let upper = 48 + tonic;
    if pc == tonic {
        upper
    } else {
        let lower = 48 + pc;
        if lower >= upper {
            lower - 12
        } else {
            lower
        }
        .clamp(41, 57)
    }
}

/// Timpani part. Baroque and Classical drums stay on tonic and dominant and
/// mostly mark cadences, not every bar. Later styles may follow the chord root
/// but still avoid a four-on-the-floor kick pattern. `roll` writes an eighth-note
/// roll that swells, not a stream of full-velocity sixteenths.
pub fn render_timpani(prog: &[Chord], key: u8, genre: Genre, energy: u8, roll: bool, rng: &mut Rng) -> PolyPart {
    let bars = prog.len().max(1);
    let mut part = PolyPart::silent(bars * STEPS_PER_BAR);
    let (tonic_pc, dom_pc) = (key % 12, (key + 7) % 12);
    let concert = matches!(genre, Genre::Baroque | Genre::Classical | Genre::Romantic);
    let strict = matches!(genre, Genre::Baroque | Genre::Classical);
    for (bar, chord) in prog.iter().enumerate() {
        let root = chord.root_pc(key);
        let pcs = chord.core_pcs(key);
        let prev_root = if bar > 0 { prog[bar - 1].root_pc(key) } else { root };
        let next_root = prog.get(bar + 1).map(|c| c.root_pc(key));
        let cadence = root == tonic_pc && (bar + 1 == bars || bar % 4 == 3 || prev_root == dom_pc);
        let half = root == dom_pc
            && (bar + 1 == bars || next_root == Some(tonic_pc) || bar % 4 == 3 || bar % 4 == 2);
        let note_pc = if strict {
            if root == dom_pc || (!pcs.contains(&tonic_pc) && pcs.contains(&dom_pc)) {
                Some(dom_pc)
            } else if pcs.contains(&tonic_pc) {
                Some(tonic_pc)
            } else {
                None
            }
        } else if concert && (root == tonic_pc || root == dom_pc) {
            Some(if root == dom_pc { dom_pc } else { tonic_pc })
        } else {
            Some(root)
        };
        let Some(pc) = note_pc else { continue };
        // Concert writing: rest through the phrase and speak on the cadence,
        // the dominant arrival, or once at the start of a loud section.
        if concert && !cadence && !half && !(energy >= 3 && bar % 4 == 0) {
            continue;
        }
        let note = timpani_note(pc, tonic_pc);
        let base = bar * STEPS_PER_BAR;
        if roll && bar + 2 >= bars {
            for s in (0..STEPS_PER_BAR).step_by(2) {
                let swell = 58 + (s as i32) * 2;
                part.steps[base + s] = vec![note];
                part.holds[base + s] = 2;
                part.vels[base + s] = humanize(rng, swell, 3);
            }
            continue;
        }
        let hits: &[(usize, i32)] = if concert {
            &[(0, 78)]
        } else {
            match energy {
                0..=2 => &[(0, 72)],
                3 => &[(0, 80), (8, 68)],
                _ => &[(0, 86), (8, 74)],
            }
        };
        for &(s, vel) in hits {
            part.steps[base + s] = vec![note];
            // Let the head ring instead of choking it after one beat.
            part.holds[base + s] = 12;
            part.vels[base + s] = humanize(rng, vel, 4);
        }
    }
    part
}

/// Name the cadence formed by the last two chords, for teaching labels.
pub fn cadence_name(prog: &[Chord], minor: bool) -> Option<&'static str> {
    let (pen, last) = match prog {
        [.., a, b] => (a, b),
        _ => return None,
    };
    let vi = if minor { 8 } else { 9 };
    match (pen.offset, last.offset) {
        (7, 0) => Some("perfect cadence (V–I)"),
        (5, 0) => Some("plagal cadence (IV–I)"),
        (7, x) if x == vi => Some("deceptive cadence (V–vi)"),
        (_, 7) => Some("half cadence (ends on V)"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_roman_numerals() {
        let p = parse_progression("I V vi IV bVII ii7 V7 Imaj7 iiø bVImaj7 V7b9");
        assert_eq!(p.len(), 11);
        assert_eq!(p[0], Chord { offset: 0, q: Q::Maj });
        assert_eq!(p[1], Chord { offset: 7, q: Q::Maj });
        assert_eq!(p[2], Chord { offset: 9, q: Q::Min });
        assert_eq!(p[3], Chord { offset: 5, q: Q::Maj });
        assert_eq!(p[4], Chord { offset: 10, q: Q::Maj });
        assert_eq!(p[5].q, Q::Min7);
        assert_eq!(p[6].q, Q::Dom7);
        assert_eq!(p[7].q, Q::Maj7);
        assert_eq!(p[8], Chord { offset: 2, q: Q::HalfDim });
        assert_eq!(p[9], Chord { offset: 8, q: Q::Maj7 });
        assert_eq!(p[10].q, Q::Dom7b9);
        assert_eq!(p[4].name(0), "Bb");
    }

    #[test]
    fn every_bank_entry_parses() {
        for g in [
            Genre::Pop,
            Genre::Edm,
            Genre::Synthwave,
            Genre::HipHop,
            Genre::Trap,
            Genre::RnB,
            Genre::Funk,
            Genre::Rock,
            Genre::Metal,
            Genre::NuMetal,
            Genre::Djent,
            Genre::PercMetal,
            Genre::ModalMetal,
            Genre::Jazz,
            Genre::Blues,
            Genre::Reggae,
            Genre::Latin,
            Genre::Bossa,
            Genre::Afro,
            Genre::Ambient,
            Genre::Country,
            Genre::World,
            Genre::Classical,
            Genre::Baroque,
            Genre::Romantic,
            Genre::Impressionist,
            Genre::Minimalist,
            Genre::Cinematic,
        ] {
            let (maj, min) = banks(g);
            for text in maj.iter().chain(min.iter()) {
                let n = text.split_whitespace().count();
                assert_eq!(parse_progression(text).len(), n, "{g:?}: {text}");
            }
            for minor in [false, true] {
                for text in bridge_bank(g, minor) {
                    let n = text.split_whitespace().count();
                    assert_eq!(parse_progression(text).len(), n, "{g:?} bridge: {text}");
                }
            }
        }
    }

    #[test]
    fn each_genre_has_its_own_progressions() {
        let genres = [
            Genre::Pop, Genre::Edm, Genre::Synthwave, Genre::HipHop, Genre::Trap, Genre::RnB,
            Genre::Funk, Genre::Rock, Genre::Metal, Genre::NuMetal, Genre::Djent, Genre::PercMetal, Genre::ModalMetal, Genre::Jazz, Genre::Blues, Genre::Reggae,
            Genre::Latin, Genre::Bossa, Genre::Afro, Genre::Ambient, Genre::Country, Genre::World,
            Genre::Classical, Genre::Baroque, Genre::Romantic, Genre::Impressionist,
            Genre::Minimalist, Genre::Cinematic,
        ];
        for g in genres {
            let (maj, min) = banks(g);
            let need = match g {
                Genre::Jazz | Genre::Blues | Genre::Classical | Genre::Baroque | Genre::Romantic | Genre::Cinematic => 8,
                Genre::Trap | Genre::Reggae | Genre::Funk => 6,
                _ => 7,
            };
            assert!(maj.len() >= need, "{g:?} major bank has only {}", maj.len());
            assert!(min.len() >= need, "{g:?} minor bank has only {}", min.len());
        }
        // Neighbouring genres should not share the same major vocabulary.
        let signature = |g: Genre| banks(g).0.join("|");
        for (i, a) in genres.iter().enumerate() {
            for b in genres.iter().skip(i + 1) {
                assert_ne!(signature(*a), signature(*b), "{a:?} and {b:?} share a major bank");
            }
        }
        for g in [Genre::Classical, Genre::Baroque, Genre::Romantic] {
            let (maj, min) = banks(g);
            for text in maj.iter().chain(min.iter()) {
                let n = text.split_whitespace().count();
                assert_eq!(n, 8, "{g:?} phrase should be an 8-bar period ({n}): {text}");
                assert!(!text.starts_with("I V vi IV"), "{g:?} opens like a pop loop: {text}");
            }
        }
        for text in banks(Genre::Jazz).0.iter().chain(banks(Genre::Jazz).1.iter()) {
            let n = text.split_whitespace().count();
            assert!(n >= 8, "jazz phrase too short ({n}): {text}");
        }
        assert!(banks(Genre::Trap).0.iter().any(|t| t.split_whitespace().count() == 2));
        assert!(banks(Genre::Reggae).0.iter().any(|t| t.split_whitespace().count() == 2));
        for text in banks(Genre::Blues).0.iter().chain(banks(Genre::Blues).1.iter()) {
            assert_eq!(text.split_whitespace().count(), 12, "blues form is 12 bars: {text}");
        }
        // Classical harmony must not reuse the house/pop axis.
        let axis = ["I V vi IV", "vi IV I V", "i bVI bIII bVII"];
        for g in [Genre::Classical, Genre::Baroque, Genre::Romantic] {
            let (maj, min) = banks(g);
            for text in maj.iter().chain(min.iter()) {
                assert!(!axis.contains(text), "{g:?} still uses {text}");
            }
        }
    }

    #[test]
    fn songs_use_more_than_four_roots() {
        for g in [Genre::Pop, Genre::Rock, Genre::Edm, Genre::HipHop, Genre::Country, Genre::World] {
            let (mut wide, mut seven) = (0, 0);
            for seed in 1..=100u32 {
                let progs = pick_song_progressions(g, seed % 2 == 0, &mut Rng::new(seed * 31));
                let most = progs.iter().map(|p| crate::progressions::distinct_roots(p)).max().unwrap();
                wide += (most >= 5) as usize;
                seven += (most >= 7) as usize;
            }
            assert!(wide >= 85, "{g:?}: only {wide} of 100 songs leave the four-chord loop");
            assert!(seven >= 15, "{g:?}: only {seven} of 100 songs reach seven roots");
        }
    }

    #[test]
    fn voice_leading_moves_little() {
        let prog = parse_progression("I vi IV V");
        let mut prev = Vec::new();
        for c in &prog {
            let v = voice_lead(c, 0, &prev, 50, 76);
            assert!(!v.is_empty());
            if !prev.is_empty() {
                let motion: i32 = v
                    .iter()
                    .zip(prev.iter())
                    .map(|(a, b)| (*a as i32 - *b as i32).abs())
                    .sum();
                assert!(motion <= 12, "too much motion {motion} for {c:?}");
            }
            prev = v;
        }
    }

    #[test]
    fn melody_lands_chord_tones_on_downbeats() {
        let prog = parse_progression("I V vi IV");
        let mut rng = Rng::new(7);
        let m = render_melody(&prog, 0, Genre::Pop, ScaleKind::Major, MelodyShape::Chorus, &mut rng);
        assert_eq!(m.notes.len(), 64);
        for (bar, chord) in prog.iter().enumerate() {
            let first = (0..STEPS_PER_BAR)
                .map(|s| m.notes[bar * STEPS_PER_BAR + s])
                .find(|&n| n != 0);
            if let Some(n) = first {
                assert!(chord.core_pcs(0).contains(&(n % 12)), "bar {bar} starts on {n}");
            }
        }
    }

    #[test]
    fn textures_fill_every_bar() {
        let prog = parse_progression("I IV V I");
        for t in [
            Texture::Alberti,
            Texture::BrokenChord,
            Texture::Nocturne,
            Texture::Rolled,
            Texture::ArpUp,
            Texture::ArpUpDown,
            Texture::Ostinato,
            Texture::Tremolo,
            Texture::Chorale,
            Texture::Sustain,
        ] {
            let p = render_texture(&prog, 0, t, 3, &mut Rng::new(5));
            for bar in 0..4 {
                assert!(!p.steps[bar * 16].is_empty(), "{t:?} bar {bar} has no downbeat");
            }
        }
    }

    #[test]
    fn crescendo_ramps_velocity() {
        let mut v = vec![90u8; 64];
        apply_dynamics(&mut v, Dynamic::P, Dynamic::Ff);
        assert!(v[0] < 60 && v[63] > 105, "{} → {}", v[0], v[63]);
    }

    #[test]
    fn classical_timpani_only_tonic_and_dominant() {
        let prog = parse_progression("I IV V I vi ii V I");
        let p = render_timpani(&prog, 0, Genre::Classical, 3, false, &mut Rng::new(1));
        let hits: Vec<u8> = p.steps.iter().flatten().copied().collect();
        assert!(!hits.is_empty(), "classical cadence should get a timpani stroke");
        for n in &hits {
            assert!(*n % 12 == 0 || *n % 12 == 7, "timpani on {n}");
            assert!((41..=59).contains(n), "timpani out of range {n}");
        }
        // A classical phrase must not pulse on every beat.
        let struck = p.steps.iter().filter(|s| !s.is_empty()).count();
        assert!(struck <= prog.len(), "timpani too busy: {struck} strokes in {} bars", prog.len());
        assert_eq!(cadence_name(&prog, false), Some("perfect cadence (V–I)"));
        // Dominant drums answer the tonic on the half cadence.
        let dom = render_timpani(&parse_progression("I IV V I"), 0, Genre::Classical, 4, false, &mut Rng::new(2));
        assert!(dom.steps.iter().flatten().any(|n| n % 12 == 7), "expected a dominant timpani stroke");
    }

    #[test]
    fn concert_styles_use_concert_harmony() {
        use crate::styles::GenerateStyle;
        let g = |label: &str| genre_for(GenerateStyle::named(label).unwrap());
        assert_eq!(g("Classical Sonata"), Genre::Classical);
        assert_eq!(g("Classical Minuet"), Genre::Classical);
        assert_eq!(g("String Quartet"), Genre::Classical);
        assert_eq!(g("Piano Étude"), Genre::Classical);
        assert_eq!(g("Choir Hymn"), Genre::Classical);
        assert_eq!(g("Fanfare"), Genre::Classical);
        assert_eq!(g("Renaissance Dance"), Genre::Baroque);
        assert_eq!(g("Gregorian Chant"), Genre::Baroque);
        assert_eq!(g("Opera Aria"), Genre::Romantic);
        assert_ne!(g("Drone Hymn 4st"), Genre::Classical);
    }

    #[test]
    fn nu_metal_and_djent_are_their_own_genres() {
        let g = |label: &str| genre_for(GenerateStyle::named(label).unwrap());
        assert_eq!(g("Nu Metal"), Genre::NuMetal);
        assert_eq!(g("Alt Metal"), Genre::NuMetal);
        assert_eq!(g("Rap Metal"), Genre::NuMetal);
        assert_eq!(g("Nu Metal Groove"), Genre::NuMetal);
        assert_eq!(g("Djent"), Genre::Djent);
        assert_eq!(g("Prog Djent"), Genre::Djent);
        assert_eq!(g("Modern Metal"), Genre::Djent);
        assert_eq!(g("Metal"), Genre::Metal);
        assert_eq!(GenerateStyle::named("Nu Metal").unwrap().kit(), "Metal Kit");
        assert_eq!(GenerateStyle::named("Djent").unwrap().rhythm_label(), "Syncopated");
        assert_eq!(GenerateStyle::named("Nu Metal").unwrap().rhythm_label(), "Half-time");
        assert_eq!(g("Percussive Metal"), Genre::PercMetal);
        assert_eq!(g("Percussive Metal Drive"), Genre::PercMetal);
        assert_eq!(g("Modal Alt Metal"), Genre::ModalMetal);
        assert_eq!(g("Modal Alt Metal Drive"), Genre::ModalMetal);
        assert_eq!(GenerateStyle::named("Percussive Metal").unwrap().rhythm_label(), "Dense");
        assert_eq!(GenerateStyle::named("Modal Alt Metal").unwrap().rhythm_label(), "Gallop");
        assert_eq!(GenerateStyle::named("Alt Metal").unwrap().rhythm_label(), "Half-time");
    }

    #[test]
    fn nu_metal_and_djent_drums_differ_from_generic_metal() {
        let metal = GenerateStyle::named("Metal").unwrap();
        let nu = GenerateStyle::named("Nu Metal").unwrap();
        let djent = GenerateStyle::named("Djent").unwrap();
        let mut a = 1u32;
        let mut b = 1u32;
        let mut c = 1u32;
        let metal_g = crate::grooves::groove_bar(metal, 0, &mut a, 0.3);
        let nu_g = crate::grooves::groove_bar(nu, 0, &mut b, 0.3);
        let dj_g = crate::grooves::groove_bar(djent, 0, &mut c, 0.3);
        assert_ne!(metal_g, nu_g);
        assert_ne!(metal_g, dj_g);
        assert_ne!(nu_g, dj_g);
        let nu_kicks = nu_g.iter().filter(|s| s.contains(&36)).count();
        let dj_hats = dj_g.iter().filter(|s| s.contains(&42)).count();
        assert!(nu_kicks >= 3, "nu metal kick pocket {nu_kicks}");
        assert_eq!(dj_hats, 16, "djent hats stay on every 16th");
    }

    #[test]
    fn percussive_and_modal_metal_drums_differ_from_nu_metal() {
        let nu = GenerateStyle::named("Nu Metal").unwrap();
        let perc = GenerateStyle::named("Percussive Metal").unwrap();
        let modal = GenerateStyle::named("Modal Alt Metal").unwrap();
        let mut a = 1u32;
        let mut b = 2u32;
        let mut c = 3u32;
        let nu_g = crate::grooves::groove_bar(nu, 1, &mut a, 0.3);
        let perc_g = crate::grooves::groove_bar(perc, 1, &mut b, 0.3);
        let modal_g = crate::grooves::groove_bar(modal, 1, &mut c, 0.3);
        assert_ne!(nu_g, perc_g);
        assert_ne!(nu_g, modal_g);
        assert_ne!(perc_g, modal_g);
        let perc_kicks = perc_g.iter().filter(|s| s.contains(&36)).count();
        assert!(perc_kicks >= 8, "percussive metal double-kick {perc_kicks}");
        assert!(perc_g[0].contains(&52), "china on the downbeat");
        assert!(modal_g[14].is_empty() && modal_g[15].is_empty(), "modal alt metal stop");
    }

    #[test]
    fn walking_bass_hits_every_beat() {
        let prog = parse_progression("ii7 V7 Imaj7 VI7");
        let mut rng = Rng::new(3);
        let b = render_bass(&prog, 0, Genre::Jazz, 2, &mut rng);
        for bar in 0..4 {
            for beat in 0..4 {
                assert_ne!(b.notes[bar * 16 + beat * 4], 0);
            }
        }
    }

    #[test]
    fn film_cue_bass_holds_tonic_pedal() {
        let prog = parse_progression("i v bVII IV");
        let mut rng = Rng::new(9);
        let b = render_bass(&prog, 9, Genre::Cinematic, 2, &mut rng);
        let tonic = b.notes[0] % 12;
        for bar in 0..4 {
            assert_eq!(b.notes[bar * 16] % 12, tonic, "bar {bar} should stay on the pedal");
        }
    }

    #[test]
    fn film_melody_avoids_chord_roots_on_downbeats() {
        let prog = parse_progression("i v bVII IV");
        let key = 9;
        for seed in 1..12 {
            let mut rng = Rng::new(seed);
            let m = render_melody(
                &prog,
                key,
                Genre::Cinematic,
                ScaleKind::Minor,
                MelodyShape::Verse,
                &mut rng,
            );
            for (bar, chord) in prog.iter().enumerate() {
                let first = (0..STEPS_PER_BAR)
                    .map(|s| m.notes[bar * STEPS_PER_BAR + s])
                    .find(|&n| n != 0);
                if let Some(n) = first {
                    assert_ne!(n % 12, chord.root_pc(key), "seed {seed} bar {bar} lands on the root");
                }
            }
        }
    }
}
