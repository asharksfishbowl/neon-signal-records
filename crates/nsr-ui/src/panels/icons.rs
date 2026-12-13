//! Vector icons drawn with egui Painter — no emoji font required.

use egui::{Color32, Pos2, Response, Sense, Stroke, Ui, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    /// Spark / generate.
    Generate,
    /// Gear / settings.
    Settings,
    /// Play triangle.
    Play,
    /// Record circle.
    Record,
    /// Refresh / reshuffle arrows.
    Refresh,
    /// Stop square.
    Stop,
    /// Feedback / report issue (speech bubble).
    Feedback,
}

/// Paint an icon centered in `rect`.
pub fn paint_icon(painter: &egui::Painter, rect: egui::Rect, kind: IconKind, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.5;
    let stroke = Stroke::new((s * 0.22).clamp(1.2, 2.2), color);

    match kind {
        IconKind::Generate => {
            // Four-point spark
            let arms = [
                (0.0, -1.0),
                (0.28, -0.28),
                (1.0, 0.0),
                (0.28, 0.28),
                (0.0, 1.0),
                (-0.28, 0.28),
                (-1.0, 0.0),
                (-0.28, -0.28),
            ];
            let pts: Vec<Pos2> = arms
                .iter()
                .map(|(x, y)| Pos2::new(c.x + x * s * 0.85, c.y + y * s * 0.85))
                .collect();
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
            // Inner diamond cut
            painter.circle_filled(c, s * 0.18, Color32::from_rgb(0x14, 0x0e, 0x1c));
        }
        IconKind::Settings => {
            // Gear: circle + teeth
            painter.circle_stroke(c, s * 0.42, stroke);
            painter.circle_filled(c, s * 0.18, color);
            for i in 0..6 {
                let a = (i as f32) * std::f32::consts::TAU / 6.0;
                let inner = Pos2::new(c.x + a.cos() * s * 0.42, c.y + a.sin() * s * 0.42);
                let outer = Pos2::new(c.x + a.cos() * s * 0.78, c.y + a.sin() * s * 0.78);
                painter.line_segment([inner, outer], Stroke::new(stroke.width + 0.8, color));
            }
        }
        IconKind::Play => {
            let pts = vec![
                Pos2::new(c.x - s * 0.45, c.y - s * 0.7),
                Pos2::new(c.x + s * 0.65, c.y),
                Pos2::new(c.x - s * 0.45, c.y + s * 0.7),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        IconKind::Record => {
            painter.circle_filled(c, s * 0.72, color);
        }
        IconKind::Refresh => {
            // Circular arrow
            let r = s * 0.65;
            let steps = 14;
            let mut pts = Vec::with_capacity(steps);
            let start = -std::f32::consts::FRAC_PI_2;
            let sweep = std::f32::consts::TAU * 0.75;
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let a = start + sweep * t;
                pts.push(Pos2::new(c.x + a.cos() * r, c.y + a.sin() * r));
            }
            painter.add(egui::Shape::line(pts, stroke));
            // Arrow head
            let tip_a = start + sweep;
            let tip = Pos2::new(c.x + tip_a.cos() * r, c.y + tip_a.sin() * r);
            let tang = tip_a + std::f32::consts::FRAC_PI_2;
            let left = Pos2::new(
                tip.x - tip_a.cos() * s * 0.35 - tang.cos() * s * 0.28,
                tip.y - tip_a.sin() * s * 0.35 - tang.sin() * s * 0.28,
            );
            let right = Pos2::new(
                tip.x - tip_a.cos() * s * 0.35 + tang.cos() * s * 0.28,
                tip.y - tip_a.sin() * s * 0.35 + tang.sin() * s * 0.28,
            );
            painter.add(egui::Shape::convex_polygon(
                vec![tip, left, right],
                color,
                Stroke::NONE,
            ));
        }
        IconKind::Stop => {
            let r = egui::Rect::from_center_size(c, Vec2::splat(s * 1.15));
            painter.rect_filled(r, 2.0, color);
        }
        IconKind::Feedback => {
            // Rounded speech bubble + tail
            let bubble = egui::Rect::from_center_size(
                Pos2::new(c.x, c.y - s * 0.08),
                Vec2::new(s * 1.45, s * 1.05),
            );
            painter.rect_filled(bubble, s * 0.28, color);
            let tail = vec![
                Pos2::new(c.x - s * 0.35, c.y + s * 0.28),
                Pos2::new(c.x - s * 0.05, c.y + s * 0.28),
                Pos2::new(c.x - s * 0.45, c.y + s * 0.78),
            ];
            painter.add(egui::Shape::convex_polygon(tail, color, Stroke::NONE));
            // Inner cut so it reads on dark chrome
            let inner = bubble.shrink(s * 0.22);
            painter.rect_filled(inner, s * 0.18, Color32::from_rgb(0x14, 0x0e, 0x1c));
        }
    }
}

/// Icon + label button. Returns click response.
pub fn icon_button(
    ui: &mut Ui,
    kind: IconKind,
    label: &str,
    color: Color32,
) -> Response {
    let icon_size = 14.0;
    let pad = 6.0;
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        egui::FontId::proportional(13.0),
        color,
    );
    let size = Vec2::new(
        pad * 2.0 + icon_size + 6.0 + galley.size().x,
        (icon_size + pad * 2.0).max(22.0),
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());

    let bg = if response.is_pointer_button_down_on() {
        Color32::from_rgb(0x3a, 0x28, 0x4e)
    } else if response.hovered() {
        Color32::from_rgb(0x2a, 0x1c, 0x38)
    } else {
        Color32::from_rgb(0x22, 0x1a, 0x2e)
    };
    ui.painter()
        .rect_filled(rect, 4.0, bg);
    ui.painter().rect_stroke(
        rect,
        4.0,
        Stroke::new(1.0_f32, Color32::from_rgb(0x3a, 0x2a, 0x4e)),
    );

    let icon_rect = egui::Rect::from_center_size(
        Pos2::new(rect.left() + pad + icon_size * 0.5, rect.center().y),
        Vec2::splat(icon_size),
    );
    paint_icon(ui.painter(), icon_rect, kind, color);

    let text_pos = Pos2::new(
        rect.left() + pad + icon_size + 6.0,
        rect.center().y - galley.size().y * 0.5,
    );
    ui.painter().galley(text_pos, galley, color);

    response
}

/// Compact icon-only button (e.g. refresh).
pub fn icon_only_button(ui: &mut Ui, kind: IconKind, color: Color32, tip: &str) -> Response {
    let size = Vec2::splat(22.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let bg = if response.hovered() {
        Color32::from_rgb(0x2a, 0x1c, 0x38)
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 3.0, bg);
    paint_icon(ui.painter(), rect.shrink(3.0), kind, color);
    response.on_hover_text(tip)
}
