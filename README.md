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

Check the workspace:

```bash
cargo check
```

## Features (starter)

- Session grid (scenes × tracks) with launchable clips
- Transport: play / stop / record / tempo
- Device + browser panel with preset instruments
- Teach mode lesson steps for music production
- Push device connection status (Disconnected stub + Connect)

## Research

See [`research/`](research/) for clean-room Ableton Live interoperability notes (ALS / Push protocols) using [rea](https://github.com/morluto/rea) as agent RE tooling. No proprietary binaries.

## License

MIT — see [LICENSE](LICENSE).
