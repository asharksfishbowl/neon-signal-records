# Neon Signal Records

Desktop music creation + teaching tool for the **Neon Signal Records** synthwave & soundtrack label.

Built in Rust with an Ableton-inspired **Session View** (original Neon Signal product — not a clone or pirate of Ableton Live).

Cross-platform desktop DAW: **macOS**, **Windows**, and **Linux** (via `eframe` / `cpal` / `midir`).

Standalone **Android** / **iOS** session DAW apps ship from `mobile/` (Capacitor) — Session grid, clip editor, levels, and WAV bounce on-device with no desktop install required.

## Crates

| Crate | Role |
|-------|------|
| `nsr-core` | Project model: tracks, clips, scenes, instruments, plugins |
| `nsr-audio` | Engine: clock, mixer, record buffer, sine/saw synth stubs |
| `nsr-midi` | Native MIDI I/O (any controller via midir) + Push 2/3 adapters |
| `nsr-plugins` | Plugin host API + simple DSP plugin stubs |
| `nsr-collab` | Share/collab stubs (JSON export, invite placeholder) |
| `nsr-ui` | egui desktop UI: Session, Arrangement, clip editor, Generate, Mixer, Keys, Pads, Devices |
| `nsr-app` | Binary entrypoint (`nsr-app`) + offline bounce (`nsr-render`) |

## Prerequisites

Install a recent [Rust stable](https://rustup.rs/) toolchain (`rust-toolchain.toml` pins `stable`).

### macOS

```bash
xcode-select --install   # if needed for clang / SDK
# Rust:
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Audio uses Core Audio through `cpal`; MIDI uses CoreMIDI through `midir`. No extra brew packages required for a basic build.

### Windows

1. Install [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with the **Desktop development with C++** workload (MSVC + Windows SDK).
2. Install Rust with the `x86_64-pc-windows-msvc` default host from [rustup.rs](https://rustup.rs/).

Audio uses WASAPI through `cpal`; MIDI uses WinMM through `midir`.

### Linux

You need ALSA and X11/Wayland OpenGL headers to link the desktop binary:

```bash
# Debian / Ubuntu
sudo apt-get install -y \
  build-essential pkg-config \
  libasound2-dev libxkbcommon-dev libxkbcommon-x11-0 \
  libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libx11-dev libxi-dev libgl1-mesa-dev
```

`nsr-render` (offline WAV bounce) only needs a Rust toolchain — no audio device or GUI libs at runtime.

## Run

```bash
cargo run -p nsr-app
```

Bounce the demo Am→F→C→G progression to a WAV (works on every OS, no sound card required):

```bash
cargo run -p nsr-app --bin nsr-render -- neon-signal-progression.wav
```

Then open the WAV with QuickTime / Music (macOS), Windows Media Player, VLC, etc.

Check the workspace:

```bash
cargo test --workspace
cargo build -p nsr-app --bins
```

## Downloads / packaging

GitHub Releases ship desktop + mobile builds:

https://github.com/asharksfishbowl/neon-signal-records/releases

### Build locally

Product version comes from **macOS** `packaging/macos/Info.plist` (override with `NSR_VERSION`).
Every package script syncs Cargo, Settings, Android, and iOS to that version.

```bash
# Desktop
./scripts/package-macos.sh          # → dist/NeonSignalRecords-*-macos.dmg
./scripts/package-linux.sh          # → dist/NeonSignalRecords-*-linux-x86_64.tar.gz
.\scripts\package-windows.ps1       # → dist/NeonSignalRecords-*-windows-x64.zip

# Mobile DAW (Session / Arrangement / Generate / Piano / Push / Devices / Levels)
./scripts/package-android.sh        # → dist/NeonSignalRecords-*-android.apk
./scripts/package-ios.sh            # → dist/NeonSignalRecords-*-ios.zip (Xcode on macOS)
```

See [`mobile/README.md`](mobile/README.md) for the Capacitor mobile DAW.

FluidR3 (~148 MB) is downloaded into `assets/soundfonts/` during desktop packaging if missing.
Packaged desktop apps resolve assets from the bundle (or `NSR_ASSETS_DIR`). macOS desktop
builds are ad-hoc codesigned; Apple Developer ID / notarization is not included yet.
iOS packages need your Apple team signing for device install.

### Publish a release (CI)

Every push to **`main`** runs `.github/workflows/release.yml`:

1. Reads the product version from `packaging/macos/Info.plist`
2. If that version was already published, auto-bumps the patch (e.g. `0.3.17` → `0.3.18`)
3. Syncs Cargo / mobile / Android / iOS, commits `chore: release vX.Y.Z [skip release]`
4. Builds macOS / Windows / Linux / Android / iOS and publishes a GitHub Release

Put `[skip release]` in a commit message to push without packaging.
You can also run **Release** manually from the Actions tab (`workflow_dispatch`).

## CI

GitHub Actions builds and tests on **ubuntu-latest**, **macos-latest**, and **windows-latest** (see `.github/workflows/ci.yml`).

## Features

- Session grid (scenes × tracks) with launchable clips
- **Progression track** — demo Am → F → C → G arpeggios across Intro / Drive / Chorus / Breakdown
- **Add / remove tracks** and **create / assign instruments** from the browser
- **Clip editor** — piano roll in the bottom dock: draw, move, resize and duplicate notes, edit velocity, fold to used pitches, double or halve the loop. Hold Shift while dragging the loop end to stretch the notes
- **Arrangement editing** — drag regions to move them, drag an edge to trim, Shift-drag an edge to time-stretch; Split (Cmd/Ctrl+E), Duplicate (Cmd/Ctrl+D), Delete, Undo/Redo
- **Zoom** — Cmd/Ctrl+scroll or drag the ruler in both editors; Fit shows the whole song
- **Responsive desktop layout** — one top bar, Session or Arrangement in the middle, a collapsible Devices strip, then Keys and Pads on the bottom
- **Track octave** — each track can move up or down by octaves. Written notes stay put, and drum kits keep their drum notes
- **Generate songs** — 300+ styles with their own forms, grooves and progressions. Most band songs have a section on five to seven different chord roots, and later choruses vary the tune
- **Generate one track** — writes a part that follows the song's chords, scenes, and form, and keeps the instrument already on that track
- **Metal guitars** — high-gain guitars sit in 7-string and 8-string range, with short palm-muted chugs and a heavier amp chain
- **Composed classical pieces** — bagatelle (rondo), moonlight-style adagio, nocturne, waltz, prelude, impromptu, sonata, minuet and rondo, each with its full form, key changes, dynamics and a coda
- **Session sequencer** — launched clips step MIDI note patterns (sine/saw/drum stubs) in tempo
- Transport: play / stop / record / tempo
- Device rack with instrument picker + built-in FX stubs
- **Levels** — per-track + master faders (wired into the realtime mixer)
- **Settings** — Audio / MIDI / Push / Interface / About (buffer + latency; Check for updates reads GitHub `releases/latest` and can download the installer)
- **Report** — always-available status-bar / mobile top-bar button; optional window screenshot saved to Downloads, then a prefilled GitHub issue
- **Auto update check** — desktop + mobile poll `releases/latest` on launch (and when the mobile app returns to foreground)
- **Low-latency audio** — requests 128-frame buffers via cpal / Core Audio
- **Grand Piano** + Neon Rhodes (polyphonic additive keys)
- Device rack FX: Gain, Soft Clip, Delay, **Reverb**, **Chorus**
- **Any MIDI controller** — port picker + Connect (native midir: CoreMIDI / WinMM / ALSA)
- Live notes play the selected or armed track’s instrument
- Optional pad notes (36–99) → Session clip launch
- **Virtual Push** 8×8 pad grid (row→scene, col→track)
- Push Connect: midir hardware backend with stub fallback
- JSON project export for sharing (`nsr-collab`)
- Offline WAV bounce (`nsr-render`) for headless / CI listening

## Research

See [`research/`](research/) for clean-room Ableton Live interoperability notes (ALS / Push protocols) using [rea](https://github.com/morluto/rea) as agent RE tooling. No proprietary binaries.

## Support

Optional: [GitHub Sponsors](https://github.com/sponsors/asharksfishbowl). The apps and site also link **View on GitHub** / **Donate / Sponsor** from Settings → About (and the Music download block on asharksfishbowl.com). MIT license either way.

## License

MIT — see [LICENSE](LICENSE).

Bundled third-party samples:

- FluidR3 GM SoundFont — MIT ([packaging/licenses/FluidR3-MIT.txt](packaging/licenses/FluidR3-MIT.txt))
- FreePats Electric Bass YR — CC0 ([packaging/licenses/FreePats-Bass-CC0.txt](packaging/licenses/FreePats-Bass-CC0.txt))
- oxisynth — LGPL-2.1, vendored with a small multi-output patch ([vendor/oxisynth/PATCHES.md](vendor/oxisynth/PATCHES.md))
