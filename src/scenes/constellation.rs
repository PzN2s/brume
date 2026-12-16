use crate::theme::Palette;
use rand::Rng;
use ratatui::layout::Rect;
use ratatui::symbols::Marker;
use ratatui::widgets::canvas::{Context, Canvas, Line as CanvasLine, Points};
use ratatui::Frame;

struct Node {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    group: u8,
}

struct BgStar {
    x: f64,
    y: f64,
    phase: f64,
}

struct Ripple {
    x: f64,
    y: f64,
    age: f64,
}

pub struct ConstellationScene {
    nodes: Vec<Node>,
    bg_stars: Vec<BgStar>,
    ripples: Vec<Ripple>,
    mouse: Option<(f64, f64)>,
    time: f64,
}

impl ConstellationScene {
    pub fn new() -> Self {
        let mut rng = rand::thread_rng();
        let mut nodes = Vec::with_capacity(38);
        for i in 0..38 {
            nodes.push(Node {
                x: rng.gen_range(6.0..94.0),
                y: rng.gen_range(8.0..92.0),
                vx: rng.gen_range(-4.5..4.5),
                vy: rng.gen_range(-3.5..3.5),
                group: (i % 3) as u8,
            });
        }
        let mut bg_stars = Vec::with_capacity(45);
        for _ in 0..45 {
            bg_stars.push(BgStar {
                x: rng.gen_range(2.0..98.0),
                y: rng.gen_range(5.0..95.0),
                phase: rng.gen_range(0.0..std::f64::consts::TAU),
            });
        }
        Self {
            nodes,
            bg_stars,
            ripples: Vec::new(),
            mouse: None,
            time: 0.0,
        }
    }

    pub fn on_click(&mut self, x: f64, y: f64) {
        self.ripples.push(Ripple { x, y, age: 0.0 });
        for n in &mut self.nodes {
            let dx = n.x - x;
            let dy = n.y - y;
            let d = (dx * dx + dy * dy).sqrt().max(1.0);
            if d < 32.0 {
                let push = (32.0 - d) * 0.9;
                n.vx += (dx / d) * push;
                n.vy += (dy / d) * push;
            }
        }
    }

    pub fn update(&mut self, dt: f64, audio: f32, mouse: Option<(f64, f64)>) {
        self.time += dt;
        self.mouse = mouse;
        let speed_mul = 1.0 + (audio as f64) * 1.8;

        for n in &mut self.nodes {
            if let Some((mx, my)) = mouse {
                let dx = mx - n.x;
                let dy = my - n.y;
                let d = (dx * dx + dy * dy).sqrt();
                if d > 6.0 && d < 36.0 {
                    n.vx += (dx / d) * 10.0 * dt;
                    n.vy += (dy / d) * 10.0 * dt;
                }
            }

            // Clamp velocity gently so constellation stays graceful
            let spd = (n.vx * n.vx + n.vy * n.vy).sqrt();
            if spd > 12.0 {
                n.vx = (n.vx / spd) * 12.0;
                n.vy = (n.vy / spd) * 12.0;
            } else if spd < 1.8 {
                n.vx *= 1.04;
                n.vy *= 1.04;
            }

            n.x += n.vx * dt * speed_mul;
            n.y += n.vy * dt * speed_mul;

            if n.x < 3.0 {
                n.x = 3.0;
                n.vx = n.vx.abs();
            } else if n.x > 97.0 {
                n.x = 97.0;
                n.vx = -n.vx.abs();
            }
            if n.y < 5.0 {
                n.y = 5.0;
                n.vy = n.vy.abs();
            } else if n.y > 95.0 {
                n.y = 95.0;
                n.vy = -n.vy.abs();
            }
        }

        for r in &mut self.ripples {
            r.age += dt;
        }
        self.ripples.retain(|r| r.age < 1.3);
    }

    pub fn draw_on(&self, ctx: &mut Context<'_>, pal: &Palette, audio: f32) {
        let link_range = 19.5 + (audio as f64) * 6.0;
                // Distant stars
                let bg_pts: Vec<(f64, f64)> = self
                    .bg_stars
                    .iter()
                    .filter(|s| (self.time * 1.6 + s.phase).sin() > -0.3)
                    .map(|s| (s.x, s.y))
                    .collect();
                ctx.draw(&Points {
                    coords: &bg_pts,
                    color: pal.fg_muted1.to_color(),
                });

                // Node-to-node links
                for i in 0..self.nodes.len() {
                    let a = &self.nodes[i];
                    for b in &self.nodes[(i + 1)..] {
                        let dx = a.x - b.x;
                        let dy = a.y - b.y;
                        let d2 = dx * dx + dy * dy;
                        if d2 < link_range * link_range {
                            let d = d2.sqrt();
                            let col = if d < 10.5 {
                                pal.accent1.to_color()
                            } else if d < 15.0 {
                                pal.accent2.to_color()
                            } else {
                                pal.bg_elevated.to_color()
                            };
                            ctx.draw(&CanvasLine {
                                x1: a.x,
                                y1: a.y,
                                x2: b.x,
                                y2: b.y,
                                color: col,
                            });
                        }
                    }
                }

                // Mouse constellation web
                if let Some((mx, my)) = self.mouse {
                    for n in &self.nodes {
                        let dx = n.x - mx;
                        let dy = n.y - my;
                        if dx * dx + dy * dy < 24.0 * 24.0 {
                            ctx.draw(&CanvasLine {
                                x1: mx,
                                y1: my,
                                x2: n.x,
                                y2: n.y,
                                color: pal.accent3.to_color(),
                            });
                        }
                    }
                }

                // Ripples on click
                let mut r_pts = Vec::new();
                for r in &self.ripples {
                    let rad = r.age * 24.0;
                    for k in 0..24 {
                        let ang = (k as f64 / 24.0) * std::f64::consts::TAU;
                        let px = r.x + ang.cos() * rad;
                        let py = r.y + ang.sin() * rad;
                        if (1.0..=99.0).contains(&px) && (1.0..=99.0).contains(&py) {
                            r_pts.push((px, py));
                        }
                    }
                }
                ctx.draw(&Points {
                    coords: &r_pts,
                    color: pal.accent1.to_color(),
                });

                // Glowing constellation nodes
                let mut g0 = Vec::new();
                let mut g1 = Vec::new();
                let mut g2 = Vec::new();
                for n in &self.nodes {
                    let dst = match n.group {
                        0 => &mut g0,
                        1 => &mut g1,
                        _ => &mut g2,
                    };
                    dst.push((n.x, n.y));
                    dst.push((n.x + 0.4, n.y));
                    dst.push((n.x, n.y + 0.45));
                }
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
