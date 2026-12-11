#!/usr/bin/env bash
# Shared helpers for platform packaging scripts.
# shellcheck disable=SC2034

ensure_soundfont() {
  local root="$1"
  local sf2_name="FluidR3_GM.sf2"
  local sf2_url="https://github.com/pianobooster/fluid-soundfont/releases/download/v3.1/FluidR3_GM.sf2"
  local sf2_src="$root/assets/soundfonts/$sf2_name"

  mkdir -p "$root/assets/soundfonts"
  if [[ ! -f "$sf2_src" ]] || [[ "$(wc -c <"$sf2_src" | tr -d ' ')" -lt 50000000 ]]; then
    echo "    downloading $sf2_name (~148 MB)…" >&2
    local tmp="$sf2_src.partial"
    curl -L --fail --progress-bar -o "$tmp" "$sf2_url" >&2
    mv "$tmp" "$sf2_src"
  fi
  # Path only on stdout so callers can capture it cleanly.
  printf '%s\n' "$sf2_src"
}

# Copy FluidR3 into the Capacitor web bundle so mobile never needs a runtime download.
ensure_mobile_soundfont() {
  local root="$1"
  local sf2_src
  sf2_src="$(ensure_soundfont "$root")"
  local dest_dir="$root/mobile/public/soundfonts"
  mkdir -p "$dest_dir"
  if [[ ! -f "$dest_dir/FluidR3_GM.sf2" ]] || ! cmp -s "$sf2_src" "$dest_dir/FluidR3_GM.sf2"; then
    echo "    bundling FluidR3 into mobile/public/soundfonts/…" >&2
    cp -f "$sf2_src" "$dest_dir/FluidR3_GM.sf2"
  fi
  printf '%s\n' "$dest_dir/FluidR3_GM.sf2"
}

copy_bundle_assets() {
  local root="$1"
  local dest_assets="$2"
  local dest_licenses="$3"
  local sf2_src="$4"

  mkdir -p "$dest_assets/soundfonts" "$dest_assets/samples" "$dest_licenses"
  cp "$sf2_src" "$dest_assets/soundfonts/FluidR3_GM.sf2"
  cp -R "$root/assets/samples/bass" "$dest_assets/samples/bass"
  cp "$root/packaging/licenses/FluidR3-MIT.txt" "$dest_licenses/"
  cp "$root/packaging/licenses/FreePats-Bass-CC0.txt" "$dest_licenses/"
  cp "$root/packaging/licenses/oxisynth-LGPL-2.1.txt" "$dest_licenses/"
}
