//! World + era style catalog for Generate — grooves, BPM, kit hints.
//!
//! Patterns are informed by common practice across clave / iqaʿ / aksak / tala /
//! and popular-music drum idioms (house, boom-bap, one-drop, samba, etc.).

/// Rhythmic engine used to build 16-step (8th-note) grooves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrooveFamily {
    FourOnFloor,
    BoomBap,
    Trap,
    Rock,
    Breakbeat,
    Ambient,
    JazzSwing,
    Funk,
    Disco,
    OneDrop,
    Ska,
    Clave32,
    Clave23,
    Samba,
    Bossa,
    Cumbia,
    Triplet68,
    Maqsum,
    Bhangra,
    Afrobeat,
    Highlife,
    DnB,
    Techno,
    Trance,
    March,
    Waltz,
    Polka,
    Taiko,
    Powwow,
    Aksak7,
    Metal,
    Country,
    Blues,
}

impl GrooveFamily {
    /// Steps per clip = one bar of 16th notes (or half-bar for sparse feels).
    pub fn default_steps(self) -> usize {
        match self {
            Self::Ambient => 8,
            // Everything else uses a full 16th-note bar so pockets stay authentic.
            _ => 16,
        }
    }

    /// Clip length in beats for one groove cycle (1 bar = 4; clave uses 2 scenes × 4).
    pub fn default_length_beats(self) -> f32 {
        match self {
            Self::Ambient => 8.0,
            Self::Waltz | Self::Triplet68 => 6.0, // compound bar feel
            Self::Aksak7 => 7.0,                  // one 7/8 cycle
            Self::Clave32 | Self::Clave23 => 4.0, // pair scenes for 2-bar clave
            Self::JazzSwing | Self::Bossa | Self::Blues => 4.0,
            Self::DnB | Self::Breakbeat | Self::Trap => 4.0,
            _ => 4.0,
        }
    }

    /// Suggested melodic rhythm feel when this style is selected.
    pub fn default_rhythm_label(self) -> &'static str {
        match self {
            Self::BoomBap | Self::Funk | Self::JazzSwing | Self::Blues | Self::OneDrop => "Swing",
            Self::FourOnFloor | Self::Techno | Self::Trance | Self::Disco => "Straight",
            Self::Ambient => "Sparse",
            Self::Trap | Self::DnB | Self::Breakbeat => "Dense",
            _ => "Syncopated",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct StyleInfo {
    pub label: &'static str,
    pub region: &'static str,
    pub bpm: f32,
    pub family: GrooveFamily,
    pub kit: &'static str,
}

/// Compact handle into [`STYLES`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GenerateStyle(pub u16);

impl Default for GenerateStyle {
    fn default() -> Self {
        Self::named("Hip-Hop Boom-Bap").unwrap_or(Self(0))
    }
}

impl GenerateStyle {
    pub fn info(self) -> &'static StyleInfo {
        STYLES
            .get(self.0 as usize)
            .unwrap_or(&STYLES[0])
    }

    pub fn label(self) -> &'static str {
        self.info().label
    }

    pub fn region(self) -> &'static str {
        self.info().region
    }

    pub fn bpm(self) -> f32 {
        self.info().bpm
    }

    pub fn family(self) -> GrooveFamily {
        self.info().family
    }

    pub fn kit(self) -> &'static str {
        self.info().kit
    }

    /// Default step-sequencer resolution for this style (4 / 8 / 16).
    pub fn default_steps(self) -> usize {
        self.family().default_steps()
    }

    /// Default clip length in beats for this style.
    pub fn default_length_beats(self) -> f32 {
        self.family().default_length_beats()
    }

    pub fn named(label: &str) -> Option<Self> {
        STYLES
            .iter()
            .position(|s| s.label == label)
            .map(|i| Self(i as u16))
    }

    pub fn all() -> impl Iterator<Item = Self> {
        (0..STYLES.len() as u16).map(Self)
    }

    pub fn regions() -> Vec<&'static str> {
        let mut out = Vec::new();
        for s in STYLES {
            if !out.contains(&s.region) {
                out.push(s.region);
            }
        }
        out
    }
}

/// Curated cross-world / cross-era styles (not every subgenre — playable starters).
pub static STYLES: &[StyleInfo] = &[
    // ——— Electronic & club ———
    StyleInfo { label: "House", region: "Electronic", bpm: 124.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Deep House", region: "Electronic", bpm: 120.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Techno", region: "Electronic", bpm: 130.0, family: GrooveFamily::Techno, kit: "Electronic Kit" },
    StyleInfo { label: "Trance", region: "Electronic", bpm: 138.0, family: GrooveFamily::Trance, kit: "Electronic Kit" },
    StyleInfo { label: "Synthwave", region: "Electronic", bpm: 100.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Disco", region: "Electronic", bpm: 118.0, family: GrooveFamily::Disco, kit: "Electronic Kit" },
    StyleInfo { label: "Drum & Bass", region: "Electronic", bpm: 174.0, family: GrooveFamily::DnB, kit: "Standard Kit" },
    StyleInfo { label: "Breakbeat", region: "Electronic", bpm: 135.0, family: GrooveFamily::Breakbeat, kit: "Standard Kit" },
    StyleInfo { label: "Ambient", region: "Electronic", bpm: 80.0, family: GrooveFamily::Ambient, kit: "Room Kit" },
    StyleInfo { label: "UK Garage", region: "Electronic", bpm: 132.0, family: GrooveFamily::Breakbeat, kit: "Electronic Kit" },
    // ——— Hip-Hop / R&B ———
    StyleInfo { label: "Hip-Hop Boom-Bap", region: "Hip-Hop & R&B", bpm: 90.0, family: GrooveFamily::BoomBap, kit: "Analog 808 Kit" },
    StyleInfo { label: "Trap", region: "Hip-Hop & R&B", bpm: 140.0, family: GrooveFamily::Trap, kit: "Analog 808 Kit" },
    StyleInfo { label: "Drill", region: "Hip-Hop & R&B", bpm: 142.0, family: GrooveFamily::Trap, kit: "Analog 808 Kit" },
    StyleInfo { label: "G-Funk", region: "Hip-Hop & R&B", bpm: 96.0, family: GrooveFamily::Funk, kit: "Analog 808 Kit" },
    StyleInfo { label: "Neo-Soul", region: "Hip-Hop & R&B", bpm: 88.0, family: GrooveFamily::JazzSwing, kit: "Jazz Kit" },
    StyleInfo { label: "Funk", region: "Hip-Hop & R&B", bpm: 100.0, family: GrooveFamily::Funk, kit: "Power Kit" },
    StyleInfo { label: "Phonk", region: "Hip-Hop & R&B", bpm: 130.0, family: GrooveFamily::Trap, kit: "Analog 808 Kit" },
    // ——— Rock / Metal / Punk ———
    StyleInfo { label: "Classic Rock", region: "Rock & Metal", bpm: 120.0, family: GrooveFamily::Rock, kit: "Power Kit" },
    StyleInfo { label: "Indie Rock", region: "Rock & Metal", bpm: 118.0, family: GrooveFamily::Rock, kit: "Room Kit" },
    StyleInfo { label: "Punk", region: "Rock & Metal", bpm: 180.0, family: GrooveFamily::Rock, kit: "Power Kit" },
    StyleInfo { label: "Metal", region: "Rock & Metal", bpm: 160.0, family: GrooveFamily::Metal, kit: "Power Kit" },
    StyleInfo { label: "Shoegaze", region: "Rock & Metal", bpm: 110.0, family: GrooveFamily::Ambient, kit: "Room Kit" },
    StyleInfo { label: "Post-Rock", region: "Rock & Metal", bpm: 100.0, family: GrooveFamily::Ambient, kit: "Room Kit" },
    // ——— Jazz / Blues ———
    StyleInfo { label: "Swing Jazz", region: "Jazz & Blues", bpm: 140.0, family: GrooveFamily::JazzSwing, kit: "Jazz Kit" },
    StyleInfo { label: "Bebop", region: "Jazz & Blues", bpm: 200.0, family: GrooveFamily::JazzSwing, kit: "Jazz Kit" },
    StyleInfo { label: "Modal Jazz", region: "Jazz & Blues", bpm: 100.0, family: GrooveFamily::JazzSwing, kit: "Jazz Kit" },
    StyleInfo { label: "Blues Shuffle", region: "Jazz & Blues", bpm: 85.0, family: GrooveFamily::Blues, kit: "Jazz Kit" },
    StyleInfo { label: "Gypsy Jazz", region: "Jazz & Blues", bpm: 180.0, family: GrooveFamily::JazzSwing, kit: "Jazz Kit" },
    // ——— Pop / Song ———
    StyleInfo { label: "Pop", region: "Pop & Song", bpm: 120.0, family: GrooveFamily::Rock, kit: "Electronic Kit" },
    StyleInfo { label: "K-Pop", region: "Pop & Song", bpm: 128.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "City Pop", region: "Pop & Song", bpm: 108.0, family: GrooveFamily::Disco, kit: "Electronic Kit" },
    StyleInfo { label: "Country", region: "Pop & Song", bpm: 100.0, family: GrooveFamily::Country, kit: "Room Kit" },
    StyleInfo { label: "Folk Ballad", region: "Pop & Song", bpm: 90.0, family: GrooveFamily::Ambient, kit: "Room Kit" },
    // ——— Caribbean ———
    StyleInfo { label: "Reggae One-Drop", region: "Caribbean", bpm: 78.0, family: GrooveFamily::OneDrop, kit: "Room Kit" },
    StyleInfo { label: "Dancehall", region: "Caribbean", bpm: 100.0, family: GrooveFamily::OneDrop, kit: "Analog 808 Kit" },
    StyleInfo { label: "Ska", region: "Caribbean", bpm: 140.0, family: GrooveFamily::Ska, kit: "Power Kit" },
    StyleInfo { label: "Soca", region: "Caribbean", bpm: 150.0, family: GrooveFamily::FourOnFloor, kit: "Standard Kit" },
    StyleInfo { label: "Calypso", region: "Caribbean", bpm: 120.0, family: GrooveFamily::Clave32, kit: "Standard Kit" },
    StyleInfo { label: "Kompa", region: "Caribbean", bpm: 100.0, family: GrooveFamily::Disco, kit: "Room Kit" },
    // ——— Latin / Brazil ———
    StyleInfo { label: "Salsa (3-2 Clave)", region: "Latin & Brazil", bpm: 95.0, family: GrooveFamily::Clave32, kit: "Standard Kit" },
    StyleInfo { label: "Salsa (2-3 Clave)", region: "Latin & Brazil", bpm: 95.0, family: GrooveFamily::Clave23, kit: "Standard Kit" },
    StyleInfo { label: "Cumbia", region: "Latin & Brazil", bpm: 92.0, family: GrooveFamily::Cumbia, kit: "Room Kit" },
    StyleInfo { label: "Merengue", region: "Latin & Brazil", bpm: 140.0, family: GrooveFamily::March, kit: "Power Kit" },
    StyleInfo { label: "Bachata", region: "Latin & Brazil", bpm: 128.0, family: GrooveFamily::Rock, kit: "Room Kit" },
    StyleInfo { label: "Tango", region: "Latin & Brazil", bpm: 66.0, family: GrooveFamily::March, kit: "Jazz Kit" },
    StyleInfo { label: "Milonga", region: "Latin & Brazil", bpm: 100.0, family: GrooveFamily::Clave32, kit: "Jazz Kit" },
    StyleInfo { label: "Samba", region: "Latin & Brazil", bpm: 105.0, family: GrooveFamily::Samba, kit: "Standard Kit" },
    StyleInfo { label: "Bossa Nova", region: "Latin & Brazil", bpm: 120.0, family: GrooveFamily::Bossa, kit: "Jazz Kit" },
    StyleInfo { label: "Baião", region: "Latin & Brazil", bpm: 110.0, family: GrooveFamily::Triplet68, kit: "Room Kit" },
    StyleInfo { label: "Baile Funk", region: "Latin & Brazil", bpm: 130.0, family: GrooveFamily::Trap, kit: "Analog 808 Kit" },
    StyleInfo { label: "Reggaeton", region: "Latin & Brazil", bpm: 95.0, family: GrooveFamily::Clave32, kit: "Analog 808 Kit" },
    // ——— Africa ———
    StyleInfo { label: "Afrobeat", region: "Africa", bpm: 110.0, family: GrooveFamily::Afrobeat, kit: "Standard Kit" },
    StyleInfo { label: "Afrobeats", region: "Africa", bpm: 105.0, family: GrooveFamily::Afrobeat, kit: "Electronic Kit" },
    StyleInfo { label: "Highlife", region: "Africa", bpm: 120.0, family: GrooveFamily::Highlife, kit: "Room Kit" },
    StyleInfo { label: "Amapiano", region: "Africa", bpm: 112.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Gqom", region: "Africa", bpm: 120.0, family: GrooveFamily::Techno, kit: "Electronic Kit" },
    StyleInfo { label: "Soukous", region: "Africa", bpm: 125.0, family: GrooveFamily::Clave32, kit: "Standard Kit" },
    StyleInfo { label: "Mbalax", region: "Africa", bpm: 130.0, family: GrooveFamily::Triplet68, kit: "Standard Kit" },
    StyleInfo { label: "Desert Blues", region: "Africa", bpm: 90.0, family: GrooveFamily::Blues, kit: "Room Kit" },
    // ——— Middle East / N. Africa ———
    StyleInfo { label: "Maqsum", region: "Middle East & N. Africa", bpm: 100.0, family: GrooveFamily::Maqsum, kit: "Room Kit" },
    StyleInfo { label: "Baladi", region: "Middle East & N. Africa", bpm: 100.0, family: GrooveFamily::Maqsum, kit: "Room Kit" },
    StyleInfo { label: "Saidi", region: "Middle East & N. Africa", bpm: 110.0, family: GrooveFamily::Maqsum, kit: "Power Kit" },
    StyleInfo { label: "Malfuf", region: "Middle East & N. Africa", bpm: 120.0, family: GrooveFamily::Clave32, kit: "Room Kit" },
    StyleInfo { label: "Raï", region: "Middle East & N. Africa", bpm: 110.0, family: GrooveFamily::Disco, kit: "Electronic Kit" },
    StyleInfo { label: "Gnawa", region: "Middle East & N. Africa", bpm: 90.0, family: GrooveFamily::Triplet68, kit: "Room Kit" },
    StyleInfo { label: "Dabke", region: "Middle East & N. Africa", bpm: 120.0, family: GrooveFamily::March, kit: "Power Kit" },
    // ——— South Asia ———
    StyleInfo { label: "Bhangra", region: "South Asia", bpm: 130.0, family: GrooveFamily::Bhangra, kit: "Power Kit" },
    StyleInfo { label: "Bollywood", region: "South Asia", bpm: 120.0, family: GrooveFamily::Disco, kit: "Electronic Kit" },
    StyleInfo { label: "Keherwa (Tabla)", region: "South Asia", bpm: 100.0, family: GrooveFamily::Bhangra, kit: "Room Kit" },
    StyleInfo { label: "Dadra", region: "South Asia", bpm: 90.0, family: GrooveFamily::Triplet68, kit: "Room Kit" },
    StyleInfo { label: "Qawwali", region: "South Asia", bpm: 100.0, family: GrooveFamily::Triplet68, kit: "Room Kit" },
    // ——— East / SE Asia ———
    StyleInfo { label: "Taiko", region: "East & SE Asia", bpm: 100.0, family: GrooveFamily::Taiko, kit: "Power Kit" },
    StyleInfo { label: "Enka", region: "East & SE Asia", bpm: 72.0, family: GrooveFamily::Waltz, kit: "Jazz Kit" },
    StyleInfo { label: "J-Pop", region: "East & SE Asia", bpm: 128.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Dangdut", region: "East & SE Asia", bpm: 120.0, family: GrooveFamily::Disco, kit: "Electronic Kit" },
    StyleInfo { label: "Luk Thung", region: "East & SE Asia", bpm: 100.0, family: GrooveFamily::Country, kit: "Room Kit" },
    StyleInfo { label: "C-Pop Ballad", region: "East & SE Asia", bpm: 76.0, family: GrooveFamily::Ambient, kit: "Room Kit" },
    // ——— Europe folk / aksak ———
    StyleInfo { label: "Rachenitsa 7/8", region: "Europe Folk", bpm: 140.0, family: GrooveFamily::Aksak7, kit: "Power Kit" },
    StyleInfo { label: "Kalamatianos 7/8", region: "Europe Folk", bpm: 120.0, family: GrooveFamily::Aksak7, kit: "Room Kit" },
    StyleInfo { label: "Polka", region: "Europe Folk", bpm: 120.0, family: GrooveFamily::Polka, kit: "Power Kit" },
    StyleInfo { label: "Waltz", region: "Europe Folk", bpm: 90.0, family: GrooveFamily::Waltz, kit: "Jazz Kit" },
    StyleInfo { label: "Celtic Reel", region: "Europe Folk", bpm: 120.0, family: GrooveFamily::Polka, kit: "Room Kit" },
    StyleInfo { label: "Jig 6/8", region: "Europe Folk", bpm: 120.0, family: GrooveFamily::Triplet68, kit: "Room Kit" },
    StyleInfo { label: "Flamenco Rumba", region: "Europe Folk", bpm: 100.0, family: GrooveFamily::Clave32, kit: "Room Kit" },
    StyleInfo { label: "Tarantella", region: "Europe Folk", bpm: 140.0, family: GrooveFamily::Triplet68, kit: "Power Kit" },
    StyleInfo { label: "Klezmer Freylekhs", region: "Europe Folk", bpm: 130.0, family: GrooveFamily::Polka, kit: "Jazz Kit" },
    // ——— Americas roots ———
    StyleInfo { label: "Powwow", region: "Americas Roots", bpm: 100.0, family: GrooveFamily::Powwow, kit: "Power Kit" },
    StyleInfo { label: "Second Line", region: "Americas Roots", bpm: 110.0, family: GrooveFamily::March, kit: "Power Kit" },
    StyleInfo { label: "Fife & Drum Blues", region: "Americas Roots", bpm: 100.0, family: GrooveFamily::Blues, kit: "Room Kit" },
    StyleInfo { label: "Norteño", region: "Americas Roots", bpm: 120.0, family: GrooveFamily::Polka, kit: "Power Kit" },
    StyleInfo { label: "Huayno", region: "Americas Roots", bpm: 100.0, family: GrooveFamily::Polka, kit: "Room Kit" },
    // ——— Classical & orchestral ———
    StyleInfo { label: "March", region: "Classical & Orchestral", bpm: 120.0, family: GrooveFamily::March, kit: "Power Kit" },
    StyleInfo { label: "Baroque Pulse", region: "Classical & Orchestral", bpm: 80.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Baroque Prelude", region: "Classical & Orchestral", bpm: 72.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Classical Sonata", region: "Classical & Orchestral", bpm: 126.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Classical Rondo", region: "Classical & Orchestral", bpm: 112.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Pizzicato Scherzo", region: "Classical & Orchestral", bpm: 138.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Romantic Nocturne", region: "Classical & Orchestral", bpm: 62.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Romantic Symphony", region: "Classical & Orchestral", bpm: 96.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Impressionist", region: "Classical & Orchestral", bpm: 68.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Minimalist Pulse", region: "Classical & Orchestral", bpm: 120.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Epic Orchestral", region: "Classical & Orchestral", bpm: 100.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Film Score Adagio", region: "Classical & Orchestral", bpm: 64.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
];
