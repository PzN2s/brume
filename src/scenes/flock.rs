use crate::theme::Palette;
use rand::Rng;
use ratatui::layout::Rect;
use ratatui::symbols::Marker;
use ratatui::widgets::canvas::{Canvas, Context, Line as CanvasLine, Points};
use ratatui::Frame;

struct Boid {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    group: u8,
}

pub struct FlockScene {
    boids: Vec<Boid>,
    scare: Option<(f64, f64, f64)>,
    time: f64,
}

impl FlockScene {
    pub fn new() -> Self {
        let mut rng = rand::thread_rng();
        let mut boids = Vec::with_capacity(72);
        for i in 0..72 {
            let ang = rng.gen_range(0.0..std::f64::consts::TAU);
            let spd = rng.gen_range(14.0..24.0);
            boids.push(Boid {
                x: rng.gen_range(10.0..90.0),
                y: rng.gen_range(12.0..88.0),
                vx: ang.cos() * spd,
                vy: ang.sin() * spd,
                group: (i % 3) as u8,
            });
        }
        Self {
            boids,
            scare: None,
            time: 0.0,
        }
    }

    pub fn on_click(&mut self, x: f64, y: f64) {
        self.scare = Some((x, y, 0.75));
        for b in &mut self.boids {
            let dx = b.x - x;
            let dy = b.y - y;
            let d = (dx * dx + dy * dy).sqrt().max(1.0);
            if d < 36.0 {
                let push = (36.0 - d) * 1.6;
                b.vx += (dx / d) * push;
                b.vy += (dy / d) * push;
            }
        }
    }

    pub fn update(&mut self, dt: f64, audio: f32, mouse: Option<(f64, f64)>, clock_box: bool) {
        self.time += dt;
        let mut clear_scare = false;
        if let Some((_, _, ref mut t)) = self.scare {
            *t -= dt;
            if *t <= 0.0 {
                clear_scare = true;
            }
        }
        if clear_scare {
            self.scare = None;
        }

        let n = self.boids.len();
        let mut forces = vec![(0.0f64, 0.0f64); n];

        for i in 0..n {
            let mut sep_x = 0.0;
            let mut sep_y = 0.0;
            let mut ali_x = 0.0;
            let mut ali_y = 0.0;
            let mut coh_x = 0.0;
            let mut coh_y = 0.0;
            let mut count = 0.0;

            let bi = &self.boids[i];
            for (j, bj) in self.boids.iter().enumerate() {
                if i == j {
                    continue;
                }
                let dx = bj.x - bi.x;
                let dy = bj.y - bi.y;
                let d2 = dx * dx + dy * dy;
                if d2 < 14.0 * 14.0 {
                    let d = d2.sqrt().max(0.2);
                    if d < 4.8 {
                        sep_x -= (dx / d) * (4.8 - d) * 6.0;
                        sep_y -= (dy / d) * (4.8 - d) * 6.0;
                    }
                    ali_x += bj.vx;
                    ali_y += bj.vy;
                    coh_x += bj.x;
                    coh_y += bj.y;
                    count += 1.0;
                }
            }

            let mut fx = sep_x;
            let mut fy = sep_y;
            if count > 0.0 {
                fx += (ali_x / count - bi.vx) * 1.3;
                fy += (ali_y / count - bi.vy) * 1.3;
                fx += (coh_x / count - bi.x) * 0.9;
                fy += (coh_y / count - bi.y) * 0.9;
            }

            if bi.x < 8.0 { fx += (8.0 - bi.x) * 8.0; }
            if bi.x > 92.0 { fx -= (bi.x - 92.0) * 8.0; }
            if bi.y < 10.0 { fy += (10.0 - bi.y) * 8.0; }
            if bi.y > 90.0 { fy -= (bi.y - 90.0) * 8.0; }

            if clock_box && (26.0..=74.0).contains(&bi.x) && (39.0..=61.0).contains(&bi.y) {
                let dx = bi.x - 50.0;
                let dy = bi.y - 50.0;
                let d = (dx * dx + dy * dy).sqrt().max(1.0);
                fx += (dx / d) * 85.0;
                fy += (dy / d) * 85.0;
            }

            if let Some((mx, my)) = mouse {
                let dx = mx - bi.x;
                let dy = my - bi.y;
                let d = (dx * dx + dy * dy).sqrt();
                if d > 4.0 && d < 42.0 {
                    fx += (dx / d) * 26.0;
                    fy += (dy / d) * 26.0;
                }
            }

            forces[i] = (fx, fy);
        }

        let max_spd = 26.0 + audio as f64 * 12.0;
        let min_spd = 11.0;
        for (i, b) in self.boids.iter_mut().enumerate() {
            b.vx += forces[i].0 * dt;
            b.vy += forces[i].1 * dt;
            let spd = (b.vx * b.vx + b.vy * b.vy).sqrt().max(0.01);
            let clamped = spd.clamp(min_spd, max_spd);
            b.vx = (b.vx / spd) * clamped;
            b.vy = (b.vy / spd) * clamped;

            b.x = (b.x + b.vx * dt).clamp(1.0, 99.0);
            b.y = (b.y + b.vy * dt).clamp(2.0, 98.0);
        }
    }

    pub fn draw_on(&self, ctx: &mut Context<'_>, pal: &Palette) {
        let mut heads0 = Vec::new();
        let mut heads1 = Vec::new();
        let mut heads2 = Vec::new();

        for b in &self.boids {
            let spd = (b.vx * b.vx + b.vy * b.vy).sqrt().max(0.1);
            let tx = (b.x - (b.vx / spd) * 1.9).clamp(0.5, 99.5);
            let ty = (b.y - (b.vy / spd) * 1.9).clamp(1.0, 99.0);
            let col = match b.group {
                0 => {
                    heads0.push((b.x, b.y));
                    pal.accent1.to_color()
                }
                1 => {
                    heads1.push((b.x, b.y));
                    pal.accent2.to_color()
                }
                _ => {
                    heads2.push((b.x, b.y));
                    pal.accent3.to_color()
                }
            };
            ctx.draw(&CanvasLine {
                x1: tx,
                y1: ty,
                x2: b.x,
                y2: b.y,
                color: col,
            });
        }

        ctx.draw(&Points { coords: &heads0, color: pal.fg_main.to_color() });
        ctx.draw(&Points { coords: &heads1, color: pal.accent2.to_color() });
        ctx.draw(&Points { coords: &heads2, color: pal.accent3.to_color() });

        if let Some((sx, sy, rem)) = self.scare {
            let rad = (0.75 - rem) * 32.0;
            let mut ring = Vec::with_capacity(24);
            for k in 0..24 {
                let a = (k as f64 / 24.0) * std::f64::consts::TAU;
                let px = sx + a.cos() * rad;
                let py = sy + a.sin() * rad;
                if (1.0..=99.0).contains(&px) && (1.0..=99.0).contains(&py) {
                    ring.push((px, py));
                }
            }
            ctx.draw(&Points { coords: &ring, color: pal.accent3.to_color() });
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
