import { toBlob } from "html-to-image";
import { APP_LABEL, APP_VERSION, GITHUB_ISSUES_NEW } from "./version";

function encodeQuery(s: string): string {
  return encodeURIComponent(s).replace(/%20/g, "+");
}

/** Capture the visible app as a PNG. Returns null if unsupported. */
export async function captureAppScreenshot(
  el: HTMLElement,
): Promise<{ blob: Blob; filename: string } | null> {
  try {
    const blob = await toBlob(el, {
      cacheBust: true,
      pixelRatio: Math.min(2, window.devicePixelRatio || 1),
      backgroundColor: "#07010f",
      filter: (node) => {
        if (!(node instanceof HTMLElement)) return true;
        // Skip open drawers/backdrops so the report matches the working surface.
        return !node.classList.contains("menu-backdrop");
      },
    });
    if (!blob) return null;
    return { blob, filename: `nsr-screenshot-${Date.now()}.png` };
  } catch {
    return null;
  }
}

export function downloadBlob(blob: Blob, filename: string): void {
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.rel = "noopener";
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 2_000);
}

export async function copyBlobToClipboard(blob: Blob): Promise<boolean> {
  try {
    if (!navigator.clipboard || typeof ClipboardItem === "undefined") return false;
    await navigator.clipboard.write([new ClipboardItem({ [blob.type]: blob })]);
    return true;
  } catch {
    return false;
  }
}

export type FeedbackOptions = {
  notes: string;
  context?: string;
  screenshotFilename?: string;
  screenshotCopied?: boolean;
};

export function openFeedbackGithubIssue(opts: FeedbackOptions): void {
  const notes = opts.notes.trim() || "(no notes — see screenshot / context)";
  const shotLines = opts.screenshotFilename
    ? [
        "#### Screenshot",
        `Saved on device as \`${opts.screenshotFilename}\`.`,
        opts.screenshotCopied
          ? "Also copied to the clipboard — paste into this issue if your browser supports it."
          : "Please attach that PNG to this GitHub issue (URLs cannot upload files).",
        "",
      ]
    : ["#### Screenshot", "Not captured.", ""];

  const body = [
    "### Feedback / bug report",
    "",
    `**App:** ${APP_LABEL}`,
    `**UA:** ${navigator.userAgent}`,
    "",
    "#### What happened",
    notes,
    "",
    ...shotLines,
    "#### App context",
    "```",
    (opts.context ?? "").slice(0, 1500) || "(none)",
    "```",
    "",
    "#### Steps to reproduce",
    "1. ",
  ].join("\n");

  const title = encodeQuery(`Feedback — v${APP_VERSION}`);
  const url = `${GITHUB_ISSUES_NEW}?title=${title}&body=${encodeQuery(body)}&labels=${encodeQuery("bug")}`;
  window.open(url, "_blank", "noopener,noreferrer");
}
