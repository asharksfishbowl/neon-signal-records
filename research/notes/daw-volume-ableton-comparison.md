# How Ableton (and peers) handle volume vs Neon Signal

Research snapshot for the “everything is too quiet” pass.

## Ableton Live (and common DAW practice)

Sources: [Ableton Mixing manual](https://www.ableton.com/en/manual/mixing/),
[ELXR gain staging](https://elxr.net/guides/gain-staging-ableton/),
[TouchDAW gain staging](https://touchdaw.com/blog/gain-staging/),
Ableton forum (Simpler/Operator defaults −12 dB).

| Stage | Ableton / typical DAW | Why |
| --- | --- | --- |
| Instrument / clip gain | Often defaults around **−12 dB** (Simpler, Operator) | Safety for chords + stacked pads |
| Track fader | **0 dB unity** by default | Faders are mix *balance*, not emergency trim |
| Internal bus | **32-bit float** — “into the red” does **not** clip | Only physical outs / export clip at 0 dBFS |
| Per-track limiter | **None** by default | Limiting while mixing hides problems |
| Master fader | **0 dB unity** | Don’t fix gain staging with the master |
| Working peaks | Tracks **−12…−6 dBFS**; master ~**−6 dBFS** before mastering | Headroom for bus processing / export |
| Final limiter | Optional, **last** on master / export | Catch peaks; don’t squash the whole mix |

FL Studio / Logic agree on the same split: **source/clip gain** sets inherent loudness; **faders** balance; **master** stays near unity; only the DAC/export cares about 0 dBFS.

## What Neon Signal was doing (too quiet)

1. Instrument preset gains calibrated so a single voice peaked near **−12 dBFS** *through* an attenuated path.
2. **Master default 0.85** (−1.4 dB) on top of that.
3. **Soft-knee on every track** (knee 0.85) *and* on the master (knee 0.7 ≈ −3 dBFS).

That is the opposite of Ableton’s float-bus mindset: we were limiting early and often, so Generate bands and live playing never got near a competitive listening level.

## Target alignment

1. Track faders default **1.0** (already).
2. Master default **1.0** (unity, like Ableton Main).
3. **Linear** per-track path (float-style); no per-track soft-knee.
4. Master soft-knee only near full scale (DAC/export protection).
5. Recalibrate instrument peaks toward **≈ −6 dBFS** at those defaults — the loud end of Ableton’s recommended clip/instrument working range, so a solo voice feels present and a full band still has master headroom before the output knee.
