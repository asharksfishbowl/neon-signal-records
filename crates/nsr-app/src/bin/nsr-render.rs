//! Offline bounce of the demo progression to a WAV file.
//!
//! ```bash
//! cargo run -p nsr-app --bin nsr-render -- progression.wav
//! ```

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

use nsr_audio::bounce_project_wav;
use nsr_core::Project;

fn main() -> ExitCode {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let out = env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("neon-signal-progression.wav"));

    let project = Project::demo();
    let sample_rate = 48_000.0;

    match bounce_project_wav(&project, &out, sample_rate) {
        Ok(frames) => {
            let secs = frames as f32 / sample_rate;
            println!(
                "Rendered {} scenes → {} ({frames} frames, {secs:.1}s @ {sample_rate} Hz)",
                project.scenes.len(),
                out.display()
            );
            for (i, scene) in project.scenes.iter().enumerate() {
                println!("  scene {i}: {}", scene.name);
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("render failed: {e}");
            ExitCode::FAILURE
        }
    }
}
