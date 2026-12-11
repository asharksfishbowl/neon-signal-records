# Research — Ableton Live interoperability (clean-room)

This folder documents **planned interoperability research** for Neon Signal Records: understanding session clips, Push MIDI mappings, and device-rack concepts so Neon Signal can offer compatible layers for users who also work in Ableton Live.

## Tooling: `rea`

Use **[rea](https://github.com/morluto/rea)** as agent-oriented reverse-engineering tooling when investigating public/documentable surface areas of ALS project structures and Push-facing MIDI/SysEx protocols.

Goals:

- Map **documented and observable** behaviors (MIDI note grids, clock, clip launch semantics) into Neon Signal’s own model (`nsr-core`, `nsr-midi`).
- Produce **clean-room** notes and adapters — never redistribute Ableton proprietary binaries, firmware dumps, cracked software, or copyrighted assets.
- Prefer public specs, MIDI Monitor captures from *your own* licensed hardware, and community-documented protocol outlines.

## Rules of engagement

| Do | Don’t |
|----|-------|
| Capture MIDI from hardware you own | Include Ableton Live installers or cracked builds |
| Document message formats you observe | Copy proprietary source or encrypted pack contents |
| Implement original Neon Signal adapters | Ship Ableton trademarks as product identity |
| Cite open research / RFCs / MIDI specs | Claim binary compatibility without verification |

## Docs in this folder

- [`ableton-interop.md`](ableton-interop.md) — research plan: session clips, Push MIDI mapping, device racks → Neon Signal compatibility layers.
- [`notes/push-midi-mapping.md`](notes/push-midi-mapping.md) — pad note map, session wiring, Virtual Push, capture checklist.
- [`notes/mixing-and-gain-staging.md`](notes/mixing-and-gain-staging.md) — how DAWs structure channel strips and gain staging; the per-track mixer fix.
- [`notes/music-generation-theory.md`](notes/music-generation-theory.md) — swing, velocity, progressions, voice leading, motifs, bass idioms and song forms used by Generate / Random Song.
- [`notes/classical-orchestral-techniques.md`](notes/classical-orchestral-techniques.md) — glossary for the Classical & Orchestral styles: arpeggio types, ostinato, dynamics (crescendo, terraced), cadences, forms, timpani tuning.

## Related crates

- `nsr-midi` — `PushDevice` trait + `PushStub` (pad grid / notes)
- `nsr-core` — Session View project model (scenes × tracks × clips)
- `nsr-plugins` — device rack host API (original DSP stubs)
