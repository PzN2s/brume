use crate::integrations::audio::AudioSnapshot;
use crate::theme::Palette;
use rand::Rng;
use ratatui::layout::Rect;
use ratatui::symbols::Marker;
use ratatui::widgets::canvas::{Canvas, Context, Line as CanvasLine, Points};
use ratatui::Frame;
use std::collections::VecDeque;

struct DoublePendulum {
    t1: f64,
    t2: f64,
    w1: f64,
    w2: f64,
    trail: VecDeque<(f64, f64)>,
}

pub struct ChaosScene {
    pends: Vec<DoublePendulum>,
    time: f64,
}

impl ChaosScene {
    pub fn new() -> Self {
        let mut s = Self {
            pends: Vec::with_capacity(4),
            time: 0.0,
        };
        s.reset_with_angle(2.15, 2.55);
        s
    }

    pub fn reset_with_angle(&mut self, base_t1: f64, base_t2: f64) {
        self.pends.clear();
        for i in 0..4 {
            self.pends.push(DoublePendulum {
                t1: base_t1 + (i as f64) * 0.0025,
                t2: base_t2 + (i as f64) * 0.0025,
                w1: 0.0,
                w2: 0.0,
                trail: VecDeque::with_capacity(80),
            });
        }
    }

    pub fn randomize(&mut self) {
        let mut rng = rand::thread_rng();
        let a1 = rng.gen_range(1.6..2.8);
        let a2 = rng.gen_range(1.2..3.0);
        self.reset_with_angle(a1, a2);
    }

    pub fn on_click(&mut self, _x: f64, _y: f64) {
        for p in &mut self.pends {
            p.w1 += 1.4;
            p.w2 -= 1.8;
        }
    }

    fn deriv(t1: f64, t2: f64, w1: f64, w2: f64, g: f64) -> (f64, f64, f64, f64) {
        let delta = t1 - t2;
        let den = 3.0 - (2.0 * delta).cos();
        let dw1 = (-3.0 * g * t1.sin()
            - g * (t1 - 2.0 * t2).sin()
            - 2.0 * delta.sin() * (w2 * w2 + w1 * w1 * delta.cos()))
            / den;
        let dw2 = (2.0 * delta.sin()
            * (2.0 * w1 * w1 + 2.0 * g * t1.cos() + w2 * w2 * delta.cos()))
            / den;
        (w1, w2, dw1, dw2)
    }

    fn step_rk4(p: &mut DoublePendulum, h: f64, g: f64) {
        let k1 = Self::deriv(p.t1, p.t2, p.w1, p.w2, g);
        let k2 = Self::deriv(
            p.t1 + 0.5 * h * k1.0,
            p.t2 + 0.5 * h * k1.1,
            p.w1 + 0.5 * h * k1.2,
            p.w2 + 0.5 * h * k1.3,
            g,
        );
        let k3 = Self::deriv(
            p.t1 + 0.5 * h * k2.0,
            p.t2 + 0.5 * h * k2.1,
            p.w1 + 0.5 * h * k2.2,
            p.w2 + 0.5 * h * k2.3,
            g,
        );
        let k4 = Self::deriv(
            p.t1 + h * k3.0,
            p.t2 + h * k3.1,
            p.w1 + h * k3.2,
            p.w2 + h * k3.3,
            g,
        );
        p.t1 += (h / 6.0) * (k1.0 + 2.0 * k2.0 + 2.0 * k3.0 + k4.0);
        p.t2 += (h / 6.0) * (k1.1 + 2.0 * k2.1 + 2.0 * k3.1 + k4.1);
        p.w1 += (h / 6.0) * (k1.2 + 2.0 * k2.2 + 2.0 * k3.2 + k4.2);
        p.w2 += (h / 6.0) * (k1.3 + 2.0 * k2.3 + 2.0 * k3.3 + k4.3);
        p.w1 = (p.w1 * 0.99992).clamp(-16.0, 16.0);
        p.w2 = (p.w2 * 0.99992).clamp(-20.0, 20.0);
    }

    pub fn update(&mut self, dt: f64, audio: &AudioSnapshot) {
        self.time += dt;
        let g = 9.81 + (audio.bass as f64) * 3.5;
        let sub_h = (dt / 3.0).clamp(0.002, 0.014);
        let r = 18.5;

        for p in &mut self.pends {
            for _ in 0..3 {
                Self::step_rk4(p, sub_h, g);
            }
            let x1 = 50.0 + r * p.t1.sin();
            let y1 = 58.0 - r * p.t1.cos();
            let x2 = (x1 + r * p.t2.sin()).clamp(1.0, 99.0);
            let y2 = (y1 - r * p.t2.cos()).clamp(2.0, 98.0);
            if p.trail.len() >= 80 {
                p.trail.pop_front();
            }
            p.trail.push_back((x2, y2));
        }
    }

    pub fn draw_on(&self, ctx: &mut Context<'_>, pal: &Palette) {
        let cols = [
            pal.fg_muted2.to_color(),
            pal.accent2.to_color(),
            pal.accent3.to_color(),
            pal.accent1.to_color(),
        ];
        let r = 18.5;

        for (i, p) in self.pends.iter().enumerate() {
            let pts: Vec<(f64, f64)> = p.trail.iter().copied().collect();
            ctx.draw(&Points {
                coords: &pts,
                color: cols[i % 4],
            });
        }

        for (i, p) in self.pends.iter().enumerate() {
            let x1 = (50.0 + r * p.t1.sin()).clamp(1.0, 99.0);
            let y1 = (58.0 - r * p.t1.cos()).clamp(2.0, 98.0);
            let x2 = (x1 + r * p.t2.sin()).clamp(1.0, 99.0);
            let y2 = (y1 - r * p.t2.cos()).clamp(2.0, 98.0);

            let rod_col = if i == 3 {
                pal.fg_main.to_color()
            } else {
                pal.bg_elevated.to_color()
            };
            ctx.draw(&CanvasLine { x1: 50.0, y1: 58.0, x2: x1, y2: y1, color: rod_col });
            ctx.draw(&CanvasLine { x1, y1, x2, y2, color: cols[i % 4] });
            ctx.draw(&Points {
                coords: &[(x1, y1), (x2, y2)],
                color: pal.fg_main.to_color(),
            });
        }
    }

    pub fn render(&self, frame: &mut Frame, area: Rect, pal: &Palette, clock: Option<&str>) {
        let canvas = Canvas::default()
            .background_color(pal.bg_deep.to_color())
            .marker(Marker::Braille)
            .x_bounds([0.0, 100.0])
            .y_bounds([0.0, 100.0])
            .paint(|ctx| {
                self.draw_on(ctx, pal);
                if let Some(hhmm) = clock {
                    crate::ui::clock::draw_canvas_clock(ctx, pal, hhmm, self.time);
                }
            });
        frame.render_widget(canvas, area);
    }
}
