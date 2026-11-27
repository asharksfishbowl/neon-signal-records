use egui::{RichText, Ui};

use crate::theme::BRAND_PURPLE_EGUI;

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
            body: "This is a Session View: scenes (rows) × tracks (columns). Each cell is a clip you can launch live — like painting a set in real time.".into(),
        },
        LessonStep {
            title: "Launch a clip".into(),
            body: "Click a colored clip cell to start it. Only one clip plays per track. Use the ▶ on the left to launch an entire scene at once.".into(),
        },
        LessonStep {
            title: "Transport & tempo".into(),
            body: "Use Play / Stop / Record in the top bar. Drag the BPM value to match your synthwave pulse — 100–140 BPM is a classic range.".into(),
        },
        LessonStep {
            title: "Instruments & devices".into(),
            body: "The Browser lists preset instruments (sine/saw stubs). Select a track and load effects into the Device Rack to shape the tone.".into(),
        },
        LessonStep {
            title: "Push & performance".into(),
            body: "Connect a Push-class pad controller (stub for now) to launch clips from hardware. Pads map to the session grid for stage performance.".into(),
        },
        LessonStep {
            title: "Next steps".into(),
            body: "Export your project JSON via collab tools, sketch arrangement markers, and grow Neon Signal into your label’s teaching + production home.".into(),
        },
    ]
}

pub fn draw_teach_mode(ui: &mut Ui, teach: &mut TeachState) {
    ui.label(
        RichText::new("Teach Mode")
            .strong()
            .color(BRAND_PURPLE_EGUI),
    );
    ui.label(
        RichText::new("Music production lessons")
            .small()
            .weak(),
    );
    ui.add_space(6.0);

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

    // Progress dots
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        for i in 0..n {
            let filled = i <= teach.step;
            let c = if filled {
                BRAND_PURPLE_EGUI
            } else {
                egui::Color32::from_rgb(0x40, 0x30, 0x50)
            };
            ui.colored_label(c, "●");
        }
    });
}
