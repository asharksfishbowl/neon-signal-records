#!/usr/bin/env bash
# Build a portable Linux x86_64 tarball (binary + assets + licenses).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
# shellcheck source=package-common.sh
source "$ROOT/scripts/package-common.sh"

VERSION="$(nsr_version "$ROOT")"
nsr_sync_versions "$ROOT" "$VERSION"
echo "==> Product version $VERSION (from macOS Info.plist / NSR_VERSION)"
DIST_DIR="$ROOT/dist"
STAGE="$DIST_DIR/linux-stage"
BUNDLE="NeonSignalRecords-${VERSION}-linux-x86_64"
OUT_TAR="$DIST_DIR/${BUNDLE}.tar.gz"

echo "==> Building release binary"
cargo build -p nsr-app --release --bin nsr-app

BIN="$ROOT/target/release/nsr-app"
if [[ ! -x "$BIN" ]]; then
  echo "error: missing $BIN" >&2
  exit 1
fi

echo "==> Ensuring FluidR3 SoundFont"
SF2_SRC="$(ensure_soundfont "$ROOT")"

if [[ ! -d "$ROOT/assets/samples/bass/finger" ]]; then
  echo "error: missing bass samples at assets/samples/bass/finger" >&2
  exit 1
fi

echo "==> Assembling $BUNDLE"
rm -rf "$STAGE"
mkdir -p "$STAGE/$BUNDLE/bin" "$STAGE/$BUNDLE/assets" "$STAGE/$BUNDLE/licenses"

cp "$BIN" "$STAGE/$BUNDLE/bin/nsr-app"
chmod +x "$STAGE/$BUNDLE/bin/nsr-app"
copy_bundle_assets "$ROOT" "$STAGE/$BUNDLE/assets" "$STAGE/$BUNDLE/licenses" "$SF2_SRC"

cat > "$STAGE/$BUNDLE/README.txt" <<EOF
Neon Signal Records ${VERSION} (Linux x86_64)

Run:
  ./bin/nsr-app

Requires a working OpenGL/Vulkan + ALSA (or PipeWire ALSA) stack.
Assets resolve from ./assets next to the binary (or NSR_ASSETS_DIR).
EOF

cat > "$STAGE/$BUNDLE/run.sh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
export NSR_ASSETS_DIR="${NSR_ASSETS_DIR:-$HERE/assets}"
exec "$HERE/bin/nsr-app" "$@"
EOF
chmod +x "$STAGE/$BUNDLE/run.sh"

echo "==> Creating tarball"
mkdir -p "$DIST_DIR"
rm -f "$OUT_TAR"
tar -C "$STAGE" -czf "$OUT_TAR" "$BUNDLE"
rm -rf "$STAGE"

echo
echo "Packed:"
echo "  $OUT_TAR"
