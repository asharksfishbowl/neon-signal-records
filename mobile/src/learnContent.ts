/** In-app curriculum: music theory + DAW how-to. */

export type LearnBlock = {
  title: string;
  body: string;
  /** Optional MIDI notes to audition (relative to C4 = 60 unless absolute). */
  hear?: number[];
  hearLabel?: string;
};

export type LearnTopic = {
  id: string;
  label: string;
  blurb: string;
  blocks: LearnBlock[];
};

export const THEORY_TOPICS: LearnTopic[] = [
  {
    id: "pitch",
    label: "Pitch & notes",
    blurb: "The twelve pitch classes and how we name them.",
    blocks: [
      {
        title: "The chromatic ladder",
        body: "Western pop / classical music divides the octave into 12 equal semitones. From any starting note you climb: C · C♯/D♭ · D · D♯/E♭ · E · F · F♯/G♭ · G · G♯/A♭ · A · A♯/B♭ · B · (then C an octave higher). Same letter names repeat every 12 semitones — that’s an octave.",
        hear: [60, 62, 64, 65, 67, 69, 71, 72],
        hearLabel: "Hear C major scale",
      },
      {
        title: "MIDI note numbers",
        body: "Neon Signal (and most DAWs) use MIDI numbers: middle C is 60, each integer is one semitone. Kick drums often sit on 36, snares on 38 — GM drum map on channel 10. Melodies usually live around 48–84.",
      },
      {
        title: "Enharmonics",
        body: "C♯ and D♭ are the same piano key but different spellings. Theory chooses the spelling that fits the key (sharps in G major, flats in F major) so Roman numerals and voice-leading stay readable.",
      },
    ],
  },
  {
    id: "intervals",
    label: "Intervals",
    blurb: "Distance between two notes — the atoms of melody and harmony.",
    blocks: [
      {
        title: "Semitone counting",
        body: "An interval is how many semitones separate two pitches. Unison = 0, minor 2nd = 1, major 2nd = 2, minor 3rd = 3, major 3rd = 4, perfect 4th = 5, tritone = 6, perfect 5th = 7, octave = 12.",
        hear: [60, 64],
        hearLabel: "Hear a major 3rd (C–E)",
      },
      {
        title: "Consonance vs tension",
        body: "Perfect 5ths and octaves feel stable. Major/minor 3rds define major vs minor color. Tritones and minor 2nds feel tense — jazz and metal lean on them; lullabies mostly avoid them.",
        hear: [60, 66],
        hearLabel: "Hear a tritone (C–F♯)",
      },
      {
        title: "Inversion",
        body: "Flip an interval and it becomes its complement to an octave: a major 3rd up (4) inverts to a minor 6th up (8). Chord inversions move the bass note without changing the chord’s identity.",
      },
    ],
  },
  {
    id: "scales",
    label: "Scales & modes",
    blurb: "Seven-note collections that define a key’s vocabulary.",
    blocks: [
      {
        title: "Major (Ionian)",
        body: "Intervals from the root: W–W–H–W–W–W–H (2–2–1–2–2–2–1 semitones). Bright, resolved. Pop I–V–vi–IV lives here.",
        hear: [60, 62, 64, 65, 67, 69, 71, 72],
        hearLabel: "C major",
      },
      {
        title: "Natural minor (Aeolian)",
        body: "W–H–W–W–H–W–W. Darker third, sixth, and seventh. Lots of Generate styles default here (A minor = relative of C major).",
        hear: [57, 59, 60, 62, 64, 65, 67, 69],
        hearLabel: "A natural minor",
      },
      {
        title: "Common modes",
        body: "Dorian = minor with a raised 6th (funky, jazzy). Mixolydian = major with a flat 7th (rock, blues, Celtic). Phrygian = minor with a flat 2nd (metal, flamenco). Lydian = major with a sharp 4th (dreamy, film). Harmonic minor raises the 7th for a leading tone into the tonic.",
      },
      {
        title: "How Generate uses this",
        body: "Generate’s scale picker sets the key color. Surprise Song also flips major/minor from the style’s genre bias. Melodies prefer chord tones on strong beats and fill with scale tones that aren’t “avoid notes” (a half-step above a chord tone).",
      },
    ],
  },
  {
    id: "chords",
    label: "Chords & qualities",
    blurb: "Stack thirds (or other intervals) to build harmony.",
    blocks: [
      {
        title: "Triads",
        body: "Three notes: root + 3rd + 5th. Major = 4 then 3 semitones (C–E–G). Minor = 3 then 4 (C–E♭–G). Diminished = 3+3. Augmented = 4+4.",
        hear: [60, 64, 67],
        hearLabel: "C major triad",
      },
      {
        title: "Sevenths & extensions",
        body: "Add another third for 7ths: maj7 (major + major 7), m7 (minor + minor 7), dominant 7 (major triad + minor 7 — the jazz/blues workhorse). 9ths, 11ths, 13ths keep stacking. sus2/sus4 replace the 3rd with 2 or 4 for open, unresolved color.",
        hear: [60, 64, 67, 70],
        hearLabel: "C7 (dominant)",
      },
      {
        title: "Voicing & voice leading",
        body: "The same chord can be spread wide or tight, and inverted (different bass note). Good progressions move each voice a small distance to the next chord. Generate’s harmony path voice-leads; pads often sustain; bass hits roots and fifths (or walks in jazz).",
      },
    ],
  },
  {
    id: "roman",
    label: "Roman numerals",
    blurb: "Name chords by function in a key — portable across roots.",
    blocks: [
      {
        title: "Degree numbers",
        body: "In a key, I is the tonic chord, V the dominant, IV the subdominant, vi the relative minor in major keys, etc. Uppercase ≈ major-ish quality, lowercase ≈ minor. So in C: I=C, ii=Dm, iii=Em, IV=F, V=G, vi=Am, vii°=Bdim.",
      },
      {
        title: "Borrowed & altered",
        body: "bVII (e.g. B♭ in C) is a common rock borrow from minor. V7 pulls hard to I. ii–V–I is the jazz cadence. Generate banks are written as Roman strings (vi–IV–I–V, ii7–V7–Imaj7…) then parsed into absolute chords for your chosen root.",
      },
      {
        title: "Cadences",
        body: "Authentic: V→I (strong close). Plagal: IV→I (“Amen”). Half cadence ends on V (question mark). Deceptive: V→vi (fake-out). Orchestral Random Song tags some of these in the Learn line of the status message.",
      },
    ],
  },
  {
    id: "rhythm",
    label: "Rhythm & meter",
    blurb: "When notes happen — grooves, swing, and the 16th grid.",
    blocks: [
      {
        title: "Bars, beats, 16ths",
        body: "Neon Signal’s clip grid is 16th notes: 4 beats × 4 sixteenths = 16 steps per bar at 4/4. Clip length in beats × 4 = step count. Arrangement regions are measured in bars.",
      },
      {
        title: "Groove families",
        body: "Generate styles map to groove families: four-on-the-floor (house/techno kicks on every beat), boom-bap (hip-hop pocket), clave (Afro-Cuban 3–2 / 2–3), swing/jazz (uneven 8ths), trap (hi-hat rolls), one-drop (reggae), and more. The kit program and drum pattern follow the style.",
      },
      {
        title: "Swing",
        body: "Swing delays every other subdivision so pairs feel long–short. Clip swing % (50 = straight, ~66 = triplet feel) and swing unit (1 = 16ths, 2 = 8ths) match the desktop engine.",
      },
    ],
  },
  {
    id: "form",
    label: "Song form",
    blurb: "How sections become a track — what Random Song builds.",
    blocks: [
      {
        title: "Pop / song sections",
        body: "Intro → Verse → Chorus → Verse → Chorus → Bridge → Outro is a classic. Verses tell; choruses hook; bridges contrast. Energy often rises into the chorus (fuller drums, higher melody).",
      },
      {
        title: "EDM & other forms",
        body: "Build → Drop swaps verse/chorus language for tension/release. Jazz loves AABA. Blues uses 12-bar cycles. Concert styles may use sonata, rondo, or film-cue shapes. Random Song picks a form from the style’s genre, then writes one scene per unique section and lays them on the Arrangement timeline.",
      },
      {
        title: "Dynamics & texture",
        body: "Orchestral generates shape loudness (crescendo / diminuendo) and textures (chorale, tremolo, pizzicato-like patterns). Timpani often sticks to tonic & dominant pitches — classical drum language, not a rock kit.",
      },
    ],
  },
  {
    id: "roles",
    label: "Band roles",
    blurb: "Melody, harmony, bass, drums — who plays what.",
    blocks: [
      {
        title: "Four roles",
        body: "Melody: singable line, motifs, chord tones on downbeats. Harmony: pads/comping, voice-led chords. Bass: low foundation, roots/fifths or walking. Drums: groove + fills; orchestral → timpani. Generate Band / Song assign instruments from style-aware pools (kits, GM programs, Neon Finger Bass on desktop).",
      },
      {
        title: "Play Along",
        body: "Band and Song leave an armed Play Along track so you can jam on piano/MIDI over the arrangement — same idea as the Mac app.",
      },
    ],
  },
];

export const TUTORIAL_TOPICS: LearnTopic[] = [
  {
    id: "start",
    label: "Quick start",
    blurb: "From cold launch to hearing a song.",
    blocks: [
      {
        title: "1 · Hear something",
        body: "Tap Play in the transport. The demo session launches clips on the Session grid. Stop resets the playhead. Tempo and Master sit under the transport.",
      },
      {
        title: "2 · Generate a song",
        body: "Menu → Generate → Random Song. Wait for FluidR3 if prompted. You’ll jump to Arrangement with Arr Play on — same Mac engine via WASM. Status shows the Mac-style summary (style, key, form, Learn tips).",
      },
      {
        title: "3 · Lock the phone",
        body: "Playback can continue with the screen off. Don’t swipe the app away; that still stops audio.",
      },
    ],
  },
  {
    id: "session",
    label: "Session view",
    blurb: "Ableton-style clip grid: scenes × tracks.",
    blocks: [
      {
        title: "Grid language",
        body: "Rows are tracks, columns are scenes. Tap a clip to select it; launch buttons fire a scene across tracks. Empty slots stay quiet. Follow actions on clips can advance to the next scene when a loop ends (Session mode).",
      },
      {
        title: "Arm & record",
        body: "Arm a track for piano / MIDI input. On the Piano tab, Record writes notes into empty steps of the selected clip.",
      },
    ],
  },
  {
    id: "arrangement",
    label: "Arrangement",
    blurb: "Linear timeline of scene blocks — the finished song order.",
    blocks: [
      {
        title: "Arr Play",
        body: "When Arr On, transport follows arrangement regions (bar ruler) and switches scenes automatically. Arr Off = classic Session launching only.",
      },
      {
        title: "Editing the timeline",
        body: "Append scene block adds another region. Rebuild from scenes rebuilds a simple linear map from the Session scene list. Random Song writes a full form here for you.",
      },
    ],
  },
  {
    id: "generate",
    label: "Generate",
    blurb: "Mac-parity styles, roles, track / band / song.",
    blocks: [
      {
        title: "Controls",
        body: "Pick style, key, scale, role, rhythm, pattern, wildness, seed. Style defaults nudge steps-per-chord and clip length. Surprise Song randomizes style and key.",
      },
      {
        title: "Track vs Band vs Song",
        body: "Track fills the focused track’s role. Band grows an ensemble and fills every MIDI track (+ Play Along). Song runs the shared Rust engine: form, progressions, instruments, arrangement, dynamics.",
      },
      {
        title: "Undo",
        body: "Generate Undo restores the project snapshot from before the last successful generate.",
      },
    ],
  },
  {
    id: "play-input",
    label: "Piano & Push",
    blurb: "Play and audition without external gear.",
    blocks: [
      {
        title: "Piano guide",
        body: "On-screen keyboard targets the armed track. Octave and span controls shift the range. Notes use FluidR3 when enabled.",
      },
      {
        title: "Virtual Push",
        body: "8×8 pads map to session clips (column ≈ track, row ≈ scene) — tap to launch like a hardware clip grid.",
      },
    ],
  },
  {
    id: "mix",
    label: "Devices & Levels",
    blurb: "Per-track tone and balance.",
    blocks: [
      {
        title: "Device rack",
        body: "Instrument picker (GM + kits), gain / delay / reverb macros, pan, arm. Kits use FluidR3 channel 10; melodic parts use per-track MIDI channels like desktop.",
      },
      {
        title: "Levels",
        body: "Volume faders plus mute/solo. Soloing one track silences others that aren’t soloed.",
      },
    ],
  },
  {
    id: "files",
    label: "Files & export",
    blurb: "Save locally, share JSON / WAV / MIDI.",
    blocks: [
      {
        title: "Save / Open",
        body: "Save stores the project in this device’s browser storage. Open / Export JSON round-trip the same format. New clears to a blank session; Reset demo restores the factory progression.",
      },
      {
        title: "Bounce & MIDI",
        body: "Export WAV renders a bounce of launched material. Export MIDI writes a standard MIDI file for other DAWs.",
      },
    ],
  },
  {
    id: "settings",
    label: "Settings & updates",
    blurb: "MIDI, SoundFont, and getting new builds.",
    blocks: [
      {
        title: "FluidR3",
        body: "Packaged SoundFont = desktop GM voices. Keep it on for real instruments. “Thin procedural synth” is the oscillator fallback — fine for UI taps, not for finishing tracks.",
      },
      {
        title: "MIDI controllers",
        body: "Refresh → pick an input → Connect. Prefer ports named MIDI (keys/pads) over MCU/HUI control surfaces. CC7 sets track volume; optional pad→clip mapping uses notes 36–99.",
      },
      {
        title: "Updates",
        body: "Check for updates downloads the GitHub Release APK. After the stable signing key fix, updates should install over the previous build; if you still see “App not installed,” uninstall once, then install the new APK.",
      },
    ],
  },
];

export function topicById(topics: LearnTopic[], id: string): LearnTopic {
  return topics.find((t) => t.id === id) ?? topics[0]!;
}
