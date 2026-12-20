//! Neon Signal Records — desktop DAW starter entrypoint.

use nsr_ui::NeonSignalApp;

fn window_icon_candidates() -> Vec<std::path::PathBuf> {
    let mut paths = vec![
        std::path::PathBuf::from("assets/brand/nsr-icon-256.png"),
        std::path::PathBuf::from("assets/brand/nsr-icon-512.png"),
        std::path::PathBuf::from("assets/brand/nsr-logo-synthwave.png"),
    ];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(macos) = exe.parent() {
            if let Some(contents) = macos.parent() {
                let brand = contents.join("Resources/assets/brand");
                paths.push(brand.join("nsr-icon-256.png"));
                paths.push(brand.join("nsr-icon-512.png"));
                paths.push(brand.join("nsr-logo-synthwave.png"));
            }
        }
    }
    if let Ok(dir) = std::env::var("NSR_ASSETS_DIR") {
        let brand = std::path::PathBuf::from(dir).join("brand");
        paths.push(brand.join("nsr-icon-256.png"));
        paths.push(brand.join("nsr-logo-synthwave.png"));
    }
    paths
}

fn load_window_icon() -> Option<eframe::egui::IconData> {
    for path in window_icon_candidates() {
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

fn preferred_renderer() -> eframe::Renderer {
    if let Ok(choice) = std::env::var("NSR_RENDERER") {
        match choice.trim().to_ascii_lowercase().as_str() {
            "glow" | "opengl" | "gl" => return eframe::Renderer::Glow,
            "wgpu" | "metal" => return eframe::Renderer::Wgpu,
            _ => {}
        }
    }
    // macOS deprecated OpenGL (`AppleIntelICLGraphicsGLDriver` can wedge
    // WindowServer under continuous redraws); use native Metal via wgpu.
    #[cfg(target_os = "macos")]
    {
        eframe::Renderer::Wgpu
    }
    #[cfg(not(target_os = "macos"))]
    {
        eframe::Renderer::Glow
    }
}

fn main() -> eframe::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    nsr_ui::install_panic_hook();

    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([960.0, 600.0])
        .with_title("Neon Signal Records");
    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        vsync: true,
        renderer: preferred_renderer(),
        ..Default::default()
    };

    eframe::run_native(
        "Neon Signal Records",
        options,
        Box::new(|cc| Ok(Box::new(NeonSignalApp::new(cc)))),
    )
}
