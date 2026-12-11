#!/usr/bin/env node
/**
 * Copy FluidR3 into public/soundfonts before vite build (desktop packaging parity).
 * Looks in ../assets/soundfonts, then downloads if missing.
 */
import { createWriteStream, existsSync, mkdirSync, copyFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { pipeline } from "node:stream/promises";
import { Readable } from "node:stream";

const __dirname = dirname(fileURLToPath(import.meta.url));
const mobileRoot = join(__dirname, "..");
const repoRoot = join(mobileRoot, "..");
const name = "FluidR3_GM.sf2";
const destDir = join(mobileRoot, "public", "soundfonts");
const dest = join(destDir, name);
const src = join(repoRoot, "assets", "soundfonts", name);
const url =
  "https://github.com/pianobooster/fluid-soundfont/releases/download/v3.1/FluidR3_GM.sf2";

mkdirSync(destDir, { recursive: true });

function ok(path) {
  try {
    return existsSync(path) && statSync(path).size > 50_000_000;
  } catch {
    return false;
  }
}

if (ok(dest)) {
  console.log("FluidR3 already bundled in public/soundfonts/");
  process.exit(0);
}

if (ok(src)) {
  console.log("Copying FluidR3 from assets/soundfonts/…");
  copyFileSync(src, dest);
  process.exit(0);
}

console.log("Downloading FluidR3 GM (~142 MB) for packaging…");
const res = await fetch(url);
if (!res.ok || !res.body) {
  console.error(`Failed to fetch FluidR3 (${res.status}). Place ${name} in assets/soundfonts/.`);
  process.exit(1);
}
await pipeline(Readable.fromWeb(res.body), createWriteStream(dest));
mkdirSync(dirname(src), { recursive: true });
copyFileSync(dest, src);
console.log("FluidR3 ready.");
