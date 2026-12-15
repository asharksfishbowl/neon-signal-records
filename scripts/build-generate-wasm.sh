#!/usr/bin/env bash
# Rebuild the shared Mac Generate engine for mobile (wasm-bindgen).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/mobile/src/wasm/nsr-generate"
cd "$ROOT"
command -v wasm-pack >/dev/null || {
  echo "wasm-pack required: cargo install wasm-pack" >&2
  exit 1
}
rustup target add wasm32-unknown-unknown >/dev/null
wasm-pack build crates/nsr-generate \
  --target web \
  --out-dir "$OUT" \
  --features wasm
rm -f "$OUT/.gitignore"
echo "Wrote $OUT"
