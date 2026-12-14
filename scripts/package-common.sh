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
  mkdir -p "$dest_assets/brand"
  # Sized logos for in-app UI + window icon (avoid shipping only the 1024 master).
  for f in nsr-logo-synthwave.png nsr-logo-1024.png \
    nsr-icon-16.png nsr-icon-24.png nsr-icon-32.png nsr-icon-48.png \
    nsr-icon-64.png nsr-icon-128.png nsr-icon-256.png nsr-icon-512.png; do
    if [[ -f "$root/assets/brand/$f" ]]; then
      cp "$root/assets/brand/$f" "$dest_assets/brand/"
    fi
  done
  if [[ -d "$root/assets/brand/linux" ]]; then
    cp -R "$root/assets/brand/linux" "$dest_assets/brand/"
  fi
  cp "$root/packaging/licenses/FluidR3-MIT.txt" "$dest_licenses/"
  cp "$root/packaging/licenses/FreePats-Bass-CC0.txt" "$dest_licenses/"
  cp "$root/packaging/licenses/oxisynth-LGPL-2.1.txt" "$dest_licenses/"
}

# ── Version (macOS Info.plist is canonical) ───────────────────────────
# Override with NSR_VERSION when needed; otherwise every platform reads
# packaging/macos/Info.plist so desktop + mobile stay in lockstep.

nsr_version_from_mac() {
  local root="$1"
  local plist="$root/packaging/macos/Info.plist"
  python3 - "$plist" <<'PY'
import re, sys
text = open(sys.argv[1], encoding="utf-8").read()
m = re.search(
    r"CFBundleShortVersionString</key>\s*<string>([^<]+)</string>",
    text,
)
if not m:
    raise SystemExit(f"missing CFBundleShortVersionString in {sys.argv[1]}")
print(m.group(1).strip())
PY
}

nsr_version() {
  local root="$1"
  if [[ -n "${NSR_VERSION:-}" ]]; then
    printf '%s\n' "$NSR_VERSION"
  else
    nsr_version_from_mac "$root"
  fi
}

nsr_version_code() {
  python3 -c 'import sys; v=sys.argv[1].split("."); print(int(v[0])*10000+int(v[1])*100+int(v[2]) if len(v)>=3 else 0)' "$1"
}

nsr_bump_patch() {
  python3 -c 'import sys; a,b,c=sys.argv[1].split("."); print(f"{a}.{b}.{int(c)+1}")' "$1"
}

# Write the canonical macOS product version (Info.plist).
nsr_set_mac_version() {
  local root="$1"
  local ver="$2"
  local plist="$root/packaging/macos/Info.plist"
  python3 - "$plist" "$ver" <<'PY'
import re, sys
path, ver = sys.argv[1], sys.argv[2]
text = open(path, encoding="utf-8").read()
text2, n1 = re.subn(
    r"(CFBundleShortVersionString</key>\s*<string>)[^<]+(</string>)",
    rf"\g<1>{ver}\2",
    text,
    count=1,
)
text3, n2 = re.subn(
    r"(CFBundleVersion</key>\s*<string>)[^<]+(</string>)",
    rf"\g<1>{ver}\2",
    text2,
    count=1,
)
if n1 != 1 or n2 != 1:
    raise SystemExit(f"could not update version strings in {path}")
open(path, "w", encoding="utf-8").write(text3)
PY
}

# Stamp Cargo / Settings / mobile / Android / iOS from the mac version.
nsr_sync_versions() {
  local root="$1"
  local ver="$2"
  local code
  code="$(nsr_version_code "$ver")"
  nsr_set_mac_version "$root" "$ver"
  python3 - "$root" "$ver" "$code" <<'PY'
import json, re, sys
from pathlib import Path
root, ver, code = Path(sys.argv[1]), sys.argv[2], sys.argv[3]

cargo = root / "Cargo.toml"
text = cargo.read_text()
text2, n = re.subn(r'(?m)^(version = )"\d+\.\d+\.\d+"', rf'\1"{ver}"', text, count=1)
if n == 0:
    raise SystemExit("could not update Cargo.toml version")
cargo.write_text(text2)

settings = root / "crates/nsr-ui/src/panels/settings.rs"
st = settings.read_text()
st2, n = re.subn(r'v\d+\.\d+\.\d+ · MIT', f'v{ver} · MIT', st, count=1)
if n:
    settings.write_text(st2)

pkg = root / "mobile/package.json"
data = json.loads(pkg.read_text())
data["version"] = ver
pkg.write_text(json.dumps(data, indent=2) + "\n")

# Mobile feedback / update-check copy (must stay with package.json).
ver_ts = root / "mobile/src/version.ts"
if ver_ts.is_file():
    vt = ver_ts.read_text()
    vt2, n = re.subn(
        r'export const APP_VERSION = "\d+\.\d+\.\d+";',
        f'export const APP_VERSION = "{ver}";',
        vt,
        count=1,
    )
    if n == 0:
        raise SystemExit("could not update mobile/src/version.ts APP_VERSION")
    ver_ts.write_text(vt2)

gradle = root / "mobile/android/app/build.gradle"
g = gradle.read_text()
g = re.sub(
    r"versionCode \(project\.hasProperty\('nsrVersionCode'\) \? nsrVersionCode\.toInteger\(\) : \d+\)",
    f"versionCode (project.hasProperty('nsrVersionCode') ? nsrVersionCode.toInteger() : {code})",
    g,
    count=1,
)
g = re.sub(
    r'versionName \(project\.hasProperty\(\'nsrVersionName\'\) \? nsrVersionName : "[^"]+"\)',
    f'versionName (project.hasProperty(\'nsrVersionName\') ? nsrVersionName : "{ver}")',
    g,
    count=1,
)
gradle.write_text(g)

pbx = root / "mobile/ios/App/App.xcodeproj/project.pbxproj"
p = pbx.read_text()
p = re.sub(r"MARKETING_VERSION = [^;]+;", f"MARKETING_VERSION = {ver};", p)
p = re.sub(r"CURRENT_PROJECT_VERSION = [^;]+;", f"CURRENT_PROJECT_VERSION = {code};", p)
pbx.write_text(p)

print(f"synced versions → {ver} (code {code})", file=sys.stderr)
PY
}

