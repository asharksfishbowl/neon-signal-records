# Neon Signal Records — Mobile DAW

Standalone **Android / iOS** session DAW (Capacitor + Web Audio). Same core workflow as the desktop app:

- Session grid (scenes × tracks) with clip launch
- Transport (play / stop / tempo / master)
- Clip step editor + instrument picker
- Levels (volume / mute / solo)
- Bounce to WAV
- Add track / scene, reset demo (Am → F → C → G)

No desktop install required. Desktop still has richer SoundFont / MIDI hardware / Push support.

## Develop

```bash
cd mobile
npm install
npm run dev
```

## Package

```bash
./scripts/package-android.sh   # → dist/NeonSignalRecords-*-android.apk
./scripts/package-ios.sh       # → dist/NeonSignalRecords-*-ios.zip
```

Set `NSR_VERSION=0.2.1` (default in scripts may still say 0.1.1 — export the version you want).
