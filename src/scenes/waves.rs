use crate::theme::Palette;
use ratatui::layout::Rect;
use ratatui::symbols::Marker;
use ratatui::widgets::canvas::{Context, Canvas, Points};
use ratatui::Frame;

struct Pulse {
    x: f64,
    age: f64,
}

pub struct WavesScene {
    time: f64,
    mouse: Option<(f64, f64)>,
    pulses: Vec<Pulse>,
}

impl WavesScene {
    pub fn new() -> Self {
        Self {
            time: 0.0,
            mouse: None,
            pulses: Vec::new(),
        }
    }

    pub fn on_click(&mut self, x: f64, _y: f64) {
        self.pulses.push(Pulse { x, age: 0.0 });
    }

    pub fn update(&mut self, dt: f64, audio: f32, mouse: Option<(f64, f64)>) {
        self.time += dt * (1.0 + audio as f64 * 0.8);
        self.mouse = mouse;
        for p in &mut self.pulses {
            p.age += dt;
        }
        self.pulses.retain(|p| p.age < 2.2);
    }

    pub fn draw_on(&self, ctx: &mut Context<'_>, pal: &Palette, audio: f32) {
                let amp_boost = 1.0 + (audio as f64) * 2.4;
                let layers = [
                    (62.0, 6.5, 0.09, 1.1, pal.fg_muted1),
                    (52.0, 8.0, 0.11, 1.5, pal.accent2),
                    (42.0, 9.5, 0.13, 2.0, pal.accent1),
                    (32.0, 7.0, 0.16, 2.5, pal.accent3),
                ];

                for (idx, (base_y, amp, freq, spd, rgb)) in layers.iter().enumerate() {
                    let mut pts = Vec::with_capacity(200);
                    for step in 0..200 {
                        let x = step as f64 * 0.5;
                        let mut y = base_y
                            + (x * freq + self.time * spd + idx as f64 * 1.1).sin() * amp * amp_boost
                            + (x * freq * 0.55 - self.time * spd * 0.7).cos() * (amp * 0.4);

                        if let Some((mx, my)) = self.mouse {
                            let dx = x - mx;
                            let gauss = (-dx * dx / 70.0).exp();
                            let pull = (my - base_y).clamp(-18.0, 18.0) * 0.45;
                            y += gauss * pull;
                        }

                        for p in &self.pulses {
                            let radius = p.age * 36.0;
                            let dist = (x - p.x).abs() - radius;
                            let env = (-dist * dist / 14.0).exp() * (1.0 - p.age / 2.2);
                            y += env * 9.0 * (p.age * 14.0).cos();
                        }

                        pts.push((x, y.clamp(2.0, 98.0)));
                    }
                    ctx.draw(&Points {
                        coords: &pts,
                        color: rgb.to_color(),
                    });
                }

    }

    pub fn render(&self, frame: &mut Frame, area: Rect, pal: &Palette, audio: f32, clock: Option<&str>) {
        let canvas = Canvas::default()
            .background_color(pal.bg_deep.to_color())
            .marker(Marker::Braille)
            .x_bounds([0.0, 100.0])
            .y_bounds([0.0, 100.0])
            .paint(|ctx| {
                self.draw_on(ctx, pal, audio);
                if let Some(hhmm) = clock {
                    crate::ui::clock::draw_canvas_clock(ctx, pal, hhmm, self.time);
                }
            });
        frame.render_widget(canvas, area);
    }
}
