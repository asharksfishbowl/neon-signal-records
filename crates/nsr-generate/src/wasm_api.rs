//! WASM bindings for the mobile DAW — same Generate engine as Mac desktop.

use nsr_core::Project;
use wasm_bindgen::prelude::*;

use crate::roles::{ScaleKind, SongGenerateInput, SongState};
use crate::song::apply_generate_song;
use crate::styles::GenerateStyle;

#[wasm_bindgen(start)]
pub fn wasm_start() {
    console_error_panic_hook::set_once();
}

fn parse_scale(s: &str) -> ScaleKind {
    match s.to_ascii_lowercase().as_str() {
        "major" => ScaleKind::Major,
        "dorian" => ScaleKind::Dorian,
        "mixolydian" => ScaleKind::Mixolydian,
        "phrygian" => ScaleKind::Phrygian,
        "lydian" => ScaleKind::Lydian,
        "harmonicminor" | "harmonic_minor" | "harmonic-minor" => ScaleKind::HarmonicMinor,
        "melodicminor" | "melodic_minor" | "melodic-minor" => ScaleKind::MelodicMinor,
        "locrian" => ScaleKind::Locrian,
        "phrygiandominant" | "phrygian_dominant" | "phrygian-dominant" => ScaleKind::PhrygianDominant,
        "blues" => ScaleKind::Blues,
        "minorpentatonic" | "minor_pentatonic" | "minor-pentatonic" => ScaleKind::MinorPentatonic,
        "majorpentatonic" | "major_pentatonic" | "major-pentatonic" => ScaleKind::MajorPentatonic,
        _ => ScaleKind::Minor,
    }
}

/// Run Random Song on a blank factory project (exact Mac logic).
///
/// `input_json` is [`SongGenerateInput`]:
/// `{ "seed", "style_label", "root", "scale", "surprise" }`
///
/// Returns `{ "ok": true, "message": "...", "project": <nsr-core Project JSON> }`
/// or `{ "ok": false, "error": "..." }`.
#[wasm_bindgen]
pub fn generate_song_json(input_json: &str) -> String {
    let input: SongGenerateInput = match serde_json::from_str(input_json) {
        Ok(v) => v,
        Err(e) => {
            return serde_json::json!({ "ok": false, "error": format!("input: {e}") }).to_string();
        }
    };

    let style = if input.surprise {
        GenerateStyle::default()
    } else {
        GenerateStyle::named(&input.style_label).unwrap_or_default()
    };

    let mut state = SongState {
        seed: input.seed,
        style,
        root: input.root % 12,
        scale: input.scale,
    };

    let mut project = Project::blank();
    match apply_generate_song(&mut project, &mut state, input.surprise) {
        Ok(message) => serde_json::json!({
            "ok": true,
            "message": message,
            "seed": state.seed,
            "style_label": state.style.label(),
            "root": state.root,
            "scale": format!("{:?}", state.scale),
            "project": project,
        })
        .to_string(),
        Err(error) => serde_json::json!({ "ok": false, "error": error }).to_string(),
    }
}

/// Convenience: build input from discrete JS args (avoids TS having to match serde names).
#[wasm_bindgen]
pub fn generate_song(
    seed: u32,
    style_label: &str,
    root: u8,
    scale: &str,
    surprise: bool,
) -> String {
    let input = SongGenerateInput {
        seed,
        style_label: style_label.to_string(),
        root,
        scale: parse_scale(scale),
        surprise,
    };
    match serde_json::to_string(&input) {
        Ok(json) => generate_song_json(&json),
        Err(e) => serde_json::json!({ "ok": false, "error": format!("encode: {e}") }).to_string(),
    }
}

/// List every Generate style label (for the mobile picker).
#[wasm_bindgen]
pub fn list_style_labels() -> String {
    let labels: Vec<&str> = GenerateStyle::all().map(|s| s.label()).collect();
    serde_json::to_string(&labels).unwrap_or_else(|_| "[]".into())
}
