//! Crash / bug reports → prefilled GitHub issues (no embedded tokens).
//!
//! Panics write a pending report to a temp file; the next launch (or an
//! in-session catch) offers “Report on GitHub”, which opens the browser to
//! `issues/new` with title + body filled in.

use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;

const REPO_ISSUES_NEW: &str =
    "https://github.com/asharksfishbowl/neon-signal-records/issues/new";
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone)]
pub struct CrashReport {
    pub title: String,
    /// Short line for the in-app dialog.
    pub summary: String,
    pub body: String,
}

impl CrashReport {
    pub fn generate_panic(kind: &str, context: &str, panic_text: &str) -> Self {
        let panic_text = truncate(panic_text, 2_500);
        let title = format!("Generate crash ({kind}) — v{APP_VERSION}");
        let summary = format!("Generate {kind} crashed: {}", first_line(&panic_text));
        let body = format!(
            "### Generate crash\n\n\
             **Kind:** `{kind}`\n\
             **App:** Neon Signal Records v{APP_VERSION}\n\
             **OS:** `{os}`\n\
             **Arch:** `{arch}`\n\n\
             #### Generate context\n\
             ```\n{context}\n```\n\n\
             #### Panic / error\n\
             ```\n{panic_text}\n```\n\n\
             #### Steps\n\
             1. Open Generate\n\
             2. …\n\n\
             <!-- Please add anything else you remember (style, seed, track count). -->\n",
            os = std::env::consts::OS,
            arch = std::env::consts::ARCH,
        );
        Self {
            title,
            summary,
            body,
        }
    }

    pub fn soft_failure(kind: &str, context: &str, error: &str) -> Self {
        let mut report = Self::generate_panic(kind, context, error);
        report.title = format!("Generate error ({kind}) — v{APP_VERSION}");
        report.summary = format!("Generate {kind} failed: {}", first_line(error));
        report
    }

    pub fn general(summary: impl Into<String>, details: impl Into<String>) -> Self {
        let summary = summary.into();
        let details = truncate(&details.into(), 2_500);
        let title = format!("Bug report — v{APP_VERSION}");
        let body = format!(
            "### Bug report\n\n\
             **App:** Neon Signal Records v{APP_VERSION}\n\
             **OS:** `{os}`\n\
             **Arch:** `{arch}`\n\n\
             #### Summary\n\
             {summary}\n\n\
             #### Details\n\
             ```\n{details}\n```\n\n\
             #### Steps to reproduce\n\
             1. \n",
            os = std::env::consts::OS,
            arch = std::env::consts::ARCH,
        );
        Self {
            title,
            summary,
            body,
        }
    }

    /// Manual feedback from the always-available Report button.
    pub fn feedback(notes: &str, screenshot_path: Option<&std::path::Path>, context: &str) -> Self {
        let notes = truncate(notes.trim(), 2_500);
        let notes = if notes.is_empty() {
            "(no notes — see screenshot / context)".to_string()
        } else {
            notes
        };
        let shot = match screenshot_path {
            Some(p) => format!(
                "#### Screenshot\n\
                 Saved on this machine:\n\
                 `{path}`\n\n\
                 Please drag that PNG onto this GitHub issue (GitHub cannot attach files via the URL).\n",
                path = p.display()
            ),
            None => "#### Screenshot\nNot captured.\n".into(),
        };
        let title = format!("Feedback — v{APP_VERSION}");
        let summary = format!("Feedback: {}", first_line(&notes));
        let body = format!(
            "### Feedback / bug report\n\n\
             **App:** Neon Signal Records desktop v{APP_VERSION}\n\
             **OS:** `{os}`\n\
             **Arch:** `{arch}`\n\n\
             #### What happened\n\
             {notes}\n\n\
             {shot}\n\
             #### App context\n\
             ```\n{context}\n```\n\n\
             #### Steps to reproduce\n\
             1. \n",
            os = std::env::consts::OS,
            arch = std::env::consts::ARCH,
            context = truncate(context, 1_500),
        );
        Self {
            title,
            summary,
            body,
        }
    }

    pub fn github_url(&self) -> String {
        format!(
            "{REPO_ISSUES_NEW}?title={}&body={}&labels={}",
            percent_encode(&self.title),
            percent_encode(&self.body),
            percent_encode("bug"),
        )
    }
}

fn first_line(s: &str) -> String {
    s.lines()
        .next()
        .unwrap_or(s)
        .chars()
        .take(120)
        .collect()
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        format!("{}…\n[truncated]", &s[..max])
    }
}

fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn crash_path() -> PathBuf {
    std::env::temp_dir().join("neon-signal-records-last-crash.txt")
}

/// Persist a report so a hard crash can still be filed on the next launch.
pub fn save_pending(report: &CrashReport) {
    let text = format!(
        "TITLE:{}\nSUMMARY:{}\n---\n{}",
        report.title.replace('\n', " "),
        report.summary.replace('\n', " "),
        report.body
    );
    let _ = fs::write(crash_path(), text);
}

pub fn clear_pending() {
    let _ = fs::remove_file(crash_path());
}

/// Load and clear a crash left by a previous run / panic hook.
pub fn take_pending() -> Option<CrashReport> {
    let path = crash_path();
    let text = fs::read_to_string(&path).ok()?;
    let _ = fs::remove_file(&path);
    let mut title = format!("Crash — v{APP_VERSION}");
    let mut summary = "The app crashed last time.".to_string();
    let mut body = text.clone();
    if let Some(rest) = text.strip_prefix("TITLE:") {
        let mut lines = rest.lines();
        if let Some(t) = lines.next() {
            title = t.trim().to_string();
        }
        if let Some(s) = lines.next().and_then(|l| l.strip_prefix("SUMMARY:")) {
            summary = s.trim().to_string();
        }
        let joined: String = lines.collect::<Vec<_>>().join("\n");
        if let Some(b) = joined.strip_prefix("---\n") {
            body = b.to_string();
        } else if joined.starts_with("---") {
            body = joined.trim_start_matches('-').trim_start().to_string();
        }
    } else {
        body = format!(
            "### Crash\n\n**App:** v{APP_VERSION}\n**OS:** `{}`\n\n```\n{text}\n```\n",
            std::env::consts::OS
        );
    }
    Some(CrashReport {
        title,
        summary,
        body,
    })
}

pub fn open_github_issue(report: &CrashReport) -> Result<(), String> {
    open_url(&report.github_url())
}

pub fn open_url(url: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(url)
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", unix)))]
    {
        let _ = url;
        Err("opening URLs is not supported on this platform".into())
    }
}

fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "unknown panic payload".into()
    }
}

pub fn panic_payload_message(payload: Box<dyn std::any::Any + Send>) -> String {
    panic_text(payload.as_ref())
}

/// Install once: write a pending crash file, then chain to the previous hook.
pub fn install_panic_hook() {
    static HOOK: OnceLock<()> = OnceLock::new();
    HOOK.get_or_init(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let location = info
                .location()
                .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
                .unwrap_or_else(|| "unknown".into());
            let msg = panic_text(info.payload());
            let report = CrashReport::general(
                format!("Panic at {location}"),
                format!("{msg}\n\nLocation: {location}"),
            );
            save_pending(&report);
            prev(info);
        }));
    });
}

/// egui modal for a pending crash / Generate failure.
pub fn draw_crash_dialog(
    ctx: &egui::Context,
    report: &CrashReport,
) -> CrashDialogAction {
    let mut action = CrashDialogAction::None;
    egui::Window::new("Report a problem")
        .id(egui::Id::new("nsr_crash_report"))
        .collapsible(false)
        .resizable(true)
        .default_width(420.0)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.label(
                egui::RichText::new(&report.summary)
                    .strong()
                    .color(egui::Color32::from_rgb(255, 140, 160)),
            );
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(
                    "Open a GitHub issue with crash details prefilled. You can edit before submitting.",
                )
                .small()
                .weak(),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui
                    .button(egui::RichText::new("Report on GitHub").strong())
                    .on_hover_text("Opens github.com/…/issues/new in your browser")
                    .clicked()
                {
                    action = CrashDialogAction::Report;
                }
                if ui.button("Dismiss").clicked() {
                    action = CrashDialogAction::Dismiss;
                }
                if ui
                    .small_button("Copy details")
                    .on_hover_text("Copy the issue body to the clipboard")
                    .clicked()
                {
                    ui.output_mut(|o| o.copied_text = report.body.clone());
                    action = CrashDialogAction::Copied;
                }
            });
        });
    action
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CrashDialogAction {
    #[default]
    None,
    Report,
    Dismiss,
    Copied,
}

/// Always-available feedback form (status bar Report button).
#[derive(Debug, Clone)]
pub struct FeedbackState {
    pub open: bool,
    pub notes: String,
    pub include_screenshot: bool,
    pub screenshot_path: Option<PathBuf>,
    pub awaiting_screenshot: bool,
    /// After a successful capture, open the GitHub issue automatically.
    pub submit_after_capture: bool,
    pub status: String,
}

impl Default for FeedbackState {
    fn default() -> Self {
        Self {
            open: false,
            notes: String::new(),
            include_screenshot: true,
            screenshot_path: None,
            awaiting_screenshot: false,
            submit_after_capture: false,
            status: String::new(),
        }
    }
}

impl FeedbackState {
    pub fn open_fresh(&mut self) {
        self.open = true;
        self.notes.clear();
        self.include_screenshot = true;
        self.screenshot_path = None;
        self.awaiting_screenshot = false;
        self.submit_after_capture = false;
        self.status = "Describe the issue, optionally capture a screenshot, then open GitHub."
            .into();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FeedbackDialogAction {
    #[default]
    None,
    CaptureScreenshot,
    Submit,
    Dismiss,
    RevealScreenshot,
}

pub fn draw_feedback_dialog(ctx: &egui::Context, state: &mut FeedbackState) -> FeedbackDialogAction {
    if !state.open {
        return FeedbackDialogAction::None;
    }
    let mut action = FeedbackDialogAction::None;
    let mut open = state.open;
    egui::Window::new("Report an issue")
        .id(egui::Id::new("nsr_feedback"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(460.0)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.label(
                egui::RichText::new("Send feedback anytime — opens a prefilled GitHub issue.")
                    .small()
                    .weak(),
            );
            ui.add_space(8.0);
            ui.label("What happened?");
            ui.add(
                egui::TextEdit::multiline(&mut state.notes)
                    .desired_rows(5)
                    .desired_width(f32::INFINITY)
                    .hint_text("Steps, expected vs actual, style/seed if Generate…"),
            );
            ui.add_space(6.0);
            ui.checkbox(
                &mut state.include_screenshot,
                "Include screenshot of the app window",
            );
            if let Some(path) = &state.screenshot_path {
                ui.label(
                    egui::RichText::new(format!("Captured: {}", path.display()))
                        .small()
                        .color(egui::Color32::from_rgb(0x2d, 0xe2, 0xe6)),
                );
                if ui.small_button("Show in folder").clicked() {
                    action = FeedbackDialogAction::RevealScreenshot;
                }
            } else if state.awaiting_screenshot {
                ui.label(
                    egui::RichText::new("Capturing screenshot…")
                        .small()
                        .weak(),
                );
            }
            if !state.status.is_empty() {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(&state.status).small().weak());
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if state.include_screenshot && state.screenshot_path.is_none() {
                    let label = if state.awaiting_screenshot {
                        "Capturing…"
                    } else {
                        "Capture screenshot"
                    };
                    if ui
                        .add_enabled(!state.awaiting_screenshot, egui::Button::new(label))
                        .clicked()
                    {
                        action = FeedbackDialogAction::CaptureScreenshot;
                    }
                }
                if ui
                    .button(egui::RichText::new("Open GitHub issue").strong())
                    .on_hover_text("Prefills title/body — attach the PNG on GitHub if you captured one")
                    .clicked()
                {
                    action = FeedbackDialogAction::Submit;
                }
                if ui.button("Cancel").clicked() {
                    action = FeedbackDialogAction::Dismiss;
                }
            });
        });
    state.open = open;
    if !open && action == FeedbackDialogAction::None {
        action = FeedbackDialogAction::Dismiss;
    }
    action
}

/// Save an egui framebuffer screenshot under Downloads (or temp).
pub fn save_screenshot_png(image: &egui::ColorImage) -> Result<PathBuf, String> {
    let w = image.width();
    let h = image.height();
    let mut rgba = Vec::with_capacity(w * h * 4);
    for px in &image.pixels {
        rgba.push(px.r());
        rgba.push(px.g());
        rgba.push(px.b());
        rgba.push(px.a());
    }
    let buf = image::RgbaImage::from_raw(w as u32, h as u32, rgba)
        .ok_or_else(|| "screenshot buffer size mismatch".to_string())?;
    let dir = screenshot_dir();
    let _ = fs::create_dir_all(&dir);
    let name = format!(
        "nsr-screenshot-{}.png",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    );
    let path = dir.join(name);
    buf.save(&path).map_err(|e| e.to_string())?;
    Ok(path)
}

fn screenshot_dir() -> PathBuf {
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        let downloads = PathBuf::from(&home).join("Downloads");
        if downloads.is_dir() {
            return downloads;
        }
        return PathBuf::from(home);
    }
    std::env::temp_dir()
}

pub fn reveal_path(path: &std::path::Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg("-R")
            .arg(path)
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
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
    #[cfg(not(any(target_os = "macos", target_os = "windows", unix)))]
    {
        let _ = path;
        Err("reveal unsupported".into())
    }
}
