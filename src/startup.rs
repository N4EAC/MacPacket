use eframe::egui::{self, Color32, Pos2, Rect, Vec2};
use std::time::{Duration, Instant};

const DURATION: f32 = 2.2;

#[derive(Default)]
pub struct StartupAnimation {
    started: Option<Instant>,
    finished: bool,
    texture: Option<egui::TextureHandle>,
}

impl StartupAnimation {
    pub fn replay(&mut self) {
        self.started = None;
        self.finished = false;
    }

    /// Returns true while this frame belongs to the splash, consuming skip clicks.
    pub fn show(&mut self, ctx: &egui::Context) -> bool {
        if self.finished {
            return false;
        }
        let t = self
            .started
            .get_or_insert_with(Instant::now)
            .elapsed()
            .as_secs_f32();
        if t >= DURATION {
            self.finished = true;
            return false;
        }
        let texture = self.texture.get_or_insert_with(|| {
            let icon =
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/mac-packet-icon.png"))
                    .expect("bundled burger artwork must be a valid PNG");
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [icon.width as usize, icon.height as usize],
                &icon.rgba,
            );
            ctx.load_texture("burger-startup", image, egui::TextureOptions::LINEAR)
        });
        let progress = (t / 0.65).clamp(0.0, 1.0);
        // A gentle overshoot, followed by a small, damped burger bounce.
        let x = progress - 1.0;
        let pop = 1.0 + 2.4 * x.powi(3) + 1.4 * x.powi(2);
        let alpha = (t / 0.18).min(1.0) * ((DURATION - t) / 0.3).clamp(0.0, 1.0);
        let bounce = if t > 0.65 {
            ((t - 0.65) * 9.0).sin() * 5.0 * (-(t - 0.65) * 2.8).exp()
        } else {
            0.0
        };
        let mut skip = ctx.input(|i| {
            i.key_pressed(egui::Key::Escape)
                || i.key_pressed(egui::Key::Enter)
                || i.key_pressed(egui::Key::Space)
                || i.pointer.any_click()
        });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::from_rgb(15, 24, 37)))
            .show(ctx, |ui| {
                let bounds = ui.max_rect();
                let center = bounds.center() - Vec2::new(0.0, 12.0);
                let size = bounds.height().min(bounds.width()).min(650.0) * 0.36;
                let painter = ui.painter();
                for phase in [0.0, 0.5] {
                    let pulse = (t * 0.8 + phase) % 1.0;
                    painter.circle_stroke(
                        center,
                        size * (0.47 + pulse * 0.26),
                        egui::Stroke::new(
                            1.5_f32,
                            Color32::from_rgba_unmultiplied(
                                82,
                                220,
                                189,
                                (55.0 * (1.0 - pulse) * alpha) as u8,
                            ),
                        ),
                    );
                }
                let image_center = center + Vec2::new(0.0, (1.0 - pop) * 30.0 + bounce);
                painter.image(
                    texture.id(),
                    Rect::from_center_size(image_center, Vec2::splat(size * pop.max(0.01))),
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE.gamma_multiply(alpha),
                );
                for dot in 0..3 {
                    let wave = (t * 5.0 - dot as f32 * 0.8).sin() * 0.5 + 0.5;
                    painter.circle_filled(
                        center + Vec2::new((dot as f32 - 1.0) * 13.0, size * 0.6),
                        2.5,
                        Color32::from_rgba_unmultiplied(
                            82,
                            220,
                            189,
                            ((70.0 + wave * 160.0) * alpha) as u8,
                        ),
                    );
                }
                let skip_rect = Rect::from_min_size(
                    bounds.right_bottom() - Vec2::new(70.0, 34.0),
                    Vec2::new(58.0, 23.0),
                );
                skip |= ui.put(skip_rect, egui::Button::new("Skip")).clicked();
            });
        if skip {
            self.finished = true;
        }
        ctx.request_repaint_after(Duration::from_millis(16));
        true
    }
}
