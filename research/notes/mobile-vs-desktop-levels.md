# Mobile vs Mac: why Generate sounded different

## Level bug (fixed)

Desktop clip velocity scaling (`ClipFeel::velocity_scale`):

```text
step = midi_velocity / 100     // 100 = unity
sf_amp = preset.gain * 1.15 * step
MIDI out = sf_amp * 127
```

Mobile was doing `midi / 127` and `× 1.05`, which under-drove FluidR3 by ~24 MIDI
velocity steps on a typical Generate note (vel 96, piano gain ≈ 0.6). That is an
instrument **base level** mismatch, not a master-fader issue.

Fix: `mobile/src/audio/instrumentGains.ts` `sfVelocityFromGain` / `sfVelocityForProgram`
now mirrors the desktop formula (including the synth-bass 36–39 ×1.12 bump).

## Architectural difference that remains

| | Desktop (Mac) | Mobile |
| --- | --- | --- |
| SoundFont | oxisynth **multi-out** → per-track mixer | js-synthesizer **stereo mix** |
| Track fader | Linear gain **after** SF | Approximated inside MIDI velocity |
| Bass | FreePats **sampled** bass for programs 32–35 | FluidR3 GM bass (same gain table) |
| Generate theory | Full `generate_theory.rs` (~2k lines) | Thinner `generateTheory.ts` (~500 lines) |

So even with matched velocities, bass timbre and some Generate patterns can still
differ. Master at unity is correct (Ableton-style); do not use it to paper over
preset/velocity bugs.

## How to re-check

1. Generate the same style/seed on Mac and mobile with FluidR3 on.
2. Solo one melodic track — levels should feel in the same ballpark.
3. Re-run `./scripts/check-instrument-levels.sh --write` after gain table changes
   (rewrites both Rust and `instrumentGains.ts` helpers).
