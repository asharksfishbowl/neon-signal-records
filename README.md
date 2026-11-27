# Neon Signal Records

Desktop music creation + teaching tool for the **Neon Signal Records** synthwave & soundtrack label.

Built in Rust with an Ableton-inspired **Session View** (original Neon Signal product — not a clone or pirate of Ableton Live).

## Crates

| Crate | Role |
|-------|------|
| `nsr-core` | Project model: tracks, clips, scenes, instruments, plugins |
| `nsr-audio` | Engine: clock, mixer, record buffer, sine/saw synth stubs |
| `nsr-midi` | MIDI I/O + Push 2/3 device layer (trait + stub) |
| `nsr-plugins` | Plugin host API + simple DSP plugin stubs |
| `nsr-collab` | Share/collab stubs (JSON export, invite placeholder) |
| `nsr-ui` | egui Session View, Arrangement stub, Device rack, Browser, Teach mode |
| `nsr-app` | Binary entrypoint |

## Run

```bash
cargo run -p nsr-app
```

Bounce the demo Am→F→C→G progression to a WAV (no audio device needed):

```bash
cargo run -p nsr-app --bin nsr-render -- neon-signal-progression.wav
```

Check the workspace:

```bash
cargo check
```

## Features

- Session grid (scenes × tracks) with launchable clips
- **Progression track** — demo Am → F → C → G arpeggios across Intro / Drive / Chorus / Breakdown
- **Add / remove tracks** and **create / assign instruments** from the browser
- **MIDI clip editor** — right-click a clip (or double-click empty) to edit steps, length, name
- **Session sequencer** — launched clips step MIDI note patterns (sine/saw/drum stubs) in tempo
- Transport: play / stop / record / tempo
- Device rack with instrument picker + built-in FX stubs
- Teach mode lesson steps for music production
- **Virtual Push** 8×8 pad grid (row→scene, col→track)
- Push Connect: midir hardware backend with stub fallback
- JSON project export for sharing (`nsr-collab`)

## Research

See [`research/`](research/) for clean-room Ableton Live interoperability notes (ALS / Push protocols) using [rea](https://github.com/morluto/rea) as agent RE tooling. No proprietary binaries.

## License

MIT — see [LICENSE](LICENSE).
