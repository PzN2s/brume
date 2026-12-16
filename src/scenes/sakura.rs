use crate::integrations::audio::AudioSnapshot;
use crate::theme::Palette;
use rand::Rng;
use ratatui::widgets::canvas::{Context, Line as CanvasLine, Points};

struct Petal {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    phase: f64,
    group: u8,
}

struct Ember {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
}

pub struct SakuraScene {
    theta: f64,
    omega: f64,
    petals: Vec<Petal>,
    embers: Vec<Ember>,
    last_mouse: Option<(f64, f64)>,
    time: f64,
}

impl SakuraScene {
    pub fn new() -> Self {
        let mut rng = rand::thread_rng();
        let petals = (0..65)
            .map(|i| Petal {
                x: rng.gen_range(2.0..98.0),
                y: rng.gen_range(4.0..96.0),
                vx: rng.gen_range(-4.0..2.0),
                vy: rng.gen_range(-9.0..-4.5),
                phase: rng.gen_range(0.0..6.28),
                group: (i % 3) as u8,
            })
            .collect();
        Self {
            theta: 0.25,
            omega: 0.0,
            petals,
            embers: Vec::with_capacity(48),
            last_mouse: None,
            time: 0.0,
        }
    }

    pub fn kick(&mut self, x: f64, y: f64) {
        let dir = if x < 50.0 { 1.0 } else { -1.0 };
        self.omega += dir * 3.2;
        let lx = 50.0 + self.theta.sin() * 24.0;
        let ly = 96.0 - self.theta.cos() * 24.0;
        let mut rng = rand::thread_rng();
        for _ in 0..16 {
            if self.embers.len() < 48 {
                let a = rng.gen_range(0.0..std::f64::consts::TAU);
                let spd = rng.gen_range(6.0..18.0);
                self.embers.push(Ember {
                    x: (lx + x) * 0.5,
                    y: (ly + y) * 0.5,
                    vx: a.cos() * spd,
                    vy: a.sin() * spd,
                    life: 1.2,
                });
            }
        }
    }

    pub fn update(&mut self, dt: f64, audio: &AudioSnapshot, mouse: Option<(f64, f64)>) {
        self.time += dt;
        let (mdx, mdy) = if let (Some((mx, my)), Some((lx, ly))) = (mouse, self.last_mouse) {
            (((mx - lx) / dt).clamp(-60.0, 60.0), ((my - ly) / dt).clamp(-60.0, 60.0))
        } else {
            (0.0, 0.0)
        };
        self.last_mouse = mouse;

        // Real pendulum lantern physics
        let lx = 50.0 + self.theta.sin() * 24.0;
        let ly = 96.0 - self.theta.cos() * 24.0;
        if let Some((mx, my)) = mouse {
            if (mx - lx).powi(2) + (my - ly).powi(2) < 110.0 {
                self.omega += mdx * 0.22 * dt;
            }
        }
        let g_over_l = 14.0;
        let alpha = -g_over_l * self.theta.sin() - 0.55 * self.omega;
        self.omega += alpha * dt;
        self.theta = (self.theta + self.omega * dt).clamp(-1.2, 1.2);

        let mut rng = rand::thread_rng();
        for p in &mut self.petals {
            let flutter = (self.time * 2.2 + p.phase).sin() * 4.0;
            p.vx += (flutter - p.vx * 0.6) * dt;
            if let Some((mx, my)) = mouse {
                let d2 = (p.x - mx).powi(2) + (p.y - my).powi(2);
                if d2 < 250.0 {
                    p.vx += mdx * 0.45 * dt;
                    p.vy += mdy * 0.30 * dt;
                }
            }
            p.x += (p.vx - 2.0 - audio.level as f64 * 4.0) * dt;
            p.y += p.vy * dt;
            p.vy = p.vy * (1.0 - 0.8 * dt) + (-6.5) * (0.8 * dt);

            if p.y < 3.0 {
                p.y = 97.0 + rng.gen_range(0.0..5.0);
                p.x = rng.gen_range(5.0..102.0);
                p.vx = rng.gen_range(-4.0..2.0);
            }
            if p.x < 1.0 { p.x += 98.0; }
            if p.x > 99.0 { p.x -= 98.0; }
        }

        for e in &mut self.embers {
            e.x += e.vx * dt;
            e.y += (e.vy + 4.0) * dt;
            e.life -= dt;
        }
        self.embers.retain(|e| e.life > 0.0 && (1.0..=99.0).contains(&e.y));
    }

    pub fn draw_on(&self, ctx: &mut Context<'_>, pal: &Palette, audio: &AudioSnapshot) {
        // Minimalist sakura branch from top-left
        ctx.draw(&CanvasLine { x1: 0.0, y1: 76.0, x2: 24.0, y2: 86.0, color: pal.fg_muted2.to_color() });
        ctx.draw(&CanvasLine { x1: 12.0, y1: 81.0, x2: 20.0, y2: 73.0, color: pal.fg_muted2.to_color() });
        let branch_blossoms = [(8.0, 79.0), (16.0, 83.0), (24.0, 86.0), (20.0, 73.0), (14.0, 77.0), (26.0, 84.0)];
        ctx.draw(&Points { coords: &branch_blossoms, color: pal.accent3.to_color() });

        // Hanging Japanese Lantern
        let lx = 50.0 + self.theta.sin() * 24.0;
        let ly = 96.0 - self.theta.cos() * 24.0;
        ctx.draw(&CanvasLine { x1: 50.0, y1: 98.0, x2: lx, y2: ly + 5.0, color: pal.fg_muted1.to_color() });

        let mut body = Vec::new();
        let mut core = Vec::new();
        let glow_r = 4.6 + audio.bass as f64 * 1.4;
        for row in -5i32..=5 {
            let yy = ly + row as f64 * 0.9;
            let w = (1.0 - (row as f64 / 6.0).powi(2)).sqrt() * glow_r;
            body.push((lx - w, yy));
            body.push((lx + w, yy));
            if row.abs() <= 2 {
                core.push((lx - w * 0.45, yy));
                core.push((lx + w * 0.45, yy));
            }
        }
        ctx.draw(&CanvasLine { x1: lx - 2.8, y1: ly + 5.0, x2: lx + 2.8, y2: ly + 5.0, color: pal.fg_main.to_color() });
        ctx.draw(&CanvasLine { x1: lx - 2.8, y1: ly - 5.0, x2: lx + 2.8, y2: ly - 5.0, color: pal.fg_main.to_color() });
        ctx.draw(&CanvasLine { x1: lx, y1: ly - 5.0, x2: lx + self.theta * 3.0, y2: (ly - 10.0).max(2.0), color: pal.accent1.to_color() });
        ctx.draw(&Points { coords: &body, color: pal.accent3.to_color() });
        ctx.draw(&Points { coords: &core, color: pal.ansi_yellow.to_color() });

        // Drifting Sakura Petals & Embers
        let mut p0 = Vec::new();
        let mut p1 = Vec::new();
        let mut p2 = Vec::new();
        for p in &self.petals {
            match p.group {
                0 => p0.push((p.x, p.y)),
                1 => p1.push((p.x, p.y)),
                _ => p2.push((p.x, p.y)),
            }
        }
        ctx.draw(&Points { coords: &p0, color: pal.accent3.to_color() });
        ctx.draw(&Points { coords: &p1, color: pal.accent2.to_color() });
        ctx.draw(&Points { coords: &p2, color: pal.fg_main.to_color() });

        let epts: Vec<(f64, f64)> = self.embers.iter().map(|e| (e.x, e.y)).collect();
        ctx.draw(&Points { coords: &epts, color: pal.ansi_yellow.to_color() });
    }
}
