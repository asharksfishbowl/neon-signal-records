# Build a portable Windows x64 zip (binary + assets + licenses).
$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

# macOS Info.plist is the canonical product version (override with $env:NSR_VERSION).
if ($env:NSR_VERSION) {
    $Version = $env:NSR_VERSION
} else {
    $plist = Join-Path $Root "packaging\macos\Info.plist"
    $m = Select-String -Path $plist -Pattern "CFBundleShortVersionString" -Context 0,1
    if (-not $m) { throw "missing CFBundleShortVersionString in $plist" }
    $Version = ([regex]::Match($m.Context.PostContext[0], "<string>([^<]+)</string>")).Groups[1].Value.Trim()
}
Write-Host "==> Product version $Version (from macOS Info.plist / NSR_VERSION)"
$DistDir = Join-Path $Root "dist"
$Stage = Join-Path $DistDir "windows-stage"
$Bundle = "NeonSignalRecords-$Version-windows-x64"
$OutZip = Join-Path $DistDir "$Bundle.zip"
$Sf2Name = "FluidR3_GM.sf2"
$Sf2Url = "https://github.com/pianobooster/fluid-soundfont/releases/download/v3.1/FluidR3_GM.sf2"
$Sf2Src = Join-Path $Root "assets\soundfonts\$Sf2Name"

Write-Host "==> Building release binary"
cargo build -p nsr-app --release --bin nsr-app
$Bin = Join-Path $Root "target\release\nsr-app.exe"
if (-not (Test-Path $Bin)) {
    throw "missing $Bin"
}

Write-Host "==> Ensuring FluidR3 SoundFont"
New-Item -ItemType Directory -Force -Path (Split-Path $Sf2Src) | Out-Null
$needDownload = -not (Test-Path $Sf2Src)
if (-not $needDownload) {
    $needDownload = ((Get-Item $Sf2Src).Length -lt 50000000)
}
if ($needDownload) {
    Write-Host "    downloading $Sf2Name (~148 MB)..."
    $tmp = "$Sf2Src.partial"
    Invoke-WebRequest -Uri $Sf2Url -OutFile $tmp
    Move-Item -Force $tmp $Sf2Src
}

$BassFinger = Join-Path $Root "assets\samples\bass\finger"
if (-not (Test-Path $BassFinger)) {
    throw "missing bass samples at assets/samples/bass/finger"
}

Write-Host "==> Assembling $Bundle"
if (Test-Path $Stage) { Remove-Item -Recurse -Force $Stage }
$BundleRoot = Join-Path $Stage $Bundle
New-Item -ItemType Directory -Force -Path (Join-Path $BundleRoot "assets\soundfonts") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $BundleRoot "assets\samples") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $BundleRoot "licenses") | Out-Null

Copy-Item $Bin (Join-Path $BundleRoot "nsr-app.exe")
Copy-Item $Sf2Src (Join-Path $BundleRoot "assets\soundfonts\$Sf2Name")
Copy-Item -Recurse (Join-Path $Root "assets\samples\bass") (Join-Path $BundleRoot "assets\samples\bass")
Copy-Item (Join-Path $Root "packaging\licenses\FluidR3-MIT.txt") (Join-Path $BundleRoot "licenses\")
Copy-Item (Join-Path $Root "packaging\licenses\FreePats-Bass-CC0.txt") (Join-Path $BundleRoot "licenses\")
Copy-Item (Join-Path $Root "packaging\licenses\oxisynth-LGPL-2.1.txt") (Join-Path $BundleRoot "licenses\")

@"
Neon Signal Records $Version (Windows x64)

Double-click nsr-app.exe, or from a terminal:

  .\nsr-app.exe

Assets resolve from .\assets next to the executable (or NSR_ASSETS_DIR).
"@ | Set-Content -Encoding UTF8 (Join-Path $BundleRoot "README.txt")

Write-Host "==> Creating zip"
New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
if (Test-Path $OutZip) { Remove-Item -Force $OutZip }
Compress-Archive -Path $BundleRoot -DestinationPath $OutZip
Remove-Item -Recurse -Force $Stage

Write-Host ""
Write-Host "Packed:"
Write-Host "  $OutZip"
