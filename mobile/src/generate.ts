/** Generate — desktop Generate parity (theory banks, styles, roles, song). */

import type { InstrumentKind, Project, Track } from "./project";
import { addTrack, midiClip } from "./project";
import {
  chordName as theoryChordName,
  chordNotesMidi,
  genreForStyle,
  isOrchestral,
  minorBias,
  pickProgression,
  pickSongProgressions,
  Rng,
  type Genre,
  type TheoryChord,
} from "./generateTheory";
import {
  renderBass,
  renderHarmony,
  renderMelody,
  STEPS_PER_BAR,
  swingFor,
  type MelodyShape,
} from "./generateVoicing";
import { drumLevelForEnergy, renderDrums } from "./generateGrooves";
import { generateSongFromMac } from "./macGenerate";

export type ScaleKind =
  | "naturalMinor"
  | "major"
  | "dorian"
  | "mixolydian"
  | "phrygian"
  | "lydian"
  | "harmonicMinor"
  | "melodicMinor"
  | "locrian"
  | "phrygianDominant"
  | "blues"
  | "minorPentatonic"
  | "majorPentatonic";

export type TrackRole = "melody" | "harmony" | "bass" | "drums";
export type GenerateMode = "random" | "preset";
export type ArpPattern =
  | "up"
  | "down"
  | "upDown"
  | "downUp"
  | "alberti"
  | "broken"
  | "asPlayed"
  | "converge"
  | "diverge"
  | "octaveLeap"
  | "randomWalk"
  | "pendulum"
  | "skip"
  | "thumb"
  | "cascade"
  | "tremolo"
  | "powerFifth"
  | "bounce"
  | "insideOut"
  | "chaos"
  | "mix";
export type RhythmFeel =
  | "straight"
  | "syncopated"
  | "sparse"
  | "dense"
  | "swing"
  | "shuffle"
  | "gallop"
  | "offbeat"
  | "halfTime"
  | "doubleTime"
  | "pulse"
  | "clave"
  | "march"
  | "triplet";

export type GrooveFamily =
  | "fourOnFloor"
  | "boomBap"
  | "trap"
  | "rock"
  | "metal"
  | "breakbeat"
  | "ambient"
  | "jazz"
  | "blues"
  | "funk"
  | "disco"
  | "oneDrop"
  | "ska"
  | "clave"
  | "cumbia"
  | "samba"
  | "bossa"
  | "afrobeat"
  | "highlife"
  | "techno"
  | "trance"
  | "march"
  | "waltz"
  | "polka"
  | "triplet"
  | "maqsum"
  | "bhangra"
  | "aksak7"
  | "taiko"
  | "powwow"
  | "country";

export type StyleInfo = {
  id: string;
  label: string;
  region: string;
  bpm: number;
  family: GrooveFamily;
};

export const NOTE_NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"] as const;

export const SCALES: { id: ScaleKind; label: string }[] = [
  { id: "naturalMinor", label: "Natural minor" },
  { id: "major", label: "Major" },
  { id: "dorian", label: "Dorian" },
  { id: "mixolydian", label: "Mixolydian" },
  { id: "phrygian", label: "Phrygian" },
  { id: "lydian", label: "Lydian" },
  { id: "harmonicMinor", label: "Harmonic minor" },
  { id: "melodicMinor", label: "Melodic minor" },
  { id: "locrian", label: "Locrian" },
  { id: "phrygianDominant", label: "Phrygian dominant" },
  { id: "blues", label: "Blues" },
  { id: "minorPentatonic", label: "Minor pentatonic" },
  { id: "majorPentatonic", label: "Major pentatonic" },
];

export const ROLES: { id: TrackRole; label: string }[] = [
  { id: "melody", label: "Melody" },
  { id: "harmony", label: "Harmony" },
  { id: "bass", label: "Bass" },
  { id: "drums", label: "Drums" },
];

export const ARP_PATTERNS: { id: ArpPattern; label: string }[] = [
  { id: "up", label: "Arp up" },
  { id: "down", label: "Arp down" },
  { id: "upDown", label: "Arp up-down" },
  { id: "downUp", label: "Arp down-up" },
  { id: "alberti", label: "Alberti" },
  { id: "broken", label: "Broken chord" },
  { id: "asPlayed", label: "As played" },
  { id: "converge", label: "Converge" },
  { id: "diverge", label: "Diverge" },
  { id: "octaveLeap", label: "Octave leap" },
  { id: "randomWalk", label: "Random walk" },
  { id: "pendulum", label: "Pendulum" },
  { id: "skip", label: "Skip tones" },
  { id: "thumb", label: "Thumb bass" },
  { id: "cascade", label: "Cascade" },
  { id: "tremolo", label: "Tremolo" },
  { id: "powerFifth", label: "Power fifths" },
  { id: "bounce", label: "Bounce" },
  { id: "insideOut", label: "Inside-out" },
  { id: "chaos", label: "Chaos" },
  { id: "mix", label: "Mix (per chord)" },
];

export const RHYTHMS: { id: RhythmFeel; label: string }[] = [
  { id: "straight", label: "Straight" },
  { id: "syncopated", label: "Syncopated" },
  { id: "sparse", label: "Sparse" },
  { id: "dense", label: "Dense" },
  { id: "swing", label: "Swing" },
  { id: "shuffle", label: "Shuffle" },
  { id: "gallop", label: "Gallop" },
  { id: "offbeat", label: "Offbeat" },
  { id: "halfTime", label: "Half-time" },
  { id: "doubleTime", label: "Double-time" },
  { id: "pulse", label: "Pulse" },
  { id: "clave", label: "Clave" },
  { id: "march", label: "March" },
  { id: "triplet", label: "Triplet" },
];

export const GENERATE_PRESETS: {
  id: string;
  label: string;
  absRoots?: number[];
  degrees?: { deg: number; maj: boolean; seventh?: boolean }[];
}[] = [
  { id: "amfcg", label: "Am → F → C → G", absRoots: [45, 41, 48, 43] },
  { id: "dmbffc", label: "Dm → Bb → F → C", absRoots: [41, 46, 41, 48] },
  { id: "emcgd", label: "Em → C → G → D", absRoots: [40, 48, 43, 38] },
  { id: "neon", label: "Neon Drive (Fm–Db–Ab–Eb)", absRoots: [41, 49, 44, 39] },
  {
    id: "pop",
    label: "Pop I–V–vi–IV",
    degrees: [
      { deg: 0, maj: true },
      { deg: 4, maj: true },
      { deg: 5, maj: false },
      { deg: 3, maj: true },
    ],
  },
  {
    id: "jazz",
    label: "Jazz ii–V–I–VI",
    degrees: [
      { deg: 1, maj: false, seventh: true },
      { deg: 4, maj: true, seventh: true },
      { deg: 0, maj: true, seventh: true },
      { deg: 5, maj: true, seventh: true },
    ],
  },
];

function slug(label: string): string {
  return label
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");
}

/** Full desktop style catalog (generate_styles.rs). */
export const STYLES: StyleInfo[] = (
  [
    ["House", "Electronic", 124, "fourOnFloor"],
    ["Deep House", "Electronic", 120, "fourOnFloor"],
    ["Techno", "Electronic", 130, "techno"],
    ["Trance", "Electronic", 138, "trance"],
    ["Synthwave", "Electronic", 100, "fourOnFloor"],
    ["Disco", "Electronic", 118, "disco"],
    ["Drum & Bass", "Electronic", 174, "breakbeat"],
    ["Breakbeat", "Electronic", 135, "breakbeat"],
    ["Ambient", "Electronic", 80, "ambient"],
    ["UK Garage", "Electronic", 132, "breakbeat"],
    ["Hip-Hop Boom-Bap", "Hip-Hop & R&B", 90, "boomBap"],
    ["Trap", "Hip-Hop & R&B", 140, "trap"],
    ["Drill", "Hip-Hop & R&B", 142, "trap"],
    ["G-Funk", "Hip-Hop & R&B", 96, "funk"],
    ["Neo-Soul", "Hip-Hop & R&B", 88, "jazz"],
    ["Funk", "Hip-Hop & R&B", 100, "funk"],
    ["Phonk", "Hip-Hop & R&B", 130, "trap"],
    ["Classic Rock", "Rock & Metal", 120, "rock"],
    ["Indie Rock", "Rock & Metal", 118, "rock"],
    ["Punk", "Rock & Metal", 180, "rock"],
    ["Metal", "Rock & Metal", 160, "metal"],
    ["Shoegaze", "Rock & Metal", 110, "ambient"],
    ["Post-Rock", "Rock & Metal", 100, "ambient"],
    ["Swing Jazz", "Jazz & Blues", 140, "jazz"],
    ["Bebop", "Jazz & Blues", 200, "jazz"],
    ["Modal Jazz", "Jazz & Blues", 100, "jazz"],
    ["Blues Shuffle", "Jazz & Blues", 85, "blues"],
    ["Gypsy Jazz", "Jazz & Blues", 180, "jazz"],
    ["Pop", "Pop & Song", 120, "rock"],
    ["K-Pop", "Pop & Song", 128, "fourOnFloor"],
    ["City Pop", "Pop & Song", 108, "disco"],
    ["Country", "Pop & Song", 100, "country"],
    ["Folk Ballad", "Pop & Song", 90, "ambient"],
    ["Reggae One-Drop", "Caribbean", 78, "oneDrop"],
    ["Dancehall", "Caribbean", 100, "oneDrop"],
    ["Ska", "Caribbean", 140, "ska"],
    ["Soca", "Caribbean", 150, "fourOnFloor"],
    ["Calypso", "Caribbean", 120, "clave"],
    ["Kompa", "Caribbean", 100, "disco"],
    ["Salsa (3-2 Clave)", "Latin & Brazil", 95, "clave"],
    ["Salsa (2-3 Clave)", "Latin & Brazil", 95, "clave"],
    ["Cumbia", "Latin & Brazil", 92, "cumbia"],
    ["Merengue", "Latin & Brazil", 140, "march"],
    ["Bachata", "Latin & Brazil", 128, "rock"],
    ["Tango", "Latin & Brazil", 66, "march"],
    ["Milonga", "Latin & Brazil", 100, "clave"],
    ["Samba", "Latin & Brazil", 105, "samba"],
    ["Bossa Nova", "Latin & Brazil", 120, "bossa"],
    ["Baião", "Latin & Brazil", 110, "triplet"],
    ["Baile Funk", "Latin & Brazil", 130, "trap"],
    ["Reggaeton", "Latin & Brazil", 95, "clave"],
    ["Afrobeat", "Africa", 110, "afrobeat"],
    ["Afrobeats", "Africa", 105, "afrobeat"],
    ["Highlife", "Africa", 120, "highlife"],
    ["Amapiano", "Africa", 112, "fourOnFloor"],
    ["Gqom", "Africa", 120, "techno"],
    ["Soukous", "Africa", 125, "clave"],
    ["Mbalax", "Africa", 130, "triplet"],
    ["Desert Blues", "Africa", 90, "blues"],
    ["Maqsum", "Middle East & N. Africa", 100, "maqsum"],
    ["Baladi", "Middle East & N. Africa", 100, "maqsum"],
    ["Saidi", "Middle East & N. Africa", 110, "maqsum"],
    ["Malfuf", "Middle East & N. Africa", 120, "clave"],
    ["Raï", "Middle East & N. Africa", 110, "disco"],
    ["Gnawa", "Middle East & N. Africa", 90, "triplet"],
    ["Dabke", "Middle East & N. Africa", 120, "march"],
    ["Bhangra", "South Asia", 130, "bhangra"],
    ["Bollywood", "South Asia", 120, "disco"],
    ["Keherwa (Tabla)", "South Asia", 100, "bhangra"],
    ["Dadra", "South Asia", 90, "triplet"],
    ["Qawwali", "South Asia", 100, "triplet"],
    ["Taiko", "East & SE Asia", 100, "taiko"],
    ["Enka", "East & SE Asia", 72, "waltz"],
    ["J-Pop", "East & SE Asia", 128, "fourOnFloor"],
    ["Dangdut", "East & SE Asia", 120, "disco"],
    ["Luk Thung", "East & SE Asia", 100, "country"],
    ["C-Pop Ballad", "East & SE Asia", 76, "ambient"],
    ["Rachenitsa 7/8", "Europe Folk", 140, "aksak7"],
    ["Kalamatianos 7/8", "Europe Folk", 120, "aksak7"],
    ["Polka", "Europe Folk", 120, "polka"],
    ["Waltz", "Europe Folk", 90, "waltz"],
    ["Celtic Reel", "Europe Folk", 120, "polka"],
    ["Jig 6/8", "Europe Folk", 120, "triplet"],
    ["Flamenco Rumba", "Europe Folk", 100, "clave"],
    ["Tarantella", "Europe Folk", 140, "triplet"],
    ["Klezmer Freylekhs", "Europe Folk", 130, "polka"],
    ["Powwow", "Americas Roots", 100, "powwow"],
    ["Second Line", "Americas Roots", 110, "march"],
    ["Fife & Drum Blues", "Americas Roots", 100, "blues"],
    ["Norteño", "Americas Roots", 120, "polka"],
    ["Huayno", "Americas Roots", 100, "polka"],
    ["March", "Classical & Orchestral", 120, "march"],
    ["Baroque Pulse", "Classical & Orchestral", 80, "ambient"],
    ["Baroque Prelude", "Classical & Orchestral", 72, "ambient"],
    ["Classical Sonata", "Classical & Orchestral", 108, "ambient"],
    ["Classical Rondo", "Classical & Orchestral", 100, "ambient"],
    ["Pizzicato Scherzo", "Classical & Orchestral", 138, "ambient"],
    ["Romantic Nocturne", "Classical & Orchestral", 62, "ambient"],
    ["Romantic Symphony", "Classical & Orchestral", 96, "ambient"],
    ["Impressionist", "Classical & Orchestral", 68, "ambient"],
    ["Minimalist Pulse", "Classical & Orchestral", 120, "ambient"],
    ["Epic Orchestral", "Classical & Orchestral", 100, "ambient"],
    ["Film Score Adagio", "Classical & Orchestral", 64, "ambient"],
    ["Progressive House", "Electronic", 126, "fourOnFloor"],
    ["Tech House", "Electronic", 125, "fourOnFloor"],
    ["Acid House", "Electronic", 122, "fourOnFloor"],
    ["French House", "Electronic", 124, "disco"],
    ["Electroclash", "Electronic", 128, "fourOnFloor"],
    ["Hard Techno", "Electronic", 145, "techno"],
    ["Industrial Techno", "Electronic", 138, "techno"],
    ["Melodic Techno", "Electronic", 124, "techno"],
    ["Minimal Techno", "Electronic", 128, "techno"],
    ["Psytrance", "Electronic", 148, "trance"],
    ["Hardstyle", "Electronic", 150, "trance"],
    ["Uplifting Trance", "Electronic", 140, "trance"],
    ["Dubstep", "Electronic", 140, "trap"],
    ["Future Bass", "Electronic", 150, "trap"],
    ["Chillwave", "Electronic", 85, "ambient"],
    ["Downtempo", "Electronic", 90, "ambient"],
    ["IDM", "Electronic", 110, "breakbeat"],
    ["Electro", "Electronic", 128, "fourOnFloor"],
    ["Jersey Club", "Electronic", 135, "breakbeat"],
    ["Footwork", "Electronic", 160, "breakbeat"],
    ["Jungle", "Electronic", 170, "breakbeat"],
    ["Liquid DnB", "Electronic", 172, "breakbeat"],
    ["Neurofunk", "Electronic", 174, "breakbeat"],
    ["2-Step Garage", "Electronic", 130, "breakbeat"],
    ["Grime", "Electronic", 140, "trap"],
    ["Hyperpop", "Electronic", 155, "fourOnFloor"],
    ["Vaporwave", "Electronic", 70, "ambient"],
    ["Darksynth", "Electronic", 105, "fourOnFloor"],
    ["Eurodance", "Electronic", 140, "fourOnFloor"],
    ["Italo Disco", "Electronic", 120, "disco"],
    ["Lo-Fi Hip-Hop", "Hip-Hop & R&B", 75, "boomBap"],
    ["East Coast Rap", "Hip-Hop & R&B", 92, "boomBap"],
    ["West Coast Rap", "Hip-Hop & R&B", 98, "funk"],
    ["Southern Bounce", "Hip-Hop & R&B", 100, "trap"],
    ["Crunk", "Hip-Hop & R&B", 80, "trap"],
    ["UK Drill", "Hip-Hop & R&B", 140, "trap"],
    ["Cloud Rap", "Hip-Hop & R&B", 130, "trap"],
    ["R&B Slow Jam", "Hip-Hop & R&B", 72, "jazz"],
    ["New Jack Swing", "Hip-Hop & R&B", 108, "funk"],
    ["Quiet Storm", "Hip-Hop & R&B", 70, "jazz"],
    ["Miami Bass", "Hip-Hop & R&B", 125, "fourOnFloor"],
    ["Chopped & Screwed", "Hip-Hop & R&B", 65, "trap"],
    ["Hard Rock", "Rock & Metal", 130, "rock"],
    ["Alternative Rock", "Rock & Metal", 115, "rock"],
    ["Grunge", "Rock & Metal", 100, "rock"],
    ["Emo", "Rock & Metal", 145, "rock"],
    ["Math Rock", "Rock & Metal", 140, "rock"],
    ["Surf Rock", "Rock & Metal", 150, "rock"],
    ["Psych Rock", "Rock & Metal", 110, "ambient"],
    ["Stoner Rock", "Rock & Metal", 80, "rock"],
    ["Progressive Rock", "Rock & Metal", 105, "rock"],
    ["Garage Rock", "Rock & Metal", 135, "rock"],
    ["New Wave", "Rock & Metal", 125, "fourOnFloor"],
    ["Post-Punk", "Rock & Metal", 130, "rock"],
    ["Glam Rock", "Rock & Metal", 120, "rock"],
    ["Black Metal", "Rock & Metal", 180, "metal"],
    ["Death Metal", "Rock & Metal", 200, "metal"],
    ["Djent", "Rock & Metal", 140, "metal"],
    ["Prog Djent", "Rock & Metal", 125, "metal"],
    ["Modern Metal", "Rock & Metal", 150, "metal"],
    ["Nu Metal", "Rock & Metal", 100, "metal"],
    ["Alt Metal", "Rock & Metal", 96, "metal"],
    ["Rap Metal", "Rock & Metal", 92, "metal"],
    ["Nu Metal Groove", "Rock & Metal", 105, "metal"],
    ["Percussive Metal", "Rock & Metal", 128, "metal"],
    ["Percussive Metal Drive", "Rock & Metal", 144, "metal"],
    ["Modal Alt Metal", "Rock & Metal", 122, "metal"],
    ["Modal Alt Metal Drive", "Rock & Metal", 138, "metal"],
    ["Doom Metal", "Rock & Metal", 60, "metal"],
    ["Ska Punk", "Rock & Metal", 170, "ska"],
    ["Cool Jazz", "Jazz & Blues", 110, "jazz"],
    ["Hard Bop", "Jazz & Blues", 160, "jazz"],
    ["Free Jazz", "Jazz & Blues", 120, "jazz"],
    ["Jazz Fusion", "Jazz & Blues", 115, "funk"],
    ["Smooth Jazz", "Jazz & Blues", 90, "jazz"],
    ["Latin Jazz", "Jazz & Blues", 120, "clave"],
    ["Acid Jazz", "Jazz & Blues", 105, "funk"],
    ["Big Band Swing", "Jazz & Blues", 150, "jazz"],
    ["Boogie Woogie", "Jazz & Blues", 140, "blues"],
    ["Chicago Blues", "Jazz & Blues", 95, "blues"],
    ["Delta Blues", "Jazz & Blues", 70, "blues"],
    ["Jump Blues", "Jazz & Blues", 160, "blues"],
    ["Synth Pop", "Pop & Song", 118, "fourOnFloor"],
    ["Indie Pop", "Pop & Song", 112, "rock"],
    ["Dream Pop", "Pop & Song", 95, "ambient"],
    ["Electropop", "Pop & Song", 124, "fourOnFloor"],
    ["Soft Rock", "Pop & Song", 100, "rock"],
    ["Gospel", "Pop & Song", 90, "rock"],
    ["Americana", "Pop & Song", 95, "country"],
    ["Bluegrass", "Pop & Song", 140, "country"],
    ["Singer-Songwriter", "Pop & Song", 85, "ambient"],
    ["Power Ballad", "Pop & Song", 72, "rock"],
    ["Dance Pop", "Pop & Song", 128, "fourOnFloor"],
    ["Bubblegum Pop", "Pop & Song", 130, "fourOnFloor"],
    ["Adult Contemporary", "Pop & Song", 88, "rock"],
    ["Latin Pop", "Pop & Song", 100, "clave"],
    ["Afropop", "Pop & Song", 108, "afrobeat"],
    ["Rocksteady", "Caribbean", 70, "oneDrop"],
    ["Dub Reggae", "Caribbean", 72, "oneDrop"],
    ["Zouk", "Caribbean", 100, "disco"],
    ["Bouyon", "Caribbean", 155, "fourOnFloor"],
    ["Punta", "Caribbean", 130, "clave"],
    ["Mento", "Caribbean", 110, "oneDrop"],
    ["Chutney Soca", "Caribbean", 140, "fourOnFloor"],
    ["Ranchera", "Latin & Brazil", 100, "country"],
    ["Mariachi", "Latin & Brazil", 120, "polka"],
    ["Banda", "Latin & Brazil", 130, "polka"],
    ["Forró", "Latin & Brazil", 120, "triplet"],
    ["Frevo", "Latin & Brazil", 150, "march"],
    ["Choro", "Latin & Brazil", 110, "samba"],
    ["Pagode", "Latin & Brazil", 100, "samba"],
    ["Sertanejo", "Latin & Brazil", 100, "country"],
    ["Vallenato", "Latin & Brazil", 110, "cumbia"],
    ["Timba", "Latin & Brazil", 105, "clave"],
    ["Cha-Cha-Chá", "Latin & Brazil", 120, "clave"],
    ["Mambo", "Latin & Brazil", 160, "clave"],
    ["Bolero", "Latin & Brazil", 70, "bossa"],
    ["Paso Doble", "Latin & Brazil", 120, "march"],
    ["Samba Reggae", "Latin & Brazil", 100, "samba"],
    ["Axé", "Latin & Brazil", 130, "samba"],
    ["Cumbia Villera", "Latin & Brazil", 95, "cumbia"],
    ["Chicha", "Latin & Brazil", 110, "cumbia"],
    ["Kuduro", "Africa", 140, "fourOnFloor"],
    ["Azonto", "Africa", 120, "afrobeat"],
    ["Fuji", "Africa", 115, "afrobeat"],
    ["Jùjú", "Africa", 110, "highlife"],
    ["Palm-Wine", "Africa", 100, "highlife"],
    ["Ethio-Jazz", "Africa", 95, "jazz"],
    ["Congolese Rumba", "Africa", 105, "clave"],
    ["Coupé-Décalé", "Africa", 130, "fourOnFloor"],
    ["Bikutsi", "Africa", 135, "afrobeat"],
    ["Afro House", "Africa", 120, "fourOnFloor"],
    ["Shangaan Electro", "Africa", 170, "breakbeat"],
    ["Chaabi", "Middle East & N. Africa", 115, "maqsum"],
    ["Andalusí", "Middle East & N. Africa", 90, "waltz"],
    ["Persian 6/8", "Middle East & N. Africa", 100, "triplet"],
    ["Turkish Roman", "Middle East & N. Africa", 120, "triplet"],
    ["Sephardic", "Middle East & N. Africa", 95, "waltz"],
    ["Modern Dabke", "Middle East & N. Africa", 128, "fourOnFloor"],
    ["Egyptian Pop", "Middle East & N. Africa", 110, "disco"],
    ["Mizmar Dance", "Middle East & N. Africa", 125, "maqsum"],
    ["Carnatic Pulse", "South Asia", 100, "bhangra"],
    ["Hindustani Gat", "South Asia", 90, "triplet"],
    ["Filmi Dance", "South Asia", 128, "disco"],
    ["Tamil Gaana", "South Asia", 140, "fourOnFloor"],
    ["Sinhala Baila", "South Asia", 120, "polka"],
    ["Nepali Lok", "South Asia", 110, "polka"],
    ["Bhangra Pop", "South Asia", 135, "bhangra"],
    ["Indi-Pop", "South Asia", 118, "fourOnFloor"],
    ["Anime Opening", "East & SE Asia", 175, "rock"],
    ["Vocaloid Pop", "East & SE Asia", 140, "fourOnFloor"],
    ["K-Ballad", "East & SE Asia", 70, "ambient"],
    ["C-Trap", "East & SE Asia", 140, "trap"],
    ["Thai Luk Krung", "East & SE Asia", 100, "disco"],
    ["Indonesian Pop", "East & SE Asia", 115, "fourOnFloor"],
    ["Pinoy Ballad", "East & SE Asia", 72, "ambient"],
    ["City Pop Remix", "East & SE Asia", 110, "disco"],
    ["Kayōkyoku", "East & SE Asia", 100, "disco"],
    ["Mandopop Dance", "East & SE Asia", 128, "fourOnFloor"],
    ["Gamelan Pulse", "East & SE Asia", 90, "triplet"],
    ["Shamisen Ballad", "East & SE Asia", 70, "ambient"],
    ["Fado", "Europe Folk", 70, "waltz"],
    ["Sevillanas", "Europe Folk", 120, "clave"],
    ["Kopanitsa 11/8", "Europe Folk", 130, "aksak7"],
    ["Polonaise", "Europe Folk", 100, "march"],
    ["Mazurka", "Europe Folk", 140, "waltz"],
    ["Schottische", "Europe Folk", 120, "polka"],
    ["Breton Fest-Noz", "Europe Folk", 125, "polka"],
    ["Swedish Polska", "Europe Folk", 110, "waltz"],
    ["Norwegian Springar", "Europe Folk", 115, "triplet"],
    ["Hungarian Csárdás", "Europe Folk", 150, "polka"],
    ["Balkan Brass", "Europe Folk", 140, "polka"],
    ["Irish Hornpipe", "Europe Folk", 100, "polka"],
    ["Scottish Strathspey", "Europe Folk", 110, "polka"],
    ["Basque Fandango", "Europe Folk", 130, "triplet"],
    ["Corsican Polyphonic", "Europe Folk", 70, "ambient"],
    ["Zydeco", "Americas Roots", 130, "polka"],
    ["Cajun Two-Step", "Americas Roots", 120, "polka"],
    ["Tejano", "Americas Roots", 110, "polka"],
    ["Corrido", "Americas Roots", 100, "country"],
    ["Cueca", "Americas Roots", 110, "polka"],
    ["Capoeira Angola", "Americas Roots", 90, "triplet"],
    ["Gullah Ring Shout", "Americas Roots", 100, "powwow"],
    ["Appalachian Old-Time", "Americas Roots", 120, "country"],
    ["Honky-Tonk", "Americas Roots", 130, "country"],
    ["Western Swing", "Americas Roots", 140, "jazz"],
    ["Gregorian Chant", "Classical & Orchestral", 60, "ambient"],
    ["Renaissance Dance", "Classical & Orchestral", 110, "march"],
    ["Classical Minuet", "Classical & Orchestral", 100, "waltz"],
    ["Opera Aria", "Classical & Orchestral", 72, "ambient"],
    ["Film Action Cue", "Classical & Orchestral", 140, "march"],
    ["Horror Underscore", "Classical & Orchestral", 70, "ambient"],
    ["Western Score", "Classical & Orchestral", 100, "country"],
    ["Chiptune", "Classical & Orchestral", 150, "fourOnFloor"],
    ["Game Orchestral", "Classical & Orchestral", 120, "ambient"],
    ["Trailer Epic", "Classical & Orchestral", 130, "march"],
    ["String Quartet", "Classical & Orchestral", 90, "ambient"],
    ["Piano Étude", "Classical & Orchestral", 100, "ambient"],
    ["Choir Hymn", "Classical & Orchestral", 70, "ambient"],
    ["Fanfare", "Classical & Orchestral", 120, "march"],
    ["Cinematic Ostinato", "Classical & Orchestral", 84, "ambient"],
    ["Classical Bagatelle", "Classical & Orchestral", 70, "ambient"],
    ["Moonlight Adagio", "Classical & Orchestral", 43, "ambient"],
    ["Chopin Nocturne", "Classical & Orchestral", 66, "ambient"],
    ["Chopin Waltz", "Classical & Orchestral", 156, "ambient"],
    ["Chopin Prelude", "Classical & Orchestral", 62, "ambient"],
    ["Romantic Impromptu", "Classical & Orchestral", 132, "ambient"],
    ["Piano Sonata", "Classical & Orchestral", 120, "ambient"],
    ["Quarter Pulse 4st", "Sparse Grids", 120, "fourOnFloor"],
    ["Whole-Note Pads 4st", "Sparse Grids", 80, "ambient"],
    ["Pad Drone 4st", "Sparse Grids", 70, "ambient"],
    ["Quarter-Note March 4st", "Sparse Grids", 110, "march"],
    ["Drone Hymn 4st", "Sparse Grids", 60, "ambient"],
    ["Sparse Techno 8st", "Sparse Grids", 128, "techno"],
    ["Eighth-Note House 8st", "Sparse Grids", 122, "fourOnFloor"],
    ["Half-Time Hip-Hop 8st", "Sparse Grids", 70, "boomBap"],
    ["Half-Time Trap 8st", "Sparse Grids", 70, "trap"],
    ["Half-Time Rock 8st", "Sparse Grids", 75, "rock"],
    ["Sparse Ambient 8st", "Sparse Grids", 72, "ambient"],
    ["Folk Strum 8st", "Sparse Grids", 95, "country"],
    ["Reggae Skank 8st", "Sparse Grids", 78, "oneDrop"],
    ["Ballad 8st", "Sparse Grids", 72, "ambient"],
    ["Blues Shuffle 8st", "Sparse Grids", 80, "blues"],
    ["Bossa 8st", "Sparse Grids", 110, "bossa"],
    ["Waltz 8st", "Sparse Grids", 90, "waltz"],
    ["Gospel Pulse 8st", "Sparse Grids", 88, "rock"],
    ["Minimal Pulse 8st", "Sparse Grids", 100, "ambient"],
    ["Dub Half-Time 8st", "Sparse Grids", 68, "oneDrop"],
    ["Chillwave 8st", "Sparse Grids", 85, "ambient"],
    ["Quarter Choir 4st", "Sparse Grids", 66, "ambient"],
    ["Sparse Disco 8st", "Sparse Grids", 110, "disco"],
    ["Country Ballad 8st", "Sparse Grids", 78, "country"],
    ["Industrial 4st", "Sparse Grids", 100, "techno"],
  ] as const
).map(([label, region, bpm, family]) => ({
  id: slug(label),
  label,
  region,
  bpm,
  family: family as GrooveFamily,
}));

const SCALE_INTERVALS: Record<ScaleKind, number[]> = {
  major: [0, 2, 4, 5, 7, 9, 11],
  lydian: [0, 2, 4, 6, 7, 9, 11],
  mixolydian: [0, 2, 4, 5, 7, 9, 10],
  naturalMinor: [0, 2, 3, 5, 7, 8, 10],
  dorian: [0, 2, 3, 5, 7, 9, 10],
  phrygian: [0, 1, 3, 5, 7, 8, 10],
  harmonicMinor: [0, 2, 3, 5, 7, 8, 11],
  melodicMinor: [0, 2, 3, 5, 7, 9, 11],
  locrian: [0, 1, 3, 5, 6, 8, 10],
  phrygianDominant: [0, 1, 4, 5, 7, 8, 10],
  blues: [0, 3, 5, 6, 7, 10],
  minorPentatonic: [0, 3, 5, 7, 10],
  majorPentatonic: [0, 2, 4, 7, 9],
};

const COLORS = ["#b967ff", "#9a4de8", "#ff8ad8", "#2de2e6", "#ffaa55", "#67b9ff", "#05ffa1", "#ff6b8a"];

export type GenerateState = {
  mode: GenerateMode;
  preset: string;
  root: number;
  scale: ScaleKind;
  chordCount: number;
  stepsPerChord: number;
  lengthBeats: number;
  pattern: ArpPattern;
  rhythm: RhythmFeel;
  octave: number;
  includeSevenths: boolean;
  borrowChords: boolean;
  wildness: number;
  seed: number;
  role: TrackRole;
  styleId: string;
  songSurprise: boolean;
  targetTrack: number;
};

export function freshSeed(): number {
  return (Math.floor(Math.random() * 0xffffffff) ^ Date.now()) >>> 0;
}

export function defaultGenerateState(): GenerateState {
  return {
    mode: "random",
    preset: "amfcg",
    root: 9,
    scale: "naturalMinor",
    chordCount: 8,
    stepsPerChord: 8,
    lengthBeats: 4,
    pattern: "mix",
    rhythm: "syncopated",
    octave: 3,
    includeSevenths: false,
    borrowChords: true,
    wildness: 0.28,
    seed: freshSeed(),
    role: "melody",
    styleId: "hip-hop-boom-bap",
    songSurprise: true,
    targetTrack: 0,
  };
}

export function styleById(id: string): StyleInfo {
  return STYLES.find((s) => s.id === id) ?? STYLES.find((s) => s.id === "hip-hop-boom-bap") ?? STYLES[0]!;
}

export function styleGenre(style: StyleInfo): Genre {
  return genreForStyle(style.label, style.family);
}

export function applyStyleDefaults(state: GenerateState) {
  const style = styleById(state.styleId);
  const genre = styleGenre(style);
  const label = style.label;
  const is4 =
    /4st|Whole-Note|Quarter-Note|Quarter Pulse|Pad Drone|Gregorian|Chant|Drone|Industrial 4st|Quarter Choir/.test(
      label,
    );
  const is8 =
    /8st|Half-Time|Eighth|Sparse|Ballad|Ambient|Downtempo|Chill|Vaporwave|Lo-Fi|Nocturne|Adagio|Quiet Storm|Slow Jam|Singer-Songwriter|Hymn|Shoegaze|Post-Rock|Dream Pop|Doom|Stoner|Chopped|Fado|Bolero|Enka|Opera|Horror|Étude|String Quartet|Shamisen|Corsican|Power Ballad/.test(
      label,
    );
  const longPhrase =
    /Ballad|Nocturne|Adagio|Ambient|Shoegaze|Post-Rock|Chill|Downtempo|Vaporwave|Lo-Fi|Quiet Storm|Slow Jam|Chopped|Doom|Stoner|Dream Pop|Singer-Songwriter|Gregorian|Hymn|Chant|Horror|Étude|String Quartet|Opera|Fado|Bolero|Enka|Shamisen|Corsican|Half-Time|Pad Drone|Drone|Whole-Note|Trailer|Epic Orchestral|Film Action|Progressive Rock/.test(
      label,
    );

  if (is4) {
    state.stepsPerChord = 4;
    state.lengthBeats = /Half-Time|Pad Drone|Drone|Whole-Note|Hymn|Choir|Gregorian/.test(label) ? 8 : 4;
    state.rhythm = "sparse";
  } else if (is8 || style.family === "ambient") {
    state.stepsPerChord = 8;
    state.lengthBeats = longPhrase ? 8 : style.family === "waltz" || style.family === "triplet" ? 6 : 4;
    state.rhythm =
      style.family === "ambient" || /Ballad|Adagio|Nocturne|Ambient|Chill|Sparse|Half-Time/.test(label)
        ? "sparse"
        : "syncopated";
  } else if (style.family === "waltz" || style.family === "triplet" || style.family === "bhangra") {
    state.stepsPerChord = 8;
    state.lengthBeats = 6;
    state.rhythm = "triplet";
  } else if (style.family === "maqsum") {
    state.stepsPerChord = 8;
    state.lengthBeats = 6;
    state.rhythm = "syncopated";
  } else if (style.family === "aksak7") {
    state.stepsPerChord = 14;
    state.lengthBeats = 7;
    state.rhythm = "syncopated";
  } else if (
    style.family === "march" ||
    style.family === "country" ||
    style.family === "polka" ||
    style.family === "oneDrop" ||
    style.family === "blues" ||
    style.family === "bossa" ||
    style.family === "powwow" ||
    style.family === "taiko"
  ) {
    state.stepsPerChord = 8;
    state.lengthBeats = 4;
    if (style.family === "march" || style.family === "country" || style.family === "polka") {
      state.rhythm = "march";
    } else if (style.family === "oneDrop") {
      state.rhythm = "shuffle";
    } else if (style.family === "blues") {
      state.rhythm = "swing";
    } else if (style.family === "bossa") {
      state.rhythm = "pulse";
    } else {
      state.rhythm = "halfTime";
    }
    if (style.family === "blues" || style.family === "bossa") state.includeSevenths = true;
  } else if (style.family === "trap" || style.family === "breakbeat") {
    state.stepsPerChord = 16;
    state.lengthBeats = 4;
    state.rhythm = "dense";
  } else if (style.family === "metal") {
    state.stepsPerChord = 16;
    state.lengthBeats = 4;
    state.rhythm = /Modal Alt Metal/.test(label)
      ? "gallop"
      : /Percussive Metal/.test(label)
        ? "dense"
        : /Nu Metal|Alt Metal|Rap Metal/.test(label)
          ? "halfTime"
          : /Djent|Modern Metal/.test(label)
            ? "syncopated"
            : "gallop";
  } else if (style.family === "ska") {
    state.stepsPerChord = 16;
    state.lengthBeats = 4;
    state.rhythm = "offbeat";
  } else if (
    style.family === "clave" ||
    style.family === "afrobeat" ||
    style.family === "cumbia" ||
    style.family === "samba"
  ) {
    state.stepsPerChord = 16;
    state.lengthBeats = 4;
    state.rhythm = "clave";
  } else if (style.family === "highlife") {
    state.stepsPerChord = 16;
    state.lengthBeats = 4;
    state.rhythm = "pulse";
  } else if (
    style.family === "fourOnFloor" ||
    style.family === "techno" ||
    style.family === "trance" ||
    style.family === "disco"
  ) {
    state.stepsPerChord = 16;
    state.lengthBeats = 4;
    state.rhythm = "straight";
  } else if (style.family === "jazz" || style.family === "funk" || style.family === "boomBap") {
    state.stepsPerChord = 16;
    state.lengthBeats = 4;
    state.rhythm = style.family === "funk" ? "shuffle" : "swing";
    state.includeSevenths = true;
  } else {
    state.stepsPerChord = 8;
    state.lengthBeats = 4;
  }
  // Suggest mode from genre bias when switching styles (keep user root).
  if (state.mode === "random") {
    const bias = minorBias(genre);
    if (bias >= 0.55) state.scale = genre === "metal" || genre === "nuMetal" || genre === "djent" || genre === "percMetal" || genre === "modalMetal" || genre === "world" ? "phrygian" : "naturalMinor";
    else if (bias <= 0.2) state.scale = "major";
    else if (genre === "jazz" || genre === "funk" || genre === "rnb") state.scale = "dorian";
    else if (genre === "blues") state.scale = "mixolydian";
    else state.scale = bias > 0.4 ? "naturalMinor" : "major";
  }
}

type Chord = { name: string; notes: number[]; root: number };

function rng(seed: number): () => number {
  let s = seed >>> 0 || 1;
  return () => {
    s = (Math.imul(s, 1664525) + 1013904223) >>> 0;
    return s / 0x100000000;
  };
}

function pick<T>(rand: () => number, arr: T[]): T {
  return arr[Math.floor(rand() * arr.length) % arr.length]!;
}

function isMinorScale(scale: ScaleKind): boolean {
  return (
    scale === "naturalMinor" ||
    scale === "dorian" ||
    scale === "phrygian" ||
    scale === "harmonicMinor" ||
    scale === "melodicMinor" ||
    scale === "locrian" ||
    scale === "phrygianDominant" ||
    scale === "blues" ||
    scale === "minorPentatonic"
  );
}

function chordIntervals(maj: boolean, seventh: boolean, dim = false): number[] {
  if (dim) return seventh ? [0, 3, 6, 9] : [0, 3, 6];
  if (maj) return seventh ? [0, 4, 7, 11] : [0, 4, 7];
  return seventh ? [0, 3, 7, 10] : [0, 3, 7];
}

function degreeRoot(keyRootPc: number, scale: ScaleKind, degree: number, octaveMidi: number): number {
  const iv = SCALE_INTERVALS[scale];
  return octaveMidi + keyRootPc + (iv[degree % iv.length] ?? 0);
}

function chordNameSimple(rootMidi: number, maj: boolean, seventh: boolean): string {
  const pc = NOTE_NAMES[rootMidi % 12]!;
  return `${pc}${maj ? "" : "m"}${seventh ? (maj ? "maj7" : "7") : ""}`;
}

function theoryToChord(keyPc: number, chord: TheoryChord, octaveBase: number): Chord {
  const notes = chordNotesMidi(keyPc, chord, octaveBase);
  const root = notes[0] ?? octaveBase + keyPc;
  return { name: theoryChordName(keyPc, chord), notes, root };
}

export function buildProgression(state: GenerateState): Chord[] {
  const octaveBase = 12 * state.octave;
  const rand = rng(state.seed);
  const style = styleById(state.styleId);
  const genre = styleGenre(style);

  if (state.mode === "preset") {
    const preset = GENERATE_PRESETS.find((p) => p.id === state.preset) ?? GENERATE_PRESETS[0]!;
    if (preset.absRoots) {
      return preset.absRoots.map((r) => {
        const useMin =
          preset.id === "amfcg"
            ? r === 45
            : preset.id === "dmbffc"
              ? r === 41
              : preset.id === "emcgd"
                ? r === 40
                : preset.id === "neon"
                  ? r === 41
                  : false;
        const notes = chordIntervals(!useMin, false).map((i) => r + i);
        return { name: chordNameSimple(r, !useMin, false), notes, root: r };
      });
    }
    return (preset.degrees ?? []).map((d) => {
      const root = degreeRoot(state.root, state.scale, d.deg, octaveBase);
      const seventh = !!d.seventh || state.includeSevenths;
      const notes = chordIntervals(d.maj, seventh).map((i) => root + i);
      return { name: chordNameSimple(root, d.maj, seventh), notes, root };
    });
  }

  // Desktop parity: Roman-numeral genre banks
  const theoryRng = new Rng(state.seed ^ 0xc0ffee);
  const minor = isMinorScale(state.scale);
  let theory = pickProgression(genre, minor, theoryRng, state.chordCount);
  if (theory.length < state.chordCount) {
    while (theory.length < state.chordCount) {
      theory = theory.concat(pickProgression(genre, minor, theoryRng));
    }
    theory = theory.slice(0, state.chordCount);
  } else if (theory.length > state.chordCount) {
    theory = theory.slice(0, state.chordCount);
  }

  return theory.map((c) => {
    let chord = theoryToChord(state.root, c, octaveBase);
    if (state.borrowChords && rand() < 0.18 + state.wildness * 0.35) {
      const root = Math.max(24, Math.min(84, chord.root + pick(rand, [-1, 1, -2, 3])));
      const maj = rand() > 0.5;
      const seventh = state.includeSevenths || rand() > 0.55;
      const notes = chordIntervals(maj, seventh).map((n) => root + n);
      chord = { name: chordNameSimple(root, maj, seventh), notes, root };
    }
    if (rand() < state.wildness * 0.25) {
      const shift = pick(rand, [-12, 12]);
      chord = {
        ...chord,
        root: Math.max(24, Math.min(84, chord.root + shift)),
        notes: chord.notes.map((n) => n + shift),
      };
    }
    return chord;
  });
}

function rhythmMask(feel: RhythmFeel, steps: number, rand: () => number): boolean[] {
  return Array.from({ length: steps }, (_, i) => {
    let gate = true;
    if (feel === "straight") gate = true;
    else if (feel === "dense" || feel === "doubleTime") gate = rand() > 0.12;
    else if (feel === "sparse") gate = i % 2 === 0 && rand() > 0.25;
    else if (feel === "syncopated") gate = i % 2 === 1 || i % 4 === 0;
    else if (feel === "swing") gate = i % 4 === 0 || i % 4 === 3;
    else if (feel === "shuffle") gate = i % 4 === 0 || i % 4 === 3 || i % 8 === 6;
    else if (feel === "gallop") gate = i % 4 === 0 || i % 4 === 2 || i % 4 === 3;
    else if (feel === "offbeat") gate = i % 4 === 2;
    else if (feel === "halfTime") gate = i % 8 === 0 || i % 8 === 4;
    else if (feel === "pulse") gate = i % 4 === 0;
    else if (feel === "clave") gate = [0, 3, 6, 8, 10].includes(i % 16);
    else if (feel === "march") gate = i % 4 === 0 || i % 8 === 4;
    else if (feel === "triplet") gate = i % 3 !== 2;
    else gate = i % 2 === 1 || i % 4 === 0;
    return gate;
  });
}

const MIX_PATTERNS: ArpPattern[] = [
  "up",
  "down",
  "upDown",
  "downUp",
  "alberti",
  "broken",
  "asPlayed",
  "converge",
  "diverge",
  "octaveLeap",
  "randomWalk",
  "pendulum",
  "skip",
  "thumb",
  "cascade",
  "tremolo",
  "powerFifth",
  "bounce",
  "insideOut",
];

function arpNotes(chord: number[], pattern: ArpPattern, steps: number, rand: () => number, wildness: number): number[] {
  const tones = [...chord];
  if (!tones.length) return Array(steps).fill(0);
  const n = tones.length;
  const mid = Math.floor(n / 2);
  const up = [...tones];
  const down = [...tones].reverse();
  const alberti = [tones[0]!, tones[2] ?? tones[0]!, tones[1] ?? tones[0]!, tones[2] ?? tones[0]!];
  const broken = [tones[0]!, tones[1] ?? tones[0]!, tones[2] ?? tones[0]!, tones[1] ?? tones[0]!];
  const fifthIdx =
    tones.findIndex((t) => (t - tones[0]!) % 12 === 7) >= 0
      ? tones.findIndex((t) => (t - tones[0]!) % 12 === 7)
      : Math.min(n - 1, 2);

  let seq: number[] = up;
  const pat = pattern === "mix" ? pick(rand, MIX_PATTERNS) : pattern;
  if (pat === "down") seq = down;
  else if (pat === "upDown") seq = [...up, ...down.slice(1, -1)];
  else if (pat === "downUp") seq = [...down, ...up.slice(1, -1)];
  else if (pat === "alberti") seq = alberti;
  else if (pat === "broken") seq = broken;
  else if (pat === "asPlayed") seq = up;
  else if (pat === "converge") {
    const out: number[] = [];
    let lo = 0;
    let hi = n - 1;
    let toggle = false;
    for (let i = 0; i < steps; i++) {
      const idx = toggle ? hi : lo;
      out.push(tones[idx]!);
      if (toggle) {
        if (hi > lo) hi -= 1;
      } else if (lo < hi) lo += 1;
      if (lo >= hi) {
        lo = 0;
        hi = n - 1;
      }
      toggle = !toggle;
    }
    return out.map((note) => (rand() < wildness * 0.2 ? note + 12 : note));
  } else if (pat === "diverge") {
    return Array.from({ length: steps }, (_, i) => {
      const span = Math.floor(i / 2) % (Math.max(n - mid, 1) + 1);
      const idx = i % 2 === 0 ? Math.max(0, mid - span) : Math.min(n - 1, mid + span);
      let note = tones[idx]!;
      if (rand() < wildness * 0.2) note += 12;
      return note;
    });
  } else if (pat === "octaveLeap") {
    return Array.from({ length: steps }, (_, i) => {
      let note = tones[i % n]!;
      if (i % 2 === 1) note += 12;
      return note;
    });
  } else if (pat === "randomWalk" || pat === "chaos") {
    return Array.from({ length: steps }, () => {
      let note = pick(rand, tones);
      if (pat === "chaos" || rand() < wildness) note += pick(rand, [0, 0, 12, -12]);
      return note;
    });
  } else if (pat === "pendulum") {
    const cycle = [...Array.from({ length: n }, (_, i) => i)];
    if (n > 1) for (let i = n - 2; i >= 1; i--) cycle.push(i);
    seq = cycle.map((i) => tones[i]!);
  } else if (pat === "skip") {
    const cycle = [
      ...Array.from({ length: n }, (_, i) => i).filter((i) => i % 2 === 0),
      ...Array.from({ length: n }, (_, i) => i).filter((i) => i % 2 === 1),
    ];
    seq = cycle.map((i) => tones[i]!);
  } else if (pat === "thumb") {
    return Array.from({ length: steps }, (_, i) =>
      i % 4 === 0 ? tones[0]! : tones[1 + (Math.floor(i / 2) % Math.max(n - 1, 1))]!,
    );
  } else if (pat === "cascade") {
    let hold = 0;
    let idx = n - 1;
    return Array.from({ length: steps }, () => {
      const note = tones[idx]!;
      if (hold === 0) {
        idx = Math.max(0, idx - 1);
        if (idx === 0 && n > 1) idx = n - 1;
        hold = rand() < 0.35 ? 1 : 0;
      } else {
        hold -= 1;
      }
      return note;
    });
  } else if (pat === "tremolo") {
    return Array.from({ length: steps }, (_, i) => (i % 2 === 0 ? tones[0]! : tones[n - 1]!));
  } else if (pat === "powerFifth") {
    const root = tones[0]!;
    const fifth = tones[fifthIdx]!;
    return Array.from({ length: steps }, (_, i) => (i % 2 === 0 ? root : fifth));
  } else if (pat === "bounce") {
    seq = [tones[0]!, tones[n - 1]!, tones[0]!, tones[mid]!];
  } else if (pat === "insideOut") {
    let lo = mid;
    let hi = mid;
    let toggle = false;
    return Array.from({ length: steps }, () => {
      const idx = toggle ? hi : lo;
      if (toggle) hi = Math.min(n - 1, hi + 1);
      else lo = Math.max(0, lo - 1);
      if (lo === 0 && hi === n - 1) {
        lo = mid;
        hi = mid;
      }
      toggle = !toggle;
      return tones[idx]!;
    });
  }

  return Array.from({ length: steps }, (_, i) => {
    let note = seq[i % seq.length]!;
    if (rand() < wildness * 0.2) note += 12;
    return note;
  });
}

function ensureScenes(project: Project, count: number, names: string[]) {
  while (project.scenes.length < count) {
    const i = project.scenes.length;
    project.scenes.push({
      id: `scene-gen-${i}-${Date.now()}`,
      name: names[i] ?? `Scene ${i + 1}`,
      color: COLORS[i % COLORS.length]!,
    });
    for (const track of project.tracks) {
      track.clips.push(midiClip("Empty", track.instrument, [], "#444466", 8));
    }
  }
  for (let i = 0; i < count; i++) {
    const scene = project.scenes[i];
    if (scene && names[i]) scene.name = names[i]!;
  }
}

function pickInst(pool: InstrumentKind[], dup: number, seed = 0): InstrumentKind {
  if (pool.length === 0) return "piano";
  // Mix style seed + role duplicate so regenerates switch instruments.
  const idx = (seed + dup * 17) % pool.length;
  return pool[idx < 0 ? idx + pool.length : idx]!;
}

function hasStyle(label: string, ...parts: string[]) {
  return parts.some((p) => label.includes(p));
}

/** Style-first palette (prepended), then genre fallback — mirrors desktop. */
function styleRolePool(role: TrackRole, styleLabel: string): InstrumentKind[] {
  const l = styleLabel;
  if (role === "bass") {
    if (hasStyle(l, "Future Bass", "Bass House", "UK Garage", "Dubstep", "Techno", "House", "Trance", "Synthwave")) {
      return ["gm-038-synth-bass-1", "gm-039-synth-bass-2", "bass"];
    }
    if (hasStyle(l, "Boom-Bap", "Lo-Fi", "Neo-Soul", "Jazz")) {
      return ["gm-032-acoustic-bass", "bass", "gm-035-fretless-bass"];
    }
    if (hasStyle(l, "G-Funk", "Funk", "Phonk")) {
      return ["gm-036-slap-bass-1", "gm-037-slap-bass-2", "gm-038-synth-bass-1", "bass"];
    }
    if (hasStyle(l, "Metal", "Djent", "Punk", "Rock")) return ["gm-034-pick-bass", "bass", "gm-036-slap-bass-1"];
    if (hasStyle(l, "Country", "Folk")) return ["gm-032-acoustic-bass", "bass", "gm-033-finger-bass"];
    if (hasStyle(l, "Drum & Bass", "Jungle", "Neurofunk")) {
      return ["gm-039-synth-bass-2", "gm-038-synth-bass-1", "bass"];
    }
  }
  if (role === "harmony") {
    if (hasStyle(l, "Future Bass", "Trance", "Progressive", "Techno")) {
      return ["pad", "gm-090-poly-pad", "gm-095-sweep-pad", "gm-088-new-age-pad"];
    }
    if (hasStyle(l, "Lo-Fi", "Chill", "Downtempo", "Vaporwave", "Boom-Bap", "Neo-Soul", "Quiet Storm")) {
      return ["epiano", "gm-005-ep-2", "pad", "gm-011-vibraphone"];
    }
    if (hasStyle(l, "G-Funk", "Funk")) return ["gm-007-clavinet", "epiano", "organ"];
    if (hasStyle(l, "Shoegaze", "Dream Pop", "Post-Rock")) {
      return ["pad", "gm-027-clean-electric", "strings", "gm-088-new-age-pad"];
    }
    if (hasStyle(l, "Reggae", "Ska", "Dancehall")) return ["organ", "gm-027-clean-electric", "epiano"];
    if (hasStyle(l, "Salsa", "Latin", "Samba", "Bossa")) {
      return ["piano", "gm-024-nylon-guitar", "gm-012-marimba"];
    }
    if (hasStyle(l, "Country", "Folk")) return ["gm-025-steel-guitar", "guitar", "piano"];
    if (hasStyle(l, "Metal", "Djent")) return ["guitar", "gm-030-distortion-guitar", "gm-029-overdrive-guitar"];
    if (hasStyle(l, "Indie", "Punk", "Rock")) {
      return ["gm-027-clean-electric", "gm-029-overdrive-guitar", "organ", "epiano"];
    }
    if (hasStyle(l, "Nocturne", "Piano", "Ballad", "Singer-Songwriter")) return ["piano", "pad", "epiano"];
    if (hasStyle(l, "Afro")) return ["gm-012-marimba", "gm-108-kalimba", "gm-114-steel-drums", "epiano"];
  }
  if (role === "melody") {
    if (hasStyle(l, "Future Bass", "Trance", "Synthwave", "House")) {
      return ["gm-081-saw-lead", "lead", "gm-080-square-lead", "gm-084-charang"];
    }
    if (hasStyle(l, "Trap", "Drill", "Phonk")) {
      return ["gm-010-music-box", "gm-009-glockenspiel", "gm-011-vibraphone", "gm-081-saw-lead"];
    }
    if (hasStyle(l, "Boom-Bap", "Lo-Fi", "Hip-Hop")) {
      return ["gm-011-vibraphone", "epiano", "gm-059-muted-trumpet", "flute"];
    }
    if (hasStyle(l, "G-Funk", "Funk")) return ["gm-081-saw-lead", "gm-007-clavinet", "gm-065-alto-sax"];
    if (hasStyle(l, "Neo-Soul", "Quiet Storm", "R&B", "RnB")) {
      return ["epiano", "gm-005-ep-2", "gm-065-alto-sax", "flute"];
    }
    if (hasStyle(l, "Jazz", "Bebop", "Swing")) {
      return ["gm-066-tenor-sax", "reed", "gm-065-alto-sax", "gm-056-trumpet"];
    }
    if (hasStyle(l, "Metal", "Djent", "Punk")) {
      return ["gm-030-distortion-guitar", "gm-029-overdrive-guitar", "guitar"];
    }
    if (hasStyle(l, "Rock", "Indie")) {
      return ["gm-029-overdrive-guitar", "gm-027-clean-electric", "guitar", "gm-084-charang"];
    }
    if (hasStyle(l, "Salsa", "Mambo", "Latin")) return ["gm-056-trumpet", "brass", "gm-057-trombone", "flute"];
    if (hasStyle(l, "Bossa", "Samba")) return ["flute", "gm-024-nylon-guitar", "gm-066-tenor-sax"];
    if (hasStyle(l, "Country", "Folk", "Bluegrass")) {
      return ["gm-025-steel-guitar", "gm-022-harmonica", "gm-110-fiddle", "gm-105-banjo"];
    }
    if (hasStyle(l, "Ambient", "Shoegaze", "Dream", "Chill")) {
      return ["gm-008-celesta", "bell", "pad", "gm-075-pan-flute", "gm-046-harp"];
    }
    if (hasStyle(l, "K-Pop", "Pop", "City Pop")) {
      return ["epiano", "gm-080-square-lead", "gm-027-clean-electric", "flute", "gm-081-saw-lead"];
    }
    if (hasStyle(l, "Nocturne", "Piano")) return ["piano"];
  }
  return [];
}

/** Map desktop StyleInfo.kit names → mobile kit ids (GM drum programs). */
function kitIdForStyle(styleLabel: string, kitName?: string): InstrumentKind {
  const n = (kitName ?? "").toLowerCase();
  if (n.includes("808") || n.includes("trap") || n.includes("phonk") || n.includes("drill")) {
    return "kit-808";
  }
  if (n.includes("electronic") || n.includes("house") || n.includes("techno") || n.includes("dnb")) {
    return "kit-house";
  }
  if (n.includes("metal")) return "kit-metal";
  if (n.includes("power") || n.includes("rock")) return "kit-rock";
  if (n.includes("jazz") || n.includes("brush")) return "kit-jazz";
  if (n.includes("latin") || n.includes("reggae")) return "kit-latin";
  if (n.includes("orch") || n.includes("concert") || n.includes("cinema")) return "kit-orch";
  if (n.includes("lo-fi") || n.includes("lofi") || n.includes("room")) return "kit-lofi";
  // Fall back from style label when kit name missing.
  const l = styleLabel.toLowerCase();
  if (l.includes("trap") || l.includes("drill") || l.includes("phonk") || l.includes("boom-bap") || l.includes("808")) {
    return "kit-808";
  }
  if (l.includes("house") || l.includes("techno") || l.includes("trance") || l.includes("disco") || l.includes("synthwave")) {
    return "kit-house";
  }
  if (l.includes("jazz") || l.includes("blues") || l.includes("swing") || l.includes("bebop")) return "kit-jazz";
  if (
    l.includes("djent") ||
    l.includes("nu metal") ||
    l.includes("alt metal") ||
    l.includes("rap metal") ||
    l.includes("modern metal") ||
    l.includes("percussive metal")
  )
    return "kit-metal";
  if (l.includes("metal") || l.includes("punk") || l.includes("rock")) return "kit-rock";
  if (l.includes("reggae") || l.includes("dancehall") || l.includes("latin") || l.includes("salsa")) {
    return "kit-latin";
  }
  return "kit";
}

/** Desktop instrument_for → mobile InstrumentKind (rich GM presets). */
export function roleInstrument(
  role: TrackRole,
  genre: Genre,
  styleLabel = "",
  dup = 0,
  seed = 0,
  kitName = "",
): InstrumentKind {
  const stylePool = styleRolePool(role, styleLabel);
  const pick = (pool: InstrumentKind[]) =>
    pickInst([...stylePool, ...pool.filter((p) => !stylePool.includes(p))], dup, seed);

  if (isOrchestral(genre)) {
    if (role === "drums") return "gm-047-timpani";
    if (role === "bass") return pick(["gm-043-contrabass", "gm-042-cello", "strings"]);
    if (role === "harmony") {
      if (styleLabel.includes("Pizzicato")) return pick(["gm-045-pizzicato", "gm-046-harp"]);
      return pick(["strings", "gm-048-string-ensemble-1", "gm-049-string-ensemble-2", "pad", "piano"]);
    }
    if (styleLabel.includes("Nocturne")) return "piano";
    return pick(["flute", "gm-040-violin", "gm-068-oboe", "gm-071-clarinet", "gm-060-french-horn"]);
  }
  switch (role) {
    case "drums":
      return dup > 0
        ? pick(["perc", "gm-114-steel-drums", "gm-012-marimba"])
        : kitIdForStyle(styleLabel, kitName);
    case "bass":
      if (genre === "edm" || genre === "synthwave" || genre === "trap") {
        return pick(["gm-038-synth-bass-1", "gm-039-synth-bass-2", "bass"]);
      }
      if (genre === "jazz" || genre === "blues" || genre === "bossa") {
        return pick(["gm-032-acoustic-bass", "bass", "gm-035-fretless-bass"]);
      }
      if (genre === "funk") return pick(["gm-036-slap-bass-1", "gm-037-slap-bass-2", "bass"]);
      return pick(["bass", "gm-033-finger-bass", "gm-034-pick-bass"]);
    case "harmony":
      switch (genre) {
        case "jazz":
        case "rnb":
        case "hiphop":
        case "funk":
          return pick(["epiano", "gm-005-ep-2", "gm-007-clavinet", "gm-011-vibraphone"]);
        case "ambient":
        case "edm":
        case "synthwave":
        case "trap":
          return pick(["pad", "gm-088-new-age-pad", "gm-090-poly-pad", "gm-095-sweep-pad"]);
        case "rock":
          return pick(["organ", "gm-029-overdrive-guitar", "gm-027-clean-electric", "epiano"]);
        case "metal":
        case "nuMetal":
        case "djent":
        case "percMetal":
        case "modalMetal":
          return pick(["guitar", "gm-030-distortion-guitar", "gm-029-overdrive-guitar"]);
        case "reggae":
          return pick(["organ", "gm-027-clean-electric", "gm-024-nylon-guitar"]);
        case "latin":
        case "bossa":
          return pick(["gm-024-nylon-guitar", "clav", "gm-012-marimba", "piano"]);
        case "country":
          return pick(["gm-025-steel-guitar", "guitar", "piano", "gm-022-harmonica"]);
        case "world":
          return pick(["strings", "gm-104-sitar", "gm-108-kalimba", "gm-107-koto"]);
        case "blues":
          return pick(["organ", "epiano", "gm-022-harmonica"]);
        case "afro":
          return pick(["gm-012-marimba", "gm-114-steel-drums", "gm-108-kalimba", "epiano"]);
        default:
          return pick(["piano", "epiano", "pad", "strings", "gm-048-string-ensemble-1"]);
      }
    case "melody":
    default:
      switch (genre) {
        case "edm":
          return pick(["gm-081-saw-lead", "lead", "gm-080-square-lead", "gm-084-charang"]);
        case "synthwave":
          return pick(["pad", "gm-081-saw-lead", "gm-089-warm-pad-gm"]);
        case "trap":
        case "hiphop":
          return pick(["gm-011-vibraphone", "epiano", "gm-010-music-box", "gm-009-glockenspiel"]);
        case "jazz":
          return pick(["gm-066-tenor-sax", "reed", "gm-065-alto-sax", "gm-056-trumpet", "gm-011-vibraphone"]);
        case "blues":
          return pick(["gm-022-harmonica", "reed", "gm-059-muted-trumpet", "guitar"]);
        case "rnb":
          return pick(["epiano", "gm-005-ep-2", "flute", "gm-065-alto-sax"]);
        case "rock":
        case "metal":
        case "nuMetal":
        case "djent":
        case "percMetal":
        case "modalMetal":
          return pick(["guitar", "gm-029-overdrive-guitar", "gm-030-distortion-guitar", "gm-084-charang"]);
        case "reggae":
          return pick(["gm-022-harmonica", "gm-059-muted-trumpet", "brass", "gm-025-steel-guitar"]);
        case "latin":
          return pick(["gm-056-trumpet", "brass", "gm-057-trombone", "flute"]);
        case "bossa":
          return pick(["flute", "gm-024-nylon-guitar", "gm-066-tenor-sax"]);
        case "afro":
          return pick(["gm-012-marimba", "gm-108-kalimba", "gm-114-steel-drums", "gm-075-pan-flute"]);
        case "ambient":
          return pick(["gm-008-celesta", "bell", "pad", "gm-075-pan-flute", "gm-046-harp"]);
        case "country":
          return pick(["gm-025-steel-guitar", "gm-022-harmonica", "gm-110-fiddle", "gm-105-banjo"]);
        case "world":
          return pick(["gm-068-oboe", "gm-075-pan-flute", "gm-104-sitar", "gm-077-shakuhachi", "reed"]);
        case "funk":
          return pick(["clav", "gm-007-clavinet", "gm-065-alto-sax", "epiano"]);
        case "pop":
          return pick(["piano", "epiano", "gm-027-clean-electric", "flute"]);
        default:
          return pick(["piano", "flute", "reed", "gm-040-violin", "brass"]);
      }
  }
}

function autoRole(track: Track, index: number): TrackRole {
  const n = track.name.toLowerCase();
  const inst = track.instrument;
  if (n.includes("drum") || n.includes("kit") || n.includes("timp") || inst === "kit" || inst === "hit" || inst === "perc")
    return "drums";
  if (n.includes("bass") || inst === "bass") return "bass";
  if (
    n.includes("pad") ||
    n.includes("string") ||
    n.includes("chord") ||
    inst === "strings" ||
    inst === "pad" ||
    inst === "brass"
  )
    return "harmony";
  if (index === 1) return "harmony";
  if (index === 3) return "bass";
  if (index >= 4) return "drums";
  return "melody";
}

type FilledClip = {
  name: string;
  notes: number[];
  poly: number[][];
  velocities: number[];
  holds: number[];
  lengthBeats: number;
  instrument: InstrumentKind;
  swing: number;
  swingUnit: number;
};

/** Desktop-quality part for one or more theory chords (1 bar each). */
function fillRoleFromTheory(
  state: GenerateState,
  role: TrackRole,
  prog: TheoryChord[],
  label: string,
  sceneIdx: number,
  shape: MelodyShape,
  energy: number,
  seed: number,
): FilledClip {
  const style = styleById(state.styleId);
  const genre = styleGenre(style);
  const instrument = roleInstrument(role, genre, style.label, 0, seed, "");
  const [swing, swingUnit] = swingFor(style.label, style.family);
  const theoryRng = new Rng(seed);
  const minor = isMinorScale(state.scale);
  const bars = Math.max(1, prog.length);
  const lengthBeats = bars * 4;

  if (role === "drums") {
    const level = drumLevelForEnergy(energy, genre);
    const part = renderDrums(
      style.family,
      bars,
      level,
      energy >= 3 && sceneIdx === 0,
      energy >= 3,
      state.wildness,
      theoryRng,
      style.label,
    );
    // Kits stay nearer to straight — heavy swing on 16th hats reads “off-beat / video game”.
    // Blues/jazz/boom-bap still get pocket swing; four-on-floor stays almost straight.
    const kitSwing =
      style.family === "jazz" || style.family === "blues" || style.family === "boomBap"
        ? swing
        : style.family === "funk" || style.family === "oneDrop"
          ? Math.min(swing, 56)
          : Math.min(swing, 52);
    return {
      name: `${label} Kit`,
      notes: [36],
      poly: part.steps,
      velocities: part.vels,
      holds: part.holds,
      lengthBeats,
      instrument: isOrchestral(genre) ? "perc" : kitIdForStyle(style.label),
      swing: kitSwing,
      swingUnit,
    };
  }

  if (role === "harmony") {
    const part = renderHarmony(prog, state.root, genre, energy, theoryRng);
    return {
      name: `${label} Harm`,
      notes: [0],
      poly: part.steps,
      velocities: part.vels,
      holds: part.holds,
      lengthBeats,
      instrument,
      swing,
      swingUnit,
    };
  }

  if (role === "bass") {
    const part = renderBass(prog, state.root, genre, energy, theoryRng);
    return {
      name: `${label} Bass`,
      notes: part.notes,
      poly: [],
      velocities: part.vels,
      holds: part.holds,
      lengthBeats,
      instrument,
      swing,
      swingUnit,
    };
  }

  const chosenScale =
    state.scale === "major" || state.scale === "naturalMinor" ? undefined : SCALE_INTERVALS[state.scale];
  const part = renderMelody(prog, state.root, genre, minor, shape, theoryRng, chosenScale);
  return {
    name: `${label} Mel`,
    notes: part.notes,
    poly: [],
    velocities: part.vels,
    holds: part.holds,
    lengthBeats,
    instrument,
    swing,
    swingUnit,
  };
}

function writeTrackScenes(track: Track, scenes: FilledClip[]) {
  scenes.forEach((s, i) => {
    const color = COLORS[i % COLORS.length]!;
    if (!track.clips[i]) {
      track.clips[i] = midiClip(
        s.name,
        s.instrument,
        s.notes,
        color,
        s.lengthBeats,
        s.poly,
        s.velocities,
        s.holds,
        s.swing,
        s.swingUnit,
      );
    } else {
      const c = track.clips[i]!;
      c.name = s.name;
      c.notes = s.notes;
      c.poly = s.poly;
      c.velocities = s.velocities;
      c.holds = s.holds;
      c.instrument = s.instrument;
      c.lengthBeats = s.lengthBeats;
      c.kind = s.notes.some((n) => n > 0) || s.poly.some((p) => p.length) ? "midi" : "empty";
      c.color = color;
      c.playing = false;
      c.swing = s.swing;
      c.swingUnit = s.swingUnit;
    }
  });
  track.instrument = scenes[0]?.instrument ?? track.instrument;
}

/** Theory chords for the current Generate state (random banks / presets). */
export function buildTheoryProgression(state: GenerateState): TheoryChord[] {
  const style = styleById(state.styleId);
  const genre = styleGenre(style);
  const theoryRng = new Rng(state.seed ^ 0xc0ffee);
  const minor = isMinorScale(state.scale);

  if (state.mode === "preset") {
    const preset = GENERATE_PRESETS.find((p) => p.id === state.preset) ?? GENERATE_PRESETS[0]!;
    if (preset.degrees) {
      return preset.degrees.map((d) => ({
        offset: [0, 2, 4, 5, 7, 9, 11][d.deg % 7] ?? 0,
        q: d.seventh ? (d.maj ? "maj7" : "min7") : d.maj ? "maj" : "min",
      }));
    }
    // Absolute presets: approximate relative to selected root
    return (preset.absRoots ?? []).map((r) => {
      const useMin =
        preset.id === "amfcg"
          ? r === 45
          : preset.id === "dmbffc"
            ? r === 41
            : preset.id === "emcgd"
              ? r === 40
              : preset.id === "neon"
                ? r === 41
                : false;
      return { offset: ((r % 12) - state.root + 12) % 12, q: (useMin ? "min" : "maj") as TheoryChord["q"] };
    });
  }

  let theory = pickProgression(genre, minor, theoryRng, state.chordCount);
  while (theory.length < state.chordCount) theory = theory.concat(pickProgression(genre, minor, theoryRng));
  return theory.slice(0, state.chordCount);
}

function syncArrangement(project: Project, sceneCount: number, barsPer = 2) {
  project.arrangement = Array.from({ length: sceneCount }, (_, i) => ({
    id: `arr-${i}-${Date.now()}`,
    sceneIndex: i,
    startBar: i * barsPer,
    lengthBars: barsPer,
  }));
}

function pickStyleAcrossRegions(seed: number): string {
  const rand = rng(seed);
  const regions = [...new Set(STYLES.map((s) => s.region))];
  const region = pick(rand, regions);
  const pool = STYLES.filter((s) => s.region === region);
  return pick(rand, pool).id;
}

/** Slice a multi-bar voicing into one Session scene per chord (optionally multi-bar holds). */
function sliceFilledByBar(
  full: FilledClip,
  chordCount: number,
  names: string[],
  barsPerChord = 1,
): FilledClip[] {
  const chords = Math.max(1, chordCount);
  const barsPer = Math.max(1, barsPerChord);
  const stepsPer = STEPS_PER_BAR * barsPer;
  const lengthBeats = 4 * barsPer;
  const out: FilledClip[] = [];
  for (let i = 0; i < chords; i++) {
    const a = i * stepsPer;
    const b = a + stepsPer;
    out.push({
      name: names[i] ?? `${full.name} ${i + 1}`,
      notes: full.notes.length ? full.notes.slice(a, b) : [0],
      poly: full.poly.length ? full.poly.slice(a, b) : [],
      velocities: full.velocities.slice(a, b),
      holds: full.holds.slice(a, b),
      lengthBeats,
      instrument: full.instrument,
      swing: full.swing,
      swingUnit: full.swingUnit,
    });
  }
  return out;
}

/** Hold each chord for `barsPer` bars so clip lengths aren't stuck at 4 beats. */
function expandTheoryBars(theory: TheoryChord[], barsPer: number): TheoryChord[] {
  const n = Math.max(1, barsPer);
  return theory.flatMap((c) => Array.from({ length: n }, () => c));
}

const CHORD_SUFFIX: Record<string, TheoryChord["q"]> = {
  "": "maj",
  m: "min",
  dim: "dim",
  aug: "aug",
  sus2: "sus2",
  sus4: "sus4",
  maj7: "maj7",
  m7: "min7",
  "7": "dom7",
  m7b5: "halfDim",
  dim7: "dim7",
  "6": "maj6",
  m6: "min6",
  add9: "add9",
  maj9: "maj9",
  m9: "min9",
  "9": "dom9",
  "13": "dom13",
  "7sus4": "dom7sus4",
  "7b9": "dom7b9",
};

function parseChordToken(token: string, key: number): TheoryChord | null {
  const letter = token[0]?.toUpperCase();
  const base: Record<string, number> = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 };
  if (!letter || base[letter] == null) return null;
  let pc = base[letter]!;
  let i = 1;
  if (token[1] === "#") {
    pc = (pc + 1) % 12;
    i = 2;
  } else if (token[1] === "b") {
    pc = (pc + 11) % 12;
    i = 2;
  }
  const q = CHORD_SUFFIX[token.slice(i)];
  if (!q) return null;
  return { offset: (pc + 12 - (key % 12)) % 12, q };
}

function chordsFromSceneName(name: string, key: number): TheoryChord[] | null {
  const tail = (name.split(" · ").pop() ?? name).split(" — ")[0] ?? name;
  const chords = tail
    .trim()
    .split(/\s+/)
    .map((token) => parseChordToken(token, key))
    .filter((chord): chord is TheoryChord => chord != null);
  return chords.length ? chords : null;
}

function sceneEnergy(name: string): number {
  const n = name.toLowerCase();
  if (n.includes("chorus") || n.includes("drop") || n.includes("hook") || n.includes("solo")) return 3;
  if (n.includes("intro") || n.includes("outro") || n.includes("break")) return 1;
  return 2;
}

function sceneShape(name: string): MelodyShape {
  const n = name.toLowerCase();
  if (n.includes("chorus") || n.includes("hook") || n.includes("drop")) return "chorus";
  if (n.includes("bridge") || n.includes("break")) return "bridge";
  if (n.includes("solo")) return "solo";
  return "verse";
}

export function applyGenerateTrack(project: Project, state: GenerateState) {
  const track = project.tracks[state.targetTrack];
  if (!track) return;
  const matched = project.scenes.map((scene) => chordsFromSceneName(scene.name, state.root));
  if (matched.some((chords) => chords && chords.length)) {
    const kept = track.instrument;
    const filled = project.scenes.map((scene, i) => {
      const chords = matched[i];
      if (!chords) {
        return {
          name: scene.name,
          notes: [],
          poly: [],
          velocities: [],
          holds: [],
          lengthBeats: 4,
          instrument: kept,
          swing: 50,
          swingUnit: 1,
        };
      }
      const bars = Math.max(1, chords.length);
      const part = fillRoleFromTheory(
        state,
        state.role,
        chords,
        scene.name.split(" · ")[0] ?? scene.name,
        i,
        sceneShape(scene.name),
        sceneEnergy(scene.name),
        (state.seed ^ (i * 0x9e3779b9) ^ state.targetTrack) >>> 0,
      );
      part.instrument = kept;
      part.lengthBeats = bars * 4;
      return part;
    });
    writeTrackScenes(track, filled);
    track.instrument = kept;
    for (const clip of track.clips) clip.instrument = kept;
    return;
  }

  const timed: GenerateState = { ...state };
  const style = styleById(timed.styleId);
  const genre = styleGenre(style);
  randomizePhraseTiming(timed, timed.seed, genre);
  const kept = track.instrument;
  const songStarted = project.tracks.some((t) => t.clips.some((c) => c.notes.some((n) => n > 0) || c.poly.some((p) => p.length)));
  if (!songStarted) project.tempoBpm = Math.round(style.bpm);
  const theory = buildTheoryProgression(timed);
  const octaveBase = 12 * timed.octave;
  const names = theory.map((c) => theoryToChord(timed.root, c, octaveBase).name);
  if (!songStarted) ensureScenes(project, theory.length, names);
  const barsPer = Math.max(1, Math.round(timed.lengthBeats / 4));
  const expanded = expandTheoryBars(theory, barsPer);
  // Render full progression once so motifs / voice-lead / bass approaches span chords,
  // then slice into Session scenes (multi-bar holds when phrase timing says so).
  const full = fillRoleFromTheory(
    timed,
    timed.role,
    expanded,
    names[0] ?? "Phrase",
    0,
    "verse",
    2,
    (timed.seed ^ 0x51) >>> 0,
  );
  writeTrackScenes(track, sliceFilledByBar(full, theory.length, names, barsPer));
  track.instrument = kept;
  for (const clip of track.clips) clip.instrument = kept;
  if (!songStarted) {
    syncArrangement(project, theory.length, barsPer);
    project.name = `${NOTE_NAMES[timed.root]} ${SCALES.find((s) => s.id === timed.scale)?.label ?? ""} · ${timed.chordCount}×${barsPer}b · ${style.label}`;
  }
}


/** Inclusive track range for a genre — keeps mixes clear. */
export function ensembleRange(genre: Genre): [number, number] {
  switch (genre) {
    case "jazz":
    case "blues":
    case "bossa":
    case "ambient":
      return [4, 6];
    case "hiphop":
    case "trap":
    case "rnb":
    case "funk":
    case "reggae":
    case "country":
      return [4, 7];
    case "pop":
    case "synthwave":
    case "edm":
      return [5, 8];
    case "rock":
    case "metal":
    case "nuMetal":
    case "djent":
    case "percMetal":
    case "modalMetal":
    case "latin":
    case "afro":
    case "world":
      return [5, 9];
    case "classical":
    case "baroque":
    case "impressionist":
    case "minimalist":
      return [6, 12];
    case "romantic":
    case "cinematic":
      return [8, 16];
    default:
      return [4, 8];
  }
}

export function pickEnsembleSize(seed: number, genre: Genre): number {
  const [lo, hi] = ensembleRange(genre);
  if (hi <= lo) return lo;
  const span = hi - lo;
  const r = rng(seed ^ 0xb4517e)();
  const offset =
    r < 0.55
      ? Math.floor(rng(seed ^ 1)() * (Math.floor(span / 2) + 1))
      : r < 0.88
        ? Math.floor(span / 2) + Math.floor(rng(seed ^ 2)() * Math.max(1, span - Math.floor(span / 2)))
        : span;
  return Math.min(20, Math.max(4, lo + Math.min(offset, span)));
}

/** Generated faders stay under unity. Instrument gains still carry tone balance. */
const GENERATE_MASTER_LEVEL = 0.82;

function generateTrackLevel(role: TrackRole, dup: number): number {
  const base = role === "drums" ? 0.84 : role === "bass" ? 0.8 : role === "melody" ? 0.76 : 0.7;
  return Math.max(0.55, Math.min(0.88, base - 0.04 * Math.min(3, dup)));
}

function balanceEnsembleLevels(
  project: Project,
  ensemble: { track: Track; role: TrackRole; index: number }[],
) {
  project.masterVolume = GENERATE_MASTER_LEVEL;
  const seen: Record<TrackRole, number> = { drums: 0, bass: 0, harmony: 0, melody: 0 };
  for (const { track, role } of ensemble) {
    const dup = seen[role];
    seen[role] += 1;
    track.volume = generateTrackLevel(role, dup);
    track.fxGain = 1;
    if (role === "drums" || role === "bass") {
      track.pan = 0;
    } else if (role === "harmony") {
      const side = dup % 2 === 0 ? -1 : 1;
      track.pan = side * (0.28 + 0.12 * Math.min(2, Math.floor(dup / 2)));
    } else {
      const side = dup % 2 === 0 ? 1 : -1;
      track.pan = side * (0.18 + 0.1 * Math.min(2, dup));
    }
    track.pan = Math.max(-0.55, Math.min(0.55, track.pan));
  }
}

function rolePlan(n: number, seed: number, genre: Genre): TrackRole[] {
  const [, hi] = ensembleRange(genre);
  const count = Math.min(hi, Math.max(4, n));
  const roles: TrackRole[] = ["drums", "bass", "harmony", "melody"];
  const orch = isOrchestral(genre);
  const extras: TrackRole[] = orch
    ? ["harmony", "melody", "harmony", "melody", "bass", "melody", "harmony", "drums"]
    : ["melody", "melody", "harmony", "melody", "bass", "melody"];
  const rand = rng(seed ^ 0x517e);
  const harmCap = orch ? 5 : 2;
  const drumCap = orch ? 2 : 1;
  while (roles.length < count) {
    let r = extras[Math.floor(rand() * extras.length)]!;
    const drums = roles.filter((x) => x === "drums").length;
    const bass = roles.filter((x) => x === "bass").length;
    const harm = roles.filter((x) => x === "harmony").length;
    if (r === "drums" && drums >= drumCap) r = "melody";
    if (r === "bass" && bass >= 2) r = "melody";
    if (r === "harmony" && harm >= harmCap) r = "melody";
    roles.push(r);
  }
  // Shuffle extras only
  for (let i = roles.length - 1; i >= 4; i--) {
    const j = 4 + Math.floor(rand() * (i - 3));
    const tmp = roles[i]!;
    roles[i] = roles[j]!;
    roles[j] = tmp;
  }
  return roles;
}

const ROLE_NAMES: Record<TrackRole, string[]> = {
  drums: ["Drums", "Percussion"],
  bass: ["Bass", "Low End"],
  harmony: ["Chords", "Pads", "Keys", "Strings"],
  melody: ["Lead", "Melody", "Hook", "Counter"],
};

function ensureEnsemble(
  project: Project,
  target: number,
  genre: Genre,
  styleLabel: string,
  seed: number,
): { track: Track; role: TrackRole; index: number }[] {
  // Keep Play Along out of the generated ensemble sizing.
  const playAlong = project.tracks.find((t) => t.name === "Play Along");
  project.tracks = project.tracks.filter((t) => t.name !== "Play Along");

  const [, hi] = ensembleRange(genre);
  const size = Math.min(hi, Math.max(4, target));
  const plan = rolePlan(size, seed, genre);
  while (project.tracks.length < size) {
    const i = project.tracks.length;
    const role = plan[i]!;
    const dup = plan.slice(0, i).filter((r) => r === role).length;
    const inst = roleInstrument(role, genre, styleLabel, dup, seed ^ (i * 31));
    const name = ROLE_NAMES[role][Math.min(dup, ROLE_NAMES[role].length - 1)]!;
    addTrack(project, name, inst);
  }
  while (project.tracks.length > size) {
    project.tracks.pop();
  }
  const seen: Record<TrackRole, number> = { drums: 0, bass: 0, harmony: 0, melody: 0 };
  const used = new Set<string>();
  const ensemble = project.tracks.map((track, index) => {
    const role = plan[index]!;
    const dup = seen[role];
    seen[role] += 1;
    let inst = roleInstrument(role, genre, styleLabel, dup, seed ^ (index * 31));
    // Nudge away from duplicates when the style pool has more options.
    for (let n = 0; n < 6 && used.has(inst) && role !== "drums"; n++) {
      inst = roleInstrument(role, genre, styleLabel, dup + n + 1, seed ^ ((index + n + 1) * 31));
    }
    used.add(inst);
    track.instrument = inst;
    track.name =
      role === "drums"
        ? ROLE_NAMES[role][Math.min(dup, ROLE_NAMES[role].length - 1)]!
        : inst.replace(/^gm-\d+-/, "").replace(/-/g, " ").replace(/\b\w/g, (c) => c.toUpperCase());
    if (dup > 0 && role !== "drums") track.name = `${track.name} ${dup + 1}`;
    return { track, role, index };
  });
  if (playAlong) project.tracks.push(playAlong);
  return ensemble;
}

/**
 * Empty armed track so the player can jam over the generate, voiced with a
 * style-fitting lead the band isn't already using (mirrors desktop).
 */
export function ensurePlayAlongTrack(
  project: Project,
  genre?: Genre,
  styleLabel = "",
  seed = 0,
): InstrumentKind {
  let voice: InstrumentKind = "piano";
  if (genre) {
    const band = new Set(
      project.tracks.filter((t) => t.name !== "Play Along").map((t) => t.instrument),
    );
    const s = (seed ^ 0x504c4159) >>> 0;
    voice = roleInstrument("melody", genre, styleLabel, 0, s);
    for (let n = 1; n < 8 && band.has(voice); n++) {
      voice = roleInstrument("melody", genre, styleLabel, n, s ^ (n * 31));
    }
    if (voice.startsWith("kit")) voice = "piano";
  }
  let track = project.tracks.find((t) => t.name === "Play Along");
  if (!track) {
    addTrack(project, "Play Along", voice);
    track = project.tracks[project.tracks.length - 1]!;
  }
  track.instrument = voice;
  track.armed = true;
  track.muted = false;
  track.solo = false;
  // Sit under the mix so live playing doesn't shove the master into the red.
  track.volume = 0.72;
  track.fxGain = 1;
  track.pan = 0;
  track.fxGain = 1;
  for (const t of project.tracks) {
    if (t !== track) t.armed = false;
  }
  while (track.clips.length < project.scenes.length) {
    track.clips.push({
      id: `play-${track.clips.length}-${Date.now()}`,
      name: `Play ${track.clips.length + 1}`,
      kind: "empty",
      lengthBeats: 4,
      color: "#67b9ff",
      notes: [],
      poly: [],
      velocities: [],
      holds: [],
      instrument: voice,
      playing: false,
      swing: 0,
      swingUnit: 1,
      followAction: "none",
    });
  }
  track.clips = track.clips.slice(0, project.scenes.length).map((c, i) => ({
    ...c,
    name: `Play ${i + 1}`,
    kind: "empty" as const,
    notes: [],
    poly: [],
    velocities: [],
    holds: [],
    instrument: voice,
    playing: false,
  }));
  for (const t of project.tracks) {
    if (t !== track) t.armed = false;
  }
  return voice;
}


/** Mix chord count + bars-per-chord so band loops aren't stuck at 4 bars. */
export function randomizePhraseTiming(state: GenerateState, seed: number, genre: Genre) {
  const r = rng(seed ^ 0x4ba4);
  const counts =
    genre === "blues"
      ? [12]
      : genre === "classical" || genre === "baroque" || genre === "romantic"
        ? [8, 8, 8]
        : genre === "jazz"
          ? [8, 8, 12]
          : genre === "bossa"
            ? [4, 8, 8]
            : genre === "trap" || genre === "reggae"
              ? [2, 4, 4]
              : genre === "ambient" || genre === "impressionist"
                ? [2, 4, 4]
                : genre === "minimalist" || genre === "edm" || genre === "synthwave"
                  ? [4, 8, 8]
                  : genre === "cinematic"
                    ? [4, 8, 8]
                    : [4, 6, 8, 8, 8];
  state.chordCount = counts[Math.floor(r() * counts.length)]!;

  const barsPer =
    genre === "ambient" || genre === "minimalist"
      ? [2, 2, 4, 4, 8][Math.floor(r() * 5)]!
      : [1, 2, 2, 2, 4, 4][Math.floor(r() * 6)]!;

  state.lengthBeats = 4 * barsPer;
  state.stepsPerChord = Math.min(64, Math.max(4, 16 * barsPer));
}

export function applyGenerateBand(project: Project, state: GenerateState) {
  const timed: GenerateState = { ...state };
  const style = styleById(timed.styleId);
  const genre = styleGenre(style);
  randomizePhraseTiming(timed, timed.seed, genre);
  project.tempoBpm = Math.round(style.bpm);
  const theory = buildTheoryProgression(timed);
  const octaveBase = 12 * timed.octave;
  const names = theory.map((c) => theoryToChord(timed.root, c, octaveBase).name);
  ensureScenes(project, theory.length, names);
  const target = pickEnsembleSize(timed.seed, genre);
  const ensemble = ensureEnsemble(project, target, genre, style.label, timed.seed ^ 0x11);
  balanceEnsembleLevels(project, ensemble);
  const barsPer = Math.max(1, Math.round(timed.lengthBeats / 4));
  const expanded = expandTheoryBars(theory, barsPer);
  for (const { track, role, index: ti } of ensemble) {
    const full = fillRoleFromTheory(
      { ...timed, role },
      role,
      expanded,
      names[0] ?? "Band",
      ti,
      "chorus",
      3,
      (timed.seed ^ (ti + 1) * 0x9e3779b9) >>> 0,
    );
    writeTrackScenes(track, sliceFilledByBar(full, theory.length, names, barsPer));
  }
  syncArrangement(project, theory.length, barsPer);
  ensurePlayAlongTrack(project, genre, style.label, timed.seed);
  project.name = `Band · ${ensemble.length} tracks + Play Along · ${timed.chordCount}×${barsPer}b · ${style.label} · ${NOTE_NAMES[timed.root]}`;
}

/** Scale id → Mac `ScaleKind` string for the shared WASM engine. */
function scaleForMac(scale: ScaleKind): string {
  switch (scale) {
    case "major":
      return "major";
    case "dorian":
      return "dorian";
    case "mixolydian":
      return "mixolydian";
    case "phrygian":
      return "phrygian";
    case "lydian":
      return "lydian";
    case "harmonicMinor":
      return "harmonicMinor";
    case "melodicMinor":
      return "melodicMinor";
    case "locrian":
      return "locrian";
    case "phrygianDominant":
      return "phrygianDominant";
    case "blues":
      return "blues";
    case "minorPentatonic":
      return "minorPentatonic";
    case "majorPentatonic":
      return "majorPentatonic";
    default:
      return "minor";
  }
}

/**
 * Random Song — exact Mac logic via `nsr-generate` WASM (not the TS reimplementation).
 * Mutates `project` in place; updates style/key on `state` when surprise is on.
 */
export async function applyGenerateSong(project: Project, state: GenerateState): Promise<string> {
  const style = styleById(state.styleId);
  const result = await generateSongFromMac({
    seed: state.seed,
    styleLabel: style.label,
    root: state.root,
    scale: scaleForMac(state.scale),
    surprise: state.songSurprise,
  });

  project.name = result.project.name;
  project.tempoBpm = result.project.tempoBpm;
  project.masterVolume = result.project.masterVolume;
  project.launchQuantize = result.project.launchQuantize;
  project.arrangementPlay = result.project.arrangementPlay;
  project.scenes = result.project.scenes;
  project.tracks = result.project.tracks;
  project.arrangement = result.project.arrangement;

  state.seed = result.seed;
  state.root = result.root;
  const matched = STYLES.find((s) => s.label === result.styleLabel);
  if (matched) state.styleId = matched.id;
  const scaleKey = result.scale.toLowerCase();
  if (scaleKey.includes("dominant")) state.scale = "phrygianDominant";
  else if (scaleKey.includes("harmonic")) state.scale = "harmonicMinor";
  else if (scaleKey.includes("melodic")) state.scale = "melodicMinor";
  else if (scaleKey.includes("locrian")) state.scale = "locrian";
  else if (scaleKey.includes("blues")) state.scale = "blues";
  else if (scaleKey.includes("pentatonic") && scaleKey.includes("minor")) state.scale = "minorPentatonic";
  else if (scaleKey.includes("pentatonic")) state.scale = "majorPentatonic";
  else if (scaleKey.includes("dorian")) state.scale = "dorian";
  else if (scaleKey.includes("mixo")) state.scale = "mixolydian";
  else if (scaleKey.includes("phryg")) state.scale = "phrygian";
  else if (scaleKey.includes("lydian")) state.scale = "lydian";
  else if (scaleKey.includes("major")) state.scale = "major";
  else state.scale = "naturalMinor";

  return result.message;
}

/** Legacy helpers kept for older call sites. */
export function applyPreset(project: Project, presetId: string) {
  const state = defaultGenerateState();
  state.mode = "preset";
  state.preset = presetId;
  applyGenerateBand(project, state);
}

export function applyRandomInKey(project: Project, keyRootMidi: number, scale: ScaleKind, bars = 4) {
  const state = defaultGenerateState();
  state.mode = "random";
  state.root = ((keyRootMidi % 12) + 12) % 12;
  state.scale = scale;
  state.chordCount = (bars === 8 ? 8 : bars === 6 ? 6 : 4) as 4 | 6 | 8;
  state.octave = Math.floor(keyRootMidi / 12);
  applyGenerateBand(project, state);
}
