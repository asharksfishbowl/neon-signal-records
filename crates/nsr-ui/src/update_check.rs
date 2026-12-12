//! Check GitHub Releases for a newer Neon Signal Records build and download it.
//!
//! When you push a tagged release from the IDE / CI, the desktop app can notice
//! `releases/latest` and offer the matching platform asset (dmg / zip / tar.gz).

use std::cmp::Ordering;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use serde::Deserialize;

use crate::crash_report::open_url;

const REPO: &str = "asharksfishbowl/neon-signal-records";
const API_LATEST: &str = "https://api.github.com/repos/asharksfishbowl/neon-signal-records/releases/latest";
const USER_AGENT: &str = concat!("neon-signal-records/", env!("CARGO_PKG_VERSION"));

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
    Saved { path: PathBuf, bytes: u64 },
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

/// Background update checker. Poll `rx` each frame for results.
pub struct UpdateChecker {
    check_tx: Sender<UpdateCheckResult>,
    pub check_rx: Receiver<UpdateCheckResult>,
    download_tx: Sender<UpdateDownloadResult>,
    pub download_rx: Receiver<UpdateDownloadResult>,
    pub last: Option<UpdateCheckResult>,
    pub downloading: bool,
    started: bool,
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
        }
    }

    /// Kick a silent check once after launch (and whenever Settings asks).
    pub fn start_check(&mut self) {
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
                    Ok(path) => {
                        let bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                        // Reveal / open the installer so the user can apply it.
                        let _ = open_path(&path);
                        UpdateDownloadResult::Saved { path, bytes }
                    }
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

fn open_path(path: &std::path::Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(path)
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    #[cfg(target_os = "windows")]
    {
        // Reveal in Explorer so the user can unzip / replace the app.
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
    #[cfg(not(any(target_os = "macos", target_os = "windows", unix)))]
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
