import { APP_VERSION, GITHUB_RELEASES, GITHUB_RELEASES_LATEST } from "./version";

export type SemVer = { major: number; minor: number; patch: number };

export type UpdateInfo = {
  tag: string;
  version: SemVer;
  releaseUrl: string;
  assetName: string;
  assetUrl: string;
  assetBytes: number;
};

export type UpdateCheckResult =
  | { kind: "up_to_date"; current: SemVer; latest: SemVer }
  | { kind: "available"; info: UpdateInfo }
  | { kind: "failed"; error: string };

export function parseSemVer(raw: string): SemVer | null {
  const t = raw.trim().replace(/^v/i, "");
  const parts = t.split(".");
  if (parts.length < 2) return null;
  const major = Number(parts[0]);
  const minor = Number(parts[1]);
  const patch = Number(parts[2] ?? "0");
  if (![major, minor, patch].every((n) => Number.isFinite(n))) return null;
  return { major, minor, patch };
}

export function currentSemVer(): SemVer {
  return parseSemVer(APP_VERSION) ?? { major: 0, minor: 0, patch: 0 };
}

export function cmpSemVer(a: SemVer, b: SemVer): number {
  return a.major - b.major || a.minor - b.minor || a.patch - b.patch;
}

export function formatSemVer(v: SemVer): string {
  return `${v.major}.${v.minor}.${v.patch}`;
}

function platformAssetTest(name: string): boolean {
  const n = name.toLowerCase();
  const ua = navigator.userAgent.toLowerCase();
  if (/android/.test(ua)) {
    return n.endsWith(".apk") && n.includes("android");
  }
  if (/iphone|ipad|ipod/.test(ua)) {
    return (
      (n.includes("ios") || n.includes("iphone") || n.includes("ipad")) &&
      (n.endsWith(".ipa") || n.endsWith(".zip"))
    );
  }
  // Browser / unknown — prefer android apk as the common mobile download.
  return n.endsWith(".apk");
}

type GhRelease = {
  tag_name: string;
  html_url: string;
  assets: Array<{
    name: string;
    browser_download_url: string;
    size: number;
  }>;
};

export async function checkForUpdates(): Promise<UpdateCheckResult> {
  const current = currentSemVer();
  try {
    const res = await fetch(GITHUB_RELEASES_LATEST, {
      headers: {
        Accept: "application/vnd.github+json",
        "User-Agent": `neon-signal-mobile/${APP_VERSION}`,
      },
    });
    if (!res.ok) {
      return { kind: "failed", error: `GitHub HTTP ${res.status}` };
    }
    const release = (await res.json()) as GhRelease;
    const latest = parseSemVer(release.tag_name);
    if (!latest) {
      return { kind: "failed", error: `bad tag ${release.tag_name}` };
    }
    if (cmpSemVer(latest, current) <= 0) {
      return { kind: "up_to_date", current, latest };
    }
    const asset = release.assets.find((a) => platformAssetTest(a.name));
    if (!asset) {
      return {
        kind: "failed",
        error: `Release ${release.tag_name} has no installer for this device — see ${GITHUB_RELEASES}`,
      };
    }
    return {
      kind: "available",
      info: {
        tag: release.tag_name,
        version: latest,
        releaseUrl: release.html_url,
        assetName: asset.name,
        assetUrl: asset.browser_download_url,
        assetBytes: asset.size,
      },
    };
  } catch (e) {
    return {
      kind: "failed",
      error: e instanceof Error ? e.message : String(e),
    };
  }
}

export function openUpdateDownload(info: UpdateInfo): void {
  window.open(info.assetUrl, "_blank", "noopener,noreferrer");
}

export function openReleasePage(info?: UpdateInfo): void {
  window.open(info?.releaseUrl ?? GITHUB_RELEASES, "_blank", "noopener,noreferrer");
}
