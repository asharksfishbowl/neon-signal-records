#!/usr/bin/env bash
# Build Neon Signal Records Android APK (Capacitor companion).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
MOBILE="$ROOT/mobile"
VERSION="${NSR_VERSION:-0.3.10}"
OUT_DIR="$ROOT/dist"
OUT_APK="$OUT_DIR/NeonSignalRecords-${VERSION}-android.apk"

# shellcheck source=package-common.sh
source "$ROOT/scripts/package-common.sh"

mkdir -p "$OUT_DIR"

echo "==> Bundle FluidR3 SoundFont into mobile web assets"
ensure_mobile_soundfont "$ROOT" >/dev/null

echo "==> npm install / vite build / cap sync"
cd "$MOBILE"
npm ci --prefer-offline 2>/dev/null || npm install
npm run build
npx cap sync android

echo "==> ensure Android SDK + sideload keystore"
: "${ANDROID_HOME:=${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}}"
export ANDROID_HOME
printf 'sdk.dir=%s\n' "$ANDROID_HOME" >"$MOBILE/android/local.properties"
mkdir -p "$MOBILE/android/keystore"
if [[ ! -f "$MOBILE/android/keystore/nsr-sideload.jks" ]]; then
  keytool -genkeypair -v \
    -keystore "$MOBILE/android/keystore/nsr-sideload.jks" \
    -alias nsr \
    -keyalg RSA -keysize 2048 -validity 10000 \
    -storepass neonsignal -keypass neonsignal \
    -dname "CN=Neon Signal Records, OU=ASF, O=A Sharks Fishbowl, L=Earth, ST=NA, C=US"
fi

echo "==> gradle assembleRelease"
cd "$MOBILE/android"
chmod +x gradlew
# Keep native version in lockstep with NSR_VERSION / desktop.
VERSION_CODE="$(python3 - <<PY
v = "${VERSION}".split(".")
print(int(v[0]) * 10000 + int(v[1]) * 100 + int(v[2]) if len(v) >= 3 else 310)
PY
)"
./gradlew assembleRelease --no-daemon -PnsrVersionName="$VERSION" -PnsrVersionCode="$VERSION_CODE"
APK_SRC=$(find app/build/outputs/apk/release -name '*.apk' | head -n1)

if [[ -z "${APK_SRC:-}" || ! -f "$APK_SRC" ]]; then
  echo "error: no APK produced" >&2
  exit 1
fi

cp -f "$APK_SRC" "$OUT_APK"
ls -lah "$OUT_APK"
echo "Android package ready: $OUT_APK"
