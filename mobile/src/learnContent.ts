/** In-app curriculum: music theory + DAW how-to. */

export type LearnBlock = {
  title: string;
  body: string;
  /** Optional MIDI notes to audition (relative to C4 = 60 unless absolute). */
  hear?: number[];
  hearLabel?: string;
  /** Play chords/notes in order (each inner array sounds together). */
  hearSeq?: number[][];
  hearSeqLabel?: string;
  /** Milliseconds per step in `hearSeq`. */
  hearSeqMs?: number;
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
    id: "hooks",
    label: "Catchy songs",
    blurb: "What makes a simple song stick — hooks, repetition, contrast.",
    blocks: [
      {
        title: "The hook is a small, repeatable cell",
        body: "A hook is a short unit (often 2–4 bars, sometimes just a rhythm and 3–5 notes) distinctive enough to recognise on its own. Write it first, then build the song around it. Repetition makes it memorable; repetition with no change is boring and too much change is incoherent — so repeat it and vary the last bar or two (a new final note, a shifted rhythm).",
        hear: [67, 67, 69, 67, 72, 71],
        hearLabel: "Hear a 6-note hook shape",
      },
      {
        title: "Leave it slightly unresolved",
        body: "Studies of hit melodies find hooks often end on a stable-but-not-final note (the 5th rather than the tonic) so the ear 'fills the gap' and wants it again. Start on a non-tonic degree (2nd or 5th), land chord tones on strong beats, and keep chromatic notes rare.",
      },
      {
        title: "Section contrast: verse → pre → chorus",
        body: "Listeners carry an internal map of verse / chorus. Make the chorus feel bigger than the verse: higher range, louder, more layers, shorter note values. A pre-chorus builds the lift (rising melody, drums drop out or double up). Chorus and topline (vocal/lead) material is what people remember most — put your best idea there.",
      },
      {
        title: "Four chords go a long way",
        body: "I–V–vi–IV (C–G–Am–F) and its rotations (vi–IV–I–V) power thousands of hits because melody, not harmony, carries the song. Phrases usually begin near I and end on I or V; end sections V→I for a firm close. Generate's Pop/Rock banks follow this, and Random Song repeats the chorus progression so the hook returns.",
        hearSeq: [
          [60, 64, 67],
          [59, 62, 67],
          [57, 60, 64],
          [53, 57, 60],
        ],
        hearSeqLabel: "Hear I–V–vi–IV in C",
      },
      {
        title: "Structural hooks",
        body: "Surprise lives in structure too: a drop after a build, a half-time chorus, a key change for the last chorus, an instrument that only enters once. Intro (4–8) → verse (8) → pre (4) → chorus (8) → verse → chorus → bridge (8) → double chorus → outro is the dependable skeleton.",
      },
    ],
  },
  {
    id: "songcraft",
    label: "Song craft",
    blurb: "Arrangement, energy curve, and layering for full songs.",
    blocks: [
      {
        title: "Energy curve",
        body: "Plan loudness and density like a story: intro sparse, verse moderate, chorus full, bridge contrasting (often stripped down or modal), final chorus biggest. Add or remove one layer at each section change — drums, bass, pad, counter-melody — rather than changing everything.",
      },
      {
        title: "Frequency & role slots",
        body: "Bass owns the lows; kick and bass share, they don't fight. Pads and chords sit mid; melody sits on top and should not be doubled by a busier part at the same pitch. If it sounds muddy, thin the middle before turning anything up.",
      },
      {
        title: "Groove is the style",
        body: "Tempo + drum pattern + bass rhythm tell the listener the genre faster than chords. House (four-on-floor, ~124), boom-bap (~90 swung), trap (hi-hat rolls ~140), reggae (one-drop), rock (backbeat). Generate chooses the pattern from the style, so switch style before tweaking notes.",
      },
      {
        title: "Tight vs loose",
        body: "Machine genres want rigid 16th grids; jazz, funk and soul want swing and small velocity differences (ghost notes at ~60–70). If a part feels stiff, add swing or vary velocities; if it feels sloppy, straighten it. Off-beat feel on a phone usually means timing jitter in the audio path, not the notes.",
      },
    ],
  },
  {
    id: "film",
    label: "Film scoring",
    blurb: "From a four-chord cue to a full orchestral score.",
    blocks: [
      {
        title: "Start with 'why is there music here?'",
        body: "Film composers decide what the scene needs the audience to feel before choosing notes: tension, wonder, grief, danger. Music can match the picture or deliberately play against it (calm music over a threat). Leaner is often stronger — leave space for the audience to fill in.",
      },
      {
        title: "Leitmotif",
        body: "A leitmotif is a short, distinctive musical idea tied to a character, place, or idea. Develop it as the story changes: fragment it, change mode (major→minor), move register, reorchestrate, slow it down or speed it up. John Williams' Star Wars and Jaws motifs are the textbook examples; Herrmann in Psycho ties motifs to states of mind as well as people.",
        hear: [60, 67, 72, 71, 67],
        hearLabel: "Hear a rising 'heroic' motif shape",
      },
      {
        title: "Building tension",
        body: "Add layers, rise in register, increase rhythmic density, crescendo, and add dissonance (tremolo strings, clusters). Release by resolving to a consonant chord, dropping to a solo instrument, or sitting on a drone. Many cues use 2-, 4-, or 8-bar phrases so entrances and peaks can be placed on edit points.",
      },
      {
        title: "Orchestral colour",
        body: "Low strings, brass and timpani give weight; high strings give urgency or yearning; woodwinds are intimate and chamber-like; brass + choir mark climaxes; harp/celeste/piano add shimmer. Concert-style Generate styles (Epic Orchestral, Film Score Adagio, Cinematic Ostinato) use these roles and write timpani on tonic and dominant like a real score.",
      },
      {
        title: "Common film forms",
        body: "AAA (theme grows each pass), AABA (second idea for contrast, then home), ABAC (a different ending to point at the plot). A cue typically goes intro → theme → build → climax → release/coda, which is exactly what Cinematic Random Song writes into the Arrangement.",
      },
    ],
  },
  {
    id: "zimmer",
    label: "Hans Zimmer",
    blurb: "How he builds epic, simple-sounding scores.",
    blocks: [
      {
        title: "1 · Define the sonic world first",
        body: "Zimmer starts by choosing the sounds, not the notes: he has players record custom samples (eight pedal-steel guitarists for Man of Steel, forming a 'string section') and limits his palette to a few deep synths and samplers rather than a thousand presets. A small, characterful palette makes the whole score feel unified. In this app: pick one instrument family and stay with it.",
      },
      {
        title: "2 · A tiny motif, not a big tune",
        body: "Batman's theme is two notes — a minor third, D–F–D — because the character isn't 'ready' for an obvious heroic tune. Zimmer found 'we can get away with the barest minimum of harmonic and tune'. A short cell repeated is more ominous and more adaptable than a long melody.",
        hearSeq: [[62], [65], [62], [62], [65], [62]],
        hearSeqLabel: "Hear a D–F–D two-note ostinato",
        hearSeqMs: 360,
      },
      {
        title: "3 · The cathartic ostinato",
        body: "Musicologist Frank Lehman names the signature technique: a short motivic module repeated and cumulatively intensified. In 'Time' (Inception) one 4-bar chord loop repeats 13 times; each pass adds instruments — piano and pad at first, up to 22 low brass at the peak — without ever changing the harmony. Then it drops back to solo piano for the emotional landing. The power comes from layering and dynamics, not new chords.",
      },
      {
        title: "4 · Pedal tones and drones",
        body: "Hold the tonic (a pedal) in the bass while chords change above it: the ear hears stability and conflict at once, which is tension. It is why so many Zimmer cues feel like a held breath. Generate's cinematic bass now holds the key's tonic under changing chords (pulsing eighths once the cue has some energy).",
      },
      {
        title: "5 · Play softer to sound bigger",
        body: "Zimmer: 'All instruments, especially percussion, sound bigger when played relatively softly… when you hit drums too hard they only sound bright and thin.' Limit your upper dynamic range, then build — it keeps headroom for the climax. In the app: keep verse/intro faders low and velocity moderate; save the top for the final pass.",
      },
      {
        title: "6 · Hybrid orchestra",
        body: "He blends synth and orchestra: record electronic soundscapes, then have strings 're-interpret' the synth lines, so you can't tell where one ends. In Neon Signal, layer a pad or synth-like part under strings and brass on the same chord loop.",
      },
      {
        title: "Recipe: make a Zimmer-style cue here",
        body: "Generate → style Cinematic Ostinato → pick a minor key (A is classic) → Random song. The app now writes a cathartic ostinato: one 4–8 chord loop repeated for eight passes (Layer 1 · piano + pulse, then + strings, octave doubling, cellos & horns, timpani, brass, full orchestra, peak), a Breakdown with the solo piano theme, then a quiet Coda. The melody uses chord tones only and never the root, the bass holds the tonic, and every pass is the same notes — only the layers and dynamics change. Open Arrangement and solo or mute tracks to hear each layer. To push it further, edit one clip to a D–F–D two-note motif and keep repeating it.",
      },
      {
        title: "Sources",
        body: "Hans Zimmer, 'On the Hans Zimmer Sound' (palette and dynamics); MusicTech interview (narrative, hybrid scoring); Twenty Thousand Hertz 'Remote Control' (sampling the sonic world first); Frank Lehman, 'Manufacturing the Epic Score' (cathartic ostinato, 'Time'); Hooktheory 'Cinematic Chord Progressions' (Interstellar); MasterClass 'Character Theme: Batman'.",
      },
    ],
  },
  {
    id: "zimmerchords",
    label: "Zimmer chords",
    blurb: "Progressions from famous cues — all built into Generate's film bank.",
    blocks: [
      {
        title: "Time (Inception) · Am Em G D",
        body: "i – v – bVII – IV in A minor (or IV – i – bIII – bVII if you hear E as home). Two minor and two major chords, plagal pairs (Am→Em, G→D), and no clear tonic. One 4-bar module repeated 13 times with layers added each pass. In Generate: `i v bVII IV` and `IV i bIII bVII`.",
        hearSeq: [
          [57, 60, 64],
          [55, 59, 64],
          [55, 59, 62],
          [54, 57, 62],
        ],
        hearSeqLabel: "Hear Am–Em–G–D",
        hearSeqMs: 1100,
      },
      {
        title: "Cornfield Chase / Day One (Interstellar) · F G6 Am G6",
        body: "VI – VII – i – VII in A minor. Each chord steps up through the major chords of the relative key, so arriving on Am sounds like a deceptive cadence; going back down to G sets up the next lap. An Em (v) is used only at moments of tension. The magic is the piano/organ ostinato racing over three chords. In Generate: `bVImaj7 bVII6 i bVII`.",
        hearSeq: [
          [53, 57, 60, 64],
          [55, 59, 62, 64],
          [57, 60, 64],
          [55, 59, 62, 64],
        ],
        hearSeqLabel: "Hear Fmaj7–G6–Am–G6",
        hearSeqMs: 1100,
      },
      {
        title: "Why So Serious (Dark Knight) · Dm Bb C Am Bb Dm C G",
        body: "Mostly D minor, but a major G chord in place of the expected Gm 'red herring' hints at C major, and the missing Gm/F leave two key centres — a cyclic, unsettled feel. Long held chords give a bed to build tension on. In Generate: `i bVI bVII v bVI i bVII IV` (plus a long-chord variant).",
        hearSeq: [
          [53, 57, 62],
          [53, 58, 62],
          [52, 55, 60],
          [52, 57, 60],
          [53, 58, 62],
          [53, 57, 62],
          [52, 55, 60],
          [50, 55, 59],
        ],
        hearSeqLabel: "Hear the 8-chord loop",
        hearSeqMs: 800,
      },
      {
        title: "He's a Pirate (Pirates of the Caribbean) · Dm Bb Am Dm Bb F C … A",
        body: "i – bVI – v – i – bVI – bIII – bVII … then a late V (A major). It avoids dominant-to-tonic for most of the theme, so the harmony circles instead of resolving, then pays off with the dominant at the end. 6/8 feel, loud marcato brass and an ostinato locked to the percussion. In Generate: `i bVI v i bVI bIII bVII V`.",
        hearSeq: [
          [57, 62, 65],
          [58, 62, 65],
          [57, 60, 64],
          [57, 62, 65],
          [58, 62, 65],
          [57, 60, 65],
          [55, 60, 64],
          [57, 61, 64],
        ],
        hearSeqLabel: "Hear the Pirates loop",
        hearSeqMs: 650,
      },
      {
        title: "Chevaliers de Sangreal (Da Vinci Code) · Dm F C Am",
        body: "i – bIII – bVII – v with each chord held for 2 bars (8 beats). Very slow harmonic rhythm lets the strings build a long, steady crescendo. In Generate: `i i bIII bIII bVII bVII v v`.",
        hearSeq: [
          [57, 62, 65],
          [57, 60, 65],
          [55, 60, 64],
          [57, 60, 64],
        ],
        hearSeqLabel: "Hear Dm–F–C–Am (slow)",
        hearSeqMs: 1800,
      },
      {
        title: "Now We Are Free (Gladiator) · D E F#m E",
        body: "I – II – iii – II: a major II chord (E over D) rises to iii and back — a Lydian-flavoured lift. Chord roots move up while the vocal melody moves down (contrary motion), so harmony and tune 'breathe' apart and together. In Generate: `I II iii II`.",
        hearSeq: [
          [57, 62, 66],
          [56, 59, 64],
          [57, 61, 66],
          [56, 59, 64],
        ],
        hearSeqLabel: "Hear D–E–F#m–E",
        hearSeqMs: 1100,
      },
      {
        title: "Man of Steel · Phrygian over a tonic pedal",
        body: "The 'Superman Heroic' theme sits on a tonic pedal with a rising perfect fifth (heroic, secure, hopeful); the sinister version uses the Phrygian mode, a minor scale with a flat 2nd. Generate's `i bII i bVII` gives you the Phrygian bII colour.",
        hearSeq: [[64], [65], [67], [69], [71], [72], [74], [76]],
        hearSeqLabel: "Hear E Phrygian scale",
        hearSeqMs: 300,
      },
      {
        title: "Pop-style loops (Lion King, Planet Earth II)",
        body: "Zimmer also writes in major with simple, singable loops: I – IV – I – vi – V (Lion King) and I – V – vi – IV – I – V – IV – IV (Planet Earth II main theme). Both are in Generate's cinematic major bank.",
      },
      {
        title: "Modal mixture",
        body: "Borrow chords from the parallel minor into a major key: bVI, bVII, bIII and iv. All-major progressions like I – bVI – bIII – bVII sound hopeful yet unfamiliar. Keep a common top note (a repeated pedal on the melody) to glue chords that are far apart.",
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
        body: "Track fills the focused track’s role. Band grows an ensemble and fills every MIDI track (+ Play Along). Song runs the shared Rust engine: form, progressions, instruments, arrangement, dynamics. Try the style Cinematic Ostinato in a minor key for a Hans Zimmer–style layered build (see Music theory → Hans Zimmer).",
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
