//! Arrangement view — a zoomable timeline where clips are dragged, trimmed,
//! stretched, split and duplicated in place.

use egui::{Color32, CursorIcon, Mesh, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use nsr_core::{Arrangement, ArrangementRegion, Clip, ClipKind, Project, MIN_REGION_BEATS};

use super::grid::{navigate, snap_to, zoom_at, Snap, TimeAxis};
use crate::history::History;
use crate::theme::{dimmed, rgb, BRAND_PURPLE_EGUI, NEON_CYAN, NEON_MAGENTA};

const RULER_H: f32 = 20.0;
const TITLE_H: f32 = 14.0;
const EDGE_PX: f32 = 7.0;
const ZOOM_RANGE: (f32, f32) = (0.4, 400.0);
const INK: Color32 = Color32::from_rgb(0x12, 0x08, 0x1a);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragKind {
    Move,
    TrimStart,
    TrimEnd,
    StretchStart,
    StretchEnd,
}

#[derive(Debug, Clone)]
struct Drag {
    kind: DragKind,
    /// Arrangement as it was when the drag began; every frame starts from it,
    /// so clips that were only passed over come back.
    base: Arrangement,
    index: usize,
    /// Pointer beat minus the edge being dragged.
    grab: f32,
}

/// View state of the timeline; kept by the app between frames.
#[derive(Debug, Clone)]
pub struct TimelineState {
    px_per_beat: f32,
    scroll_beat: f32,
    scroll_y: f32,
    snap: Snap,
    pub selected: Option<usize>,
    drag: Option<Drag>,
    fit_pending: bool,
    follow: bool,
}

impl Default for TimelineState {
    fn default() -> Self {
        Self {
            px_per_beat: 12.0,
            scroll_beat: 0.0,
            scroll_y: 0.0,
            snap: Snap::Auto,
            selected: None,
            drag: None,
            fit_pending: true,
            follow: true,
        }
    }
}

impl TimelineState {
    /// Show the whole song the next time the timeline is drawn.
    pub fn fit(&mut self) {
        self.fit_pending = true;
    }

    /// Distance the arrow keys move a clip.
    pub fn grid(&self, beats_per_bar: f32) -> f32 {
        let grid = self.snap.beats(self.px_per_beat, beats_per_bar);
        if grid > 0.0 { grid } else { 0.25 }
    }

    /// Scroll along with the playhead again (after the user scrolled away).
    pub fn resume_follow(&mut self) {
        self.follow = true;
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ArrangementAction {
    AddTrack,
    RemoveTrack,
    AddReturn,
    SelectTrack(usize),
    SelectClip { track: usize, scene: usize },
    /// Select and show in the clip editor.
    OpenClip { track: usize, scene: usize },
    /// Move the playhead / start marker.
    Seek(f64),
    Generate,
    /// Shift this track's playback octave by -1 or 1.
    Octave { track: usize, delta: i8 },
}

/// Edits that act on the selected region, from a button, menu or shortcut.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RegionEdit {
    Delete,
    Duplicate,
    SplitAt(f32),
    Nudge(f32),
    MakeUnique,
    /// Multiply the length and the content by this factor.
    Stretch(f32),
    ResetStretch,
}

/// Apply an edit to the selected region. Returns false if nothing changed.
pub fn edit_region(
    project: &mut Project,
    history: &mut History,
    state: &mut TimelineState,
    edit: RegionEdit,
) -> bool {
    let Some(i) = state.selected.filter(|&i| i < project.arrangement.regions.len()) else {
        return false;
    };
    let region = project.arrangement.regions[i].clone();
    if let RegionEdit::SplitAt(beat) = edit {
        if beat < region.start_beats + MIN_REGION_BEATS || beat > region.end_beats() - MIN_REGION_BEATS {
            return false;
        }
    }
    history.checkpoint(project);
    let bpb = project.beats_per_bar;
    let arr = &mut project.arrangement;
    match edit {
        RegionEdit::Delete => {
            arr.remove_region(i);
            state.selected = None;
        }
        RegionEdit::Duplicate => state.selected = arr.duplicate_region(i),
        RegionEdit::SplitAt(beat) => state.selected = arr.split_region(i, beat).or(Some(i)),
        RegionEdit::Nudge(by) => {
            arr.move_region(i, region.start_beats + by);
            state.selected = Some(arr.clear_under(i));
        }
        RegionEdit::Stretch(factor) => {
            arr.stretch_region(i, region.length_beats * factor, false);
            state.selected = Some(arr.clear_under(i));
        }
        RegionEdit::ResetStretch => {
            arr.stretch_region(i, region.length_beats / region.stretch_factor(), false);
            state.selected = Some(arr.clear_under(i));
        }
        RegionEdit::MakeUnique => {
            project.make_region_unique(i);
        }
    }
    project.arrangement.fit_length(bpb);
    true
}

/// Where "Split" cuts: the playhead when it is inside the region, else the bar
/// line nearest the middle.
pub fn split_beat(region: &ArrangementRegion, playhead: f32, beats_per_bar: f32) -> f32 {
    let inside = |b: f32| {
        b > region.start_beats + MIN_REGION_BEATS && b < region.end_beats() - MIN_REGION_BEATS
    };
    let middle = region.start_beats + region.length_beats * 0.5;
    [playhead, snap_to(middle, beats_per_bar), snap_to(middle, 0.25)]
        .into_iter()
        .find(|&b| inside(b))
        .unwrap_or(middle)
}

/// Draw the arrangement. `playhead` is in song beats; `playing` lets the view
/// follow it.
pub fn draw_arrangement_view(
    ui: &mut Ui,
    project: &mut Project,
    history: &mut History,
    state: &mut TimelineState,
    selected_track: usize,
    playhead: f32,
    playing: bool,
) -> Vec<ArrangementAction> {
    let mut actions = Vec::new();
    if state
        .selected
        .is_some_and(|i| i >= project.arrangement.regions.len())
    {
        state.selected = None;
        state.drag = None;
    }

    draw_toolbar(ui, project, history, state, playhead, &mut actions);
    ui.add_space(4.0);

    let full = ui.available_rect_before_wrap();
    if full.height() < RULER_H + 20.0 || full.width() < 120.0 {
        return actions;
    }
    ui.allocate_rect(full, Sense::hover());

    let head_w = if full.width() < 620.0 { 84.0 } else { 132.0 };
    let tracks = project.tracks.len();
    let view_h = full.height() - RULER_H;
    let lane_h = (view_h / tracks.max(1) as f32).clamp(34.0, 64.0).floor();
    let max_y = (lane_h * tracks as f32 - view_h).max(0.0);
    let ruler = Rect::from_min_max(
        Pos2::new(full.left() + head_w, full.top()),
        Pos2::new(full.right(), full.top() + RULER_H),
    );
    let lanes = Rect::from_min_max(Pos2::new(ruler.left(), ruler.bottom()), full.max);

    let song = project.arrangement.length_beats.max(project.beats_per_bar);
    if std::mem::take(&mut state.fit_pending) {
        state.px_per_beat = (lanes.width() / song).clamp(ZOOM_RANGE.0, 60.0);
        state.scroll_beat = 0.0;
        state.scroll_y = 0.0;
    }
    let mut axis = TimeAxis {
        left: lanes.left(),
        scroll_beat: state.scroll_beat,
        px_per_beat: state.px_per_beat,
        beats_per_bar: project.beats_per_bar,
    };

    // ── View movement ──
    if navigate(ui, full, &mut axis, ZOOM_RANGE, &mut state.scroll_y, max_y) {
        state.follow = false;
    }
    let ruler_resp = ui
        .interact(ruler, ui.id().with("arr_ruler"), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::ResizeVertical)
        .on_hover_text("Click to move the playhead. Drag up or down to zoom, sideways to scroll.");
    if ruler_resp.dragged() {
        let d = ruler_resp.drag_delta();
        let at = ruler_resp.interact_pointer_pos().map_or(ruler.center().x, |p| p.x);
        zoom_at(&mut axis, at, (d.y * 0.012).exp(), ZOOM_RANGE);
        axis.scroll_beat = (axis.scroll_beat - d.x / axis.px_per_beat).max(0.0);
        state.follow = false;
    }
    let grid = state.snap.beats(axis.px_per_beat, axis.beats_per_bar);
    if let Some(p) = ruler_resp.interact_pointer_pos().filter(|_| ruler_resp.clicked()) {
        actions.push(ArrangementAction::Seek(snap_to(axis.beat(p.x), grid).max(0.0) as f64));
    }
    if playing && state.follow && state.drag.is_none() {
        let x = axis.x(playhead);
        if x > lanes.right() - 8.0 || x < lanes.left() {
            axis.scroll_beat = (playhead - lanes.width() * 0.08 / axis.px_per_beat).max(0.0);
        }
    }
    // Leave half a screen after the end to drag clips into.
    let last = (song - lanes.width() * 0.5 / axis.px_per_beat).max(0.0);
    axis.scroll_beat = axis.scroll_beat.min(last);
    state.scroll_beat = axis.scroll_beat;
    state.px_per_beat = axis.px_per_beat;

    // ── Lanes ──
    let scroll_y = state.scroll_y;
    let lane_top = |t: usize| lanes.top() + t as f32 * lane_h - scroll_y;
    let region_rect = |r: &ArrangementRegion| {
        Rect::from_min_max(
            Pos2::new(axis.x(r.start_beats), lane_top(r.track) + 1.0),
            Pos2::new(
                (axis.x(r.end_beats()) - 1.0).max(axis.x(r.start_beats) + 3.0),
                lane_top(r.track) + lane_h - 1.0,
            ),
        )
    };
    let lane_resp = ui.interact(lanes, ui.id().with("arr_lanes"), Sense::click_and_drag());
    let hit = |arr: &Arrangement, p: Pos2| {
        arr.regions
            .iter()
            .rposition(|r| r.track < tracks && region_rect(r).contains(p))
    };
    // Shift or Alt on an edge stretches; without it the edge trims.
    let modifiers = ui.input(|i| i.modifiers);
    let stretch_key = modifiers.shift || modifiers.alt;
    let edge_at = |r: &ArrangementRegion, p: Pos2| {
        let rect = region_rect(r);
        let edge = EDGE_PX.min(rect.width() * 0.25);
        match (p.x < rect.left() + edge, p.x > rect.right() - edge, stretch_key) {
            (true, _, false) => DragKind::TrimStart,
            (true, _, true) => DragKind::StretchStart,
            (_, true, false) => DragKind::TrimEnd,
            (_, true, true) => DragKind::StretchEnd,
            _ => DragKind::Move,
        }
    };

    let hover = lane_resp.hover_pos();
    let hovered = hover.and_then(|p| hit(&project.arrangement, p));
    if let Some(drag) = &state.drag {
        ui.ctx().set_cursor_icon(cursor_for(drag.kind, true));
    } else if let (Some(i), Some(p)) = (hovered, hover) {
        ui.ctx()
            .set_cursor_icon(cursor_for(edge_at(&project.arrangement.regions[i], p), false));
    }

    let press = ui.input(|i| i.pointer.press_origin());
    if lane_resp.drag_started_by(egui::PointerButton::Primary) {
        if let Some((i, p)) = press.and_then(|p| Some((hit(&project.arrangement, p)?, p))) {
            let r = &project.arrangement.regions[i];
            let kind = edge_at(r, p);
            let edge = match kind {
                DragKind::TrimEnd | DragKind::StretchEnd => r.end_beats(),
                _ => r.start_beats,
            };
            state.selected = Some(i);
            actions.push(ArrangementAction::SelectClip { track: r.track, scene: r.scene });
            state.drag = Some(Drag {
                kind,
                index: i,
                grab: axis.beat(p.x) - edge,
                base: project.arrangement.clone(),
            });
        }
    }
    if let Some(drag) = &state.drag {
        if lane_resp.dragged() {
            if let Some(p) = lane_resp.interact_pointer_pos() {
                let grid = if modifiers.command { 0.0 } else { grid };
                let raw = axis.beat(p.x) - drag.grab;
                let mut next = drag.base.clone();
                apply_drag(&mut next, drag.kind, drag.index, raw, grid);
                let index = next.clear_under(drag.index);
                next.playhead_beats = project.arrangement.playhead_beats;
                if next.regions != project.arrangement.regions {
                    history.checkpoint(project);
                    project.arrangement = next;
                    state.selected = Some(index);
                }
                // Dragging past the edge of the view pulls it along.
                let over = (p.x - lanes.right()).max(0.0) - (lanes.left() - p.x).max(0.0);
                if over != 0.0 {
                    state.scroll_beat =
                        (state.scroll_beat + over.clamp(-20.0, 20.0) / axis.px_per_beat).max(0.0);
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(16));
                }
            }
        }
        if lane_resp.drag_stopped() || !ui.input(|i| i.pointer.any_down()) {
            state.drag = None;
            project.arrangement.fit_length(axis.beats_per_bar);
        }
    }

    if lane_resp.clicked() || lane_resp.secondary_clicked() {
        if let Some(p) = lane_resp.interact_pointer_pos() {
            let i = hit(&project.arrangement, p);
            state.selected = i;
            match i.map(|i| &project.arrangement.regions[i]) {
                Some(r) => {
                    let (track, scene) = (r.track, r.scene);
                    actions.push(ArrangementAction::SelectClip { track, scene });
                }
                None => {
                    let t = ((p.y - lanes.top() + state.scroll_y) / lane_h) as usize;
                    if t < tracks {
                        actions.push(ArrangementAction::SelectTrack(t));
                    }
                }
            }
            // While stopped, a click also marks where to play from or split.
            if !playing && lane_resp.clicked() {
                actions.push(ArrangementAction::Seek(snap_to(axis.beat(p.x), grid).max(0.0) as f64));
            }
        }
    }
    if lane_resp.double_clicked() {
        if let Some(p) = lane_resp.interact_pointer_pos() {
            if let Some(i) = hit(&project.arrangement, p) {
                let r = &project.arrangement.regions[i];
                actions.push(ArrangementAction::OpenClip { track: r.track, scene: r.scene });
            } else {
                let t = ((p.y - lanes.top() + state.scroll_y) / lane_h) as usize;
                let bar = axis.beats_per_bar;
                let at = (axis.beat(p.x) / bar).floor().max(0.0) * bar;
                if let Some((track, scene)) = insert_clip(project, history, state, t, at) {
                    actions.push(ArrangementAction::OpenClip { track, scene });
                }
            }
        }
    }
    region_menu(&lane_resp, project, history, state, playhead, &mut actions);

    // ── Painting ──
    let painter = ui.painter_at(full);
    painter.rect_filled(lanes, 0.0, Color32::from_rgb(0x10, 0x0a, 0x17));
    let lane_painter = painter.with_clip_rect(lanes);
    for t in 0..tracks {
        let row = Rect::from_min_size(
            Pos2::new(lanes.left(), lane_top(t)),
            Vec2::new(lanes.width(), lane_h),
        );
        if t == selected_track {
            lane_painter.rect_filled(row, 0.0, Color32::from_rgb(0x1a, 0x12, 0x26));
        }
        lane_painter.hline(
            row.x_range(),
            row.bottom(),
            Stroke::new(1.0_f32, Color32::from_rgb(0x26, 0x1c, 0x34)),
        );
    }
    axis.paint_grid(&lane_painter, lanes, grid);

    for (i, r) in project.arrangement.regions.iter().enumerate() {
        let Some(track) = project.tracks.get(r.track) else {
            continue;
        };
        let rect = region_rect(r);
        if !rect.intersects(lanes) {
            continue;
        }
        let muted = project.effective_mute(r.track);
        let selected = state.selected == Some(i);
        let clip = track.clips.get(r.scene);
        paint_region(&lane_painter, rect, lanes, r, clip, &axis, selected, muted);
    }

    // Everything past the end of the song is dimmed.
    let end_x = axis.x(project.arrangement.length_beats);
    if end_x < lanes.right() && !project.arrangement.regions.is_empty() {
        let past = Rect::from_min_max(Pos2::new(end_x.max(lanes.left()), lanes.top()), lanes.max);
        lane_painter.rect_filled(past, 0.0, Color32::from_black_alpha(90));
        lane_painter.vline(end_x, lanes.y_range(), Stroke::new(1.0_f32, NEON_MAGENTA));
    }

    axis.paint_ruler(&painter, ruler);
    let x = axis.x(playhead);
    if x >= lanes.left() && x <= lanes.right() {
        painter.vline(x, full.y_range(), Stroke::new(1.5_f32, NEON_CYAN));
        painter.add(egui::Shape::convex_polygon(
            vec![
                Pos2::new(x - 5.0, ruler.top()),
                Pos2::new(x + 5.0, ruler.top()),
                Pos2::new(x, ruler.top() + 8.0),
            ],
            NEON_CYAN,
            Stroke::NONE,
        ));
    }

    draw_track_heads(ui, project, full, head_w, lane_h, state.scroll_y, selected_track, &mut actions);

    if project.arrangement.regions.is_empty() {
        let card = Rect::from_center_size(lanes.center(), Vec2::new(lanes.width().min(340.0), 96.0));
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(card), |ui| {
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("The timeline is empty").strong().size(15.0));
                ui.label(
                    RichText::new("Double-click a lane to add a clip, or start from a generated song.")
                        .weak(),
                );
                ui.add_space(4.0);
                if ui.button("Generate a song").clicked() {
                    actions.push(ArrangementAction::Generate);
                }
            });
        });
    }
    actions
}

fn cursor_for(kind: DragKind, active: bool) -> CursorIcon {
    match kind {
        DragKind::Move if active => CursorIcon::Grabbing,
        DragKind::Move => CursorIcon::Grab,
        DragKind::TrimStart | DragKind::TrimEnd => CursorIcon::ResizeHorizontal,
        DragKind::StretchStart | DragKind::StretchEnd => CursorIcon::ResizeColumn,
    }
}

/// Move the dragged edge (or the whole region) to `raw`, snapped to `grid`.
fn apply_drag(arr: &mut Arrangement, kind: DragKind, index: usize, raw: f32, grid: f32) {
    let Some(r) = arr.regions.get(index).cloned() else {
        return;
    };
    let at = snap_to(raw, grid);
    let shortest = if grid > 0.0 { grid.min(r.length_beats) } else { MIN_REGION_BEATS };
    match kind {
        DragKind::Move => arr.move_region(index, at),
        DragKind::TrimStart => arr.trim_start(index, at.min(r.end_beats() - shortest)),
        DragKind::TrimEnd => arr.trim_end(index, at.max(r.start_beats + shortest)),
        DragKind::StretchStart => {
            arr.stretch_region(index, r.end_beats() - at.min(r.end_beats() - shortest), true)
        }
        DragKind::StretchEnd => arr.stretch_region(index, at.max(r.start_beats + shortest) - r.start_beats, false),
    }
}

/// Add an empty one-bar MIDI clip at `start` on a track.
fn insert_clip(
    project: &mut Project,
    history: &mut History,
    state: &mut TimelineState,
    track: usize,
    start: f32,
) -> Option<(usize, usize)> {
    let t = project.tracks.get(track)?;
    let instrument = t
        .instrument
        .or_else(|| project.instruments.first().map(|i| i.id))?;
    let name = t.name.clone();
    let color = t.clips.iter().find(|c| !c.is_empty()).map_or(nsr_core::BRAND_PURPLE, |c| c.color);
    history.checkpoint(project);
    let scene = project.free_clip_slot(track)?;
    let bar = project.beats_per_bar;
    let clip = &mut project.tracks[track].clips[scene];
    clip.become_midi(name.clone(), instrument, vec![0; ((bar * 4.0).round() as usize).max(1)], color);
    clip.length_beats = bar;
    let arr = &mut project.arrangement;
    arr.regions
        .push(ArrangementRegion::new(track, scene, start, bar, name, color));
    state.selected = Some(arr.clear_under(arr.regions.len() - 1));
    arr.fit_length(bar);
    Some((track, scene))
}

fn draw_toolbar(
    ui: &mut Ui,
    project: &mut Project,
    history: &mut History,
    state: &mut TimelineState,
    playhead: f32,
    actions: &mut Vec<ArrangementAction>,
) {
    let wide = ui.available_width() >= 620.0;
    ui.horizontal(|ui| {
        let region = state
            .selected
            .and_then(|i| project.arrangement.regions.get(i).cloned());
        let split = region
            .as_ref()
            .map(|r| RegionEdit::SplitAt(split_beat(r, playhead, project.beats_per_bar)));
        let mut edit = None;
        for (label, tip, op) in [
            ("Split", "Cut the clip at the playhead (Cmd/Ctrl+E)", split),
            ("Duplicate", "Repeat the clip right after itself (Cmd/Ctrl+D)", Some(RegionEdit::Duplicate)),
            ("Delete", "Remove the clip from the timeline (Delete)", Some(RegionEdit::Delete)),
        ] {
            let button = ui
                .add_enabled(region.is_some(), egui::Button::new(label))
                .on_hover_text(tip)
                .on_disabled_hover_text("Select a clip first");
            if button.clicked() {
                edit = op;
            }
        }
        if let Some(op) = edit {
            edit_region(project, history, state, op);
        }
        if let Some(r) = region.filter(|_| wide) {
            let speed = 1.0 / r.stretch_factor();
            let mut text = format!(
                "{} · {} bars",
                r.name,
                (r.length_beats / project.beats_per_bar * 100.0).round() / 100.0
            );
            if (speed - 1.0).abs() > 0.01 {
                text += &format!(" · {speed:.2}x speed");
            }
            ui.add(egui::Label::new(RichText::new(text).small().color(NEON_MAGENTA)).truncate());
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.menu_button("More", |ui| {
                ui.set_min_width(190.0);
                if ui.button("Add track").clicked() {
                    actions.push(ArrangementAction::AddTrack);
                    ui.close_menu();
                }
                if ui.button("Add return track").clicked() {
                    actions.push(ArrangementAction::AddReturn);
                    ui.close_menu();
                }
                if ui.button("Remove selected track").clicked() {
                    actions.push(ArrangementAction::RemoveTrack);
                    ui.close_menu();
                }
                ui.separator();
                if ui
                    .button("Place playing clips here")
                    .on_hover_text("Put the clips now playing in Session view on the timeline, at the playhead")
                    .clicked()
                {
                    place_playing_clips(project, history, playhead);
                    ui.close_menu();
                }
                if ui.button("Clear timeline").clicked() {
                    history.checkpoint(project);
                    project.arrangement.clear();
                    state.selected = None;
                    ui.close_menu();
                }
            });
            if ui.button("Fit").on_hover_text("Show the whole song").clicked() {
                state.fit_pending = true;
            }
            if wide {
                let mut zoom = state.px_per_beat.ln();
                let slider = egui::Slider::new(&mut zoom, 0.7_f32.ln()..=200.0_f32.ln()).show_value(false);
                ui.spacing_mut().slider_width = 84.0;
                if ui
                    .add(slider)
                    .on_hover_text("Zoom. Also Cmd/Ctrl + scroll, pinch, or drag up and down on the ruler.")
                    .changed()
                {
                    // Keep the playhead in place while the slider moves.
                    let mut axis = TimeAxis {
                        left: 0.0,
                        scroll_beat: state.scroll_beat,
                        px_per_beat: state.px_per_beat,
                        beats_per_bar: 4.0,
                    };
                    let x = axis.x(playhead).clamp(0.0, 600.0);
                    let factor = zoom.exp() / state.px_per_beat;
                    zoom_at(&mut axis, x, factor, ZOOM_RANGE);
                    state.scroll_beat = axis.scroll_beat;
                    state.px_per_beat = axis.px_per_beat;
                }
                ui.toggle_value(&mut state.follow, "Follow")
                    .on_hover_text("Scroll along with the playhead");
            }
            state.snap.picker(ui, "arr_snap", &Snap::ALL);
        });
    });
}

fn place_playing_clips(project: &mut Project, history: &mut History, at: f32) {
    let playing: Vec<ArrangementRegion> = project
        .tracks
        .iter()
        .enumerate()
        .filter_map(|(t, track)| {
            let (s, clip) = track.clips.iter().enumerate().find(|(_, c)| c.is_playing)?;
            let len = clip.length_beats.max(MIN_REGION_BEATS);
            Some(ArrangementRegion::new(t, s, at, len, clip.name.clone(), clip.color))
        })
        .collect();
    if playing.is_empty() {
        return;
    }
    history.checkpoint(project);
    for r in playing {
        project.arrangement.regions.push(r);
        let last = project.arrangement.regions.len() - 1;
        project.arrangement.clear_under(last);
    }
    project.arrangement.fit_length(project.beats_per_bar);
}

fn region_menu(
    resp: &egui::Response,
    project: &mut Project,
    history: &mut History,
    state: &mut TimelineState,
    playhead: f32,
    actions: &mut Vec<ArrangementAction>,
) {
    let Some(r) = state
        .selected
        .and_then(|i| project.arrangement.regions.get(i).cloned())
    else {
        return;
    };
    let mut edit = None;
    resp.context_menu(|ui| {
        ui.set_min_width(190.0);
        let mut item = |ui: &mut Ui, enabled: bool, label: &str, op: RegionEdit| {
            if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
                edit = Some(op);
                ui.close_menu();
            }
        };
        if ui.button("Edit notes").clicked() {
            actions.push(ArrangementAction::OpenClip { track: r.track, scene: r.scene });
            ui.close_menu();
        }
        let shared = project.region_uses(r.track, r.scene);
        item(ui, shared > 1, "Make unique", RegionEdit::MakeUnique);
        ui.separator();
        let at = split_beat(&r, playhead, project.beats_per_bar);
        item(ui, true, "Split", RegionEdit::SplitAt(at));
        item(ui, true, "Duplicate", RegionEdit::Duplicate);
        item(ui, true, "Delete", RegionEdit::Delete);
        ui.separator();
        item(ui, true, "Stretch to double length", RegionEdit::Stretch(2.0));
        item(ui, true, "Squeeze to half length", RegionEdit::Stretch(0.5));
        let stretched = (r.stretch_factor() - 1.0).abs() > 0.001;
        item(ui, stretched, "Back to original speed", RegionEdit::ResetStretch);
    });
    if let Some(op) = edit {
        edit_region(project, history, state, op);
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_region(
    painter: &egui::Painter,
    rect: Rect,
    view: Rect,
    r: &ArrangementRegion,
    clip: Option<&Clip>,
    axis: &TimeAxis,
    selected: bool,
    muted: bool,
) {
    let base = if muted { Color32::from_gray(0x60) } else { rgb(r.color) };
    let title_h = TITLE_H.min(rect.height());
    let title = Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.top() + title_h));
    let body = Rect::from_min_max(Pos2::new(rect.left(), title.bottom()), rect.max);
    painter.rect_filled(rect, 3.0, dimmed(base, 0.2));
    painter.rect_filled(title, 3.0, if selected { Color32::WHITE } else { dimmed(base, 0.8) });

    if let Some(clip) = clip {
        paint_notes(painter, body.shrink2(Vec2::new(0.0, 3.0)).intersect(view), body, r, clip, axis, base);
    }
    let outline = if selected { Color32::WHITE } else { dimmed(base, 0.6) };
    painter.rect_stroke(rect, 3.0, Stroke::new(if selected { 1.6_f32 } else { 1.0_f32 }, outline));

    if rect.width() > 18.0 {
        let speed = 1.0 / r.stretch_factor();
        let mut label = r.name.clone();
        if (speed - 1.0).abs() > 0.01 {
            label = format!("{speed:.2}x  {label}");
        }
        // The name stays readable while the clip's start is scrolled out of view.
        let x = title.left().max(view.left()) + 4.0;
        painter.with_clip_rect(title.intersect(view)).text(
            Pos2::new(x, title.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(10.5),
            INK,
        );
    }
}

/// The notes a region really plays: trimmed, looped and stretched.
fn paint_notes(
    painter: &egui::Painter,
    visible: Rect,
    body: Rect,
    r: &ArrangementRegion,
    clip: &Clip,
    axis: &TimeAxis,
    color: Color32,
) {
    if body.height() < 8.0 || visible.width() <= 0.0 {
        return;
    }
    if clip.kind == ClipKind::Audio {
        painter.hline(visible.x_range(), body.center().y, Stroke::new(3.0_f32, color));
        return;
    }
    let pitches = clip
        .notes
        .iter()
        .chain(clip.poly.iter().flatten())
        .copied()
        .filter(|&n| n != 0);
    let (Some(lo), Some(hi)) = (pitches.clone().min(), pitches.max()) else {
        return;
    };
    // At least an octave, so a one-note part doesn't fill the clip.
    let span = ((hi - lo) as f32 + 1.0).max(12.0);
    let mid = (hi as f32 + lo as f32) * 0.5;
    let area = body.shrink2(Vec2::new(0.0, 3.0));
    let row = (area.height() / span).max(1.5);
    let step = clip.step_beats() * r.stretch_factor();
    let steps = clip.notes.len() as i64;
    let anchor = r.anchor_beats();
    let from = axis.beat(visible.left()).max(r.start_beats);
    let to = axis.beat(visible.right()).min(r.end_beats());

    let mut mesh = Mesh::default();
    let mut index = ((from - anchor) / step - 1e-3).floor() as i64;
    loop {
        let on = anchor + index as f32 * step;
        if on >= to {
            break;
        }
        let s = index.rem_euclid(steps) as usize;
        index += 1;
        let main = clip.notes[s];
        let extra = clip.poly.get(s).map_or(&[][..], |p| p.as_slice());
        if main == 0 && extra.is_empty() {
            continue;
        }
        if on < r.start_beats - 1e-3 {
            continue;
        }
        let off = (on + clip.hold_at(s) as f32 * step).min(r.end_beats());
        let x0 = axis.x(on).max(visible.left());
        let x1 = (axis.x(off) - 0.5).max(x0 + 1.0).min(visible.right());
        for &n in std::iter::once(&main).chain(extra).filter(|&&n| n != 0) {
            let y = area.center().y - (n as f32 - mid) * area.height() / span;
            mesh.add_colored_rect(
                Rect::from_min_max(Pos2::new(x0, y - row * 0.5), Pos2::new(x1, y + row * 0.5)),
                color,
            );
        }
    }
    painter.with_clip_rect(body.intersect(painter.clip_rect())).add(mesh);

    // Faint notch where the clip starts over inside a longer region.
    let len = clip.length_beats * r.stretch_factor();
    let mut k = ((from - anchor) / len).ceil() as i64;
    loop {
        let at = anchor + k as f32 * len;
        if at >= to - 1e-3 || len * axis.px_per_beat < 8.0 {
            break;
        }
        if at > r.start_beats + 1e-3 {
            painter.vline(
                axis.x(at),
                body.top()..=(body.top() + 5.0),
                Stroke::new(1.0_f32, Color32::from_white_alpha(120)),
            );
        }
        k += 1;
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_track_heads(
    ui: &mut Ui,
    project: &mut Project,
    full: Rect,
    width: f32,
    lane_h: f32,
    scroll_y: f32,
    selected_track: usize,
    actions: &mut Vec<ArrangementAction>,
) {
    let column = Rect::from_min_max(
        Pos2::new(full.left(), full.top() + RULER_H),
        Pos2::new(full.left() + width - 2.0, full.bottom()),
    );
    let painter = ui.painter_at(column);
    painter.rect_filled(column, 0.0, Color32::from_rgb(0x17, 0x10, 0x20));
    for t in 0..project.tracks.len() {
        let row = Rect::from_min_size(
            Pos2::new(column.left(), column.top() + t as f32 * lane_h - scroll_y),
            Vec2::new(column.width(), lane_h - 1.0),
        );
        if !row.intersects(column) {
            continue;
        }
        let selected = t == selected_track;
        let resp = ui.interact(
            row.intersect(column),
            ui.id().with(("arr_head", t)),
            Sense::click(),
        );
        if resp.clicked() {
            actions.push(ArrangementAction::SelectTrack(t));
        }
        let fill = if selected {
            Color32::from_rgb(0x2c, 0x20, 0x40)
        } else if resp.hovered() {
            Color32::from_rgb(0x22, 0x19, 0x30)
        } else {
            Color32::from_rgb(0x1b, 0x13, 0x26)
        };
        painter.rect_filled(row, 0.0, fill);
        if selected {
            let bar = Rect::from_min_size(row.min, Vec2::new(3.0, row.height()));
            painter.rect_filled(bar, 0.0, BRAND_PURPLE_EGUI);
        }
        let track = &mut project.tracks[t];
        painter
            .with_clip_rect(row.intersect(column).shrink2(Vec2::new(4.0, 0.0)))
            .text(
                Pos2::new(row.left() + 8.0, row.top() + 10.0),
                egui::Align2::LEFT_CENTER,
                &track.name,
                egui::FontId::proportional(12.0),
                Color32::from_rgb(0xe8, 0xe0, 0xf0),
            );
        let mut x = row.left() + 8.0;
        for (label, tip, on, color) in [
            ("M", "Mute", &mut track.muted, Color32::from_rgb(0xff, 0x9a, 0x4a)),
            ("S", "Solo", &mut track.solo, NEON_CYAN),
        ] {
            let b = Rect::from_min_size(Pos2::new(x, row.top() + 18.0), Vec2::new(18.0, 14.0));
            x += 21.0;
            if b.bottom() > column.bottom() || b.top() < column.top() {
                continue;
            }
            let r = ui
                .interact(b, ui.id().with(("arr_head", t, label)), Sense::click())
                .on_hover_text(tip);
            if r.clicked() {
                *on = !*on;
            }
            let fill = if *on { color } else { Color32::from_rgb(0x30, 0x25, 0x42) };
            painter.rect_filled(b, 3.0, fill);
            painter.text(
                b.center(),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(10.0),
                if *on { INK } else { Color32::from_rgb(0xb0, 0xa0, 0xc4) },
            );
        }
        let oct = track.octave.clamp(-3, 3);
        let oct_label = if oct > 0 {
            format!("+{oct}")
        } else {
            oct.to_string()
        };
        for (label, tip, delta) in [("-", "Down one octave", -1i8), ("+", "Up one octave", 1)] {
            let b = Rect::from_min_size(Pos2::new(x, row.top() + 18.0), Vec2::new(14.0, 14.0));
            x += 16.0;
            if b.bottom() > column.bottom() || b.top() < column.top() {
                continue;
            }
            let r = ui
                .interact(b, ui.id().with(("arr_oct", t, label)), Sense::click())
                .on_hover_text(tip);
            if r.clicked() {
                actions.push(ArrangementAction::Octave { track: t, delta });
            }
            painter.rect_filled(b, 3.0, Color32::from_rgb(0x30, 0x25, 0x42));
            painter.text(
                b.center(),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(10.0),
                Color32::from_rgb(0xb0, 0xa0, 0xc4),
            );
        }
        let label_at = Pos2::new(x + 2.0, row.top() + 25.0);
        if label_at.y < column.bottom() && label_at.y > column.top() {
            painter.text(
                label_at,
                egui::Align2::LEFT_CENTER,
                oct_label,
                egui::FontId::proportional(10.0),
                Color32::from_rgb(0xb0, 0xa0, 0xc4),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> Project {
        let mut p = Project::blank();
        let inst = p.tracks[0].instrument.unwrap();
        p.tracks[0].clips[0] = Clip::midi("riff", inst, vec![60; 16], [0; 3]);
        for i in 0..2 {
            p.arrangement
                .regions
                .push(ArrangementRegion::new(0, 0, i as f32 * 8.0, 8.0, "riff", [0; 3]));
        }
        p
    }

    #[test]
    fn edges_snap_and_never_cross() {
        let mut a = project().arrangement;
        apply_drag(&mut a, DragKind::TrimEnd, 0, 5.8, 1.0);
        assert_eq!(a.regions[0].end_beats(), 6.0);
        apply_drag(&mut a, DragKind::TrimStart, 0, 50.0, 1.0);
        assert_eq!((a.regions[0].start_beats, a.regions[0].length_beats), (5.0, 1.0));
        apply_drag(&mut a, DragKind::StretchEnd, 1, 12.2, 1.0);
        assert_eq!((a.regions[1].length_beats, a.regions[1].stretch), (4.0, 0.5));
        apply_drag(&mut a, DragKind::Move, 1, -3.0, 1.0);
        assert_eq!(a.regions[1].start_beats, 0.0);
    }

    #[test]
    fn edits_are_undoable_and_fit_the_song() {
        let mut p = project();
        let (mut h, mut s) = (History::default(), TimelineState::default());
        s.selected = Some(1);
        assert!(edit_region(&mut p, &mut h, &mut s, RegionEdit::Duplicate));
        assert_eq!(p.arrangement.length_beats, 24.0);
        h.settle(true);
        assert!(edit_region(&mut p, &mut h, &mut s, RegionEdit::Delete));
        assert_eq!(p.arrangement.length_beats, 16.0);
        h.settle(true);
        h.undo(&mut p);
        assert_eq!(p.arrangement.regions.len(), 3);
        s.selected = Some(0);
        assert!(!edit_region(&mut p, &mut h, &mut s, RegionEdit::SplitAt(0.0)));
    }

    #[test]
    fn split_prefers_the_playhead() {
        let r = ArrangementRegion::new(0, 0, 8.0, 16.0, "r", [0; 3]);
        assert_eq!(split_beat(&r, 10.0, 4.0), 10.0);
        assert_eq!(split_beat(&r, 0.0, 4.0), 16.0);
    }

    #[test]
    fn double_click_adds_a_clip_where_the_lane_was_empty() {
        let mut p = project();
        let (mut h, mut s) = (History::default(), TimelineState::default());
        let (t, scene) = insert_clip(&mut p, &mut h, &mut s, 1, 16.0).unwrap();
        assert_eq!(t, 1);
        assert_eq!(p.tracks[1].clips[scene].length_beats, 4.0);
        assert_eq!(p.arrangement.length_beats, 20.0);
    }
}
