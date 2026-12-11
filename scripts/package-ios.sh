#!/usr/bin/env bash
# Build Neon Signal Records iOS package.
# On macOS + Xcode: unsigned IPA-style zip. On Linux: Xcode project zip for signing on a Mac.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
MOBILE="$ROOT/mobile"
OUT_DIR="$ROOT/dist"
DERIVED="$ROOT/target/ios-derived"

# shellcheck source=package-common.sh
source "$ROOT/scripts/package-common.sh"

VERSION="$(nsr_version "$ROOT")"
nsr_sync_versions "$ROOT" "$VERSION"
echo "==> Product version $VERSION (from macOS Info.plist / NSR_VERSION)"
OUT_ZIP="$OUT_DIR/NeonSignalRecords-${VERSION}-ios.zip"

mkdir -p "$OUT_DIR"

echo "==> Bundle FluidR3 SoundFont into mobile web assets"
ensure_mobile_soundfont "$ROOT" >/dev/null

echo "==> npm install / vite build / cap sync"
cd "$MOBILE"
npm ci --prefer-offline 2>/dev/null || npm install
npm run build
npx cap sync ios

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "==> no Xcode here — packaging iOS project source for Mac signing"
  STAGE="$ROOT/target/ios-src-stage"
  rm -rf "$STAGE"
  mkdir -p "$STAGE/ios"
  cp -a "$MOBILE/ios/." "$STAGE/ios/"
  rm -rf "$STAGE/ios/App/Pods" "$STAGE/ios/App/build" "$STAGE/ios/App/DerivedData"
  # Fresh web assets for Xcode
  rm -rf "$STAGE/ios/App/App/public"
  mkdir -p "$STAGE/ios/App/App/public"
  cp -a "$MOBILE/dist/." "$STAGE/ios/App/App/public/"
  cat >"$STAGE/README-iOS.txt" <<EOF
Neon Signal Records ${VERSION} — iOS (build on macOS)

1. Install Xcode + CocoaPods
2. Copy the ios/ folder into a checkout of neon-signal-records/mobile/ (or open as-is)
3. cd ios/App && pod install
4. open App.xcworkspace
5. Select your Team under Signing & Capabilities
6. Run on a device / Archive for distribution

Standalone mobile DAW (Session, Arrangement, Generate, Piano, Push, Devices, Levels). No desktop install required.
EOF
  (
    cd "$STAGE"
    zip -qr "$OUT_ZIP" ios README-iOS.txt
  )
  ls -lah "$OUT_ZIP"
  echo "iOS project package ready: $OUT_ZIP"
  exit 0
fi

echo "==> xcodebuild (iphoneos, unsigned archive for sideload tooling)"
cd "$MOBILE/ios/App"
if [[ -f Podfile ]]; then
  pod install
fi
VERSION_CODE="$(nsr_version_code "$VERSION")"
xcodebuild \
  -workspace App.xcworkspace \
  -scheme App \
  -configuration Release \
  -sdk iphoneos \
  -derivedDataPath "$DERIVED" \
  MARKETING_VERSION="$VERSION" \
  CURRENT_PROJECT_VERSION="$VERSION_CODE" \
  CODE_SIGNING_ALLOWED=NO \
  CODE_SIGNING_REQUIRED=NO \
  CODE_SIGN_IDENTITY="" \
  build

APP_PATH=$(find "$DERIVED" -type d -name 'App.app' | head -n1)
if [[ -z "${APP_PATH:-}" || ! -d "$APP_PATH" ]]; then
  echo "error: App.app not found under $DERIVED" >&2
  exit 1
fi

STAGE="$ROOT/target/ios-stage"
rm -rf "$STAGE"
mkdir -p "$STAGE/Payload"
cp -R "$APP_PATH" "$STAGE/Payload/NeonSignalRecords.app"
cat >"$STAGE/README-iOS.txt" <<EOF
Neon Signal Records ${VERSION} — iOS companion

Unsigned Release .app under Payload/ (IPA-style layout).

Re-sign with your Apple team in Xcode, or open mobile/ios/App/App.xcworkspace,
set Signing & Capabilities → Team, then Product → Archive.

Standalone player — no desktop DAW required.
EOF
(
  cd "$STAGE"
  zip -qr "$OUT_ZIP" Payload README-iOS.txt
)

ls -lah "$OUT_ZIP"
echo "iOS package ready: $OUT_ZIP"
