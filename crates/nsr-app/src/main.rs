//! Neon Signal Records — desktop DAW starter entrypoint.

use nsr_ui::NeonSignalApp;

fn load_window_icon() -> Option<eframe::egui::IconData> {
    // Prefer mid-size icons so the window/taskbar stays sharp without loading the 1024 master.
    let candidates = [
        std::path::PathBuf::from("assets/brand/nsr-icon-256.png"),
        std::path::PathBuf::from("assets/brand/nsr-icon-128.png"),
        std::path::PathBuf::from("assets/brand/nsr-icon-512.png"),
        std::path::PathBuf::from("assets/brand/nsr-logo-synthwave.png"),
    ];
    for path in candidates {
        let Ok(bytes) = std::fs::read(&path) else { continue };
        let Ok(img) = image::load_from_memory(&bytes) else { continue };
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        return Some(eframe::egui::IconData {
            rgba: rgba.into_raw(),
            width: w,
            height: h,
        });
    }
    None
}

fn main() -> eframe::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([960.0, 600.0])
        .with_title("Neon Signal Records");
    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Neon Signal Records",
        options,
        Box::new(|cc| Ok(Box::new(NeonSignalApp::new(cc)))),
    )
}
