use crate::theme::Palette;
use rand::Rng;
use ratatui::layout::Rect;
use ratatui::symbols::Marker;
use ratatui::widgets::canvas::{Context, Canvas, Points};
use ratatui::Frame;

struct Firefly {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    phase: f64,
    group: u8,
    trail: Vec<(f64, f64)>,
}

struct Star {
    x: f64,
    y: f64,
    phase: f64,
}

pub struct FirefliesScene {
    flies: Vec<Firefly>,
    stars: Vec<Star>,
    time: f64,
}

impl FirefliesScene {
    pub fn new() -> Self {
        let mut rng = rand::thread_rng();
        let mut flies = Vec::with_capacity(48);
        for i in 0..48 {
            let x = rng.gen_range(5.0..95.0);
            let y = rng.gen_range(12.0..88.0);
            flies.push(Firefly {
                x,
                y,
                vx: rng.gen_range(-7.0..7.0),
                vy: rng.gen_range(-5.0..5.0),
                phase: rng.gen_range(0.0..std::f64::consts::TAU),
                group: (i % 3) as u8,
                trail: vec![(x, y); 4],
            });
        }
        let mut stars = Vec::with_capacity(55);
        for _ in 0..55 {
            stars.push(Star {
                x: rng.gen_range(2.0..98.0),
                y: rng.gen_range(34.0..95.0),
                phase: rng.gen_range(0.0..std::f64::consts::TAU),
            });
        }
        Self {
            flies,
            stars,
            time: 0.0,
        }
    }

    pub fn on_click(&mut self, x: f64, y: f64) {
        let mut rng = rand::thread_rng();
        for f in &mut self.flies {
            let dx = f.x - x;
            let dy = f.y - y;
            let d = (dx * dx + dy * dy).sqrt().max(1.0);
            if d < 40.0 {
                let kick = (40.0 - d) * 1.25;
                f.vx += (dx / d) * kick + rng.gen_range(-5.0..5.0);
                f.vy += (dy / d) * kick + rng.gen_range(-5.0..5.0);
            }
        }
    }

    pub fn update(&mut self, dt: f64, audio: f32, mouse: Option<(f64, f64)>) {
        self.time += dt;
        let energy = 1.0 + audio as f64 * 1.6;

        for (idx, f) in self.flies.iter_mut().enumerate() {
            let wander_x = (self.time * 0.9 + f.phase).cos() * 5.0 * dt;
            let wander_y = (self.time * 1.2 + idx as f64).sin() * 4.0 * dt;
            f.vx += wander_x;
            f.vy += wander_y;

            if let Some((mx, my)) = mouse {
                let dx = mx - f.x;
                let dy = my - f.y;
                let d = (dx * dx + dy * dy).sqrt();
                if d > 3.0 && d < 50.0 {
                    f.vx += (dx / d) * 20.0 * dt;
                    f.vy += (dy / d) * 20.0 * dt;
                }
            }

            f.vx *= (1.0 - 1.1 * dt).clamp(0.5, 1.0);
            f.vy *= (1.0 - 1.1 * dt).clamp(0.5, 1.0);

            f.trail.remove(0);
            f.trail.push((f.x, f.y));

            f.x += f.vx * dt * energy;
            f.y += f.vy * dt * energy;

            if f.x < 2.0 {
                f.x = 2.0;
                f.vx = f.vx.abs();
            } else if f.x > 98.0 {
                f.x = 98.0;
                f.vx = -f.vx.abs();
            }
            if f.y < 6.0 {
                f.y = 6.0;
                f.vy = f.vy.abs();
            } else if f.y > 95.0 {
                f.y = 95.0;
                f.vy = -f.vy.abs();
            }
        }
    }

    pub fn draw_on(&self, ctx: &mut Context<'_>, pal: &Palette, audio: f32) {
                // Distant soft rolling hills
                let mut hill_back = Vec::with_capacity(200);
                let mut hill_front = Vec::with_capacity(200);
                for s in 0..200 {
                    let x = s as f64 * 0.5;
                    let yb = 17.0 + (x * 0.075).sin() * 5.0 + (x * 0.03).cos() * 3.0;
                    let yf = 10.0 + (x * 0.11 + 1.4).sin() * 3.8;
                    hill_back.push((x, yb));
                    hill_front.push((x, yf));
                }
                ctx.draw(&Points {
                    coords: &hill_back,
                    color: pal.bg_elevated.to_color(),
                });
                ctx.draw(&Points {
                    coords: &hill_front,
                    color: pal.fg_muted1.to_color(),
                });

                // Crescent moon in upper right
                let mut moon = Vec::new();
                let (mcx, mcy, mr) = (83.0f64, 79.0f64, 6.0f64);
                for iy in -12..=12 {
                    for ix in -12..=12 {
                        let px = mcx + ix as f64 * 0.5;
                        let py = mcy + iy as f64 * 0.5;
                        let d_outer = ((px - mcx).powi(2) + (py - mcy).powi(2)).sqrt();
                        let d_cut = ((px - (mcx + 2.4)).powi(2) + (py - (mcy + 1.3)).powi(2)).sqrt();
                        if d_outer <= mr && d_cut >= mr * 0.86 {
                            moon.push((px, py));
                        }
                    }
                }
                ctx.draw(&Points {
                    coords: &moon,
                    color: pal.accent2.to_color(),
                });

                // Twinkling stars
                let star_pts: Vec<(f64, f64)> = self
                    .stars
                    .iter()
                    .filter(|s| (self.time * 1.8 + s.phase).sin() > -0.35)
                    .map(|s| (s.x, s.y))
                    .collect();
                ctx.draw(&Points {
                    coords: &star_pts,
                    color: pal.fg_muted2.to_color(),
                });

                let mut trails = Vec::new();
                let mut g0 = Vec::new();
                let mut g1 = Vec::new();
                let mut g2 = Vec::new();

                for f in &self.flies {
                    trails.extend_from_slice(&f.trail);
                    let pulse = (self.time * 2.8 + f.phase).sin() + audio as f64 * 0.6;
                    if pulse < -0.65 {
                        continue;
                    }
                    let dst = match f.group {
                        0 => &mut g0,
                        1 => &mut g1,
                        _ => &mut g2,
                    };
                    dst.push((f.x, f.y));
                    if pulse > 0.15 {
                        dst.push((f.x + 0.45, f.y));
                        dst.push((f.x - 0.45, f.y));
                        dst.push((f.x, f.y + 0.5));
                    }
                }

                ctx.draw(&Points {
                    coords: &trails,
                    color: pal.bg_elevated.to_color(),
                });
                ctx.draw(&Points {
                    coords: &g0,
                    color: pal.accent1.to_color(),
                });
                ctx.draw(&Points {
                    coords: &g1,
                    color: pal.accent2.to_color(),
                });
                ctx.draw(&Points {
                    coords: &g2,
                    color: pal.accent3.to_color(),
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
