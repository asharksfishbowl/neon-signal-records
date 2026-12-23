//! Check GitHub Releases for a newer Neon Signal Records build and install it.
//!
//! On macOS the update downloads the DMG, stages the `.app`, then a helper
//! replaces the running bundle after this process exits and relaunches — so
//! Finder never hits “item is in use.”

use std::cmp::Ordering;
#[cfg(target_os = "macos")]
use std::io::Write;
use std::path::{Path, PathBuf};
#[cfg(target_os = "macos")]
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::crash_report::open_url;

const REPO: &str = "asharksfishbowl/neon-signal-records";
const API_LATEST: &str =
    "https://api.github.com/repos/asharksfishbowl/neon-signal-records/releases/latest";
const USER_AGENT: &str = concat!("neon-signal-records/", env!("CARGO_PKG_VERSION"));
#[cfg(target_os = "macos")]
const APP_NAME: &str = "Neon Signal Records";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SemVer {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl SemVer {
    pub fn parse(s: &str) -> Option<Self> {
        let t = s.trim().trim_start_matches('v').trim_start_matches('V');
        let mut parts = t.split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next()?.parse().ok()?;
        let patch = parts.next().unwrap_or("0").parse().ok()?;
        Some(Self {
            major,
            minor,
            patch,
        })
    }

    pub fn current() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Self {
            major: 0,
            minor: 0,
            patch: 0,
        })
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch).cmp(&(other.major, other.minor, other.patch))
    }
}

impl std::fmt::Display for SemVer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub tag: String,
    #[allow(dead_code)]
    pub version: SemVer,
    pub release_url: String,
    pub asset_name: String,
    pub asset_url: String,
    pub asset_bytes: u64,
}

#[derive(Debug, Clone)]
pub enum UpdateCheckResult {
    UpToDate { current: SemVer, latest: SemVer },
    Available(UpdateInfo),
    Failed(String),
}

#[derive(Debug, Clone)]
pub enum UpdateDownloadResult {
    /// Installer saved (non-macOS) — user applies manually.
    #[allow(dead_code)]
    Saved { path: PathBuf, bytes: u64 },
    /// macOS: staged + helper launched; app should quit so replace can finish.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    InstalledAndRelaunching { dest: PathBuf },
    Failed(String),
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    html_url: String,
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

fn platform_asset_test(name: &str) -> bool {
    let n = name.to_lowercase();
    #[cfg(target_os = "macos")]
    {
        return n.ends_with("macos.dmg") || (n.contains("macos") && n.ends_with(".dmg"));
    }
    #[cfg(target_os = "windows")]
    {
        return n.contains("windows") && n.ends_with(".zip");
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        return n.contains("linux") && (n.ends_with(".tar.gz") || n.ends_with(".tgz"));
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", unix)))]
    {
        let _ = n;
        false
    }
}

fn fetch_latest() -> Result<UpdateCheckResult, String> {
    let current = SemVer::current();
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout_read(Duration::from_secs(20))
        .user_agent(USER_AGENT)
        .build();
    let release: GhRelease = agent
        .get(API_LATEST)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("GitHub releases: {e}"))?
        .into_json()
        .map_err(|e| format!("GitHub JSON: {e}"))?;

    let latest = SemVer::parse(&release.tag_name)
        .ok_or_else(|| format!("bad tag {}", release.tag_name))?;

    if latest <= current {
        return Ok(UpdateCheckResult::UpToDate { current, latest });
    }

    let asset = release
        .assets
        .into_iter()
        .find(|a| platform_asset_test(&a.name))
        .ok_or_else(|| {
            format!(
                "Release {} has no installer for this OS — see {}",
                release.tag_name, release.html_url
            )
        })?;

    Ok(UpdateCheckResult::Available(UpdateInfo {
        tag: release.tag_name,
        version: latest,
        release_url: release.html_url,
        asset_name: asset.name,
        asset_url: asset.browser_download_url,
        asset_bytes: asset.size,
    }))
}

fn download_dir() -> PathBuf {
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        let downloads = PathBuf::from(&home).join("Downloads");
        if downloads.is_dir() {
            return downloads;
        }
        return PathBuf::from(home);
    }
    std::env::temp_dir()
}

fn download_asset(info: &UpdateInfo) -> Result<PathBuf, String> {
    let dest = download_dir().join(&info.asset_name);
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(600))
        .user_agent(USER_AGENT)
        .build();
    let response = agent
        .get(&info.asset_url)
        .set("Accept", "application/octet-stream")
        .call()
        .map_err(|e| format!("download: {e}"))?;
    let mut reader = response.into_reader();
    let tmp = dest.with_extension("partial");
    {
        let mut file = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        std::io::copy(&mut reader, &mut file).map_err(|e| e.to_string())?;
    }
    std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
    Ok(dest)
}

/// Running `.app` bundle, if we were launched from one.
#[cfg(target_os = "macos")]
pub fn current_app_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let app = contents.parent()?;
    if app.extension().and_then(|e| e.to_str()) == Some("app") {
        Some(app.to_path_buf())
    } else {
        None
    }
}

#[cfg(target_os = "macos")]
fn install_destination() -> PathBuf {
    current_app_bundle().unwrap_or_else(|| {
        PathBuf::from(format!("/Applications/{APP_NAME}.app"))
    })
}

#[cfg(target_os = "macos")]
fn stage_app_from_dmg(dmg: &Path) -> Result<PathBuf, String> {
    let stamp = std::process::id();
    let mount = std::env::temp_dir().join(format!("nsr-dmg-mnt-{stamp}"));
    let stage = std::env::temp_dir().join(format!("nsr-update-stage-{stamp}"));
    let _ = std::fs::remove_dir_all(&mount);
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&mount).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&stage).map_err(|e| e.to_string())?;

    let status = Command::new("hdiutil")
        .args([
            "attach",
            "-nobrowse",
            "-readonly",
            "-mountpoint",
            mount.to_str().ok_or("mount path")?,
            dmg.to_str().ok_or("dmg path")?,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .status()
        .map_err(|e| format!("hdiutil attach: {e}"))?;
    if !status.success() {
        let _ = std::fs::remove_dir_all(&mount);
        return Err("could not mount the update DMG".into());
    }

    let result = (|| {
        let mut apps = Vec::new();
        for entry in std::fs::read_dir(&mount).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("app") {
                apps.push(p);
            }
        }
        let src = apps
            .into_iter()
            .next()
            .ok_or_else(|| "DMG has no .app bundle".to_string())?;
        let dest = stage.join(
            src.file_name()
                .ok_or_else(|| "bad app name".to_string())?,
        );
        let status = Command::new("ditto")
            .arg(&src)
            .arg(&dest)
            .status()
            .map_err(|e| format!("ditto: {e}"))?;
        if !status.success() {
            return Err("failed to copy app out of DMG".into());
        }
        Ok(dest)
    })();

    let _ = Command::new("hdiutil")
        .args(["detach", mount.to_str().unwrap_or(""), "-force"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = std::fs::remove_dir_all(&mount);

    result
}

#[cfg(target_os = "macos")]
fn spawn_replace_and_relaunch(staged_app: &Path, dest_app: &Path, pid: u32) -> Result<(), String> {
    let script_path = std::env::temp_dir().join(format!("nsr-apply-update-{pid}.sh"));
    let staged = staged_app.display().to_string();
    let dest = dest_app.display().to_string();
    let dest_parent = dest_app
        .parent()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "/Applications".into());

    let script = format!(
        r#"#!/bin/bash
set -euo pipefail
PID={pid}
STAGED="{staged}"
DEST="{dest}"
PARENT="{dest_parent}"
LOG="$HOME/Library/Logs/neon-signal-update.log"
mkdir -p "$(dirname "$LOG")"
exec >>"$LOG" 2>&1
echo "$(date) applying update → $DEST (wait for pid $PID)"
# Wait until the running app exits (so the bundle is not "in use").
for i in $(seq 1 120); do
  if ! kill -0 "$PID" 2>/dev/null; then
    break
  fi
  sleep 0.25
done
sleep 0.4
mkdir -p "$PARENT"
rm -rf "$DEST"
ditto "$STAGED" "$DEST"
xattr -dr com.apple.quarantine "$DEST" 2>/dev/null || true
codesign --force --deep -s - "$DEST" >/dev/null 2>&1 || true
open "$DEST"
rm -rf "$STAGED"
rm -f -- "$0"
echo "$(date) relaunch done"
"#
    );

    {
        let mut f = std::fs::File::create(&script_path).map_err(|e| e.to_string())?;
        f.write_all(script.as_bytes()).map_err(|e| e.to_string())?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&script_path)
            .map_err(|e| e.to_string())?
            .permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&script_path, perms).map_err(|e| e.to_string())?;
    }

    // Detach so the helper outlives this process.
    Command::new("bash")
        .arg(&script_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("spawn updater: {e}"))?;
    Ok(())
}

fn apply_downloaded_update(path: &Path) -> Result<UpdateDownloadResult, String> {
    #[cfg(target_os = "macos")]
    {
        let staged = stage_app_from_dmg(path)?;
        let dest = install_destination();
        let pid = std::process::id();
        spawn_replace_and_relaunch(&staged, &dest, pid)?;
        // Keep the DMG in Downloads for troubleshooting; user can delete later.
        return Ok(UpdateDownloadResult::InstalledAndRelaunching { dest });
    }
    #[cfg(not(target_os = "macos"))]
    {
        let bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        let _ = open_path(path);
        Ok(UpdateDownloadResult::Saved {
            path: path.to_path_buf(),
            bytes,
        })
    }
}

/// How often a long-running session re-asks GitHub for a newer release.
const RECHECK_INTERVAL: Duration = Duration::from_secs(4 * 60 * 60);

/// Background update checker. Poll `rx` each frame for results.
pub struct UpdateChecker {
    check_tx: Sender<UpdateCheckResult>,
    pub check_rx: Receiver<UpdateCheckResult>,
    download_tx: Sender<UpdateDownloadResult>,
    pub download_rx: Receiver<UpdateDownloadResult>,
    pub last: Option<UpdateCheckResult>,
    pub downloading: bool,
    started: bool,
    last_check_at: Option<Instant>,
    check_in_flight: bool,
}

impl Default for UpdateChecker {
    fn default() -> Self {
        Self::new()
    }
}

impl UpdateChecker {
    pub fn new() -> Self {
        let (check_tx, check_rx) = mpsc::channel();
        let (download_tx, download_rx) = mpsc::channel();
        Self {
            check_tx,
            check_rx,
            download_tx,
            download_rx,
            last: None,
            downloading: false,
            started: false,
            last_check_at: None,
            check_in_flight: false,
        }
    }

    /// Kick a silent check once after launch (and whenever Settings asks).
    pub fn start_check(&mut self) {
        if self.check_in_flight {
            return;
        }
        self.check_in_flight = true;
        self.last_check_at = Some(Instant::now());
        let tx = self.check_tx.clone();
        thread::Builder::new()
            .name("nsr-update-check".into())
            .spawn(move || {
                let result = match fetch_latest() {
                    Ok(r) => r,
                    Err(e) => UpdateCheckResult::Failed(e),
                };
                let _ = tx.send(result);
            })
            .ok();
        self.started = true;
    }

    pub fn ensure_started(&mut self) {
        if !self.started {
            self.start_check();
        }
    }

    /// Re-check GitHub periodically so long sessions still get notified.
    pub fn maybe_recheck(&mut self) {
        let due = match self.last_check_at {
            None => true,
            Some(t) => t.elapsed() >= RECHECK_INTERVAL,
        };
        if due && !self.check_in_flight {
            self.start_check();
        }
    }

    /// Download the release asset and install it (macOS auto-relaunch).
    pub fn start_download(&mut self, info: UpdateInfo) {
        if self.downloading {
            return;
        }
        self.downloading = true;
        let tx = self.download_tx.clone();
        thread::Builder::new()
            .name("nsr-update-download".into())
            .spawn(move || {
                let result = match download_asset(&info) {
                    Ok(path) => match apply_downloaded_update(&path) {
                        Ok(r) => r,
                        Err(e) => UpdateDownloadResult::Failed(e),
                    },
                    Err(e) => UpdateDownloadResult::Failed(e),
                };
                let _ = tx.send(result);
            })
            .ok();
    }

    pub fn open_release_page(&self, info: &UpdateInfo) {
        let _ = open_url(&info.release_url);
    }

    pub fn open_releases_list() {
        let _ = open_url(&format!("https://github.com/{REPO}/releases"));
    }

    /// Drain worker channels; returns true if UI should refresh status.
    pub fn poll(&mut self) -> Option<UpdateEvent> {
        let mut ev = None;
        while let Ok(r) = self.check_rx.try_recv() {
            self.check_in_flight = false;
            self.last = Some(r.clone());
            ev = Some(UpdateEvent::Check(r));
        }
        while let Ok(r) = self.download_rx.try_recv() {
            self.downloading = false;
            ev = Some(UpdateEvent::Download(r));
        }
        ev
    }
}

#[derive(Debug, Clone)]
pub enum UpdateEvent {
    Check(UpdateCheckResult),
    Download(UpdateDownloadResult),
}

#[cfg(not(target_os = "macos"))]
fn open_path(path: &std::path::Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(format!("/select,{}", path.display()))
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(parent) = path.parent() {
            std::process::Command::new("xdg-open")
                .arg(parent)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    #[cfg(not(any(target_os = "windows", unix)))]
    {
        let _ = path;
        Err("open path unsupported".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_ordering() {
        assert!(SemVer::parse("0.3.16").unwrap() < SemVer::parse("v0.3.17").unwrap());
        assert!(SemVer::parse("0.3.14").unwrap() > SemVer::parse("0.3.11").unwrap());
    }
}
