# Neon Signal Records — Mobile DAW

Standalone **Android / iOS** session DAW (Capacitor + Web Audio). Mobile-friendly versions of the desktop views:

- **Session** — scene × track clip grid with launch
- **Arrangement** — timeline of scene regions
- **Clip editor** — steps, instrument, swing, follow actions
- **Generate** — **Random Song uses the exact Mac engine** (`nsr-generate` Rust → WASM). Each genre has its own progression bank; phrase length follows the style (2-bar trap and reggae vamps, 8-bar classical periods, 12-bar blues), and most band songs have a section on five to seven chord roots. Chopin, Moonlight, Bagatelle, Sonata, Minuet and similar styles write complete classical forms. Track/band still use the TS voicing path; FluidR3 playback matches desktop gains. Concert timpani plays GM program 47 on cadences.
- **Music theory** — pitch through form, catchy-song craft, film scoring and a Hans Zimmer breakdown, band roles (Hear notes and chord progressions on FluidR3 piano)
- **How it works** — tutorial for Session, Arrangement, Generate, Piano/Push, Devices/Levels, Files, Settings
- **Piano guide** — play/record into selected clip
- **Virtual Push** — 8×8 pad grid
- **Device rack** — gain / delay / reverb / pan / arm
- **Levels** — volume / mute / solo
- **Settings** — Web MIDI controllers (USB/BT), FluidR3 GM SoundFont, launch quantize, about
- Bounce WAV · export/import JSON · add track/scene
- **Screen-off playback** — Session/Arr Play keeps going when the display sleeps (iOS `audio` background mode + Android partial wake lock; do not force-stop the app)

MIDI controllers connect in Settings (Web MIDI). Pad notes 36–99 can map to Session clips. FluidR3 GM is **packaged into the APK/iOS build** (same file as desktop) so Generate works offline with real instruments — no runtime download.

## Develop

```bash
cd mobile
npm install
npm run dev
```

### Rebuild Mac Generate WASM

After changing `crates/nsr-generate` (styles / theory / song):

```bash
./scripts/build-generate-wasm.sh
```

This writes `mobile/src/wasm/nsr-generate/` (committed so mobile builds without a Rust toolchain).

## Package

```bash
NSR_VERSION=0.3.10 ./scripts/package-android.sh   # → dist/NeonSignalRecords-0.3.10-android.apk
NSR_VERSION=0.3.10 ./scripts/package-ios.sh       # → dist/NeonSignalRecords-0.3.10-ios.zip
```

Android release APKs are signed with the **stable** keystore at
`packaging/android/nsr-sideload.jks` so GitHub updates install over the previous
build. If you still see “App not installed”, uninstall the copy that was signed
with an older ephemeral CI key **once**, then install the new APK — later updates
should not need that again. See [`packaging/android/README.md`](../packaging/android/README.md).

