use crate::theme::Palette;
use rand::Rng;
use ratatui::layout::Rect;
use ratatui::symbols::Marker;
use ratatui::widgets::canvas::{Context, Canvas, Line as CanvasLine, Points};
use ratatui::Frame;

struct Star {
    x: f64,
    y: f64,
    phase: f64,
}

pub struct AuroraScene {
    stars: Vec<Star>,
    mouse: Option<(f64, f64)>,
    time: f64,
}

impl AuroraScene {
    pub fn new() -> Self {
        let mut rng = rand::thread_rng();
        let mut stars = Vec::with_capacity(55);
        for _ in 0..55 {
            stars.push(Star {
                x: rng.gen_range(2.0..98.0),
                y: rng.gen_range(22.0..96.0),
                phase: rng.gen_range(0.0..std::f64::consts::TAU),
            });
        }
        Self {
            stars,
            mouse: None,
            time: 0.0,
        }
    }

    pub fn on_click(&mut self, _x: f64, _y: f64) {
        self.time += 0.9;
    }

    pub fn update(&mut self, dt: f64, audio: f32, mouse: Option<(f64, f64)>) {
        self.time += dt * (1.0 + audio as f64 * 1.4);
        self.mouse = mouse;
    }

    pub fn draw_on(&self, ctx: &mut Context<'_>, pal: &Palette, audio: f32) {
                // Stars
                let star_pts: Vec<(f64, f64)> = self
                    .stars
                    .iter()
                    .filter(|s| (self.time * 1.5 + s.phase).sin() > -0.25)
                    .map(|s| (s.x, s.y))
                    .collect();
                ctx.draw(&Points {
                    coords: &star_pts,
                    color: pal.fg_muted1.to_color(),
                });

                // Shimmering vertical aurora curtains
                let mut c1 = Vec::new();
                let mut c2 = Vec::new();
                let mut c3 = Vec::new();
                let audio_h = (audio as f64) * 14.0;

                for step in 0..135 {
                    let x = step as f64 * (100.0 / 135.0);
                    let mut base_y = 52.0
                        + (x * 0.08 + self.time * 0.7).sin() * 11.0
                        + (x * 0.045 - self.time * 0.45).cos() * 7.0;

                    if let Some((mx, my)) = self.mouse {
                        let dx = x - mx;
                        let gauss = (-dx * dx / 90.0).exp();
                        base_y += gauss * (my - base_y).clamp(-15.0, 15.0) * 0.45;
                    }

                    let ray_h = 16.0
                        + audio_h
                        + (x * 0.22 + self.time * 1.9).sin().abs() * 14.0;
                    let steps_y = (ray_h / 1.5) as usize;
                    for ry in 0..steps_y {
                        let py = base_y + ry as f64 * 1.5;
                        if py > 96.0 || py < 16.0 {
                            continue;
                        }
                        if ry < steps_y / 3 {
                            c1.push((x, py));
                        } else if ry < (steps_y * 2) / 3 {
                            c2.push((x, py));
                        } else {
                            c3.push((x, py));
                        }
                    }
                }

                ctx.draw(&Points {
                    coords: &c3,
                    color: pal.accent3.to_color(),
                });
                ctx.draw(&Points {
                    coords: &c2,
                    color: pal.accent2.to_color(),
                });
                ctx.draw(&Points {
                    coords: &c1,
                    color: pal.accent1.to_color(),
                });

                // Silhouette mountains at bottom
                let mut mtn = Vec::with_capacity(200);
                for s in 0..200 {
                    let x = s as f64 * 0.5;
                    let y = 11.0
                        + (x * 0.09).sin().abs() * 7.0
                        + (x * 0.21 + 1.2).cos().abs() * 3.0;
                    mtn.push((x, y));
                }
                ctx.draw(&Points {
                    coords: &mtn,
                    color: pal.fg_muted2.to_color(),
                });
                ctx.draw(&CanvasLine {
                    x1: 0.0,
                    y1: 3.0,
                    x2: 100.0,
                    y2: 3.0,
                    color: pal.bg_elevated.to_color(),
                });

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
