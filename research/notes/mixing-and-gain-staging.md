# How DAWs balance a mix — and how Neon Signal does it

Notes behind the mixer rewrite (track switching used to change the mix).

## What mainstream DAWs have in common

Ableton Live, Logic, FL Studio, Bitwig, Reaper and Pro Tools differ in UI, but the
signal path for an instrument track is effectively the same:

1. **Instrument output** (pre-fader). Multi-timbral instruments (Kontakt, Battery,
   General MIDI/SoundFont players) expose **multi-outs** so each part lands on its
   own mixer channel instead of one shared stereo bus.
2. **Insert FX** (EQ, compression, saturation…) in rack order.
3. **Channel fader** (gain) and **pan** (pan law; constant-power keeps perceived
   loudness steady as a sound moves across the stereo field).
4. **Sends** to return/aux buses (reverb, delay), usually post-fader so the wet
   level follows the fader.
5. **Master bus** with plenty of headroom, then an optional limiter as the very
   last stage to catch peaks.

Key consequence: **selecting, focusing or arming a track is UI state**. It never
changes another track's tone, pan or level. Only that channel's own controls do.

## Gain-staging rules of thumb

- Keep individual tracks well below full scale (roughly −18 to −12 dBFS average,
  peaks around −6 dBFS) so summing many tracks doesn't overload the master.
- Leave about 3–6 dB of headroom on the master before any limiting. A limiter
  should catch transients, not squash the whole mix.
- Any per-channel safety clipper must be **linear below its threshold**. Otherwise
  it changes level the moment it engages, and the relative balance shifts.
- A fader should scale the signal proportionally. Mapping the fader to a narrow
  range (e.g. "70–100 %") makes some tracks barely respond to their faders.

## What was wrong in Neon Signal

All SoundFont instruments (piano, keys, strings, leads, pads, GM drums) rendered
through **one shared synth bus**, which was mixed in after the master limiter:

- The **selected track's pan** was applied to the whole SoundFont bus. Selecting a
  hard-panned track moved every SoundFont track with it.
- The **selected track's tone dials** (brightness / cutoff / resonance) drove a
  filter over the whole bus. Selecting a dark-toned track darkened everything.
- The bus **bypassed track FX, sends and the master limiter**, so SoundFont tracks
  and sampled or synth tracks were balanced differently.
- Faders on SoundFont tracks were mapped to MIDI CC7 between 70 % and 100 %, so
  pulling a fader down barely changed the level.
- The per-track ceiling jumped from linear to `tanh` at 0.85, which caused a level
  drop and distortion exactly when a track got loud.

## The fix (DAW-style channel strips)

- **Multi-out SoundFont.** oxisynth is vendored with a small patch
  (`vendor/oxisynth/PATCHES.md`) that renders each MIDI channel to its own output
  group. Each track's channel is added to that track's mixer input pre-fader,
  exactly like sampled bass or the synths.
- **Every track keeps its own tone filter.** The UI syncs instrument dials for every
  track each frame, not just the selected one.
- **Pan, fader, FX and sends** now apply per track for all instrument types. CC7
  only gates muted tracks, so their reverb send also goes silent.
- **Shared reverb as a return.** The SoundFont's built-in reverb is summed
  pre-master like a send/return bus, so it shares master gain and limiting.
- **Ableton-style float summing.** Tracks stay linear (no per-track soft-knee).
  The master applies a soft knee only near full scale (≈ −0.7 dBFS → 0.995
  ceiling) so the DAC/export is protected without squashing the mix. See
  `daw-volume-ableton-comparison.md`. A unit test checks that changing one fader
  can't move another track's level.

Offline bounces (`render.rs`) use the same path, so what you hear is what you export.
