//! Snap grid and beat ruler shared by the timeline and the clip editor.

use egui::{Color32, Painter, Pos2, Rect, Stroke, Ui};

const GRID_MIN_PX: f32 = 14.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Snap {
    /// As fine as the zoom level can show.
    #[default]
    Auto,
    Bar,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    Off,
}

impl Snap {
    pub const ALL: [Self; 7] = [
        Self::Auto,
        Self::Bar,
        Self::Quarter,
        Self::Eighth,
        Self::Sixteenth,
        Self::ThirtySecond,
        Self::Off,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Bar => "1 bar",
            Self::Quarter => "1/4",
            Self::Eighth => "1/8",
            Self::Sixteenth => "1/16",
            Self::ThirtySecond => "1/32",
            Self::Off => "Off",
        }
    }

    /// Grid spacing in beats; 0 when snapping is off.
    pub fn beats(self, px_per_beat: f32, beats_per_bar: f32) -> f32 {
        match self {
            Self::Auto => auto_grid(px_per_beat, beats_per_bar),
            Self::Bar => beats_per_bar,
            Self::Quarter => 1.0,
            Self::Eighth => 0.5,
            Self::Sixteenth => 0.25,
            Self::ThirtySecond => 0.125,
            Self::Off => 0.0,
        }
    }

    pub fn picker(&mut self, ui: &mut Ui, id: &str, options: &[Self]) {
        egui::ComboBox::from_id_salt(id)
            .selected_text(format!("Snap {}", self.label()))
            .width(84.0)
            .show_ui(ui, |ui| {
                for &s in options {
                    ui.selectable_value(self, s, s.label());
                }
            })
            .response
            .on_hover_text("Grid that clips and notes snap to. Hold Cmd/Ctrl while dragging to ignore it.");
    }
}

fn auto_grid(px_per_beat: f32, beats_per_bar: f32) -> f32 {
    let mut steps = vec![0.25, 0.5];
    if beats_per_bar.fract() == 0.0 {
        steps.push(1.0);
    }
    steps.extend([1.0, 2.0, 4.0, 8.0, 16.0, 32.0].map(|n| n * beats_per_bar));
    steps
        .iter()
        .copied()
        .find(|s| s * px_per_beat >= GRID_MIN_PX)
        .unwrap_or(64.0 * beats_per_bar)
}

/// Round `beat` to the grid (`grid` 0 = leave it alone).
pub fn snap_to(beat: f32, grid: f32) -> f32 {
    if grid > 0.0 {
        (beat / grid).round() * grid
    } else {
        beat
    }
}

/// `bar.beat.sixteenth`, counted from 1 like every other DAW.
pub fn position_label(beat: f64, beats_per_bar: f32) -> String {
    let bpb = beats_per_bar.max(0.25) as f64;
    let beat = beat.max(0.0) + 1e-6;
    let bar = (beat / bpb).floor();
    let in_bar = beat - bar * bpb;
    let sixteenth = ((in_bar - in_bar.floor()) * 4.0).floor();
    format!("{}.{}.{}", bar + 1.0, in_bar.floor() + 1.0, sixteenth + 1.0)
}

/// Horizontal mapping between beats and pixels.
#[derive(Debug, Clone, Copy)]
pub struct TimeAxis {
    pub left: f32,
    pub scroll_beat: f32,
    pub px_per_beat: f32,
    pub beats_per_bar: f32,
}

impl TimeAxis {
    pub fn x(&self, beat: f32) -> f32 {
        self.left + (beat - self.scroll_beat) * self.px_per_beat
    }

    pub fn beat(&self, x: f32) -> f32 {
        self.scroll_beat + (x - self.left) / self.px_per_beat
    }

    /// Vertical grid lines over `area`.
    pub fn paint_grid(&self, painter: &Painter, area: Rect, grid: f32) {
        let step = if grid > 0.0 && grid * self.px_per_beat >= 6.0 {
            grid
        } else {
            auto_grid(self.px_per_beat, self.beats_per_bar)
        };
        let mut i = (self.beat(area.left()) / step).floor().max(0.0) as i64;
        loop {
            let beat = i as f32 * step;
            i += 1;
            let x = self.x(beat);
            if x > area.right() {
                break;
            }
            if x < area.left() {
                continue;
            }
            let bar = beat / self.beats_per_bar;
            let color = if (bar - bar.round()).abs() < 1e-3 {
                Color32::from_rgb(0x4a, 0x38, 0x60)
            } else if (beat - beat.round()).abs() < 1e-3 {
                Color32::from_rgb(0x30, 0x24, 0x40)
            } else {
                Color32::from_rgb(0x22, 0x1a, 0x2e)
            };
            painter.vline(x, area.y_range(), Stroke::new(1.0_f32, color));
        }
    }

    /// Bar numbers (and beats, once there is room for them).
    pub fn paint_ruler(&self, painter: &Painter, area: Rect) {
        painter.rect_filled(area, 0.0, Color32::from_rgb(0x1a, 0x13, 0x24));
        let bpb = self.beats_per_bar;
        let step = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0]
            .map(|n| n * bpb)
            .into_iter()
            .find(|s| s * self.px_per_beat >= 34.0)
            .unwrap_or(128.0 * bpb);
        let beats = step == bpb && self.px_per_beat >= 44.0 && bpb > 1.0;
        let step = if beats { 1.0_f32.min(bpb) } else { step };
        let mut bar = (self.beat(area.left()) / bpb).floor().max(0.0);
        if !beats {
            let n = (step / bpb).max(1.0);
            bar = (bar / n).floor() * n;
        }
        let mut beat = bar * bpb;
        while self.x(beat) <= area.right() {
            let bar = (beat / bpb + 1e-3).floor();
            let in_bar = beat - bar * bpb;
            let strong = in_bar < 1e-3;
            let label = if strong {
                format!("{}", bar + 1.0)
            } else {
                format!("{}.{}", bar + 1.0, in_bar.round() + 1.0)
            };
            let x = self.x(beat);
            let color = if strong {
                Color32::from_rgb(0xc0, 0xb0, 0xd4)
            } else {
                Color32::from_rgb(0x78, 0x68, 0x90)
            };
            painter.vline(
                x,
                (area.bottom() - if strong { 6.0 } else { 3.0 })..=area.bottom(),
                Stroke::new(1.0_f32, color),
            );
            painter.with_clip_rect(area).text(
                Pos2::new(x + 3.0, area.center().y),
                egui::Align2::LEFT_CENTER,
                label,
                egui::FontId::proportional(10.0),
                color,
            );
            // Beats restart at every bar line, also when a bar is not a whole
            // number of beats (3/8).
            beat = if in_bar + step > bpb - 1e-3 && beats {
                (bar + 1.0) * bpb
            } else {
                beat + step
            };
        }
    }
}

/// Zoom and scroll input over `area`: Cmd/Ctrl + wheel or pinch zooms around the
/// pointer, the wheel scrolls. Returns true if the user moved the view.
pub fn navigate(ui: &Ui, area: Rect, axis: &mut TimeAxis, range: (f32, f32), scroll_y: &mut f32, max_y: f32) -> bool {
    if !ui.rect_contains_pointer(area) {
        return false;
    }
    let (zoom, scroll, pos) = ui.input(|i| {
        (i.zoom_delta(), i.smooth_scroll_delta, i.pointer.hover_pos())
    });
    let mut moved = false;
    if zoom != 1.0 {
        let at = pos.map_or(axis.left, |p| p.x);
        zoom_at(axis, at, zoom, range);
        moved = true;
    }
    // With nothing to scroll vertically, a plain mouse wheel moves through time.
    let (dx, dy) = if max_y <= 0.0 && scroll.x == 0.0 {
        (scroll.y, 0.0)
    } else {
        (scroll.x, scroll.y)
    };
    if dx != 0.0 {
        axis.scroll_beat = (axis.scroll_beat - dx / axis.px_per_beat).max(0.0);
        moved = true;
    }
    if dy != 0.0 {
        *scroll_y -= dy;
    }
    *scroll_y = scroll_y.clamp(0.0, max_y.max(0.0));
    moved
}

/// Scale the axis while the beat under pixel `x` stays where it is.
pub fn zoom_at(axis: &mut TimeAxis, x: f32, factor: f32, range: (f32, f32)) {
    let beat = axis.beat(x);
    axis.px_per_beat = (axis.px_per_beat * factor).clamp(range.0, range.1);
    axis.scroll_beat = (beat - (x - axis.left) / axis.px_per_beat).max(0.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_count_from_one() {
        assert_eq!(position_label(0.0, 4.0), "1.1.1");
        assert_eq!(position_label(5.5, 4.0), "2.2.3");
        assert_eq!(position_label(3.0, 1.5), "3.1.1");
    }

    #[test]
    fn auto_grid_gets_finer_when_zoomed_in() {
        assert_eq!(auto_grid(100.0, 4.0), 0.25);
        assert_eq!(auto_grid(14.0, 4.0), 1.0);
        assert_eq!(auto_grid(5.0, 4.0), 4.0);
        assert_eq!(auto_grid(10.0, 1.5), 1.5);
    }

    #[test]
    fn zooming_keeps_the_beat_under_the_pointer() {
        let mut a = TimeAxis { left: 100.0, scroll_beat: 8.0, px_per_beat: 10.0, beats_per_bar: 4.0 };
        let before = a.beat(180.0);
        zoom_at(&mut a, 180.0, 2.0, (1.0, 400.0));
        assert!((a.beat(180.0) - before).abs() < 1e-4);
        assert_eq!(a.px_per_beat, 20.0);
    }
}
