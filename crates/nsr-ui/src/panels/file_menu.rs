//! File menu — New / Open / Save / Save As / Export for `.nsrproj` sessions.

use egui::{RichText, Ui};
use std::path::{Path, PathBuf};

use crate::theme::NEON_CYAN;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FileAction {
    #[default]
    None,
    New,
    Open,
    Save,
    SaveAs,
    Export,
    ExportWav,
    ExportMp3,
    ExportMidi,
}

/// Draw a macOS-style File menu. Returns the chosen action.
pub fn draw_file_menu(
    ui: &mut Ui,
    project_path: Option<&Path>,
    dirty: bool,
    master_export: &mut bool,
) -> FileAction {
    let mut action = FileAction::None;
    ui.menu_button(RichText::new(if dirty { "File *" } else { "File" }).strong().color(NEON_CYAN), |ui| {
        ui.set_min_width(220.0);
        if ui
            .add(egui::Button::new("New Project").shortcut_text(shortcut_label("N")))
            .clicked()
        {
            action = FileAction::New;
            ui.close_menu();
        }
        if ui
            .add(egui::Button::new("Open…").shortcut_text(shortcut_label("O")))
            .clicked()
        {
            action = FileAction::Open;
            ui.close_menu();
        }
        ui.separator();
        let save_label = if project_path.is_some() {
            "Save"
        } else {
            "Save…"
        };
        if ui
            .add(egui::Button::new(save_label).shortcut_text(shortcut_label("S")))
            .clicked()
        {
            action = FileAction::Save;
            ui.close_menu();
        }
        if ui
            .add(egui::Button::new("Save As…").shortcut_text(shortcut_label_shift("S")))
            .clicked()
        {
            action = FileAction::SaveAs;
            ui.close_menu();
        }
        ui.separator();
        if ui
            .add(egui::Button::new("Export JSON…").shortcut_text(shortcut_label_shift("E")))
            .on_hover_text("Shareable project JSON bundle")
            .clicked()
        {
            action = FileAction::Export;
            ui.close_menu();
        }
        ui.checkbox(master_export, "Master on export")
            .on_hover_text("Gentle EQ, glue compression and a −1 dB ceiling before the file is written");
        if ui
            .add(egui::Button::new("Export WAV…"))
            .on_hover_text("Offline bounce of the Arrangement (or Session scenes) to a WAV file")
            .clicked()
        {
            action = FileAction::ExportWav;
            ui.close_menu();
        }
        if ui
            .add(egui::Button::new("Export MP3…"))
            .on_hover_text("192 kbps MP3 bounce of the Arrangement (or Session scenes)")
            .clicked()
        {
            action = FileAction::ExportMp3;
            ui.close_menu();
        }
        if ui
            .add(egui::Button::new("Export MIDI…"))
            .on_hover_text("Standard MIDI File (.mid) with one track per part")
            .clicked()
        {
            action = FileAction::ExportMidi;
            ui.close_menu();
        }
        if let Some(path) = project_path {
            ui.separator();
            ui.label(
                RichText::new(format!(
                    "{}{}",
                    if dirty { "• " } else { "" },
                    path.file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("project")
                ))
                .small()
                .weak(),
            );
        }
    });
    action
}

fn shortcut_label(key: &str) -> String {
    if cfg!(target_os = "macos") {
        format!("⌘{key}")
    } else {
        format!("Ctrl+{key}")
    }
}

fn shortcut_label_shift(key: &str) -> String {
    if cfg!(target_os = "macos") {
        format!("⇧⌘{key}")
    } else {
        format!("Ctrl+Shift+{key}")
    }
}

/// Native open dialog for `.nsrproj` / `.json` project files.
pub fn pick_open_path() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Open Neon Signal Project")
        .add_filter("Neon Signal Project", &["nsrproj", "json"])
        .pick_file()
}

/// Native save dialog. Suggests `Untitled.nsrproj` or the current file name.
pub fn pick_save_path(suggested: Option<&Path>) -> Option<PathBuf> {
    let mut dlg = rfd::FileDialog::new()
        .set_title("Save Neon Signal Project")
        .add_filter("Neon Signal Project", &["nsrproj"]);
    if let Some(path) = suggested {
        if let Some(name) = path.file_name() {
            dlg = dlg.set_file_name(name.to_string_lossy());
        }
        if let Some(parent) = path.parent() {
            dlg = dlg.set_directory(parent);
        }
    } else {
        dlg = dlg.set_file_name("Untitled.nsrproj");
    }
    let mut path = dlg.save_file()?;
    if path.extension().is_none() {
        path.set_extension("nsrproj");
    }
    Some(path)
}

fn sanitize_stem(project_name: &str) -> String {
    project_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .to_string()
}

/// Native export dialog for shareable JSON.
pub fn pick_export_path(project_name: &str) -> Option<PathBuf> {
    let stem = sanitize_stem(project_name);
    let name = if stem.is_empty() {
        "neon-signal.nsrshare.json".into()
    } else {
        format!("{stem}.nsrshare.json")
    };
    let mut path = rfd::FileDialog::new()
        .set_title("Export Neon Signal JSON")
        .add_filter("NSR Share JSON", &["json"])
        .set_file_name(&name)
        .save_file()?;
    if path.extension().is_none() {
        path.set_extension("json");
    }
    Some(path)
}

/// Native save dialog for a bounced WAV.
pub fn pick_export_wav_path(project_name: &str) -> Option<PathBuf> {
    let stem = sanitize_stem(project_name);
    let name = if stem.is_empty() {
        "neon-signal.wav".into()
    } else {
        format!("{stem}.wav")
    };
    let mut path = rfd::FileDialog::new()
        .set_title("Export WAV")
        .add_filter("WAV audio", &["wav"])
        .set_file_name(&name)
        .save_file()?;
    if path.extension().is_none() {
        path.set_extension("wav");
    }
    Some(path)
}

/// Native save dialog for a bounced MP3.
pub fn pick_export_mp3_path(project_name: &str) -> Option<PathBuf> {
    let stem = sanitize_stem(project_name);
    let name = if stem.is_empty() {
        "neon-signal.mp3".into()
    } else {
        format!("{stem}.mp3")
    };
    let mut path = rfd::FileDialog::new()
        .set_title("Export MP3")
        .add_filter("MP3 audio", &["mp3"])
        .set_file_name(&name)
        .save_file()?;
    if path.extension().is_none() {
        path.set_extension("mp3");
    }
    Some(path)
}

/// Native save dialog for a Standard MIDI File.
pub fn pick_export_midi_path(project_name: &str) -> Option<PathBuf> {
    let stem = sanitize_stem(project_name);
    let name = if stem.is_empty() {
        "neon-signal.mid".into()
    } else {
        format!("{stem}.mid")
    };
    let mut path = rfd::FileDialog::new()
        .set_title("Export MIDI")
        .add_filter("MIDI file", &["mid", "midi"])
        .set_file_name(&name)
        .save_file()?;
    if path.extension().is_none() {
        path.set_extension("mid");
    }
    Some(path)
}

/// Ask before discarding unsaved work. Returns true if it's OK to proceed.
pub fn confirm_discard_unsaved() -> bool {
    rfd::MessageDialog::new()
        .set_title("Unsaved changes")
        .set_description("This project has unsaved changes. Discard them?")
        .set_buttons(rfd::MessageButtons::OkCancel)
        .set_level(rfd::MessageLevel::Warning)
        .show()
        == rfd::MessageDialogResult::Ok
}
