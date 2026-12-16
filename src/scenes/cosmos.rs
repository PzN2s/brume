use crate::integrations::audio::AudioSnapshot;
use crate::theme::Palette;
use rand::Rng;
use ratatui::widgets::canvas::{Context, Line as CanvasLine, Points};
use std::collections::VecDeque;

struct Body {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    group: u8,
    trail: VecDeque<(f64, f64)>,
}

struct Flare {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
}

pub struct CosmosScene {
    bodies: Vec<Body>,
    flares: Vec<Flare>,
    drag_start: Option<(f64, f64)>,
    drag_cur: Option<(f64, f64)>,
    time: f64,
}

impl CosmosScene {
    pub fn new() -> Self {
        let mut s = Self {
            bodies: Vec::with_capacity(24),
            flares: Vec::new(),
            drag_start: None,
            drag_cur: None,
            time: 0.0,
        };
        s.reseed();
        s
    }

    pub fn reseed(&mut self) {
        self.bodies.clear();
        let mut rng = rand::thread_rng();
        for i in 0..7 {
            let r = 13.0 + i as f64 * 4.6;
            let a = rng.gen_range(0.0..std::f64::consts::TAU);
            let spd = (3800.0f64 / r).sqrt();
            let px = 50.0 + a.cos() * r;
            let py = 50.0 + a.sin() * r;
            self.bodies.push(Body {
                x: px, y: py,
                vx: -a.sin() * spd, vy: a.cos() * spd,
                group: (i % 3) as u8,
                trail: VecDeque::from(vec![(px, py)]),
            });
        }
    }

    pub fn start_drag(&mut self, x: f64, y: f64) {
        self.drag_start = Some((x, y));
        self.drag_cur = Some((x, y));
    }

    pub fn update_drag(&mut self, x: f64, y: f64) {
        if self.drag_start.is_some() { self.drag_cur = Some((x, y)); }
    }

    pub fn release_drag(&mut self, x: f64, y: f64) {
        let Some((sx, sy)) = self.drag_start.take() else { return; };
        self.drag_cur = None;
        let dx = x - sx;
        let dy = y - sy;
        let (vx, vy) = if (dx * dx + dy * dy).sqrt() > 2.2 {
            (dx * 2.4, dy * 2.4)
        } else {
            let rx = sx - 50.0;
            let ry = sy - 50.0;
            let r = (rx * rx + ry * ry).sqrt().max(6.0);
            let spd = (3800.0 / r).sqrt();
            (-ry / r * spd, rx / r * spd)
        };
        if self.bodies.len() >= 24 { self.bodies.remove(0); }
        let grp = (self.bodies.len() % 3) as u8;
        self.bodies.push(Body { x: sx, y: sy, vx, vy, group: grp, trail: VecDeque::from(vec![(sx, sy)]) });
    }

    pub fn update(&mut self, dt: f64, audio: &AudioSnapshot) {
        self.time += dt;
        let gm = 3800.0 + (audio.bass as f64) * 1400.0;
        let mut rng = rand::thread_rng();
        let sub = (dt / 2.0).clamp(0.002, 0.02);

        for _ in 0..2 {
            let mut swallowed = Vec::new();
            for (idx, b) in self.bodies.iter_mut().enumerate() {
                let dx = 50.0 - b.x;
                let dy = 50.0 - b.y;
                let r2 = dx * dx + dy * dy + 6.0;
                let r = r2.sqrt();
                let acc = gm / r2;
                b.vx += (dx / r) * acc * sub;
                b.vy += (dy / r) * acc * sub;
                b.x += b.vx * sub;
                b.y += b.vy * sub;
                if r < 4.5 { swallowed.push(idx); }
            }
            for idx in swallowed.into_iter().rev() {
                let b = self.bodies.remove(idx);
                for _ in 0..14 {
                    let a = rng.gen_range(0.0..std::f64::consts::TAU);
                    let sp = rng.gen_range(10.0..28.0);
                    self.flares.push(Flare { x: b.x, y: b.y, vx: a.cos() * sp, vy: a.sin() * sp, life: 1.0 });
                }
            }
        }

        for b in &mut self.bodies {
            if b.trail.len() >= 28 { b.trail.pop_front(); }
            b.trail.push_back((b.x, b.y));
        }
        self.bodies.retain(|b| (-40.0..=140.0).contains(&b.x) && (-40.0..=140.0).contains(&b.y));

        for f in &mut self.flares { f.x += f.vx * dt; f.y += f.vy * dt; f.life -= dt * 1.4; }
        self.flares.retain(|f| f.life > 0.0);
    }

    pub fn draw_on(&self, ctx: &mut Context<'_>, pal: &Palette, audio: &AudioSnapshot) {
        let disk_r = 5.4 + (audio.bass as f64) * 2.2;
        let mut disk = Vec::with_capacity(48);
        for k in 0..48 {
            let a = (k as f64 / 48.0) * std::f64::consts::TAU + self.time * 1.8;
            let rad = disk_r + (k % 3) as f64 * 0.9;
            disk.push((50.0 + a.cos() * rad, 50.0 + a.sin() * (rad * 0.65)));
        }
        ctx.draw(&Points { coords: &disk, color: pal.accent3.to_color() });

        let mut t0 = Vec::new();
        let mut t1 = Vec::new();
        let mut t2 = Vec::new();
        let mut heads = Vec::new();
        for b in &self.bodies {
            let dst = match b.group { 0 => &mut t0, 1 => &mut t1, _ => &mut t2 };
            for &(tx, ty) in &b.trail {
                if (0.5..=99.5).contains(&tx) && (1.0..=99.0).contains(&ty) { dst.push((tx, ty)); }
            }
            if (0.5..=99.5).contains(&b.x) && (1.0..=99.0).contains(&b.y) { heads.push((b.x, b.y)); }
        }
        ctx.draw(&Points { coords: &t0, color: pal.accent1.to_color() });
        ctx.draw(&Points { coords: &t1, color: pal.accent2.to_color() });
        ctx.draw(&Points { coords: &t2, color: pal.accent3.to_color() });
        ctx.draw(&Points { coords: &heads, color: pal.fg_main.to_color() });

        let fpts: Vec<(f64, f64)> = self.flares.iter().map(|f| (f.x, f.y)).collect();
        ctx.draw(&Points { coords: &fpts, color: pal.fg_main.to_color() });

        if let (Some((sx, sy)), Some((cx, cy))) = (self.drag_start, self.drag_cur) {
            ctx.draw(&CanvasLine { x1: sx, y1: sy, x2: cx, y2: cy, color: pal.fg_main.to_color() });
            ctx.draw(&Points { coords: &[(sx, sy)], color: pal.accent1.to_color() });
        }
    }
}
