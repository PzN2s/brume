use crate::integrations::audio::AudioSnapshot;
use crate::theme::Palette;
use rand::Rng;
use ratatui::layout::Rect;
use ratatui::symbols::Marker;
use ratatui::widgets::canvas::{Context, Canvas, Line as CanvasLine, Points};
use ratatui::Frame;

struct Jelly {
    x: f64,
    y: f64,
    ang: f64,
    speed: f64,
    phase: f64,
    size: f64,
    group: u8,
}

struct Bubble {
    x: f64,
    y: f64,
    vy: f64,
    phase: f64,
    life: f64,
}

struct Plankton {
    x: f64,
    y: f64,
    phase: f64,
}

pub struct JellyScene {
    jellies: Vec<Jelly>,
    bubbles: Vec<Bubble>,
    plankton: Vec<Plankton>,
    time: f64,
}

impl JellyScene {
    pub fn new() -> Self {
        let mut rng = rand::thread_rng();
        let mut jellies = Vec::with_capacity(4);
        for i in 0..4 {
            jellies.push(Jelly {
                x: 20.0 + i as f64 * 20.0,
                y: rng.gen_range(25.0..75.0),
                ang: rng.gen_range(0.0..std::f64::consts::TAU),
                speed: 7.0 + rng.gen_range(0.0..3.0),
                phase: rng.gen_range(0.0..std::f64::consts::TAU),
                size: 4.5 + (i % 2) as f64 * 1.4,
                group: (i % 3) as u8,
            });
        }
        let mut plankton = Vec::with_capacity(48);
        for _ in 0..48 {
            plankton.push(Plankton {
                x: rng.gen_range(2.0..98.0),
                y: rng.gen_range(4.0..96.0),
                phase: rng.gen_range(0.0..std::f64::consts::TAU),
            });
        }
        Self {
            jellies,
            bubbles: Vec::new(),
            plankton,
            time: 0.0,
        }
    }

    pub fn on_click(&mut self, x: f64, y: f64) {
        let mut rng = rand::thread_rng();
        for _ in 0..12 {
            self.bubbles.push(Bubble {
                x: x + rng.gen_range(-4.0..4.0),
                y: y + rng.gen_range(-2.0..3.0),
                vy: rng.gen_range(8.0..18.0),
                phase: rng.gen_range(0.0..std::f64::consts::TAU),
                life: 4.0,
            });
        }
        for j in &mut self.jellies {
            let dx = j.x - x;
            let dy = j.y - y;
            if dx * dx + dy * dy < 35.0 * 35.0 {
                j.ang = dy.atan2(dx);
                j.speed = 22.0;
            }
        }
    }

    pub fn update(&mut self, dt: f64, audio: &AudioSnapshot, mouse: Option<(f64, f64)>) {
        self.time += dt;
        let bass_kick = (audio.bass as f64) * 10.0;
        let mut rng = rand::thread_rng();

        for (idx, j) in self.jellies.iter_mut().enumerate() {
            j.phase += dt * (2.6 + audio.bass as f64 * 2.5);
            let pulse = (j.phase.sin() * 0.5 + 0.5).powf(1.8);
            let target_spd = 4.5 + pulse * 9.5 + bass_kick;
            j.speed = j.speed * (1.0 - 2.5 * dt) + target_spd * (2.5 * dt);

            if let Some((mx, my)) = mouse {
                let dx = mx - j.x;
                let dy = my - j.y;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist > 6.0 && dist < 58.0 {
                    let desired = dy.atan2(dx);
                    let mut diff = desired - j.ang;
                    while diff > std::f64::consts::PI {
                        diff -= std::f64::consts::TAU;
                    }
                    while diff < -std::f64::consts::PI {
                        diff += std::f64::consts::TAU;
                    }
                    j.ang += diff * 1.8 * dt;
                }
            } else {
                j.ang += (self.time * 0.7 + idx as f64 * 2.1).sin() * 0.7 * dt;
            }

            j.x += j.ang.cos() * j.speed * dt;
            j.y += j.ang.sin() * j.speed * dt;

            if j.x < 10.0 {
                j.x = 10.0;
                j.ang = j.ang.sin().atan2(j.ang.cos().abs());
            } else if j.x > 90.0 {
                j.x = 90.0;
                j.ang = j.ang.sin().atan2(-j.ang.cos().abs());
            }
            if j.y < 14.0 {
                j.y = 14.0;
                j.ang = j.ang.sin().abs().atan2(j.ang.cos());
            } else if j.y > 88.0 {
                j.y = 88.0;
                j.ang = (-j.ang.sin().abs()).atan2(j.ang.cos());
            }

            if rng.gen_bool(0.03) && self.bubbles.len() < 40 {
                self.bubbles.push(Bubble {
                    x: j.x,
                    y: j.y,
                    vy: rng.gen_range(6.0..12.0),
                    phase: rng.gen_range(0.0..std::f64::consts::TAU),
                    life: 3.5,
                });
            }
        }

        for b in &mut self.bubbles {
            b.x += (self.time * 3.0 + b.phase).sin() * 2.5 * dt;
            b.y += b.vy * dt;
            b.life -= dt;
        }
        self.bubbles.retain(|b| b.life > 0.0 && b.y < 98.0);
    }

    pub fn draw_on(&self, ctx: &mut Context<'_>, pal: &Palette, audio: &AudioSnapshot) {
                // Drifting bioluminescent plankton
                let p_pts: Vec<(f64, f64)> = self
                    .plankton
                    .iter()
                    .map(|p| {
                        let px = (p.x + (self.time * 0.4 + p.phase).sin() * 1.5).clamp(1.0, 99.0);
                        let py = (p.y + (self.time * 0.3 + p.phase).cos() * 1.2).clamp(2.0, 98.0);
                        (px, py)
                    })
                    .collect();
                ctx.draw(&Points {
                    coords: &p_pts,
                    color: pal.fg_muted1.to_color(),
                });

                // Rising bubbles
                let b_pts: Vec<(f64, f64)> = self.bubbles.iter().map(|b| (b.x, b.y)).collect();
                ctx.draw(&Points {
                    coords: &b_pts,
                    color: pal.accent2.to_color(),
                });

                // Jellyfish bells + flowing tentacles
                for j in &self.jellies {
                    let col = match j.group {
                        0 => pal.accent1.to_color(),
                        1 => pal.accent2.to_color(),
                        _ => pal.accent3.to_color(),
                    };
                    let pulse = (j.phase.sin() * 0.5 + 0.5) + audio.bass as f64 * 0.35;
                    let r = j.size * (0.85 + pulse * 0.25);
                    let perp = j.ang + std::f64::consts::FRAC_PI_2;

                    // Bell dome arc
                    let mut bell = Vec::with_capacity(22);
                    for s in 0..=18 {
                        let theta = (s as f64 / 18.0) * std::f64::consts::PI - std::f64::consts::FRAC_PI_2;
                        let a = j.ang + theta;
                        let bx = j.x + a.cos() * r;
                        let by = j.y + a.sin() * r;
                        if (1.0..=99.0).contains(&bx) && (1.0..=99.0).contains(&by) {
                            bell.push((bx, by));
                        }
                    }
                    ctx.draw(&Points { coords: &bell, color: col });

                    // Bell rim line
                    let lx1 = (j.x + perp.cos() * r * 0.88).clamp(1.0, 99.0);
                    let ly1 = (j.y + perp.sin() * r * 0.88).clamp(1.0, 99.0);
                    let lx2 = (j.x - perp.cos() * r * 0.88).clamp(1.0, 99.0);
                    let ly2 = (j.y - perp.sin() * r * 0.88).clamp(1.0, 99.0);
                    ctx.draw(&CanvasLine { x1: lx1, y1: ly1, x2: lx2, y2: ly2, color: col });

                    // 5 waving tentacles trailing behind the bell
                    for t_idx in 0..5 {
                        let off = (t_idx as f64 - 2.0) * (r * 0.38);
                        let mut tx_prev = j.x + perp.cos() * off;
                        let mut ty_prev = j.y + perp.sin() * off;
                        let mut t_pts = Vec::with_capacity(9);
                        for seg in 1..=9 {
                            let back = seg as f64 * (r * 0.42);
                            let wave = (j.phase - seg as f64 * 0.65 + t_idx as f64).sin() * (0.9 + seg as f64 * 0.25);
                            let nx = (j.x - j.ang.cos() * back + perp.cos() * (off + wave)).clamp(1.0, 99.0);
                            let ny = (j.y - j.ang.sin() * back + perp.sin() * (off + wave)).clamp(1.0, 99.0);
                            if seg <= 4 {
                                ctx.draw(&CanvasLine {
                                    x1: tx_prev.clamp(1.0, 99.0),
                                    y1: ty_prev.clamp(1.0, 99.0),
                                    x2: nx,
                                    y2: ny,
                                    color: pal.fg_muted2.to_color(),
                                });
                            } else {
                                t_pts.push((nx, ny));
                            }
                            tx_prev = nx;
                            ty_prev = ny;
                        }
                        ctx.draw(&Points { coords: &t_pts, color: col });
                    }
                }

    }

    pub fn render(&self, frame: &mut Frame, area: Rect, pal: &Palette, audio: &AudioSnapshot, clock: Option<&str>) {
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
