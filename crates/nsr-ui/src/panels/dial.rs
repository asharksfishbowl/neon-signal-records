//! Shared Ableton-style rotary dial.

use egui::{Color32, FontId, Pos2, Response, Sense, Shape, Stroke, Ui, Vec2};
use std::f32::consts::{PI, TAU};

/// Standard rack dial (Device Rack size).
pub fn dial(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    default: f32,
    format: impl Fn(f32) -> String,
    accent: Color32,
) -> Response {
    dial_sized(ui, label, value, range, default, format, accent, Vec2::new(56.0, 72.0), 18.0)
}

/// Compact dial for mixer channel strips.
#[allow(dead_code)]
pub fn dial_compact(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    default: f32,
    format: impl Fn(f32) -> String,
    accent: Color32,
) -> Response {
    dial_sized(ui, label, value, range, default, format, accent, Vec2::new(48.0, 58.0), 14.0)
}

/// Tall compact dial sized to sit beside a level gauge.
pub fn dial_beside_gauge(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    default: f32,
    format: impl Fn(f32) -> String,
    accent: Color32,
) -> Response {
    dial_sized(ui, label, value, range, default, format, accent, Vec2::new(44.0, 110.0), 15.0)
}

fn dial_sized(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    default: f32,
    format: impl Fn(f32) -> String,
    accent: Color32,
    size: Vec2,
    radius: f32,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());

    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(1e-6);
    let before = *value;

    if response.double_clicked() {
        *value = default;
    } else if response.dragged() {
        let delta = -response.drag_delta().y;
        let sens = span / 90.0;
        *value = (*value + delta * sens).clamp(min, max);
    }
    // Custom widgets do not get egui's built-in `changed`. Plugin dials only
    // write back when the response says the value moved.
    let mut response = response;
    if (*value - before).abs() > f32::EPSILON {
        response.mark_changed();
    }

    let t = ((*value - min) / span).clamp(0.0, 1.0);
    let start_angle = PI * 0.75;
    let sweep = TAU * 0.75;
    let angle = start_angle + t * sweep;

    let painter = ui.painter_at(rect);
    // Center the knob in tall strip dials (beside gauges); top-align on short ones.
    let knob_y = if size.y > 80.0 {
        rect.center().y - 8.0
    } else {
        rect.top() + radius + 6.0
    };
    let center = Pos2::new(rect.center().x, knob_y);

    painter.circle_stroke(
        center,
        radius,
        Stroke::new(2.0_f32, Color32::from_rgb(0x3a, 0x2a, 0x4e)),
    );
    paint_arc(
        &painter,
        center,
        radius,
        start_angle,
        angle,
        Stroke::new(2.5_f32, accent),
    );
    painter.circle_filled(center, radius - 3.5, Color32::from_rgb(0x1c, 0x14, 0x28));
    let tip = Pos2::new(
        center.x + angle.cos() * (radius - 6.0),
        center.y + angle.sin() * (radius - 6.0),
    );
    painter.line_segment([center, tip], Stroke::new(2.0_f32, accent));
    painter.circle_filled(center, 2.0, accent);

    let label_y = center.y + radius + 4.0;
    painter.text(
        Pos2::new(rect.center().x, label_y),
        egui::Align2::CENTER_TOP,
        label,
        FontId::proportional(9.0),
        Color32::from_rgb(0xc8, 0xb8, 0xd8),
    );
    painter.text(
        Pos2::new(rect.center().x, label_y + 11.0),
        egui::Align2::CENTER_TOP,
        format(*value),
        FontId::proportional(8.5),
        accent,
    );

    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
    }

    response.on_hover_text(format!("{label}: {}", format(*value)))
}

fn paint_arc(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    from: f32,
    to: f32,
    stroke: Stroke,
) {
    if (to - from).abs() < 0.01 {
        return;
    }
    let steps = ((to - from).abs() / 0.08).ceil().max(2.0) as usize;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let a = from + (to - from) * (i as f32 / steps as f32);
        pts.push(Pos2::new(
            center.x + a.cos() * radius,
            center.y + a.sin() * radius,
        ));
    }
    painter.add(Shape::line(pts, stroke));
}

/// Format pan −1…1 as Ableton-style L/C/R.
pub fn format_pan(v: f32) -> String {
    if v.abs() < 0.02 {
        "C".into()
    } else if v < 0.0 {
        format!("L{:.0}", (-v * 50.0).round())
    } else {
        format!("R{:.0}", (v * 50.0).round())
    }
}
