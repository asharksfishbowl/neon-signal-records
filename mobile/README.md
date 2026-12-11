# Neon Signal Records — Mobile

Standalone Android / iOS app that plays the Fishbowl **Am → F → C → G** demo progression.
No desktop DAW install required.

Built with [Capacitor](https://capacitorjs.com/) + Vite. Full compose / MIDI / bounce stays on the desktop builds.

## Develop (web preview)

```bash
# from repo root — render the bundled demo if missing
cargo run -p nsr-app --bin nsr-render --release -- mobile/public/audio/progression.wav

cd mobile
npm install
npm run dev
```

## Package

```bash
# Android APK → dist/NeonSignalRecords-0.1.1-android.apk
./scripts/package-android.sh

# iOS (macOS + Xcode) → dist/NeonSignalRecords-0.1.1-ios.zip
./scripts/package-ios.sh
```

On Linux, `package-ios.sh` emits an **Xcode project zip** you can open on a Mac to sign and install.
