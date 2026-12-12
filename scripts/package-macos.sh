#!/usr/bin/env bash
# Build Neon Signal Records.app (universal Intel + Apple Silicon) and wrap it
# in a drag-to-Applications DMG.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
# shellcheck source=package-common.sh
source "$ROOT/scripts/package-common.sh"

VERSION="$(nsr_version "$ROOT")"
nsr_sync_versions "$ROOT" "$VERSION"
echo "==> Product version $VERSION (from macOS Info.plist / NSR_VERSION)"
APP_NAME="Neon Signal Records"
BUNDLE_ID="com.neonsignalrecords.app"
DIST_DIR="$ROOT/dist"
STAGE="$DIST_DIR/macos-stage"
APP="$STAGE/${APP_NAME}.app"
CONTENTS="$APP/Contents"
MACOS_DIR="$CONTENTS/MacOS"
RESOURCES="$CONTENTS/Resources"
DMG_NAME="NeonSignalRecords-${VERSION}-macos.dmg"
DMG_PATH="$DIST_DIR/$DMG_NAME"
SF2_NAME="FluidR3_GM.sf2"
SF2_URL="https://github.com/pianobooster/fluid-soundfont/releases/download/v3.1/FluidR3_GM.sf2"
SF2_SRC="$ROOT/assets/soundfonts/$SF2_NAME"

TARGET_ARM="aarch64-apple-darwin"
TARGET_X86="x86_64-apple-darwin"
# Set NSR_MAC_UNIVERSAL=0 to build host-arch only (faster local iteration).
NSR_MAC_UNIVERSAL="${NSR_MAC_UNIVERSAL:-1}"

build_one_target() {
  local triple="$1"
  echo "    cargo build --release --target ${triple}"
  cargo build -p nsr-app --release --bin nsr-app --target "$triple"
  local bin="$ROOT/target/${triple}/release/nsr-app"
  if [[ ! -x "$bin" ]]; then
    echo "error: missing $bin" >&2
    exit 1
  fi
}

echo "==> Building release binary"
UNIVERSAL_BIN="$ROOT/target/universal-apple-darwin/release/nsr-app"
mkdir -p "$(dirname "$UNIVERSAL_BIN")"

if [[ "$NSR_MAC_UNIVERSAL" == "1" ]]; then
  echo "    universal (arm64 + x86_64)"
  rustup target add "$TARGET_ARM" "$TARGET_X86" >/dev/null
  build_one_target "$TARGET_ARM"
  build_one_target "$TARGET_X86"
  lipo -create -output "$UNIVERSAL_BIN" \
    "$ROOT/target/${TARGET_ARM}/release/nsr-app" \
    "$ROOT/target/${TARGET_X86}/release/nsr-app"
  lipo -info "$UNIVERSAL_BIN"
  BIN="$UNIVERSAL_BIN"
else
  HOST="$(rustc -vV | awk '/^host:/ {print $2}')"
  echo "    host-only (${HOST})"
  build_one_target "$HOST"
  BIN="$ROOT/target/${HOST}/release/nsr-app"
fi

if [[ ! -x "$BIN" ]]; then
  echo "error: missing $BIN" >&2
  exit 1
fi

echo "==> Ensuring FluidR3 SoundFont"
mkdir -p "$ROOT/assets/soundfonts"
if [[ ! -f "$SF2_SRC" ]] || [[ "$(wc -c <"$SF2_SRC" | tr -d ' ')" -lt 50000000 ]]; then
  echo "    downloading $SF2_NAME (~148 MB)…"
  TMP="$SF2_SRC.partial"
  curl -L --fail --progress-bar -o "$TMP" "$SF2_URL"
  mv "$TMP" "$SF2_SRC"
fi

if [[ ! -d "$ROOT/assets/samples/bass/finger" ]]; then
  echo "error: missing bass samples at assets/samples/bass/finger" >&2
  exit 1
fi

echo "==> Assembling ${APP_NAME}.app"
rm -rf "$STAGE"
mkdir -p "$MACOS_DIR" "$RESOURCES/assets/soundfonts" "$RESOURCES/assets/samples" "$RESOURCES/licenses"

cp "$BIN" "$MACOS_DIR/nsr-app"
chmod +x "$MACOS_DIR/nsr-app"
cp "$ROOT/packaging/macos/Info.plist" "$CONTENTS/Info.plist"
if [[ -f "$ROOT/packaging/macos/AppIcon.icns" ]]; then
  cp "$ROOT/packaging/macos/AppIcon.icns" "$RESOURCES/AppIcon.icns"
fi

# Bundle assets next to the executable's Resources tree.
cp "$SF2_SRC" "$RESOURCES/assets/soundfonts/$SF2_NAME"
cp -R "$ROOT/assets/samples/bass" "$RESOURCES/assets/samples/bass"
mkdir -p "$RESOURCES/assets/brand"
cp "$ROOT/assets/brand/nsr-logo-synthwave.png" "$RESOURCES/assets/brand/" 2>/dev/null || true
cp "$ROOT/packaging/licenses/FluidR3-MIT.txt" "$RESOURCES/licenses/"
cp "$ROOT/packaging/licenses/FreePats-Bass-CC0.txt" "$RESOURCES/licenses/"
cp "$ROOT/packaging/licenses/oxisynth-LGPL-2.1.txt" "$RESOURCES/licenses/"

# Ad-hoc sign for local / unsigned distribution (no Developer ID yet).
if command -v codesign >/dev/null 2>&1; then
  echo "==> Ad-hoc codesign"
  codesign --force --deep -s - "$APP" || true
fi

echo "==> Creating DMG"
mkdir -p "$DIST_DIR"
rm -f "$DMG_PATH" "$DIST_DIR/.${DMG_NAME}.tmp.dmg"

# Staging volume contents: app + Applications symlink.
VOL_STAGE="$DIST_DIR/dmg-root"
rm -rf "$VOL_STAGE"
mkdir -p "$VOL_STAGE"
cp -R "$APP" "$VOL_STAGE/"
ln -s /Applications "$VOL_STAGE/Applications"

# Estimated size: SF2 + samples + binary headroom.
SIZE_MB=$(du -sm "$VOL_STAGE" | awk '{print int($1) + 32}')
TMP_DMG="$DIST_DIR/.${DMG_NAME}.tmp.dmg"
hdiutil create \
  -volname "$APP_NAME" \
  -srcfolder "$VOL_STAGE" \
  -ov \
  -format UDRW \
  -size "${SIZE_MB}m" \
  "$TMP_DMG" >/dev/null

hdiutil convert "$TMP_DMG" -format ULMO -o "$DMG_PATH" >/dev/null
rm -f "$TMP_DMG"
rm -rf "$VOL_STAGE"

# Keep the .app alongside the DMG for quick local testing.
rm -rf "$DIST_DIR/${APP_NAME}.app"
cp -R "$APP" "$DIST_DIR/${APP_NAME}.app"
rm -rf "$STAGE"

echo
echo "Packed:"
echo "  $DMG_PATH"
echo "  $DIST_DIR/${APP_NAME}.app"
file "$DIST_DIR/${APP_NAME}.app/Contents/MacOS/nsr-app" || true
echo
echo "Open with:  open \"$DMG_PATH\""
