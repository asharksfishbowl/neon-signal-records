# oxisynth 0.1.0 — local patches

Upstream: https://github.com/PolyMeilex/oxisynth (LGPL-2.1, see `LICENSE`).

This copy is unmodified except for:

- `src/core/write/mod.rs`: added `Core::read_next_groups`, which renders a block
  with effects kept separate and returns each audio group's dry stereo frame plus
  the shared reverb/chorus return.
- `src/api/write.rs`: added the public `Synth::read_next_groups` wrapper.

Neon Signal Records uses this to route every MIDI channel (one per DAW track)
into its own mixer channel strip, so faders, pan, FX and sends apply per track.
