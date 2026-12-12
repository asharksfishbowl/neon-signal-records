#!/usr/bin/env bash
# Generate Neon Signal Records logo/icon sizes for every platform from the
# 1024×1024 master: assets/brand/nsr-logo-synthwave.png
#
# Outputs:
#   assets/brand/nsr-icon-{16,24,32,48,64,128,256,512}.png
#   assets/brand/AppIcon.iconset/*          (macOS)
#   packaging/macos/AppIcon.icns
#   packaging/windows/nsr-app.ico
#   assets/brand/linux/hicolor/*/apps/neon-signal-records.png
#   mobile/public/brand/nsr-logo{-40,-80,-120,-256}.png
#   mobile Android mipmaps (launcher + adaptive foreground)
#   mobile iOS AppIcon 1024
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

MASTER="$ROOT/assets/brand/nsr-logo-synthwave.png"
if [[ ! -f "$MASTER" ]]; then
  echo "error: missing master logo $MASTER" >&2
  exit 1
fi

resize() {
  local src="$1" size="$2" dest="$3"
  mkdir -p "$(dirname "$dest")"
  # High-quality Lanczos; strip metadata; keep square PNG.
  magick "$src" -resize "${size}x${size}" -filter Lanczos -strip -define png:compression-level=9 "$dest"
}

round_mask() {
  # Soft circular crop for Android round icons.
  local src="$1" size="$2" dest="$3"
  magick -size "${size}x${size}" xc:none -fill white -draw "circle $((size/2)),$((size/2)) $((size/2)),0" \
    "$src" -compose SrcIn -composite -strip "$dest"
}

echo "==> Master: $MASTER ($(magick identify -format '%wx%h' "$MASTER"))"

# ── Shared desktop / window PNGs ────────────────────────────────────────
echo "==> Shared nsr-icon-* sizes"
for s in 16 24 32 48 64 128 256 512; do
  resize "$MASTER" "$s" "$ROOT/assets/brand/nsr-icon-${s}.png"
done
# Keep a clean 1024 master alias
cp -f "$MASTER" "$ROOT/assets/brand/nsr-logo-1024.png"
resize "$MASTER" 1024 "$ROOT/assets/brand/nsr-logo-1024.png"

# ── macOS .iconset + .icns ─────────────────────────────────────────────
echo "==> macOS AppIcon.iconset + AppIcon.icns"
ICONSET="$ROOT/assets/brand/AppIcon.iconset"
rm -rf "$ICONSET"
mkdir -p "$ICONSET"
# name → pixels
declare -a MAC_ICONS=(
  "icon_16x16.png:16"
  "icon_16x16@2x.png:32"
  "icon_32x32.png:32"
  "icon_32x32@2x.png:64"
  "icon_128x128.png:128"
  "icon_128x128@2x.png:256"
  "icon_256x256.png:256"
  "icon_256x256@2x.png:512"
  "icon_512x512.png:512"
  "icon_512x512@2x.png:1024"
)
for entry in "${MAC_ICONS[@]}"; do
  name="${entry%%:*}"
  px="${entry##*:}"
  resize "$MASTER" "$px" "$ICONSET/$name"
done
mkdir -p "$ROOT/packaging/macos"
iconutil -c icns "$ICONSET" -o "$ROOT/packaging/macos/AppIcon.icns"
echo "    $(file "$ROOT/packaging/macos/AppIcon.icns")"

# ── Windows multi-size .ico ────────────────────────────────────────────
echo "==> Windows packaging/windows/nsr-app.ico"
mkdir -p "$ROOT/packaging/windows"
magick "$MASTER" -define icon:auto-resize=256,128,64,48,32,16 -strip \
  "$ROOT/packaging/windows/nsr-app.ico"

# ── Linux hicolor theme ────────────────────────────────────────────────
echo "==> Linux hicolor icons"
for s in 16 24 32 48 64 128 256 512; do
  resize "$MASTER" "$s" \
    "$ROOT/assets/brand/linux/hicolor/${s}x${s}/apps/neon-signal-records.png"
done

# ── Mobile web / Capacitor UI (header srcset) ───────────────────────────
echo "==> Mobile public/brand UI logos"
mkdir -p "$ROOT/mobile/public/brand"
resize "$MASTER" 40 "$ROOT/mobile/public/brand/nsr-logo-40.png"
resize "$MASTER" 80 "$ROOT/mobile/public/brand/nsr-logo-80.png"
resize "$MASTER" 120 "$ROOT/mobile/public/brand/nsr-logo-120.png"
resize "$MASTER" 256 "$ROOT/mobile/public/brand/nsr-logo-256.png"
# Default / fallback used by older markup
cp -f "$ROOT/mobile/public/brand/nsr-logo-80.png" "$ROOT/mobile/public/brand/nsr-logo.png"

# ── Android launcher + adaptive foreground ─────────────────────────────
# Launcher: 48/72/96/144/192
# Adaptive foreground (108dp): 108/162/216/324/432
echo "==> Android mipmaps"
AND="$ROOT/mobile/android/app/src/main/res"
# density:launcher:foreground(108dp)
for spec in mdpi:48:108 hdpi:72:162 xhdpi:96:216 xxhdpi:144:324 xxxhdpi:192:432; do
  density="${spec%%:*}"
  rest="${spec#*:}"
  ls="${rest%%:*}"
  fs="${rest##*:}"
  dir="$AND/mipmap-${density}"
  mkdir -p "$dir"
  resize "$MASTER" "$ls" "$dir/ic_launcher.png"
  round_mask "$dir/ic_launcher.png" "$ls" "$dir/ic_launcher_round.png"
  # Adaptive foreground: logo in ~66% safe zone on transparent canvas.
  magick -size "${fs}x${fs}" xc:none \
    \( "$MASTER" -resize "$((fs * 66 / 100))x$((fs * 66 / 100))" \) \
    -gravity center -compose over -composite -strip \
    "$dir/ic_launcher_foreground.png"
done

# ── iOS App Store / Xcode single 1024 ──────────────────────────────────
echo "==> iOS AppIcon 1024"
IOS_ICON="$ROOT/mobile/ios/App/App/Assets.xcassets/AppIcon.appiconset"
mkdir -p "$IOS_ICON"
resize "$MASTER" 1024 "$IOS_ICON/AppIcon-1024.png"
cp -f "$IOS_ICON/AppIcon-1024.png" "$IOS_ICON/AppIcon-512@2x.png"
cat > "$IOS_ICON/Contents.json" <<'JSON'
{
  "images" : [
    {
      "filename" : "AppIcon-1024.png",
      "idiom" : "universal",
      "platform" : "ios",
      "size" : "1024x1024"
    }
  ],
  "info" : {
    "author" : "xcode",
    "version" : 1
  }
}
JSON

echo
echo "Done. Regenerated brand icons for macOS, Windows, Linux, Android, iOS, and mobile UI."
echo "Re-run packaging scripts (or release CI) to ship them."
