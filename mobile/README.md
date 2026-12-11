# Neon Signal Records — Mobile DAW

Standalone **Android / iOS** session DAW (Capacitor + Web Audio). Mobile-friendly versions of the desktop views:

- **Session** — scene × track clip grid with launch
- **Arrangement** — timeline of scene regions
- **Clip editor** — steps, instrument, swing, follow actions
- **Generate** — classic presets + random-in-key band
- **Piano guide** — play/record into selected clip
- **Virtual Push** — 8×8 pad grid
- **Device rack** — gain / delay / reverb / pan / arm
- **Levels** — volume / mute / solo
- **Settings** — launch quantize, project name, about
- Bounce WAV · export/import JSON · add track/scene

Desktop still has FluidR3 SoundFont, hardware MIDI ports, and Push midir.

## Develop

```bash
cd mobile
npm install
npm run dev
```

## Package

```bash
NSR_VERSION=0.3.0 ./scripts/package-android.sh   # → dist/NeonSignalRecords-0.3.0-android.apk
NSR_VERSION=0.3.0 ./scripts/package-ios.sh       # → dist/NeonSignalRecords-0.3.0-ios.zip
```
