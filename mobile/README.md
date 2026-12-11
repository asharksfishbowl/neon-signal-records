# Neon Signal Records — Mobile DAW

Standalone **Android / iOS** session DAW (Capacitor + Web Audio). Mobile-friendly versions of the desktop views:

- **Session** — scene × track clip grid with launch
- **Arrangement** — timeline of scene regions
- **Clip editor** — steps, instrument, swing, follow actions
- **Generate** — desktop Roman-numeral theory banks, motif melodies, voice-led harmony, bass idioms, swing/holds/velocities, full style catalog, FluidR3 instruments
- **Piano guide** — play/record into selected clip
- **Virtual Push** — 8×8 pad grid
- **Device rack** — gain / delay / reverb / pan / arm
- **Levels** — volume / mute / solo
- **Settings** — Web MIDI controllers (USB/BT), FluidR3 GM SoundFont, launch quantize, about
- Bounce WAV · export/import JSON · add track/scene

MIDI controllers connect in Settings (Web MIDI). Pad notes 36–99 can map to Session clips. FluidR3 GM is **packaged into the APK/iOS build** (same file as desktop) so Generate works offline with real instruments — no runtime download.

## Develop

```bash
cd mobile
npm install
npm run dev
```

## Package

```bash
NSR_VERSION=0.3.9 ./scripts/package-android.sh   # → dist/NeonSignalRecords-0.3.9-android.apk
NSR_VERSION=0.3.9 ./scripts/package-ios.sh       # → dist/NeonSignalRecords-0.3.9-ios.zip
```

