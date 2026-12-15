#!/usr/bin/env bash
# Build Neon Signal Records Android APK (Capacitor companion).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
MOBILE="$ROOT/mobile"
OUT_DIR="$ROOT/dist"

# shellcheck source=package-common.sh
source "$ROOT/scripts/package-common.sh"

VERSION="$(nsr_version "$ROOT")"
nsr_sync_versions "$ROOT" "$VERSION"
echo "==> Product version $VERSION (from macOS Info.plist / NSR_VERSION)"
OUT_APK="$OUT_DIR/NeonSignalRecords-${VERSION}-android.apk"

mkdir -p "$OUT_DIR"

echo "==> Bundle FluidR3 SoundFont into mobile web assets"
ensure_mobile_soundfont "$ROOT" >/dev/null

echo "==> npm install / vite build / cap sync"
cd "$MOBILE"
npm ci --prefer-offline 2>/dev/null || npm install
npm run build
npx cap sync android

echo "==> ensure Android SDK + stable sideload keystore"
: "${ANDROID_HOME:=${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}}"
export ANDROID_HOME
printf 'sdk.dir=%s\n' "$ANDROID_HOME" >"$MOBILE/android/local.properties"
mkdir -p "$MOBILE/android/keystore"
KEYSTORE="$MOBILE/android/keystore/nsr-sideload.jks"
CANONICAL="$ROOT/packaging/android/nsr-sideload.jks"
# Prefer an explicit base64 override (private CI secrets), else the committed
# canonical key. Never mint a fresh key in CI — that broke in-place updates
# ("App not installed") because every release had a different certificate.
if [[ -n "${ANDROID_KEYSTORE_BASE64:-}" ]]; then
  echo "Using ANDROID_KEYSTORE_BASE64 override"
  echo "$ANDROID_KEYSTORE_BASE64" | base64 -d >"$KEYSTORE"
elif [[ -f "$CANONICAL" ]]; then
  cp -f "$CANONICAL" "$KEYSTORE"
  echo "Using committed packaging/android/nsr-sideload.jks"
elif [[ -f "$KEYSTORE" ]]; then
  echo "Using existing $KEYSTORE"
elif [[ -n "${GITHUB_ACTIONS:-}" ]]; then
  echo "error: missing packaging/android/nsr-sideload.jks (required in CI for update-compatible signing)" >&2
  exit 1
else
  echo "warning: no canonical keystore — generating a local-only key (cannot update over release APKs)" >&2
  keytool -genkeypair -v \
    -keystore "$KEYSTORE" \
    -alias nsr \
    -keyalg RSA -keysize 2048 -validity 10000 \
    -storepass neonsignal -keypass neonsignal \
    -dname "CN=Neon Signal Records, OU=ASF, O=A Sharks Fishbowl, L=Earth, ST=NA, C=US"
fi

echo "==> gradle assembleRelease"
cd "$MOBILE/android"
chmod +x gradlew
VERSION_CODE="$(nsr_version_code "$VERSION")"
./gradlew assembleRelease --no-daemon -PnsrVersionName="$VERSION" -PnsrVersionCode="$VERSION_CODE"
APK_SRC=$(find app/build/outputs/apk/release -name '*.apk' | head -n1)

if [[ -z "${APK_SRC:-}" || ! -f "$APK_SRC" ]]; then
  echo "error: no APK produced" >&2
  exit 1
fi

cp -f "$APK_SRC" "$OUT_APK"
ls -lah "$OUT_APK"
echo "Android package ready: $OUT_APK"
