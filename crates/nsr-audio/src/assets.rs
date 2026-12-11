//! Resolve bundled asset directories for both `cargo run` and packaged installs.
//!
//! Search order:
//! 1. `NSR_ASSETS_DIR` env override (must contain `soundfonts/` / `samples/`)
//! 2. macOS app bundle: `Contents/Resources` next to `Contents/MacOS/<exe>`
//! 3. Directory containing the executable
//! 4. Current working directory
//! 5. Workspace `assets/` via `CARGO_MANIFEST_DIR` (dev builds)

use std::env;
use std::path::{Path, PathBuf};

/// Root `assets/` directory when found (contains `soundfonts/`, `samples/`, …).
pub fn assets_root() -> Option<PathBuf> {
    for candidate in asset_root_candidates() {
        if looks_like_assets_root(&candidate) {
            return Some(candidate);
        }
    }
    None
}

/// Directory that should contain `FluidR3_GM.sf2`.
pub fn soundfonts_dir() -> PathBuf {
    if let Some(root) = assets_root() {
        return root.join("soundfonts");
    }
    workspace_assets().join("soundfonts")
}

/// Directory that should contain `finger/` + `pick/` bass sample banks.
pub fn bass_samples_dir() -> PathBuf {
    if let Some(root) = assets_root() {
        let bass = root.join("samples").join("bass");
        if bass.join("finger").is_dir() {
            return bass;
        }
    }
    // Prefer an existing finger bank among known fallbacks.
    for candidate in bass_dir_candidates() {
        if candidate.join("finger").is_dir() {
            return candidate;
        }
    }
    workspace_assets().join("samples").join("bass")
}

fn looks_like_assets_root(path: &Path) -> bool {
    path.join("soundfonts").is_dir()
        || path.join("samples").join("bass").join("finger").is_dir()
        || path.join("samples").is_dir()
}

fn asset_root_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();

    if let Ok(dir) = env::var("NSR_ASSETS_DIR") {
        let p = PathBuf::from(dir);
        // Accept either the assets root or a parent that contains assets/.
        out.push(p.clone());
        if p.file_name().and_then(|s| s.to_str()) != Some("assets") {
            out.push(p.join("assets"));
        }
    }

    if let Some(exe) = executable_dir() {
        // Neon Signal Records.app/Contents/MacOS → …/Contents/Resources/assets
        out.push(exe.join("../Resources/assets"));
        out.push(exe.join("Resources/assets"));
        out.push(exe.join("assets"));
        out.push(exe.join("../assets"));
    }

    if let Ok(cwd) = env::current_dir() {
        out.push(cwd.join("assets"));
    }

    out.push(workspace_assets());

    // Normalize `..` components for cleaner logs / existence checks.
    out.into_iter()
        .map(|p| normalize_path(&p))
        .collect()
}

fn bass_dir_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(root) = assets_root() {
        out.push(root.join("samples").join("bass"));
    }
    for root in asset_root_candidates() {
        out.push(root.join("samples").join("bass"));
    }
    out.push(PathBuf::from("assets/samples/bass"));
    out.push(workspace_assets().join("samples").join("bass"));
    out
}

fn workspace_assets() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

fn executable_dir() -> Option<PathBuf> {
    env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
}

fn normalize_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_assets_resolves_in_dev() {
        let root = workspace_assets();
        // Repo checkout always has assets/samples (soundfonts may be gitignored).
        assert!(
            root.join("samples").exists() || root.join("soundfonts").exists(),
            "expected workspace assets at {}",
            root.display()
        );
    }
}
