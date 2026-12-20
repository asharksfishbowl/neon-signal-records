//! Floating toast notifications for short feedback (save / export / errors).

use egui::{Align2, Color32, Frame, Order, RichText, Sense};

#[derive(Debug, Clone)]
pub struct Toast {
    pub message: String,
    pub error: bool,
    pub age: f32,
}

impl Toast {
    const LIFE: f32 = 3.2;

    pub fn ok(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            error: false,
            age: 0.0,
        }
    }

    pub fn err(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            error: true,
            age: 0.0,
        }
    }

    fn alive(&self) -> bool {
        self.age < Self::LIFE
    }

    fn alpha(&self) -> f32 {
        let t = (self.age / Self::LIFE).clamp(0.0, 1.0);
        if t < 0.12 {
            (t / 0.12).clamp(0.0, 1.0)
        } else if t > 0.75 {
            (1.0 - t) / 0.25
        } else {
            1.0
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct ToastQueue {
    items: Vec<Toast>,
}

impl ToastQueue {
    pub fn push_ok(&mut self, message: impl Into<String>) {
        self.items.push(Toast::ok(message));
        if self.items.len() > 4 {
            self.items.remove(0);
        }
    }

    pub fn push_err(&mut self, message: impl Into<String>) {
        self.items.push(Toast::err(message));
        if self.items.len() > 4 {
            self.items.remove(0);
        }
    }

    pub fn tick(&mut self, dt: f32) {
        for t in &mut self.items {
            t.age += dt;
        }
        self.items.retain(|t| t.alive());
    }

    pub fn has_active(&self) -> bool {
        !self.items.is_empty()
    }

    pub fn draw(&self, ctx: &egui::Context) {
        if self.items.is_empty() {
            return;
        }
        egui::Area::new(egui::Id::new("nsr_toasts"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_TOP, egui::vec2(0.0, 56.0))
            .interactable(false)
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                ui.vertical_centered(|ui| {
                    for toast in &self.items {
                        let a = toast.alpha();
                        let bg = if toast.error {
                            Color32::from_rgba_unmultiplied(90, 20, 36, (220.0 * a) as u8)
                        } else {
                            Color32::from_rgba_unmultiplied(18, 8, 40, (230.0 * a) as u8)
                        };
                        let border = if toast.error {
                            Color32::from_rgba_unmultiplied(255, 90, 120, (200.0 * a) as u8)
                        } else {
                            Color32::from_rgba_unmultiplied(45, 226, 230, (200.0 * a) as u8)
                        };
                        let fg = Color32::from_rgba_unmultiplied(244, 236, 255, (255.0 * a) as u8);
                        Frame::none()
                            .fill(bg)
                            .stroke(egui::Stroke::new(1.0_f32, border))
                            .rounding(8.0)
                            .inner_margin(egui::Margin::symmetric(14.0, 10.0))
                            .show(ui, |ui| {
                                ui.add(
                                    egui::Label::new(RichText::new(&toast.message).color(fg))
                                        .sense(Sense::hover()),
                                );
                            });
                        ui.add_space(6.0);
                    }
                });
            });
    }
}
