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
    /// Default step grid for one groove cycle (4 = quarters, 8 = eighths, 16 = sixteenths).
    pub fn default_steps(self) -> usize {
        match self {
            // Sparse / sustained feels — fewer hits per bar.
            Self::Ambient => 8,
            Self::Waltz | Self::Triplet68 | Self::March | Self::Country | Self::Polka => 8,
            Self::OneDrop | Self::Blues | Self::Bossa | Self::Powwow => 8,
            Self::Aksak7 => 14,
            // Dense electronic / hip-hop pockets stay on 16ths.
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
            Self::BoomBap | Self::JazzSwing | Self::Blues => "Swing",
            Self::Funk | Self::OneDrop => "Shuffle",
            Self::FourOnFloor | Self::Techno | Self::Trance | Self::Disco => "Straight",
            Self::Ambient => "Sparse",
            Self::Trap | Self::DnB | Self::Breakbeat => "Dense",
            Self::Metal => "Gallop",
            Self::Ska => "Offbeat",
            Self::Clave32 | Self::Clave23 | Self::Afrobeat | Self::Cumbia | Self::Samba => "Clave",
            Self::March | Self::Polka | Self::Country => "March",
            Self::Waltz | Self::Triplet68 | Self::Bhangra => "Triplet",
            Self::Bossa | Self::Highlife => "Pulse",
            Self::Powwow | Self::Taiko => "Half-time",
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

    /// Rhythm feel for this style. Nu metal sits in half-time; djent stays syncopated.
    pub fn rhythm_label(self) -> &'static str {
        let label = self.label();
        if label.contains("Modal Alt Metal") {
            "Gallop"
        } else if label.contains("Percussive Metal") {
            "Dense"
        } else if label.contains("Nu Metal") || label.contains("Alt Metal") || label.contains("Rap Metal") {
            "Half-time"
        } else if label.contains("Djent") || label == "Modern Metal" {
            "Syncopated"
        } else {
            self.family().default_rhythm_label()
        }
    }

    /// Default step-sequencer resolution (4 / 8 / 16) — not scaled up with clip length.
    pub fn default_steps(self) -> usize {
        let label = self.label();
        let has = |s: &str| label.contains(s);
        if has("4st")
            || has("Whole-Note")
            || has("Quarter-Note")
            || has("Quarter Pulse")
            || has("Pad Drone")
            || has("Gregorian")
            || has("Chant")
            || has("Drone")
        {
            return 4;
        }
        if has("8st")
            || has("Half-Time")
            || has("Eighth")
            || has("Sparse")
            || has("Ballad")
            || has("Ambient")
            || has("Downtempo")
            || has("Chill")
            || has("Vaporwave")
            || has("Lo-Fi")
            || has("Nocturne")
            || has("Adagio")
            || has("Quiet Storm")
            || has("Slow Jam")
            || has("Singer-Songwriter")
            || has("Hymn")
            || has("Shoegaze")
            || has("Post-Rock")
            || has("Dream Pop")
            || has("Doom")
            || has("Stoner")
            || has("Chopped")
            || has("Fado")
            || has("Bolero")
            || has("Enka")
            || has("Opera")
            || has("Horror")
            || has("Étude")
            || has("String Quartet")
            || has("Shamisen")
            || has("Corsican")
            || has("Power Ballad")
        {
            return 8;
        }
        self.family().default_steps()
    }

    /// Default clip length in beats — varies by feel so the picker isn't all "16st / 4b".
    pub fn default_length_beats(self) -> f32 {
        let label = self.label();
        let has = |s: &str| label.contains(s);
        if has("4st") && !has("Half-Time") {
            return 4.0;
        }
        if has("Ballad")
            || has("Nocturne")
            || has("Adagio")
            || has("Ambient")
            || has("Shoegaze")
            || has("Post-Rock")
            || has("Chill")
            || has("Downtempo")
            || has("Vaporwave")
            || has("Lo-Fi")
            || has("Quiet Storm")
            || has("Slow Jam")
            || has("Chopped")
            || has("Doom")
            || has("Stoner")
            || has("Dream Pop")
            || has("Singer-Songwriter")
            || has("Gregorian")
            || has("Hymn")
            || has("Chant")
            || has("Horror")
            || has("Étude")
            || has("String Quartet")
            || has("Opera")
            || has("Fado")
            || has("Bolero")
            || has("Enka")
            || has("Shamisen")
            || has("Corsican")
            || has("Half-Time")
            || has("Pad Drone")
            || has("Drone")
            || has("Whole-Note")
        {
            return 8.0;
        }
        if has("Two-Bar") || has("2-Bar") {
            return 8.0;
        }
        if has("Trailer") || has("Cinematic Ostinato") || has("Epic Orchestral") || has("Film Action") || has("Progressive Rock") {
            return 8.0;
        }
        if has("Jungle") || has("Liquid DnB") || has("Neurofunk") || has("Drum & Bass") {
            return 4.0;
        }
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

/// Expanded cross-world / cross-era style catalog (~300 playable starters).
pub static STYLES: &[StyleInfo] = &[
    // ——— Electronic ———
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
    // ——— Hip-Hop & R&B ———
    StyleInfo { label: "Hip-Hop Boom-Bap", region: "Hip-Hop & R&B", bpm: 90.0, family: GrooveFamily::BoomBap, kit: "Analog 808 Kit" },
    StyleInfo { label: "Trap", region: "Hip-Hop & R&B", bpm: 140.0, family: GrooveFamily::Trap, kit: "Analog 808 Kit" },
    StyleInfo { label: "Drill", region: "Hip-Hop & R&B", bpm: 142.0, family: GrooveFamily::Trap, kit: "Analog 808 Kit" },
    StyleInfo { label: "G-Funk", region: "Hip-Hop & R&B", bpm: 96.0, family: GrooveFamily::Funk, kit: "Analog 808 Kit" },
    StyleInfo { label: "Neo-Soul", region: "Hip-Hop & R&B", bpm: 88.0, family: GrooveFamily::JazzSwing, kit: "Jazz Kit" },
    StyleInfo { label: "Funk", region: "Hip-Hop & R&B", bpm: 100.0, family: GrooveFamily::Funk, kit: "Power Kit" },
    StyleInfo { label: "Phonk", region: "Hip-Hop & R&B", bpm: 130.0, family: GrooveFamily::Trap, kit: "Analog 808 Kit" },
    // ——— Rock & Metal ———
    StyleInfo { label: "Classic Rock", region: "Rock & Metal", bpm: 120.0, family: GrooveFamily::Rock, kit: "Power Kit" },
    StyleInfo { label: "Indie Rock", region: "Rock & Metal", bpm: 118.0, family: GrooveFamily::Rock, kit: "Room Kit" },
    StyleInfo { label: "Punk", region: "Rock & Metal", bpm: 180.0, family: GrooveFamily::Rock, kit: "Power Kit" },
    StyleInfo { label: "Metal", region: "Rock & Metal", bpm: 160.0, family: GrooveFamily::Metal, kit: "Power Kit" },
    StyleInfo { label: "Shoegaze", region: "Rock & Metal", bpm: 110.0, family: GrooveFamily::Ambient, kit: "Room Kit" },
    StyleInfo { label: "Post-Rock", region: "Rock & Metal", bpm: 100.0, family: GrooveFamily::Ambient, kit: "Room Kit" },
    // ——— Jazz & Blues ———
    StyleInfo { label: "Swing Jazz", region: "Jazz & Blues", bpm: 140.0, family: GrooveFamily::JazzSwing, kit: "Jazz Kit" },
    StyleInfo { label: "Bebop", region: "Jazz & Blues", bpm: 200.0, family: GrooveFamily::JazzSwing, kit: "Jazz Kit" },
    StyleInfo { label: "Modal Jazz", region: "Jazz & Blues", bpm: 100.0, family: GrooveFamily::JazzSwing, kit: "Jazz Kit" },
    StyleInfo { label: "Blues Shuffle", region: "Jazz & Blues", bpm: 85.0, family: GrooveFamily::Blues, kit: "Jazz Kit" },
    StyleInfo { label: "Gypsy Jazz", region: "Jazz & Blues", bpm: 180.0, family: GrooveFamily::JazzSwing, kit: "Jazz Kit" },
    // ——— Pop & Song ———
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
    // ——— Latin & Brazil ———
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
    // ——— Middle East & N. Africa ———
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
    // ——— East & SE Asia ———
    StyleInfo { label: "Taiko", region: "East & SE Asia", bpm: 100.0, family: GrooveFamily::Taiko, kit: "Power Kit" },
    StyleInfo { label: "Enka", region: "East & SE Asia", bpm: 72.0, family: GrooveFamily::Waltz, kit: "Jazz Kit" },
    StyleInfo { label: "J-Pop", region: "East & SE Asia", bpm: 128.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Dangdut", region: "East & SE Asia", bpm: 120.0, family: GrooveFamily::Disco, kit: "Electronic Kit" },
    StyleInfo { label: "Luk Thung", region: "East & SE Asia", bpm: 100.0, family: GrooveFamily::Country, kit: "Room Kit" },
    StyleInfo { label: "C-Pop Ballad", region: "East & SE Asia", bpm: 76.0, family: GrooveFamily::Ambient, kit: "Room Kit" },
    // ——— Europe Folk ———
    StyleInfo { label: "Rachenitsa 7/8", region: "Europe Folk", bpm: 140.0, family: GrooveFamily::Aksak7, kit: "Power Kit" },
    StyleInfo { label: "Kalamatianos 7/8", region: "Europe Folk", bpm: 120.0, family: GrooveFamily::Aksak7, kit: "Room Kit" },
    StyleInfo { label: "Polka", region: "Europe Folk", bpm: 120.0, family: GrooveFamily::Polka, kit: "Power Kit" },
    StyleInfo { label: "Waltz", region: "Europe Folk", bpm: 90.0, family: GrooveFamily::Waltz, kit: "Jazz Kit" },
    StyleInfo { label: "Celtic Reel", region: "Europe Folk", bpm: 120.0, family: GrooveFamily::Polka, kit: "Room Kit" },
    StyleInfo { label: "Jig 6/8", region: "Europe Folk", bpm: 120.0, family: GrooveFamily::Triplet68, kit: "Room Kit" },
    StyleInfo { label: "Flamenco Rumba", region: "Europe Folk", bpm: 100.0, family: GrooveFamily::Clave32, kit: "Room Kit" },
    StyleInfo { label: "Tarantella", region: "Europe Folk", bpm: 140.0, family: GrooveFamily::Triplet68, kit: "Power Kit" },
    StyleInfo { label: "Klezmer Freylekhs", region: "Europe Folk", bpm: 130.0, family: GrooveFamily::Polka, kit: "Jazz Kit" },
    // ——— Americas Roots ———
    StyleInfo { label: "Powwow", region: "Americas Roots", bpm: 100.0, family: GrooveFamily::Powwow, kit: "Power Kit" },
    StyleInfo { label: "Second Line", region: "Americas Roots", bpm: 110.0, family: GrooveFamily::March, kit: "Power Kit" },
    StyleInfo { label: "Fife & Drum Blues", region: "Americas Roots", bpm: 100.0, family: GrooveFamily::Blues, kit: "Room Kit" },
    StyleInfo { label: "Norteño", region: "Americas Roots", bpm: 120.0, family: GrooveFamily::Polka, kit: "Power Kit" },
    StyleInfo { label: "Huayno", region: "Americas Roots", bpm: 100.0, family: GrooveFamily::Polka, kit: "Room Kit" },
    // ——— Classical & Orchestral ———
    StyleInfo { label: "March", region: "Classical & Orchestral", bpm: 120.0, family: GrooveFamily::March, kit: "Power Kit" },
    StyleInfo { label: "Baroque Pulse", region: "Classical & Orchestral", bpm: 80.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Baroque Prelude", region: "Classical & Orchestral", bpm: 72.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Classical Sonata", region: "Classical & Orchestral", bpm: 108.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Classical Rondo", region: "Classical & Orchestral", bpm: 100.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Pizzicato Scherzo", region: "Classical & Orchestral", bpm: 138.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Romantic Nocturne", region: "Classical & Orchestral", bpm: 62.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Romantic Symphony", region: "Classical & Orchestral", bpm: 96.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Impressionist", region: "Classical & Orchestral", bpm: 68.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Minimalist Pulse", region: "Classical & Orchestral", bpm: 120.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Epic Orchestral", region: "Classical & Orchestral", bpm: 100.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Film Score Adagio", region: "Classical & Orchestral", bpm: 64.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    // ——— Electronic ———
    StyleInfo { label: "Progressive House", region: "Electronic", bpm: 126.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Tech House", region: "Electronic", bpm: 125.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Acid House", region: "Electronic", bpm: 122.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "French House", region: "Electronic", bpm: 124.0, family: GrooveFamily::Disco, kit: "Electronic Kit" },
    StyleInfo { label: "Electroclash", region: "Electronic", bpm: 128.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Hard Techno", region: "Electronic", bpm: 145.0, family: GrooveFamily::Techno, kit: "Electronic Kit" },
    StyleInfo { label: "Industrial Techno", region: "Electronic", bpm: 138.0, family: GrooveFamily::Techno, kit: "Electronic Kit" },
    StyleInfo { label: "Melodic Techno", region: "Electronic", bpm: 124.0, family: GrooveFamily::Techno, kit: "Electronic Kit" },
    StyleInfo { label: "Minimal Techno", region: "Electronic", bpm: 128.0, family: GrooveFamily::Techno, kit: "Electronic Kit" },
    StyleInfo { label: "Psytrance", region: "Electronic", bpm: 148.0, family: GrooveFamily::Trance, kit: "Electronic Kit" },
    StyleInfo { label: "Hardstyle", region: "Electronic", bpm: 150.0, family: GrooveFamily::Trance, kit: "Electronic Kit" },
    StyleInfo { label: "Uplifting Trance", region: "Electronic", bpm: 140.0, family: GrooveFamily::Trance, kit: "Electronic Kit" },
    StyleInfo { label: "Dubstep", region: "Electronic", bpm: 140.0, family: GrooveFamily::Trap, kit: "Analog 808 Kit" },
    StyleInfo { label: "Future Bass", region: "Electronic", bpm: 150.0, family: GrooveFamily::Trap, kit: "Electronic Kit" },
    StyleInfo { label: "Chillwave", region: "Electronic", bpm: 85.0, family: GrooveFamily::Ambient, kit: "Room Kit" },
    StyleInfo { label: "Downtempo", region: "Electronic", bpm: 90.0, family: GrooveFamily::Ambient, kit: "Room Kit" },
    StyleInfo { label: "IDM", region: "Electronic", bpm: 110.0, family: GrooveFamily::Breakbeat, kit: "Electronic Kit" },
    StyleInfo { label: "Electro", region: "Electronic", bpm: 128.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Jersey Club", region: "Electronic", bpm: 135.0, family: GrooveFamily::Breakbeat, kit: "Analog 808 Kit" },
    StyleInfo { label: "Footwork", region: "Electronic", bpm: 160.0, family: GrooveFamily::Breakbeat, kit: "Electronic Kit" },
    StyleInfo { label: "Jungle", region: "Electronic", bpm: 170.0, family: GrooveFamily::DnB, kit: "Standard Kit" },
    StyleInfo { label: "Liquid DnB", region: "Electronic", bpm: 172.0, family: GrooveFamily::DnB, kit: "Standard Kit" },
    StyleInfo { label: "Neurofunk", region: "Electronic", bpm: 174.0, family: GrooveFamily::DnB, kit: "Electronic Kit" },
    StyleInfo { label: "2-Step Garage", region: "Electronic", bpm: 130.0, family: GrooveFamily::Breakbeat, kit: "Electronic Kit" },
    StyleInfo { label: "Grime", region: "Electronic", bpm: 140.0, family: GrooveFamily::Trap, kit: "Analog 808 Kit" },
    StyleInfo { label: "Hyperpop", region: "Electronic", bpm: 155.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Vaporwave", region: "Electronic", bpm: 70.0, family: GrooveFamily::Ambient, kit: "Room Kit" },
    StyleInfo { label: "Darksynth", region: "Electronic", bpm: 105.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Eurodance", region: "Electronic", bpm: 140.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Italo Disco", region: "Electronic", bpm: 120.0, family: GrooveFamily::Disco, kit: "Electronic Kit" },
    // ——— Hip-Hop & R&B ———
    StyleInfo { label: "Lo-Fi Hip-Hop", region: "Hip-Hop & R&B", bpm: 75.0, family: GrooveFamily::BoomBap, kit: "Analog 808 Kit" },
    StyleInfo { label: "East Coast Rap", region: "Hip-Hop & R&B", bpm: 92.0, family: GrooveFamily::BoomBap, kit: "Analog 808 Kit" },
    StyleInfo { label: "West Coast Rap", region: "Hip-Hop & R&B", bpm: 98.0, family: GrooveFamily::Funk, kit: "Analog 808 Kit" },
    StyleInfo { label: "Southern Bounce", region: "Hip-Hop & R&B", bpm: 100.0, family: GrooveFamily::Trap, kit: "Analog 808 Kit" },
    StyleInfo { label: "Crunk", region: "Hip-Hop & R&B", bpm: 80.0, family: GrooveFamily::Trap, kit: "Analog 808 Kit" },
    StyleInfo { label: "UK Drill", region: "Hip-Hop & R&B", bpm: 140.0, family: GrooveFamily::Trap, kit: "Analog 808 Kit" },
    StyleInfo { label: "Cloud Rap", region: "Hip-Hop & R&B", bpm: 130.0, family: GrooveFamily::Trap, kit: "Analog 808 Kit" },
    StyleInfo { label: "R&B Slow Jam", region: "Hip-Hop & R&B", bpm: 72.0, family: GrooveFamily::JazzSwing, kit: "Jazz Kit" },
    StyleInfo { label: "New Jack Swing", region: "Hip-Hop & R&B", bpm: 108.0, family: GrooveFamily::Funk, kit: "Electronic Kit" },
    StyleInfo { label: "Quiet Storm", region: "Hip-Hop & R&B", bpm: 70.0, family: GrooveFamily::JazzSwing, kit: "Jazz Kit" },
    StyleInfo { label: "Miami Bass", region: "Hip-Hop & R&B", bpm: 125.0, family: GrooveFamily::FourOnFloor, kit: "Analog 808 Kit" },
    StyleInfo { label: "Chopped & Screwed", region: "Hip-Hop & R&B", bpm: 65.0, family: GrooveFamily::Trap, kit: "Analog 808 Kit" },
    // ——— Rock & Metal ———
    StyleInfo { label: "Hard Rock", region: "Rock & Metal", bpm: 130.0, family: GrooveFamily::Rock, kit: "Power Kit" },
    StyleInfo { label: "Alternative Rock", region: "Rock & Metal", bpm: 115.0, family: GrooveFamily::Rock, kit: "Room Kit" },
    StyleInfo { label: "Grunge", region: "Rock & Metal", bpm: 100.0, family: GrooveFamily::Rock, kit: "Power Kit" },
    StyleInfo { label: "Emo", region: "Rock & Metal", bpm: 145.0, family: GrooveFamily::Rock, kit: "Room Kit" },
    StyleInfo { label: "Math Rock", region: "Rock & Metal", bpm: 140.0, family: GrooveFamily::Rock, kit: "Room Kit" },
    StyleInfo { label: "Surf Rock", region: "Rock & Metal", bpm: 150.0, family: GrooveFamily::Rock, kit: "Room Kit" },
    StyleInfo { label: "Psych Rock", region: "Rock & Metal", bpm: 110.0, family: GrooveFamily::Ambient, kit: "Room Kit" },
    StyleInfo { label: "Stoner Rock", region: "Rock & Metal", bpm: 80.0, family: GrooveFamily::Rock, kit: "Power Kit" },
    StyleInfo { label: "Progressive Rock", region: "Rock & Metal", bpm: 105.0, family: GrooveFamily::Rock, kit: "Power Kit" },
    StyleInfo { label: "Garage Rock", region: "Rock & Metal", bpm: 135.0, family: GrooveFamily::Rock, kit: "Power Kit" },
    StyleInfo { label: "New Wave", region: "Rock & Metal", bpm: 125.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Post-Punk", region: "Rock & Metal", bpm: 130.0, family: GrooveFamily::Rock, kit: "Room Kit" },
    StyleInfo { label: "Glam Rock", region: "Rock & Metal", bpm: 120.0, family: GrooveFamily::Rock, kit: "Power Kit" },
    StyleInfo { label: "Black Metal", region: "Rock & Metal", bpm: 180.0, family: GrooveFamily::Metal, kit: "Power Kit" },
    StyleInfo { label: "Death Metal", region: "Rock & Metal", bpm: 200.0, family: GrooveFamily::Metal, kit: "Power Kit" },
    StyleInfo { label: "Djent", region: "Rock & Metal", bpm: 140.0, family: GrooveFamily::Metal, kit: "Metal Kit" },
    StyleInfo { label: "Prog Djent", region: "Rock & Metal", bpm: 125.0, family: GrooveFamily::Metal, kit: "Metal Kit" },
    StyleInfo { label: "Modern Metal", region: "Rock & Metal", bpm: 150.0, family: GrooveFamily::Metal, kit: "Metal Kit" },
    StyleInfo { label: "Nu Metal", region: "Rock & Metal", bpm: 100.0, family: GrooveFamily::Metal, kit: "Metal Kit" },
    StyleInfo { label: "Alt Metal", region: "Rock & Metal", bpm: 96.0, family: GrooveFamily::Metal, kit: "Metal Kit" },
    StyleInfo { label: "Rap Metal", region: "Rock & Metal", bpm: 92.0, family: GrooveFamily::Metal, kit: "Metal Kit" },
    StyleInfo { label: "Nu Metal Groove", region: "Rock & Metal", bpm: 105.0, family: GrooveFamily::Metal, kit: "Metal Kit" },
    StyleInfo { label: "Percussive Metal", region: "Rock & Metal", bpm: 128.0, family: GrooveFamily::Metal, kit: "Metal Kit" },
    StyleInfo { label: "Percussive Metal Drive", region: "Rock & Metal", bpm: 144.0, family: GrooveFamily::Metal, kit: "Metal Kit" },
    StyleInfo { label: "Modal Alt Metal", region: "Rock & Metal", bpm: 122.0, family: GrooveFamily::Metal, kit: "Metal Kit" },
    StyleInfo { label: "Modal Alt Metal Drive", region: "Rock & Metal", bpm: 138.0, family: GrooveFamily::Metal, kit: "Metal Kit" },
    StyleInfo { label: "Doom Metal", region: "Rock & Metal", bpm: 60.0, family: GrooveFamily::Metal, kit: "Power Kit" },
    StyleInfo { label: "Ska Punk", region: "Rock & Metal", bpm: 170.0, family: GrooveFamily::Ska, kit: "Power Kit" },
    // ——— Jazz & Blues ———
    StyleInfo { label: "Cool Jazz", region: "Jazz & Blues", bpm: 110.0, family: GrooveFamily::JazzSwing, kit: "Jazz Kit" },
    StyleInfo { label: "Hard Bop", region: "Jazz & Blues", bpm: 160.0, family: GrooveFamily::JazzSwing, kit: "Jazz Kit" },
    StyleInfo { label: "Free Jazz", region: "Jazz & Blues", bpm: 120.0, family: GrooveFamily::JazzSwing, kit: "Jazz Kit" },
    StyleInfo { label: "Jazz Fusion", region: "Jazz & Blues", bpm: 115.0, family: GrooveFamily::Funk, kit: "Jazz Kit" },
    StyleInfo { label: "Smooth Jazz", region: "Jazz & Blues", bpm: 90.0, family: GrooveFamily::JazzSwing, kit: "Jazz Kit" },
    StyleInfo { label: "Latin Jazz", region: "Jazz & Blues", bpm: 120.0, family: GrooveFamily::Clave32, kit: "Jazz Kit" },
    StyleInfo { label: "Acid Jazz", region: "Jazz & Blues", bpm: 105.0, family: GrooveFamily::Funk, kit: "Jazz Kit" },
    StyleInfo { label: "Big Band Swing", region: "Jazz & Blues", bpm: 150.0, family: GrooveFamily::JazzSwing, kit: "Jazz Kit" },
    StyleInfo { label: "Boogie Woogie", region: "Jazz & Blues", bpm: 140.0, family: GrooveFamily::Blues, kit: "Jazz Kit" },
    StyleInfo { label: "Chicago Blues", region: "Jazz & Blues", bpm: 95.0, family: GrooveFamily::Blues, kit: "Jazz Kit" },
    StyleInfo { label: "Delta Blues", region: "Jazz & Blues", bpm: 70.0, family: GrooveFamily::Blues, kit: "Room Kit" },
    StyleInfo { label: "Jump Blues", region: "Jazz & Blues", bpm: 160.0, family: GrooveFamily::Blues, kit: "Jazz Kit" },
    // ——— Pop & Song ———
    StyleInfo { label: "Synth Pop", region: "Pop & Song", bpm: 118.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Indie Pop", region: "Pop & Song", bpm: 112.0, family: GrooveFamily::Rock, kit: "Room Kit" },
    StyleInfo { label: "Dream Pop", region: "Pop & Song", bpm: 95.0, family: GrooveFamily::Ambient, kit: "Room Kit" },
    StyleInfo { label: "Electropop", region: "Pop & Song", bpm: 124.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Soft Rock", region: "Pop & Song", bpm: 100.0, family: GrooveFamily::Rock, kit: "Room Kit" },
    StyleInfo { label: "Gospel", region: "Pop & Song", bpm: 90.0, family: GrooveFamily::Rock, kit: "Room Kit" },
    StyleInfo { label: "Americana", region: "Pop & Song", bpm: 95.0, family: GrooveFamily::Country, kit: "Room Kit" },
    StyleInfo { label: "Bluegrass", region: "Pop & Song", bpm: 140.0, family: GrooveFamily::Country, kit: "Room Kit" },
    StyleInfo { label: "Singer-Songwriter", region: "Pop & Song", bpm: 85.0, family: GrooveFamily::Ambient, kit: "Room Kit" },
    StyleInfo { label: "Power Ballad", region: "Pop & Song", bpm: 72.0, family: GrooveFamily::Rock, kit: "Power Kit" },
    StyleInfo { label: "Dance Pop", region: "Pop & Song", bpm: 128.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Bubblegum Pop", region: "Pop & Song", bpm: 130.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Adult Contemporary", region: "Pop & Song", bpm: 88.0, family: GrooveFamily::Rock, kit: "Room Kit" },
    StyleInfo { label: "Latin Pop", region: "Pop & Song", bpm: 100.0, family: GrooveFamily::Clave32, kit: "Electronic Kit" },
    StyleInfo { label: "Afropop", region: "Pop & Song", bpm: 108.0, family: GrooveFamily::Afrobeat, kit: "Electronic Kit" },
    // ——— Caribbean ———
    StyleInfo { label: "Rocksteady", region: "Caribbean", bpm: 70.0, family: GrooveFamily::OneDrop, kit: "Room Kit" },
    StyleInfo { label: "Dub Reggae", region: "Caribbean", bpm: 72.0, family: GrooveFamily::OneDrop, kit: "Room Kit" },
    StyleInfo { label: "Zouk", region: "Caribbean", bpm: 100.0, family: GrooveFamily::Disco, kit: "Electronic Kit" },
    StyleInfo { label: "Bouyon", region: "Caribbean", bpm: 155.0, family: GrooveFamily::FourOnFloor, kit: "Standard Kit" },
    StyleInfo { label: "Punta", region: "Caribbean", bpm: 130.0, family: GrooveFamily::Clave32, kit: "Standard Kit" },
    StyleInfo { label: "Mento", region: "Caribbean", bpm: 110.0, family: GrooveFamily::OneDrop, kit: "Room Kit" },
    StyleInfo { label: "Chutney Soca", region: "Caribbean", bpm: 140.0, family: GrooveFamily::FourOnFloor, kit: "Standard Kit" },
    // ——— Latin & Brazil ———
    StyleInfo { label: "Ranchera", region: "Latin & Brazil", bpm: 100.0, family: GrooveFamily::Country, kit: "Room Kit" },
    StyleInfo { label: "Mariachi", region: "Latin & Brazil", bpm: 120.0, family: GrooveFamily::Polka, kit: "Power Kit" },
    StyleInfo { label: "Banda", region: "Latin & Brazil", bpm: 130.0, family: GrooveFamily::Polka, kit: "Power Kit" },
    StyleInfo { label: "Forró", region: "Latin & Brazil", bpm: 120.0, family: GrooveFamily::Triplet68, kit: "Room Kit" },
    StyleInfo { label: "Frevo", region: "Latin & Brazil", bpm: 150.0, family: GrooveFamily::March, kit: "Power Kit" },
    StyleInfo { label: "Choro", region: "Latin & Brazil", bpm: 110.0, family: GrooveFamily::Samba, kit: "Jazz Kit" },
    StyleInfo { label: "Pagode", region: "Latin & Brazil", bpm: 100.0, family: GrooveFamily::Samba, kit: "Standard Kit" },
    StyleInfo { label: "Sertanejo", region: "Latin & Brazil", bpm: 100.0, family: GrooveFamily::Country, kit: "Room Kit" },
    StyleInfo { label: "Vallenato", region: "Latin & Brazil", bpm: 110.0, family: GrooveFamily::Cumbia, kit: "Room Kit" },
    StyleInfo { label: "Timba", region: "Latin & Brazil", bpm: 105.0, family: GrooveFamily::Clave32, kit: "Standard Kit" },
    StyleInfo { label: "Cha-Cha-Chá", region: "Latin & Brazil", bpm: 120.0, family: GrooveFamily::Clave32, kit: "Jazz Kit" },
    StyleInfo { label: "Mambo", region: "Latin & Brazil", bpm: 160.0, family: GrooveFamily::Clave32, kit: "Power Kit" },
    StyleInfo { label: "Bolero", region: "Latin & Brazil", bpm: 70.0, family: GrooveFamily::Bossa, kit: "Jazz Kit" },
    StyleInfo { label: "Paso Doble", region: "Latin & Brazil", bpm: 120.0, family: GrooveFamily::March, kit: "Power Kit" },
    StyleInfo { label: "Samba Reggae", region: "Latin & Brazil", bpm: 100.0, family: GrooveFamily::Samba, kit: "Standard Kit" },
    StyleInfo { label: "Axé", region: "Latin & Brazil", bpm: 130.0, family: GrooveFamily::Samba, kit: "Standard Kit" },
    StyleInfo { label: "Cumbia Villera", region: "Latin & Brazil", bpm: 95.0, family: GrooveFamily::Cumbia, kit: "Analog 808 Kit" },
    StyleInfo { label: "Chicha", region: "Latin & Brazil", bpm: 110.0, family: GrooveFamily::Cumbia, kit: "Electronic Kit" },
    // ——— Africa ———
    StyleInfo { label: "Kuduro", region: "Africa", bpm: 140.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Azonto", region: "Africa", bpm: 120.0, family: GrooveFamily::Afrobeat, kit: "Electronic Kit" },
    StyleInfo { label: "Fuji", region: "Africa", bpm: 115.0, family: GrooveFamily::Afrobeat, kit: "Standard Kit" },
    StyleInfo { label: "Jùjú", region: "Africa", bpm: 110.0, family: GrooveFamily::Highlife, kit: "Room Kit" },
    StyleInfo { label: "Palm-Wine", region: "Africa", bpm: 100.0, family: GrooveFamily::Highlife, kit: "Room Kit" },
    StyleInfo { label: "Ethio-Jazz", region: "Africa", bpm: 95.0, family: GrooveFamily::JazzSwing, kit: "Jazz Kit" },
    StyleInfo { label: "Congolese Rumba", region: "Africa", bpm: 105.0, family: GrooveFamily::Clave32, kit: "Room Kit" },
    StyleInfo { label: "Coupé-Décalé", region: "Africa", bpm: 130.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Bikutsi", region: "Africa", bpm: 135.0, family: GrooveFamily::Afrobeat, kit: "Standard Kit" },
    StyleInfo { label: "Afro House", region: "Africa", bpm: 120.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Shangaan Electro", region: "Africa", bpm: 170.0, family: GrooveFamily::Breakbeat, kit: "Electronic Kit" },
    // ——— Middle East & N. Africa ———
    StyleInfo { label: "Chaabi", region: "Middle East & N. Africa", bpm: 115.0, family: GrooveFamily::Maqsum, kit: "Room Kit" },
    StyleInfo { label: "Andalusí", region: "Middle East & N. Africa", bpm: 90.0, family: GrooveFamily::Waltz, kit: "Jazz Kit" },
    StyleInfo { label: "Persian 6/8", region: "Middle East & N. Africa", bpm: 100.0, family: GrooveFamily::Triplet68, kit: "Room Kit" },
    StyleInfo { label: "Turkish Roman", region: "Middle East & N. Africa", bpm: 120.0, family: GrooveFamily::Triplet68, kit: "Power Kit" },
    StyleInfo { label: "Sephardic", region: "Middle East & N. Africa", bpm: 95.0, family: GrooveFamily::Waltz, kit: "Jazz Kit" },
    StyleInfo { label: "Modern Dabke", region: "Middle East & N. Africa", bpm: 128.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Egyptian Pop", region: "Middle East & N. Africa", bpm: 110.0, family: GrooveFamily::Disco, kit: "Electronic Kit" },
    StyleInfo { label: "Mizmar Dance", region: "Middle East & N. Africa", bpm: 125.0, family: GrooveFamily::Maqsum, kit: "Power Kit" },
    // ——— South Asia ———
    StyleInfo { label: "Carnatic Pulse", region: "South Asia", bpm: 100.0, family: GrooveFamily::Bhangra, kit: "Room Kit" },
    StyleInfo { label: "Hindustani Gat", region: "South Asia", bpm: 90.0, family: GrooveFamily::Triplet68, kit: "Room Kit" },
    StyleInfo { label: "Filmi Dance", region: "South Asia", bpm: 128.0, family: GrooveFamily::Disco, kit: "Electronic Kit" },
    StyleInfo { label: "Tamil Gaana", region: "South Asia", bpm: 140.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Sinhala Baila", region: "South Asia", bpm: 120.0, family: GrooveFamily::Polka, kit: "Room Kit" },
    StyleInfo { label: "Nepali Lok", region: "South Asia", bpm: 110.0, family: GrooveFamily::Polka, kit: "Room Kit" },
    StyleInfo { label: "Bhangra Pop", region: "South Asia", bpm: 135.0, family: GrooveFamily::Bhangra, kit: "Electronic Kit" },
    StyleInfo { label: "Indi-Pop", region: "South Asia", bpm: 118.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    // ——— East & SE Asia ———
    StyleInfo { label: "Anime Opening", region: "East & SE Asia", bpm: 175.0, family: GrooveFamily::Rock, kit: "Power Kit" },
    StyleInfo { label: "Vocaloid Pop", region: "East & SE Asia", bpm: 140.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "K-Ballad", region: "East & SE Asia", bpm: 70.0, family: GrooveFamily::Ambient, kit: "Room Kit" },
    StyleInfo { label: "C-Trap", region: "East & SE Asia", bpm: 140.0, family: GrooveFamily::Trap, kit: "Analog 808 Kit" },
    StyleInfo { label: "Thai Luk Krung", region: "East & SE Asia", bpm: 100.0, family: GrooveFamily::Disco, kit: "Room Kit" },
    StyleInfo { label: "Indonesian Pop", region: "East & SE Asia", bpm: 115.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Pinoy Ballad", region: "East & SE Asia", bpm: 72.0, family: GrooveFamily::Ambient, kit: "Room Kit" },
    StyleInfo { label: "City Pop Remix", region: "East & SE Asia", bpm: 110.0, family: GrooveFamily::Disco, kit: "Electronic Kit" },
    StyleInfo { label: "Kayōkyoku", region: "East & SE Asia", bpm: 100.0, family: GrooveFamily::Disco, kit: "Room Kit" },
    StyleInfo { label: "Mandopop Dance", region: "East & SE Asia", bpm: 128.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Gamelan Pulse", region: "East & SE Asia", bpm: 90.0, family: GrooveFamily::Triplet68, kit: "Room Kit" },
    StyleInfo { label: "Shamisen Ballad", region: "East & SE Asia", bpm: 70.0, family: GrooveFamily::Ambient, kit: "Jazz Kit" },
    // ——— Europe Folk ———
    StyleInfo { label: "Fado", region: "Europe Folk", bpm: 70.0, family: GrooveFamily::Waltz, kit: "Jazz Kit" },
    StyleInfo { label: "Sevillanas", region: "Europe Folk", bpm: 120.0, family: GrooveFamily::Clave32, kit: "Room Kit" },
    StyleInfo { label: "Kopanitsa 11/8", region: "Europe Folk", bpm: 130.0, family: GrooveFamily::Aksak7, kit: "Power Kit" },
    StyleInfo { label: "Polonaise", region: "Europe Folk", bpm: 100.0, family: GrooveFamily::March, kit: "Power Kit" },
    StyleInfo { label: "Mazurka", region: "Europe Folk", bpm: 140.0, family: GrooveFamily::Waltz, kit: "Jazz Kit" },
    StyleInfo { label: "Schottische", region: "Europe Folk", bpm: 120.0, family: GrooveFamily::Polka, kit: "Room Kit" },
    StyleInfo { label: "Breton Fest-Noz", region: "Europe Folk", bpm: 125.0, family: GrooveFamily::Polka, kit: "Room Kit" },
    StyleInfo { label: "Swedish Polska", region: "Europe Folk", bpm: 110.0, family: GrooveFamily::Waltz, kit: "Room Kit" },
    StyleInfo { label: "Norwegian Springar", region: "Europe Folk", bpm: 115.0, family: GrooveFamily::Triplet68, kit: "Room Kit" },
    StyleInfo { label: "Hungarian Csárdás", region: "Europe Folk", bpm: 150.0, family: GrooveFamily::Polka, kit: "Power Kit" },
    StyleInfo { label: "Balkan Brass", region: "Europe Folk", bpm: 140.0, family: GrooveFamily::Polka, kit: "Power Kit" },
    StyleInfo { label: "Irish Hornpipe", region: "Europe Folk", bpm: 100.0, family: GrooveFamily::Polka, kit: "Room Kit" },
    StyleInfo { label: "Scottish Strathspey", region: "Europe Folk", bpm: 110.0, family: GrooveFamily::Polka, kit: "Room Kit" },
    StyleInfo { label: "Basque Fandango", region: "Europe Folk", bpm: 130.0, family: GrooveFamily::Triplet68, kit: "Power Kit" },
    StyleInfo { label: "Corsican Polyphonic", region: "Europe Folk", bpm: 70.0, family: GrooveFamily::Ambient, kit: "Room Kit" },
    // ——— Americas Roots ———
    StyleInfo { label: "Zydeco", region: "Americas Roots", bpm: 130.0, family: GrooveFamily::Polka, kit: "Power Kit" },
    StyleInfo { label: "Cajun Two-Step", region: "Americas Roots", bpm: 120.0, family: GrooveFamily::Polka, kit: "Room Kit" },
    StyleInfo { label: "Tejano", region: "Americas Roots", bpm: 110.0, family: GrooveFamily::Polka, kit: "Power Kit" },
    StyleInfo { label: "Corrido", region: "Americas Roots", bpm: 100.0, family: GrooveFamily::Country, kit: "Room Kit" },
    StyleInfo { label: "Cueca", region: "Americas Roots", bpm: 110.0, family: GrooveFamily::Polka, kit: "Room Kit" },
    StyleInfo { label: "Capoeira Angola", region: "Americas Roots", bpm: 90.0, family: GrooveFamily::Triplet68, kit: "Room Kit" },
    StyleInfo { label: "Gullah Ring Shout", region: "Americas Roots", bpm: 100.0, family: GrooveFamily::Powwow, kit: "Room Kit" },
    StyleInfo { label: "Appalachian Old-Time", region: "Americas Roots", bpm: 120.0, family: GrooveFamily::Country, kit: "Room Kit" },
    StyleInfo { label: "Honky-Tonk", region: "Americas Roots", bpm: 130.0, family: GrooveFamily::Country, kit: "Room Kit" },
    StyleInfo { label: "Western Swing", region: "Americas Roots", bpm: 140.0, family: GrooveFamily::JazzSwing, kit: "Jazz Kit" },
    // ——— Classical & Orchestral ———
    StyleInfo { label: "Gregorian Chant", region: "Classical & Orchestral", bpm: 60.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Renaissance Dance", region: "Classical & Orchestral", bpm: 110.0, family: GrooveFamily::March, kit: "Orchestra Kit" },
    StyleInfo { label: "Classical Minuet", region: "Classical & Orchestral", bpm: 100.0, family: GrooveFamily::Waltz, kit: "Orchestra Kit" },
    StyleInfo { label: "Opera Aria", region: "Classical & Orchestral", bpm: 72.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Film Action Cue", region: "Classical & Orchestral", bpm: 140.0, family: GrooveFamily::March, kit: "Orchestra Kit" },
    StyleInfo { label: "Horror Underscore", region: "Classical & Orchestral", bpm: 70.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Western Score", region: "Classical & Orchestral", bpm: 100.0, family: GrooveFamily::Country, kit: "Orchestra Kit" },
    StyleInfo { label: "Chiptune", region: "Classical & Orchestral", bpm: 150.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Game Orchestral", region: "Classical & Orchestral", bpm: 120.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Trailer Epic", region: "Classical & Orchestral", bpm: 130.0, family: GrooveFamily::March, kit: "Orchestra Kit" },
    StyleInfo { label: "String Quartet", region: "Classical & Orchestral", bpm: 90.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Piano Étude", region: "Classical & Orchestral", bpm: 100.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Choir Hymn", region: "Classical & Orchestral", bpm: 70.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Fanfare", region: "Classical & Orchestral", bpm: 120.0, family: GrooveFamily::March, kit: "Orchestra Kit" },
    StyleInfo { label: "Cinematic Ostinato", region: "Classical & Orchestral", bpm: 84.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Classical Bagatelle", region: "Classical & Orchestral", bpm: 70.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Moonlight Adagio", region: "Classical & Orchestral", bpm: 43.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Chopin Nocturne", region: "Classical & Orchestral", bpm: 66.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Chopin Waltz", region: "Classical & Orchestral", bpm: 156.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Chopin Prelude", region: "Classical & Orchestral", bpm: 62.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Romantic Impromptu", region: "Classical & Orchestral", bpm: 132.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Piano Sonata", region: "Classical & Orchestral", bpm: 120.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    // ——— Sparse grids (4st / 8st) ———
    StyleInfo { label: "Quarter Pulse 4st", region: "Sparse Grids", bpm: 120.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Whole-Note Pads 4st", region: "Sparse Grids", bpm: 80.0, family: GrooveFamily::Ambient, kit: "Room Kit" },
    StyleInfo { label: "Pad Drone 4st", region: "Sparse Grids", bpm: 70.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Quarter-Note March 4st", region: "Sparse Grids", bpm: 110.0, family: GrooveFamily::March, kit: "Power Kit" },
    StyleInfo { label: "Drone Hymn 4st", region: "Sparse Grids", bpm: 60.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Sparse Techno 8st", region: "Sparse Grids", bpm: 128.0, family: GrooveFamily::Techno, kit: "Electronic Kit" },
    StyleInfo { label: "Eighth-Note House 8st", region: "Sparse Grids", bpm: 122.0, family: GrooveFamily::FourOnFloor, kit: "Electronic Kit" },
    StyleInfo { label: "Half-Time Hip-Hop 8st", region: "Sparse Grids", bpm: 70.0, family: GrooveFamily::BoomBap, kit: "Analog 808 Kit" },
    StyleInfo { label: "Half-Time Trap 8st", region: "Sparse Grids", bpm: 70.0, family: GrooveFamily::Trap, kit: "Analog 808 Kit" },
    StyleInfo { label: "Half-Time Rock 8st", region: "Sparse Grids", bpm: 75.0, family: GrooveFamily::Rock, kit: "Power Kit" },
    StyleInfo { label: "Sparse Ambient 8st", region: "Sparse Grids", bpm: 72.0, family: GrooveFamily::Ambient, kit: "Room Kit" },
    StyleInfo { label: "Folk Strum 8st", region: "Sparse Grids", bpm: 95.0, family: GrooveFamily::Country, kit: "Room Kit" },
    StyleInfo { label: "Reggae Skank 8st", region: "Sparse Grids", bpm: 78.0, family: GrooveFamily::OneDrop, kit: "Room Kit" },
    StyleInfo { label: "Ballad 8st", region: "Sparse Grids", bpm: 72.0, family: GrooveFamily::Ambient, kit: "Room Kit" },
    StyleInfo { label: "Blues Shuffle 8st", region: "Sparse Grids", bpm: 80.0, family: GrooveFamily::Blues, kit: "Jazz Kit" },
    StyleInfo { label: "Bossa 8st", region: "Sparse Grids", bpm: 110.0, family: GrooveFamily::Bossa, kit: "Jazz Kit" },
    StyleInfo { label: "Waltz 8st", region: "Sparse Grids", bpm: 90.0, family: GrooveFamily::Waltz, kit: "Jazz Kit" },
    StyleInfo { label: "Gospel Pulse 8st", region: "Sparse Grids", bpm: 88.0, family: GrooveFamily::Rock, kit: "Room Kit" },
    StyleInfo { label: "Minimal Pulse 8st", region: "Sparse Grids", bpm: 100.0, family: GrooveFamily::Ambient, kit: "Electronic Kit" },
    StyleInfo { label: "Dub Half-Time 8st", region: "Sparse Grids", bpm: 68.0, family: GrooveFamily::OneDrop, kit: "Room Kit" },
    StyleInfo { label: "Chillwave 8st", region: "Sparse Grids", bpm: 85.0, family: GrooveFamily::Ambient, kit: "Electronic Kit" },
    StyleInfo { label: "Quarter Choir 4st", region: "Sparse Grids", bpm: 66.0, family: GrooveFamily::Ambient, kit: "Orchestra Kit" },
    StyleInfo { label: "Sparse Disco 8st", region: "Sparse Grids", bpm: 110.0, family: GrooveFamily::Disco, kit: "Electronic Kit" },
    StyleInfo { label: "Country Ballad 8st", region: "Sparse Grids", bpm: 78.0, family: GrooveFamily::Country, kit: "Room Kit" },
    StyleInfo { label: "Industrial 4st", region: "Sparse Grids", bpm: 100.0, family: GrooveFamily::Techno, kit: "Electronic Kit" },
];
