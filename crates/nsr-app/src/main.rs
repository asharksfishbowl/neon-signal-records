//! Neon Signal Records — desktop DAW starter entrypoint.

use nsr_ui::NeonSignalApp;

fn main() -> eframe::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([960.0, 600.0])
            .with_title("Neon Signal Records"),
        ..Default::default()
    };

    eframe::run_native(
        "Neon Signal Records",
        options,
        Box::new(|cc| Ok(Box::new(NeonSignalApp::new(cc)))),
    )
}
