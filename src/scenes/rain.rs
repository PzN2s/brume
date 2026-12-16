use crate::theme::Palette;
use rand::Rng;
use ratatui::layout::Rect;
use ratatui::symbols::Marker;
use ratatui::widgets::canvas::{Context, Canvas, Line as CanvasLine, Points};
use ratatui::Frame;

struct Drop {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    layer: u8,
}

struct Splash {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
}

pub struct RainScene {
    drops: Vec<Drop>,
    splashes: Vec<Splash>,
    mouse: Option<(f64, f64)>,
    time: f64,
}

impl RainScene {
    pub fn new() -> Self {
        let mut rng = rand::thread_rng();
        let mut drops = Vec::with_capacity(95);
        for i in 0..95 {
            let layer = (i % 3) as u8;
            let speed = match layer {
                0 => 28.0 + rng.gen_range(0.0..10.0),
                1 => 46.0 + rng.gen_range(0.0..12.0),
                _ => 66.0 + rng.gen_range(0.0..16.0),
            };
            drops.push(Drop {
                x: rng.gen_range(0.0..100.0),
                y: rng.gen_range(0.0..100.0),
                vx: -8.0 - layer as f64 * 2.5,
                vy: -speed,
                layer,
            });
        }
        Self {
            drops,
            splashes: Vec::new(),
            mouse: None,
            time: 0.0,
        }
    }

    pub fn on_click(&mut self, x: f64, y: f64) {
        let mut rng = rand::thread_rng();
        for _ in 0..16 {
            let ang = rng.gen_range(0.0..std::f64::consts::TAU);
            let spd = rng.gen_range(8.0..26.0);
            self.splashes.push(Splash {
                x,
                y,
                vx: ang.cos() * spd,
                vy: ang.sin() * spd + 8.0,
                life: 1.0,
            });
        }
    }

    pub fn update(&mut self, dt: f64, audio: f32, mouse: Option<(f64, f64)>, clock_box: bool) {
        self.time += dt;
        self.mouse = mouse;
        let mut rng = rand::thread_rng();
        let boost = 1.0 + audio as f64 * 0.5;

        for d in &mut self.drops {
            d.x += d.vx * dt * boost;
            d.y += d.vy * dt * boost;

            if let Some((mx, my)) = mouse {
                let dx = d.x - mx;
                let dy = d.y - my;
                let dist2 = dx * dx + dy * dy;
                if dist2 < 90.0 && dist2 > 0.05 {
                    let dist = dist2.sqrt();
                    let push = (9.5 - dist) * 14.0 * dt;
                    d.x += (dx / dist) * push;
                    d.y += (dy / dist) * push * 0.4;
                }
            }

            // Rain splashes off the top edge of the center clock!
            if clock_box && (28.0..=72.0).contains(&d.x) && (56.5..=60.0).contains(&d.y) {
                if self.splashes.len() < 120 {
                    for dir in [-1.0f64, 1.0] {
                        self.splashes.push(Splash {
                            x: d.x,
                            y: 59.5,
                            vx: dir * rng.gen_range(3.0..9.0),
                            vy: rng.gen_range(5.0..12.0),
                            life: 0.55,
                        });
                    }
                }
                d.x = rng.gen_range(0.0..115.0);
                d.y = 100.0 + rng.gen_range(0.0..15.0);
            } else if d.y <= 3.0 {
                if self.splashes.len() < 120 && d.layer >= 1 {
                    for dir in [-1.0f64, 1.0] {
                        self.splashes.push(Splash {
                            x: d.x,
                            y: 3.2,
                            vx: dir * rng.gen_range(4.0..12.0),
                            vy: rng.gen_range(7.0..15.0),
                            life: 0.7,
                        });
                    }
                }
                d.x = rng.gen_range(0.0..115.0);
                d.y = 100.0 + rng.gen_range(0.0..15.0);
            }
            if d.x < -5.0 {
                d.x += 108.0;
            }
        }

        for s in &mut self.splashes {
            s.x += s.vx * dt;
            s.y += s.vy * dt;
            s.vy -= 34.0 * dt;
            s.life -= dt * 1.6;
        }
        self.splashes.retain(|s| s.life > 0.0 && s.y > 0.5);
    }

    pub fn draw_on(&self, ctx: &mut Context<'_>, pal: &Palette) {
                ctx.draw(&CanvasLine {
                    x1: 0.0,
                    y1: 3.0,
                    x2: 100.0,
                    y2: 3.0,
                    color: pal.bg_elevated.to_color(),
                });

                for d in &self.drops {
                    let (len, col) = match d.layer {
                        0 => (2.0, pal.fg_muted1.to_color()),
                        1 => (3.2, pal.accent2.to_color()),
                        _ => (4.4, pal.accent1.to_color()),
                    };
                    ctx.draw(&CanvasLine {
                        x1: d.x,
                        y1: d.y,
                        x2: d.x - d.vx * 0.03 * len,
                        y2: d.y + len,
                        color: col,
                    });
                }

                let sp_pts: Vec<(f64, f64)> = self.splashes.iter().map(|s| (s.x, s.y)).collect();
                ctx.draw(&Points {
                    coords: &sp_pts,
                    color: pal.accent3.to_color(),
                });

                if let Some((mx, my)) = self.mouse {
                    let mut halo = Vec::with_capacity(18);
                    for i in 0..18 {
                        let a = (i as f64 / 18.0) * std::f64::consts::TAU;
                        halo.push((mx + a.cos() * 7.5, my + a.sin() * 7.5));
                    }
                    ctx.draw(&Points {
                        coords: &halo,
                        color: pal.accent2.to_color(),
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
