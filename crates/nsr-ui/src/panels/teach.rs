use egui::{RichText, Ui};

use crate::theme::{BRAND_PURPLE_EGUI, NEON_CYAN, NEON_MAGENTA};

#[derive(Debug, Clone)]
pub struct TeachState {
    pub step: usize,
    pub lessons: Vec<LessonStep>,
}

#[derive(Debug, Clone)]
pub struct LessonStep {
    pub title: String,
    pub body: String,
}

impl Default for TeachState {
    fn default() -> Self {
        Self {
            step: 0,
            lessons: default_lessons(),
        }
    }
}

fn default_lessons() -> Vec<LessonStep> {
    vec![
        LessonStep {
            title: "Welcome to Neon Signal".into(),
            body: "Session View is scenes (rows) × tracks (columns). Launch clips live — then watch the neon piano light up as you play.".into(),
        },
        LessonStep {
            title: "Play the glowing keys".into(),
            body: "Live keys (MiniLab / A–K) and playing clips both light the neon piano. Launch a scene, watch the track paint cyan / magenta / sunset as each step fires.".into(),
        },
        LessonStep {
            title: "Launch a clip".into(),
            body: "Switch to Session, click a colored clip to start it. One clip per track. Use ▶ on the left to fire a whole scene — Teach mirrors whatever the track is playing.".into(),
        },
        LessonStep {
            title: "Generate a progression".into(),
            body: "Open Generate, pick a key + scale (or Random in key), hit Generate onto your Piano track, Play a scene, and follow the glowing keys.".into(),
        },
        LessonStep {
            title: "Levels & tone".into(),
            body: "Ride the Levels strip — green→red meters show peaks. Dial Master down if chords clip. Add Reverb on the Device Rack for space.".into(),
        },
        LessonStep {
            title: "Controllers".into(),
            body: "Settings → MIDI connects any controller. Arm a track (R) so live notes hit the right instrument — Grand Piano is ready by default.".into(),
        },
    ]
}

/// Full Teach workspace (lesson copy + tips). Piano overlay is drawn by the app below.
pub fn draw_teach_mode(ui: &mut Ui, teach: &mut TeachState) {
    ui.label(
        RichText::new("Teach Mode")
            .heading()
            .color(NEON_MAGENTA),
    );
    ui.label(
        RichText::new("Learn the box · watch the neon keys answer every note")
            .small()
            .color(NEON_CYAN),
    );
    ui.add_space(8.0);

    if teach.lessons.is_empty() {
        return;
    }

    let n = teach.lessons.len();
    teach.step = teach.step.min(n - 1);
    let lesson = &teach.lessons[teach.step];

    ui.label(
        RichText::new(format!("Step {} / {}", teach.step + 1, n))
            .small()
            .color(BRAND_PURPLE_EGUI),
    );
    ui.heading(&lesson.title);
    ui.add_space(4.0);
    ui.label(&lesson.body);

    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if ui
            .add_enabled(teach.step > 0, egui::Button::new("← Prev"))
            .clicked()
        {
            teach.step -= 1;
        }
        if ui
            .add_enabled(teach.step + 1 < n, egui::Button::new("Next →"))
            .clicked()
        {
            teach.step += 1;
        }
    });

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        for i in 0..n {
            let filled = i <= teach.step;
            let c = if filled {
                NEON_MAGENTA
            } else {
                egui::Color32::from_rgb(0x40, 0x30, 0x50)
            };
            ui.colored_label(c, "●");
        }
    });
}
