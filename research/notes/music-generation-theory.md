# Music theory behind Generate and Random Song

Code: `crates/nsr-ui/src/panels/generate_theory.rs` (theory toolkit) and
`generate_song.rs` (song forms and arrangement).

## Feel: swing, velocity, note length

Clips now carry per-step **velocities**, per-step **holds** (gate length in steps,
so rests inside a gate sustain the note) and a clip **swing**.

Swing is MPC-style: the second unit of each pair starts at `swing %` of the pair.
50 % is straight and 66 % is a triplet feel. Typical settings:

| Style | Swing | Unit |
|---|---|---|
| Techno, trap, drill, DnB | 50 % | 16ths |
| House | 52 % (deep house 55 %) | 16ths |
| Funk | 54 % (G-funk 56 %) | 16ths |
| Afrobeats / amapiano | 55–56 % | 16ths |
| Reggae one-drop | 56 % | 16ths |
| Boom-bap | 58 % | 16ths |
| UK garage | 59 % | 16ths |
| Neo-soul | 60 % | 16ths |
| Jazz swing | 65 % (bebop 62 %) | 8ths |
| Blues shuffle | 66 % | 8ths |

Swing only delays the off-beat subdivisions. Kick and snare on the main beats
stay tight, which is how drummers and groove templates behave.

Drum velocities use the common three-level hat accent: about 100 on quarters,
84 on 8th off-beats and 62 on 16ths. Kicks on 1 and 3 get about 118, backbeat
snares or claps about 108, and ghost snares 35–50. Everything gets a ±5 random
humanize.

Fills replace the last half or last quarter bar with snare and tom figures that
crescendo into the next section. Builds double the snare rate each quarter of the
section and ramp velocity from about 55 to 120.

## Harmony

- **Progression banks per genre** are written in Roman numerals relative to the
  tonic, e.g. `i bVI bIII bVII`, `ii7 V7 Imaj7 VI7`, or the 12-bar blues
  `I7 I7 I7 I7 IV7 IV7 I7 I7 V7 IV7 I7 V7`. Accidentals give **borrowed chords**
  (`bVII` and `iv` in major, `V7` in minor, `bII` Phrygian/Neapolitan color).
- **Extended qualities**: sus2/sus4, 6, add9, maj7/9, m7/m9, 7/9/13, m7b5, dim7,
  7b9 and 7sus4.
- **Voice leading**: each chord tries every inversion in a register window and keeps
  the voicing with the least total motion from the previous chord, with a pull
  toward the center of the range. Five-note chords drop the fifth.
- **Comping by genre**:
  - whole-note pads (ambient, trap, synthwave)
  - off-beat skanks (reggae) and off-beat stabs (house drops)
  - Charleston and other jazz comps
  - bossa and montuno syncopations
  - 8th-note power chords (rock, metal)
  - boom-chick (country)
  - Alberti figures (classical)

## Melody

Melodies are built from **motifs**, not random notes:

- A one-bar rhythm motif is drawn with weights: downbeats > 8th off-beats > 16ths.
  The 16th weight goes up for syncopated genres (hip-hop, funk, afro, latin, R&B).
- Phrases follow **A A′ B A-cadence**. A′ keeps A's rhythm and re-fits its contour to
  the new chord. B brings contrast. The cadence bar ends on a held root or third.
- **Chord tones on strong beats**. Weak beats move mostly **by step** through the
  chord-scale: chord tones plus key-scale tones that aren't avoid notes (a half step
  above a chord tone).
- **Leap recovery**: after a leap larger than a major third, the next move steps
  back the other way.
- Pentatonic passing tones for pop, afro, country, reggae and trap hooks; blues
  scale for blues.
- Register and density depend on the section: verses are lower and sparser,
  choruses higher and hookier, solos dense.

## Bass

Each genre has its own idiom, tied to the chord root and the next chord:

- walking quarters for jazz (root, chord tone, 5th, chromatic approach)
- the boogie line for blues (1 3 5 6 ♭7 6 5 3)
- tumbao-style anticipation for latin
- octave pops and dead-note 16ths for funk
- long 808 holds for trap
- driving 8ths for rock and synthwave
- off-beat bass for house drops
- the one-drop space-on-1 line for reggae

At high energy the bass adds a pickup or approach note into the next chord.

## Song forms (Random Song)

| Genre | Form |
|---|---|
| Pop, R&B, funk, afro, latin, reggae, country | Intro 4 · Verse 8 · Chorus 8 · Verse 8 · Chorus 8 · Bridge 8 · Chorus 8 · Outro 4 |
| Rock / metal | same, with a Solo instead of the Bridge |
| EDM | Intro 8 · Build 8 · Drop 16 · Breakdown 8 · Build 8 · Drop 16 · Outro 8 |
| Synthwave | Intro 8 · Verse/Chorus ×2 · Breakdown 8 · Chorus 8 · Outro 8 |
| Hip-hop / trap | Intro 4 · Hook 8 · Verse 16 · Hook 8 · Verse 16 · Hook 8 · Outro 4 |
| Jazz / bossa | Intro 4 · A 8 · A 8 · B 8 · A 8 · Outro 4 (AABA) |
| Blues | Intro 4 · Head 12 · Solo 12 · Head 12 · Outro 4 |
| Ambient | Intro 8 · A 16 · B 16 · A 16 · Outro 8 |
| World / classical | Intro 4 · A 8 · B 8 · A 8 · B 8 · Outro 4 |

Each unique section becomes a scene with its own progression: verse-type sections
use the verse progression, chorus-type the chorus progression (always different
from the verse), bridge/breakdown a contrasting progression, and the outro ends on
the tonic.

Energy decides which parts play:

- intros and outros: pads plus light or no drums
- builds: a riser, no bass
- breakdowns: no drums
- choruses and drops: everything, with a crash on the downbeat

Sections are laid out on the Arrangement in song order, and Arrangement playback
starts each region from its first step.
