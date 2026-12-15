# Mobile vs Mac: why Generate sounded different

## Level bugs (fixed)

1. **Velocity scale** — Desktop: `midi/100 × 1.15`. Mobile was `/127 × 1.05`
   (~−3 dB into FluidR3). Fixed in `instrumentGains.ts`.
2. **SF engine gain** — Desktop oxisynth `gain: 0.85`. Mobile js-synthesizer
   default ~0.5 (~−4.6 dB). Fixed: `setGain(0.85)` in `soundfont.ts`.
3. **SF bus lift** — Desktop `SF_TRACK_GAIN = 1.8` into the mixer. Mobile had
   none (~−5.1 dB). Fixed: GainNode ×1.8 between FluidSynth and master.
4. **Kit / program IDs** — Style kits + `kit-*` now use drum channel 10; organ /
   clav / reed short-ids match desktop GM programs.

Together (2)+(3) recover ~10 dB of missing instrument bus level — not master.

## Architectural difference that remains

| | Desktop (Mac) | Mobile |
| --- | --- | --- |
| SoundFont | oxisynth **multi-out** → per-track mixer | js-synthesizer **stereo mix** |
| Track fader | Linear gain **after** SF | Approximated inside MIDI velocity |
| Bass | FreePats **sampled** bass for programs 32–35 | FluidR3 GM bass (same gain table) |
| Generate theory | Full `generate_theory.rs` (~2k lines) | Thinner `generateTheory.ts` (~500 lines) |

Bass timbre and some Generate patterns can still differ. Master at unity is correct;
do not use it to paper over preset/bus bugs.

## How to re-check

1. Generate the same style/seed on Mac and mobile with FluidR3 on.
2. Solo one melodic track — levels should feel in the same ballpark.
3. Re-run `./scripts/check-instrument-levels.sh --write` after gain table changes.