# Neon Signal Records — Mobile DAW

Standalone **Android / iOS** session DAW (Capacitor + Web Audio). Mobile-friendly versions of the desktop views:

- **Session** — scene × track clip grid with launch
- **Arrangement** — timeline of scene regions
- **Clip editor** — steps, instrument, swing, follow actions
- **Generate** — desktop Roman-numeral theory banks, full world style catalog, genre-aware instruments
- **Piano guide** — play/record into selected clip
- **Virtual Push** — 8×8 pad grid
- **Device rack** — gain / delay / reverb / pan / arm
- **Levels** — volume / mute / solo
- **Settings** — launch quantize, optional FluidR3 GM SoundFont (real instruments), about
- Bounce WAV · export/import JSON · add track/scene

Desktop still has hardware MIDI ports and Push midir. Mobile can enable the same FluidR3 SoundFont from Settings.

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
