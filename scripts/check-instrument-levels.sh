#!/usr/bin/env bash
# Measure factory-instrument peak/RMS and optionally write calibrated gains.
#
# Usage:
#   ./scripts/check-instrument-levels.sh            # calibrate report (unity gain)
#   ./scripts/check-instrument-levels.sh --write    # regenerate instrument_gains.rs
#   ./scripts/check-instrument-levels.sh --verify   # check peaks with current gains
#   ./scripts/check-instrument-levels.sh --csv      # machine-readable table
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

# Ensure FluidR3 is present (same path the audio engine uses).
SF_DIR="$ROOT/assets/soundfonts"
SF="$SF_DIR/FluidR3_GM.sf2"
if [[ ! -f "$SF" ]]; then
  echo "==> FluidR3 missing — fetching for level check"
  mkdir -p "$SF_DIR"
  curl -L --fail --progress-bar \
    -o "$SF" \
    "https://github.com/pianobooster/fluid-soundfont/releases/download/v3.1/FluidR3_GM.sf2"
fi

echo "==> Building nsr-check-levels (release)"
cargo build -p nsr-app --release --bin nsr-check-levels

echo "==> Measuring instrument levels"
./target/release/nsr-check-levels "$@"

if [[ "$*" == *"--write"* ]] || [[ "$*" == *"-w"* ]]; then
  echo "==> Verifying compile with new gains"
  cargo check -p nsr-core -p nsr-audio -q
  echo "==> Done. Review crates/nsr-core/src/instrument_gains.rs and mobile/src/audio/instrumentGains.ts then commit."
fi
