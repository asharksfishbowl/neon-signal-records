//! Clip editor — piano roll with movable, resizable notes, a velocity lane,
//! loop length, stretch and zoom.

use std::collections::BTreeSet;

use egui::{Color32, CursorIcon, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use nsr_core::{Clip, ClipKind, FollowAction, InstrumentKind, Project};

use super::grid::{navigate, snap_to, zoom_at, Snap, TimeAxis};
use crate::history::History;
use crate::theme::{dimmed, rgb, NEON_CYAN, NEON_MAGENTA, NEON_SUNSET};

const KEYS_W: f32 = 52.0;
const RULER_H: f32 = 18.0;
const VEL_H: f32 = 42.0;
const ZOOM_X: (f32, f32) = (2.0, 600.0);
const ZOOM_Y: (f32, f32) = (6.0, 30.0);
const SNAPS: [Snap; 6] = [
    Snap::Auto,
    Snap::Bar,
    Snap::Quarter,
    Snap::Eighth,
    Snap::Sixteenth,
    Snap::ThirtySecond,
];

type Note = (usize, u8);

#[derive(Debug, Clone)]
enum NoteDrag {
    Move { base: Clip, picked: Vec<Note>, note: Note, grab_beat: f32 },
    Resize { base: Clip, picked: Vec<Note>, note: Note },
    /// Rubber band, from a beat and a row.
    Marquee { beat: f32, row: f32, keep: BTreeSet<Note> },
    Paint { erase: bool },
    LoopEnd { base: Clip },
}

#[derive(Debug, Clone)]
pub struct ClipEditorState {
    px_per_beat: f32,
    row_h: f32,
    scroll_beat: f32,
    scroll_y: f32,
    snap: Snap,
    draw: bool,
    fold: bool,
    selected: BTreeSet<Note>,
    drag: Option<NoteDrag>,
    /// Clip the view was last fitted to.
    shown: Option<(usize, usize)>,
}

impl Default for ClipEditorState {
    fn default() -> Self {
        Self {
            px_per_beat: 60.0,
            row_h: 12.0,
            scroll_beat: 0.0,
            scroll_y: 0.0,
            snap: Snap::Auto,
            draw: false,
            fold: false,
            selected: BTreeSet::new(),
            drag: None,
            shown: None,
        }
    }
}

impl ClipEditorState {
    /// Fit the view to the clip the next time it is drawn.
    pub fn refit(&mut self) {
        self.shown = None;
    }

    pub fn has_selection(&self) -> bool {
        !self.selected.is_empty()
    }

    pub fn toggle_draw(&mut self) {
        self.draw = !self.draw;
    }
}

/// Edits on the selected notes, from the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteEdit {
    SelectAll,
    Delete,
    Duplicate,
    /// Steps of the current grid, and semitones.
    Move(i32, i32),
}

/// Apply a keyboard edit to the notes of a clip. Returns false if there was
/// nothing to do.
pub fn edit_notes(
    project: &mut Project,
    history: &mut History,
    state: &mut ClipEditorState,
    (track, scene): (usize, usize),
    edit: NoteEdit,
) -> bool {
    let bpb = project.beats_per_bar;
    let Some(clip) = project.tracks.get(track).and_then(|t| t.clips.get(scene)) else {
        return false;
    };
    if edit == NoteEdit::SelectAll {
        state.selected = all_notes(clip);
        return true;
    }
    if state.selected.is_empty() {
        return false;
    }
    history.checkpoint(project);
    let clip = &mut project.tracks[track].clips[scene];
    let picked: Vec<Note> = state.selected.iter().copied().collect();
    match edit {
        NoteEdit::SelectAll => {}
        NoteEdit::Delete => {
            for (s, n) in picked {
                clip.delete_note(s, n);
            }
            state.selected.clear();
        }
        NoteEdit::Move(grid_steps, semitones) => {
            let per = grid_in_steps(state.snap, state.px_per_beat, bpb, clip) as i32;
            state.selected = clip
                .move_notes(&picked, grid_steps * per, semitones)
                .into_iter()
                .collect();
        }
        NoteEdit::Duplicate => {
            state.selected = duplicate_notes(clip, &picked).into_iter().collect();
        }
    }
    true
}

fn all_notes(clip: &Clip) -> BTreeSet<Note> {
    (0..clip.notes.len())
        .flat_map(|s| clip.hits_at(s).into_iter().map(move |n| (s, n)))
        .collect()
}

/// Copy notes right after themselves, growing the loop if they don't fit.
fn duplicate_notes(clip: &mut Clip, picked: &[Note]) -> Vec<Note> {
    let (Some(first), Some(last)) = (
        picked.iter().map(|p| p.0).min(),
        picked.iter().map(|&(s, _)| s + clip.hold_at(s) as usize).max(),
    ) else {
        return Vec::new();
    };
    // Whole beats, so the copy lands on the same part of the beat.
    let per_beat = (1.0 / clip.step_beats()).round().max(1.0) as usize;
    let span = (last - first).max(1).div_ceil(per_beat) * per_beat;
    let need = picked.iter().map(|p| p.0 + span + 1).max().unwrap_or(0);
    if need > clip.notes.len() {
        let steps = clip.notes.len();
        clip.set_loop_length(clip.length_beats * need.div_ceil(steps) as f32);
        if need > clip.notes.len() {
            return picked.to_vec();
        }
    }
    let mut out = Vec::new();
    for &(s, n) in picked {
        let fresh = clip.hits_at(s + span).is_empty();
        clip.add_note(s + span, n, clip.hold_at(s));
        if fresh {
            clip.set_velocity(s + span, clip.velocity_at(s));
        }
        out.push((s + span, n));
    }
    out
}

/// Current grid as a whole number of clip steps.
fn grid_in_steps(snap: Snap, px_per_beat: f32, bpb: f32, clip: &Clip) -> usize {
    let grid = snap.beats(px_per_beat, bpb);
    (grid / clip.step_beats()).round().max(1.0) as usize
}

#[derive(Debug, Default)]
pub struct ClipEditorOutput {
    /// A note to preview, because it was added or changed pitch.
    pub audition: Option<u8>,
    /// The user clicked or dragged in here, so shortcuts apply to notes.
    pub focused: bool,
    pub message: Option<String>,
}

/// Draw the editor for one clip. `region` is the selected region if it plays
/// this clip; `play_beat` is the position inside the clip while it sounds.
pub fn draw_clip_editor(
    ui: &mut Ui,
    project: &mut Project,
    history: &mut History,
    state: &mut ClipEditorState,
    clip_at: Option<(usize, usize)>,
    region: Option<usize>,
    play_beat: Option<f32>,
) -> ClipEditorOutput {
    let mut out = ClipEditorOutput::default();
    let valid = clip_at.filter(|&(t, s)| project.tracks.get(t).is_some_and(|t| s < t.clips.len()));
    let Some((track, scene)) = valid else {
        empty_hint(ui, "Select a clip to edit its notes.");
        return out;
    };
    let kind = project.tracks[track].clips[scene].kind;
    if kind == ClipKind::Empty {
        draw_empty_slot(ui, project, history, track, scene);
        return out;
    }
    if kind == ClipKind::Audio {
        draw_audio_clip(ui, project, history, track, scene);
        return out;
    }
    {
        // A clip without steps still has a length; give it a grid to draw on.
        let clip = &mut project.tracks[track].clips[scene];
        if clip.notes.is_empty() {
            clip.notes = vec![0; ((clip.length_beats * 4.0).round() as usize).max(1)];
        }
    }

    draw_toolbar(ui, project, history, state, track, scene, region, &mut out);
    ui.add_space(3.0);

    let full = ui.available_rect_before_wrap();
    if full.height() < RULER_H + 40.0 || full.width() < KEYS_W + 80.0 {
        return out;
    }
    ui.allocate_rect(full, Sense::hover());
    let vel_h = if full.height() > 170.0 { VEL_H } else { 0.0 };
    let ruler = Rect::from_min_max(
        Pos2::new(full.left() + KEYS_W, full.top()),
        Pos2::new(full.right(), full.top() + RULER_H),
    );
    let grid_rect = Rect::from_min_max(
        Pos2::new(ruler.left(), ruler.bottom()),
        Pos2::new(full.right(), full.bottom() - vel_h),
    );
    let keys = Rect::from_min_max(
        Pos2::new(full.left(), grid_rect.top()),
        Pos2::new(grid_rect.left(), grid_rect.bottom()),
    );

    let bpb = project.beats_per_bar;
    let drums = project.tracks[track]
        .instrument
        .and_then(|id| project.instrument(id))
        .is_some_and(|i| i.kind == InstrumentKind::DrumKit);
    let rows = visible_rows(&project.tracks[track].clips[scene], state.fold, drums);

    if state.shown != Some((track, scene)) {
        state.shown = Some((track, scene));
        state.selected.clear();
        state.drag = None;
        fit_view(state, &project.tracks[track].clips[scene], &rows, grid_rect);
    }
    let max_y = (rows.len() as f32 * state.row_h - grid_rect.height()).max(0.0);
    state.scroll_y = state.scroll_y.clamp(0.0, max_y);
    let mut axis = TimeAxis {
        left: grid_rect.left(),
        scroll_beat: state.scroll_beat,
        px_per_beat: state.px_per_beat,
        beats_per_bar: bpb,
    };
    navigate(ui, full, &mut axis, ZOOM_X, &mut state.scroll_y, max_y);

    // ── Ruler: zoom, scroll and the loop end ──
    let loop_x = axis.x(project.tracks[track].clips[scene].length_beats);
    let ruler_resp = ui.interact(ruler, ui.id().with("clip_ruler"), Sense::click_and_drag());
    let handle = Rect::from_center_size(Pos2::new(loop_x, ruler.center().y), Vec2::new(14.0, RULER_H));
    let modifiers = ui.input(|i| i.modifiers);
    let press = ui.input(|i| i.pointer.press_origin());
    let on_handle = ruler_resp.hover_pos().is_some_and(|p| handle.contains(p));
    if on_handle {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
    }
    let ruler_resp = if on_handle && !ruler_resp.dragged() {
        ruler_resp.on_hover_text("Drag to set the loop length. Hold Shift to stretch the notes.")
    } else {
        ruler_resp
    };
    if ruler_resp.drag_started() && press.is_some_and(|p| handle.contains(p)) {
        state.drag = Some(NoteDrag::LoopEnd {
            base: project.tracks[track].clips[scene].clone(),
        });
    }
    if ruler_resp.dragged() {
        let pos = ruler_resp.interact_pointer_pos().unwrap_or(ruler.center());
        if let Some(NoteDrag::LoopEnd { base }) = &state.drag {
            let base = base.clone();
            let unit = if modifiers.command {
                base.step_beats()
            } else {
                state.snap.beats(axis.px_per_beat, bpb).max(base.step_beats())
            };
            let len = snap_to(axis.beat(pos.x), unit).max(unit);
            if (len - project.tracks[track].clips[scene].length_beats).abs() > 1e-3 {
                history.checkpoint(project);
                let clip = &mut project.tracks[track].clips[scene];
                restore(clip, &base);
                if modifiers.shift {
                    clip.stretch(len / base.length_beats);
                } else {
                    clip.set_loop_length(len);
                }
            }
        } else {
            let d = ruler_resp.drag_delta();
            zoom_at(&mut axis, pos.x, (d.y * 0.012).exp(), ZOOM_X);
            axis.scroll_beat = (axis.scroll_beat - d.x / axis.px_per_beat).max(0.0);
        }
        out.focused = true;
    }

    // ── Keys: vertical zoom and scroll, click to hear a note ──
    let keys_resp = ui
        .interact(keys, ui.id().with("clip_keys"), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::ResizeHorizontal);
    if keys_resp.dragged() {
        let d = keys_resp.drag_delta();
        let y = keys_resp.interact_pointer_pos().map_or(keys.center().y, |p| p.y) - keys.top();
        let row = (state.scroll_y + y) / state.row_h;
        state.row_h = (state.row_h * (d.x * 0.015).exp()).clamp(ZOOM_Y.0, ZOOM_Y.1);
        state.scroll_y = row * state.row_h - y - d.y;
    }
    let max_y = (rows.len() as f32 * state.row_h - grid_rect.height()).max(0.0);
    state.scroll_y = state.scroll_y.clamp(0.0, max_y);
    let row_at = |y: f32| (y - grid_rect.top() + state.scroll_y) / state.row_h;
    let pitch_at = |y: f32| rows[(row_at(y).max(0.0) as usize).min(rows.len() - 1)];
    if let Some(p) = keys_resp.interact_pointer_pos().filter(|_| keys_resp.clicked()) {
        out.audition = Some(pitch_at(p.y));
    }

    // Keep the end of the loop reachable, but no endless empty space.
    let len = project.tracks[track].clips[scene].length_beats;
    axis.scroll_beat = axis
        .scroll_beat
        .min((len - grid_rect.width() * 0.4 / axis.px_per_beat).max(0.0));
    state.scroll_beat = axis.scroll_beat;
    state.px_per_beat = axis.px_per_beat;

    // ── Notes ──
    let resp = ui.interact(grid_rect, ui.id().with("clip_grid"), Sense::click_and_drag());
    if resp.is_pointer_button_down_on() || resp.clicked() {
        out.focused = true;
    }
    let row_y = |pitch: u8| {
        rows.iter()
            .position(|&p| p == pitch)
            .map(|r| grid_rect.top() + r as f32 * state.row_h - state.scroll_y)
    };
    let row_h = state.row_h;
    let note_rect = |clip: &Clip, (s, n): Note| {
        let step = clip.step_beats();
        let x0 = axis.x(s as f32 * step);
        let x1 = axis.x((s as f32 + clip.hold_at(s) as f32) * step) - 1.0;
        row_y(n).map(|y| {
            Rect::from_min_max(Pos2::new(x0, y + 0.5), Pos2::new(x1.max(x0 + 3.0), y + row_h - 0.5))
        })
    };
    let find = |clip: &Clip, p: Pos2| -> Option<Note> {
        let pitch = pitch_at(p.y);
        let beat = axis.beat(p.x);
        let step = clip.step_beats();
        // The last note that starts before the pointer and still covers it.
        (0..clip.notes.len())
            .rev()
            .skip_while(|&s| s as f32 * step > beat)
            .find(|&s| {
                beat < (s as f32 + clip.hold_at(s) as f32) * step && clip.hits_at(s).contains(&pitch)
            })
            .map(|s| (s, pitch))
    };
    let on_edge = |clip: &Clip, note: Note, p: Pos2| {
        note_rect(clip, note).is_some_and(|r| p.x > r.right() - 6.0_f32.min(r.width() * 0.35))
    };

    let clip = &project.tracks[track].clips[scene];
    if let Some(p) = resp.hover_pos() {
        let icon = match find(clip, p) {
            _ if state.draw => CursorIcon::Crosshair,
            Some(n) if on_edge(clip, n, p) => CursorIcon::ResizeHorizontal,
            Some(_) => CursorIcon::Grab,
            None => CursorIcon::Default,
        };
        ui.ctx().set_cursor_icon(icon);
    }

    // A 1/32 grid needs finer steps than most clips start with.
    let wants_finer = state.snap == Snap::ThirtySecond;
    let place = |project: &mut Project, history: &mut History, p: Pos2| -> Option<Note> {
        let beat = axis.beat(p.x);
        if beat < 0.0 || beat >= project.tracks[track].clips[scene].length_beats {
            return None;
        }
        history.checkpoint(project);
        let clip = &mut project.tracks[track].clips[scene];
        while wants_finer && clip.step_beats() > 0.13 && clip.refine_grid() {}
        let per = grid_in_steps(state.snap, axis.px_per_beat, bpb, clip);
        let step = (beat / (per as f32 * clip.step_beats())) as usize * per;
        let step = step.min(clip.notes.len() - 1);
        let pitch = pitch_at(p.y);
        clip.add_note(step, pitch, per.min(255) as u8)
            .then_some((step, pitch))
    };

    if resp.double_clicked() && !state.draw {
        if let Some(p) = resp.interact_pointer_pos() {
            if let Some((s, n)) = find(clip, p) {
                history.checkpoint(project);
                project.tracks[track].clips[scene].delete_note(s, n);
                state.selected.remove(&(s, n));
            } else if let Some(note) = place(project, history, p) {
                state.selected = BTreeSet::from([note]);
                out.audition = Some(note.1);
            }
        }
    } else if resp.clicked() {
        if let Some(p) = resp.interact_pointer_pos() {
            let hit = find(clip, p);
            if state.draw {
                if let Some((s, n)) = hit {
                    history.checkpoint(project);
                    project.tracks[track].clips[scene].delete_note(s, n);
                } else if let Some(note) = place(project, history, p) {
                    out.audition = Some(note.1);
                }
                state.selected.clear();
            } else {
                match hit {
                    Some(note) if modifiers.shift => {
                        if !state.selected.remove(&note) {
                            state.selected.insert(note);
                        }
                    }
                    Some(note) => state.selected = BTreeSet::from([note]),
                    None if !modifiers.shift => state.selected.clear(),
                    None => {}
                }
                out.audition = hit.map(|n| n.1);
            }
        }
    }

    if resp.drag_started_by(egui::PointerButton::Primary) {
        if let Some(p) = press {
            let clip = &project.tracks[track].clips[scene];
            let hit = find(clip, p);
            state.drag = Some(match hit {
                _ if state.draw => NoteDrag::Paint { erase: hit.is_some() },
                Some(note) => {
                    if !state.selected.contains(&note) {
                        if !modifiers.shift {
                            state.selected.clear();
                        }
                        state.selected.insert(note);
                    }
                    let picked = state.selected.iter().copied().collect();
                    let base = clip.clone();
                    if on_edge(clip, note, p) {
                        NoteDrag::Resize { base, picked, note }
                    } else {
                        out.audition = Some(note.1);
                        NoteDrag::Move { base, picked, note, grab_beat: axis.beat(p.x) }
                    }
                }
                None => NoteDrag::Marquee {
                    beat: axis.beat(p.x),
                    row: row_at(p.y),
                    keep: if modifiers.shift { state.selected.clone() } else { BTreeSet::new() },
                },
            });
        }
    }
    let mut band = None;
    if resp.dragged() {
        if let (Some(drag), Some(p)) = (state.drag.clone(), resp.interact_pointer_pos()) {
            let beat = axis.beat(p.x);
            match drag {
                NoteDrag::Move { base, picked, note, grab_beat } => {
                    let per = if modifiers.command {
                        1
                    } else {
                        grid_in_steps(state.snap, axis.px_per_beat, bpb, &base)
                    } as f32;
                    let ds = ((beat - grab_beat) / base.step_beats() / per).round() * per;
                    let dn = pitch_at(p.y.clamp(grid_rect.top(), grid_rect.bottom() - 1.0)) as i32
                        - note.1 as i32;
                    let mut next = base.clone();
                    let moved: BTreeSet<Note> =
                        next.move_notes(&picked, ds as i32, dn).into_iter().collect();
                    if moved != state.selected {
                        let pitch = |set: &BTreeSet<Note>| set.iter().map(|n| n.1).max();
                        if pitch(&moved) != pitch(&state.selected) {
                            let shift = moved.iter().map(|n| n.1 as i32).max().unwrap_or(0)
                                - picked.iter().map(|n| n.1 as i32).max().unwrap_or(0);
                            out.audition = Some((note.1 as i32 + shift).clamp(1, 127) as u8);
                        }
                        history.checkpoint(project);
                        restore(&mut project.tracks[track].clips[scene], &next);
                        state.selected = moved;
                    }
                }
                NoteDrag::Resize { base, picked, note } => {
                    let step = base.step_beats();
                    let per = if modifiers.command {
                        1
                    } else {
                        grid_in_steps(state.snap, axis.px_per_beat, bpb, &base)
                    } as f32;
                    let end = (beat / step / per).round() * per;
                    let grow = end as i32 - (note.0 + base.hold_at(note.0) as usize) as i32;
                    history.checkpoint(project);
                    let clip = &mut project.tracks[track].clips[scene];
                    restore(clip, &base);
                    for &(s, _) in &picked {
                        clip.set_hold(s, (base.hold_at(s) as i32 + grow).max(1) as usize);
                    }
                }
                NoteDrag::Marquee { beat: b0, row: r0, keep } => {
                    let r1 = row_at(p.y);
                    let clip = &project.tracks[track].clips[scene];
                    let step = clip.step_beats();
                    let (lo_b, hi_b) = (b0.min(beat), b0.max(beat));
                    let (lo_r, hi_r) = (r0.min(r1), r0.max(r1));
                    state.selected = keep;
                    state.selected.extend(all_notes(clip).into_iter().filter(|&(s, n)| {
                        let row = rows.iter().position(|&p| p == n).map_or(-9.0, |r| r as f32);
                        (s as f32) * step < hi_b
                            && (s as f32 + clip.hold_at(s) as f32) * step > lo_b
                            && row < hi_r
                            && row + 1.0 > lo_r
                    }));
                    let y = |r: f32| grid_rect.top() + r * state.row_h - state.scroll_y;
                    band = Some(Rect::from_two_pos(
                        Pos2::new(axis.x(b0), y(r0)),
                        Pos2::new(axis.x(beat), y(r1)),
                    ));
                }
                NoteDrag::Paint { erase } => {
                    let hit = find(&project.tracks[track].clips[scene], p);
                    if let (true, Some((s, n))) = (erase, hit) {
                        history.checkpoint(project);
                        project.tracks[track].clips[scene].delete_note(s, n);
                    } else if !erase && hit.is_none() && grid_rect.contains(p) {
                        if let Some(note) = place(project, history, p) {
                            out.audition = Some(note.1);
                        }
                    }
                }
                NoteDrag::LoopEnd { .. } => {}
            }
        }
    }
    if !ui.input(|i| i.pointer.any_down()) {
        state.drag = None;
    }

    // ── Painting ──
    let clip = &project.tracks[track].clips[scene];
    let painter = ui.painter_at(full);
    let g = painter.with_clip_rect(grid_rect);
    g.rect_filled(grid_rect, 0.0, Color32::from_rgb(0x16, 0x0f, 0x1f));
    let first = (state.scroll_y / row_h) as usize;
    let last = (first + (grid_rect.height() / row_h) as usize + 2).min(rows.len());
    let k = painter.with_clip_rect(keys);
    for (r, &pitch) in rows.iter().enumerate().take(last).skip(first) {
        let y = grid_rect.top() + r as f32 * row_h - state.scroll_y;
        let row = Rect::from_min_size(Pos2::new(grid_rect.left(), y), Vec2::new(grid_rect.width(), row_h));
        if is_black(pitch) && !drums {
            g.rect_filled(row, 0.0, Color32::from_rgb(0x11, 0x0b, 0x18));
        }
        if pitch % 12 == 0 || drums || state.fold {
            g.hline(row.x_range(), row.bottom(), Stroke::new(1.0_f32, Color32::from_rgb(0x2c, 0x20, 0x3a)));
        }
        paint_key(&k, Rect::from_min_size(Pos2::new(keys.left(), y), Vec2::new(KEYS_W - 2.0, row_h)), pitch, drums, state.fold);
    }
    let per = grid_in_steps(state.snap, axis.px_per_beat, bpb, clip) as f32;
    axis.paint_grid(&g, grid_rect, per * clip.step_beats());

    let color = rgb(clip.color);
    for note in all_notes(clip) {
        let Some(rect) = note_rect(clip, note).filter(|r| r.intersects(grid_rect)) else {
            continue;
        };
        let vel = clip.velocity_at(note.0) as f32 / 127.0;
        let selected = state.selected.contains(&note);
        let sounding = play_beat.is_some_and(|b| {
            let s = note.0 as f32 * clip.step_beats();
            b >= s && b < s + clip.hold_at(note.0) as f32 * clip.step_beats()
        });
        let fill = if sounding {
            NEON_SUNSET
        } else if selected {
            Color32::WHITE
        } else {
            dimmed(color, 0.35 + 0.65 * vel)
        };
        g.rect_filled(rect, 2.0, fill);
        g.rect_stroke(rect, 2.0, Stroke::new(1.0_f32, if selected { NEON_CYAN } else { Color32::from_black_alpha(140) }));
        if row_h >= 11.0 && rect.width() > 24.0 {
            g.with_clip_rect(rect.intersect(grid_rect)).text(
                rect.left_center() + Vec2::new(3.0, 0.0),
                egui::Align2::LEFT_CENTER,
                if drums { drum_name(note.1).unwrap_or("").to_string() } else { note_name(note.1) },
                egui::FontId::proportional(9.5),
                Color32::from_rgb(0x12, 0x08, 0x1a),
            );
        }
    }
    if let Some(b) = band {
        g.rect(b, 0.0, Color32::from_rgba_unmultiplied(0, 0xf0, 0xff, 24), Stroke::new(1.0_f32, NEON_CYAN));
    }
    if clip.notes.iter().all(|&n| n == 0) && clip.poly.iter().all(|p| p.is_empty()) {
        g.text(
            grid_rect.center(),
            egui::Align2::CENTER_CENTER,
            if state.draw { "Click or drag to draw notes" } else { "Double-click to add a note" },
            egui::FontId::proportional(13.0),
            Color32::from_rgb(0x90, 0x80, 0xa8),
        );
    }

    axis.paint_ruler(&painter, ruler);
    let end_x = axis.x(clip.length_beats);
    let vel_rect = Rect::from_min_max(Pos2::new(grid_rect.left(), grid_rect.bottom()), full.max);
    if vel_h > 0.0 {
        velocity_lane(ui, &painter, project, history, state, (track, scene), vel_rect, &axis);
    }
    if end_x < full.right() {
        let past = Rect::from_min_max(
            Pos2::new(end_x.max(grid_rect.left()), grid_rect.top()),
            full.max,
        );
        painter.rect_filled(past, 0.0, Color32::from_black_alpha(130));
        if end_x >= grid_rect.left() {
            painter.vline(end_x, full.y_range(), Stroke::new(1.5_f32, NEON_MAGENTA));
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(end_x, ruler.top()),
                    Pos2::new(end_x, ruler.bottom()),
                    Pos2::new(end_x - 9.0, ruler.center().y),
                ],
                NEON_MAGENTA,
                Stroke::NONE,
            ));
        }
    }
    if let Some(b) = play_beat {
        let x = axis.x(b);
        if grid_rect.x_range().contains(x) {
            painter.vline(x, full.y_range(), Stroke::new(1.5_f32, NEON_CYAN));
        }
    }
    out
}

/// Put `from` into the slot but keep whether it is playing right now.
fn restore(clip: &mut Clip, from: &Clip) {
    let playing = clip.is_playing;
    *clip = from.clone();
    clip.is_playing = playing;
}

/// Pitches shown, top to bottom. Folded, only the ones the clip uses.
fn visible_rows(clip: &Clip, fold: bool, drums: bool) -> Vec<u8> {
    let used: BTreeSet<u8> = all_notes(clip).into_iter().map(|n| n.1).collect();
    if fold && !used.is_empty() {
        return used.into_iter().rev().collect();
    }
    if drums {
        // The kit pieces, plus whatever else the clip plays.
        let kit = (35..=59).filter(|&n| drum_name(n).is_some());
        return kit.chain(used).collect::<BTreeSet<u8>>().into_iter().rev().collect();
    }
    (12..=119).rev().collect()
}

fn fit_view(state: &mut ClipEditorState, clip: &Clip, rows: &[u8], grid: Rect) {
    // Long clips open on their first bars rather than as a blur.
    let show = clip.length_beats.min((grid.width() / 24.0).max(4.0));
    state.px_per_beat = ((grid.width() - 14.0) / show).clamp(ZOOM_X.0, 160.0);
    state.scroll_beat = 0.0;
    let used: Vec<usize> = all_notes(clip)
        .iter()
        .filter_map(|n| rows.iter().position(|&p| p == n.1))
        .collect();
    let (top, bottom) = match (used.iter().min(), used.iter().max()) {
        (Some(&a), Some(&b)) => (a as f32, b as f32 + 1.0),
        _ => {
            let c = rows.iter().position(|&p| p == 60).unwrap_or(0) as f32;
            (c - 6.0, c + 6.0)
        }
    };
    state.row_h = (grid.height() / (bottom - top + 4.0)).clamp(8.0, 16.0);
    state.scroll_y = (top + bottom) * 0.5 * state.row_h - grid.height() * 0.5;
}

fn paint_key(painter: &egui::Painter, rect: Rect, pitch: u8, drums: bool, fold: bool) {
    let (fill, ink) = if drums {
        (Color32::from_rgb(0x24, 0x1a, 0x32), Color32::from_rgb(0xc8, 0xb8, 0xd8))
    } else if is_black(pitch) {
        (Color32::from_rgb(0x1c, 0x14, 0x28), Color32::from_rgb(0xb8, 0xa8, 0xc8))
    } else {
        (Color32::from_rgb(0xdc, 0xd4, 0xe8), Color32::from_rgb(0x50, 0x28, 0x70))
    };
    painter.rect_filled(rect.shrink2(Vec2::new(0.0, 0.4)), 1.0, fill);
    let label = if drums {
        drum_name(pitch).map(str::to_string)
    } else if fold || pitch % 12 == 0 || rect.height() >= 13.0 {
        Some(note_name(pitch))
    } else {
        None
    };
    if let Some(label) = label.filter(|_| rect.height() >= 7.0) {
        painter.with_clip_rect(rect.intersect(painter.clip_rect())).text(
            rect.left_center() + Vec2::new(4.0, 0.0),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional((rect.height() - 1.0).min(10.0)),
            ink,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn velocity_lane(
    ui: &Ui,
    painter: &egui::Painter,
    project: &mut Project,
    history: &mut History,
    state: &ClipEditorState,
    (track, scene): (usize, usize),
    rect: Rect,
    axis: &TimeAxis,
) {
    painter.rect_filled(rect, 0.0, Color32::from_rgb(0x12, 0x0c, 0x1a));
    painter.hline(rect.x_range(), rect.top(), Stroke::new(1.0_f32, Color32::from_rgb(0x3a, 0x2a, 0x4e)));
    painter.text(
        Pos2::new(rect.left() - KEYS_W + 4.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        "Velocity",
        egui::FontId::proportional(10.0),
        Color32::from_rgb(0x90, 0x80, 0xa8),
    );
    let resp = ui
        .interact(rect, ui.id().with("clip_velocity"), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::ResizeVertical);
    let area = rect.shrink2(Vec2::new(0.0, 4.0));
    if let Some(p) = resp
        .interact_pointer_pos()
        .filter(|_| resp.dragged() || resp.clicked())
    {
        let clip = &project.tracks[track].clips[scene];
        let step = clip.step_beats();
        // The note start closest to the pointer, within a few pixels.
        let near = (0..clip.notes.len())
            .filter(|&s| !clip.hits_at(s).is_empty())
            .map(|s| (s, (axis.x(s as f32 * step) + 3.0 - p.x).abs()))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|n| n.1 < (step * axis.px_per_beat).max(8.0));
        if let Some((s, _)) = near {
            let vel = ((area.bottom() - p.y) / area.height() * 127.0).round().clamp(1.0, 127.0) as u8;
            if clip.velocity_at(s) != vel {
                history.checkpoint(project);
                project.tracks[track].clips[scene].set_velocity(s, vel);
            }
        }
    }
    let clip = &project.tracks[track].clips[scene];
    let step = clip.step_beats();
    let p = painter.with_clip_rect(rect);
    for s in 0..clip.notes.len() {
        let hits = clip.hits_at(s);
        if hits.is_empty() {
            continue;
        }
        let x = axis.x(s as f32 * step) + 3.0;
        let y = area.bottom() - clip.velocity_at(s) as f32 / 127.0 * area.height();
        let on = hits.iter().any(|&n| state.selected.contains(&(s, n)));
        let color = if on { Color32::WHITE } else { rgb(clip.color) };
        p.vline(x, y..=area.bottom(), Stroke::new(2.0_f32, color));
        p.circle_filled(Pos2::new(x, y), 2.5, color);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_toolbar(
    ui: &mut Ui,
    project: &mut Project,
    history: &mut History,
    state: &mut ClipEditorState,
    track: usize,
    scene: usize,
    region: Option<usize>,
    out: &mut ClipEditorOutput,
) {
    let bpb = project.beats_per_bar;
    ui.horizontal_wrapped(|ui| {
        let clip = &project.tracks[track].clips[scene];
        let mut name = clip.name.clone();
        let edit = ui.add(egui::TextEdit::singleline(&mut name).desired_width(110.0));
        if edit.changed() {
            history.checkpoint(project);
            project.tracks[track].clips[scene].name = name.clone();
            for r in &mut project.arrangement.regions {
                if r.track == track && r.scene == scene {
                    r.name = name.clone();
                }
            }
        }

        ui.label(RichText::new("Loop").small().weak());
        let clip = &project.tracks[track].clips[scene];
        let step = clip.step_beats();
        let mut bars = clip.length_beats / bpb;
        let changed = ui
            .add(
                egui::DragValue::new(&mut bars)
                    .speed(0.05)
                    .range(step / bpb..=64.0)
                    .max_decimals(2)
                    .suffix(" bars"),
            )
            .on_hover_text("Loop length. Notes keep their speed.")
            .changed();
        if changed {
            history.checkpoint(project);
            project.tracks[track].clips[scene].set_loop_length(bars * bpb);
        }

        let mut edited = None;
        for (label, tip, factor) in [
            ("/2", "Squeeze the notes into half the length (twice as fast)", 0.5),
            ("x2", "Stretch the notes over twice the length (half as fast)", 2.0),
        ] {
            if ui.button(label).on_hover_text(tip).clicked() {
                edited = Some(factor);
            }
        }
        if let Some(factor) = edited {
            history.checkpoint(project);
            if project.tracks[track].clips[scene].stretch(factor) {
                state.refit();
            } else {
                out.message = Some("Clips can be 1/16 to 256 beats long".into());
            }
        }
        if ui
            .button("Double loop")
            .on_hover_text("Make the loop twice as long and repeat its notes")
            .clicked()
        {
            history.checkpoint(project);
            if project.tracks[track].clips[scene].duplicate_loop() {
                state.refit();
            } else {
                out.message = Some("This clip is already at the longest loop length".into());
            }
        }

        ui.separator();
        state.snap.picker(ui, "clip_snap", &SNAPS);
        ui.toggle_value(&mut state.draw, "Draw")
            .on_hover_text("Draw notes with a click or drag; click a note to erase it (B)");
        if ui
            .toggle_value(&mut state.fold, "Fold")
            .on_hover_text("Show only the pitches this clip uses")
            .changed()
        {
            state.refit();
        }

        let uses = project.region_uses(track, scene);
        if uses > 1 {
            ui.separator();
            ui.label(RichText::new(format!("Plays in {uses} places")).small().color(NEON_SUNSET))
                .on_hover_text("Changes here are heard everywhere this clip is used");
            let here = region.filter(|&i| {
                project
                    .arrangement
                    .regions
                    .get(i)
                    .is_some_and(|r| (r.track, r.scene) == (track, scene))
            });
            if let Some(i) = here {
                if ui
                    .button("Make unique")
                    .on_hover_text("Give the selected clip on the timeline its own notes")
                    .clicked()
                {
                    history.checkpoint(project);
                    project.make_region_unique(i);
                    out.message = Some("This clip now has its own notes".into());
                }
            }
        }

        ui.menu_button("More", |ui| {
            ui.set_min_width(180.0);
            for (label, by) in [
                ("Up an octave", 12),
                ("Up a semitone", 1),
                ("Down a semitone", -1),
                ("Down an octave", -12),
            ] {
                if ui.button(label).clicked() {
                    history.checkpoint(project);
                    if !project.tracks[track].clips[scene].transpose(by) {
                        out.message = Some("Some notes would leave the keyboard".into());
                    }
                    state.selected.clear();
                    state.refit();
                    ui.close_menu();
                }
            }
            ui.separator();
            if ui.button("Remove all notes").clicked() {
                history.checkpoint(project);
                let clip = &mut project.tracks[track].clips[scene];
                let steps = clip.notes.len();
                clip.clear_notes();
                clip.notes = vec![0; steps];
                state.selected.clear();
                ui.close_menu();
            }
            ui.separator();
            draw_follow_action(ui, &mut project.tracks[track].clips[scene]);
        });
    });
}

fn draw_follow_action(ui: &mut Ui, clip: &mut Clip) {
    ui.label(RichText::new("After this clip, in Session view").small().weak());
    ui.horizontal(|ui| {
        for (action, label) in [
            (FollowAction::None, "Loop"),
            (FollowAction::Next, "Next"),
            (FollowAction::Prev, "Back"),
            (FollowAction::Random, "Any"),
            (FollowAction::Stop, "Stop"),
        ] {
            ui.selectable_value(&mut clip.follow_action, action, label);
        }
    });
    if clip.follow_action != FollowAction::None {
        ui.add(
            egui::DragValue::new(&mut clip.follow_time_beats)
                .speed(0.25)
                .range(0.0..=64.0)
                .prefix("after ")
                .suffix(" beats"),
        )
        .on_hover_text("0 = one full clip length");
    }
}

fn empty_hint(ui: &mut Ui, text: &str) {
    ui.centered_and_justified(|ui| {
        ui.label(RichText::new(text).weak());
    });
}

fn draw_empty_slot(
    ui: &mut Ui,
    project: &mut Project,
    history: &mut History,
    track: usize,
    scene: usize,
) {
    let name = project.tracks[track].name.clone();
    ui.add_space(12.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(format!("Empty slot on {name}")).strong());
        ui.add_space(4.0);
        if ui.button("Create MIDI clip").clicked() {
            history.checkpoint(project);
            if project.ensure_midi_clip(track, scene, format!("{name} clip")).is_ok() {
                let bar = project.beats_per_bar;
                let clip = &mut project.tracks[track].clips[scene];
                clip.clear_notes();
                clip.notes = vec![0; ((bar * 4.0).round() as usize).max(1)];
                clip.length_beats = bar;
            }
        }
        if ui
            .button("Create audio clip")
            .on_hover_text("Play a 16-bit WAV file")
            .clicked()
        {
            history.checkpoint(project);
            project.tracks[track].clips[scene].become_audio(format!("{name} audio"), "");
        }
    });
}

fn draw_audio_clip(
    ui: &mut Ui,
    project: &mut Project,
    history: &mut History,
    track: usize,
    scene: usize,
) {
    let mut clip = project.tracks[track].clips[scene].clone();
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.label("WAV file");
        let mut path = clip.audio_path.clone().unwrap_or_default();
        if ui.add(egui::TextEdit::singleline(&mut path).desired_width(260.0)).changed() {
            clip.audio_path = Some(path);
            changed = true;
        }
        if ui.button("Browse").clicked() {
            if let Some(p) = rfd::FileDialog::new().add_filter("WAV audio", &["wav"]).pick_file() {
                clip.audio_path = Some(p.to_string_lossy().into_owned());
                changed = true;
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        changed |= ui
            .checkbox(&mut clip.warp_enabled, "Match song tempo")
            .changed();
        ui.label("Recorded at");
        changed |= ui
            .add(egui::DragValue::new(&mut clip.warp_bpm).speed(0.5).range(40.0..=300.0).suffix(" BPM"))
            .changed();
        ui.label("Length");
        changed |= ui
            .add(egui::DragValue::new(&mut clip.length_beats).speed(0.25).range(0.25..=256.0).suffix(" beats"))
            .changed();
    });
    if changed {
        history.checkpoint(project);
        project.tracks[track].clips[scene] = clip;
    }
}

fn is_black(note: u8) -> bool {
    matches!(note % 12, 1 | 3 | 6 | 8 | 10)
}

fn note_name(note: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    format!("{}{}", NAMES[(note % 12) as usize], note as i32 / 12 - 1)
}

/// General MIDI drum names, short enough for the key column.
fn drum_name(note: u8) -> Option<&'static str> {
    Some(match note {
        35 | 36 => "Kick",
        37 => "Rim",
        38 => "Snare",
        39 => "Clap",
        40 => "Snare 2",
        41 | 43 => "Low tom",
        42 => "Hat",
        44 => "Hat pedal",
        45 | 47 => "Mid tom",
        46 => "Open hat",
        48 | 50 => "High tom",
        49 | 57 => "Crash",
        51 | 59 => "Ride",
        52 => "China",
        53 => "Ride bell",
        54 => "Tamb",
        55 => "Splash",
        56 => "Cowbell",
        60 | 61 => "Bongo",
        62..=64 => "Conga",
        69 => "Cabasa",
        70 => "Maracas",
        75 => "Claves",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (Project, History, ClipEditorState) {
        let mut p = Project::blank();
        let inst = p.tracks[0].instrument.unwrap();
        let mut notes = vec![0; 16];
        notes[0] = 60;
        notes[4] = 64;
        p.tracks[0].clips[0] = Clip::midi("c", inst, notes, [0; 3]);
        (p, History::default(), ClipEditorState::default())
    }

    #[test]
    fn keyboard_edits_follow_the_selection() {
        let (mut p, mut h, mut s) = setup();
        let at = (0, 0);
        assert!(!edit_notes(&mut p, &mut h, &mut s, at, NoteEdit::Delete), "nothing selected");
        edit_notes(&mut p, &mut h, &mut s, at, NoteEdit::SelectAll);
        assert!(edit_notes(&mut p, &mut h, &mut s, at, NoteEdit::Move(0, 12)));
        assert_eq!(p.tracks[0].clips[0].notes[0], 72);
        h.settle(true);
        edit_notes(&mut p, &mut h, &mut s, at, NoteEdit::Duplicate);
        let clip = &p.tracks[0].clips[0];
        assert_eq!(clip.hits_at(8), vec![72]);
        assert_eq!(clip.hits_at(12), vec![76]);
        assert_eq!(clip.length_beats, 4.0);
        h.undo(&mut p);
        h.undo(&mut p);
        assert_eq!(p.tracks[0].clips[0].notes[0], 60);
    }

    #[test]
    fn duplicate_grows_a_full_loop() {
        let (mut p, _, _) = setup();
        let clip = &mut p.tracks[0].clips[0];
        clip.add_note(15, 70, 1);
        let out = duplicate_notes(clip, &[(15, 70)]);
        assert_eq!(clip.length_beats, 8.0);
        assert_eq!(out, vec![(19, 70)]);
        assert_eq!(clip.hits_at(19), vec![70]);
    }

    #[test]
    fn folding_shows_used_pitches_only() {
        let (p, _, _) = setup();
        assert_eq!(visible_rows(&p.tracks[0].clips[0], true, false), vec![64, 60]);
    }
}
