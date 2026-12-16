use crate::integrations::audio::AudioSnapshot;
use crate::theme::Palette;
use rand::Rng;
use ratatui::widgets::canvas::{Context, Line as CanvasLine, Points};

const SEGS: usize = 10;

struct Koi {
    x: f64,
    y: f64,
    ang: f64,
    speed: f64,
    base_speed: f64,
    phase: f64,
    size: f64,
    color_idx: u8,
    segs: [(f64, f64); SEGS],
}

struct Ripple {
    x: f64,
    y: f64,
    age: f64,
    max_age: f64,
    speed: f64,
}

struct Pellet {
    x: f64,
    y: f64,
    age: f64,
}

struct Bubble {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
}

struct LilyPad {
    x: f64,
    y: f64,
    rad: f64,
    notch: f64,
    has_flower: bool,
    phase: f64,
}

pub struct KoiScene {
    fish: Vec<Koi>,
    ripples: Vec<Ripple>,
    pellets: Vec<Pellet>,
    bubbles: Vec<Bubble>,
    pads: Vec<LilyPad>,
    last_wake_pos: Option<(f64, f64)>,
    time: f64,
}

impl KoiScene {
    pub fn new() -> Self {
        let mut rng = rand::thread_rng();
        let mut fish = Vec::with_capacity(5);
        for i in 0..5 {
            let x = rng.gen_range(18.0..82.0);
            let y = rng.gen_range(18.0..82.0);
            let ang = rng.gen_range(0.0..std::f64::consts::TAU);
            let size = 0.85 + (i % 3) as f64 * 0.22;
            let seg_len = 0.92 * size;
            let mut segs = [(x, y); SEGS];
            for s in 1..SEGS {
                segs[s] = (
                    x - ang.cos() * (s as f64 * seg_len),
                    y - ang.sin() * (s as f64 * seg_len),
                );
            }
            let base_speed = 9.0 + (i % 3) as f64 * 1.8;
            fish.push(Koi {
                x,
                y,
                ang,
                speed: base_speed,
                base_speed,
                phase: rng.gen_range(0.0..std::f64::consts::TAU),
                size,
                color_idx: (i % 4) as u8,
                segs,
            });
        }

        let pads = vec![
            LilyPad { x: 18.0, y: 76.0, rad: 6.2, notch: 0.6, has_flower: true, phase: 0.0 },
            LilyPad { x: 80.0, y: 24.0, rad: 6.8, notch: 2.3, has_flower: true, phase: 1.7 },
            LilyPad { x: 76.0, y: 78.0, rad: 4.8, notch: 4.1, has_flower: false, phase: 3.1 },
            LilyPad { x: 22.0, y: 22.0, rad: 5.0, notch: 5.2, has_flower: false, phase: 4.4 },
        ];

        Self {
            fish,
            ripples: Vec::with_capacity(28),
            pellets: Vec::with_capacity(16),
            bubbles: Vec::with_capacity(32),
            pads,
            last_wake_pos: None,
            time: 0.0,
        }
    }

    pub fn on_click(&mut self, x: f64, y: f64) {
        if self.pellets.len() < 16 {
            self.pellets.push(Pellet { x, y, age: 0.0 });
        }
        self.ripples.push(Ripple { x, y, age: 0.0, max_age: 1.9, speed: 14.0 });
        self.ripples.push(Ripple { x, y, age: -0.18, max_age: 1.9, speed: 12.0 });
    }

    pub fn scatter(&mut self, x: f64, y: f64) {
        self.ripples.push(Ripple { x, y, age: 0.0, max_age: 2.2, speed: 22.0 });
        let mut rng = rand::thread_rng();
        for f in &mut self.fish {
            let dx = f.x - x;
            let dy = f.y - y;
            f.ang = dy.atan2(dx) + rng.gen_range(-0.35..0.35);
            f.speed = 26.0;
            for _ in 0..4 {
                if self.bubbles.len() < 40 {
                    self.bubbles.push(Bubble {
                        x: f.x + rng.gen_range(-1.5..1.5),
                        y: f.y + rng.gen_range(-1.5..1.5),
                        vx: rng.gen_range(-3.0..3.0),
                        vy: rng.gen_range(3.0..8.0),
                        life: 1.4,
                    });
                }
            }
        }
    }

    pub fn update(&mut self, dt: f64, audio: &AudioSnapshot, mouse: Option<(f64, f64)>, clock_box: bool) {
        self.time += dt;
        let mut rng = rand::thread_rng();

        if let Some((mx, my)) = mouse {
            let moved_far = self.last_wake_pos.map_or(true, |(lx, ly)| {
                (mx - lx).powi(2) + (my - ly).powi(2) > 20.0
            });
            if moved_far && self.ripples.len() < 26 {
                self.ripples.push(Ripple { x: mx, y: my, age: 0.0, max_age: 1.2, speed: 10.0 });
                self.last_wake_pos = Some((mx, my));
            }
        }

        if audio.bass > 0.42 && rng.gen_bool(0.18) && self.ripples.len() < 28 {
            self.ripples.push(Ripple {
                x: rng.gen_range(10.0..90.0),
                y: rng.gen_range(10.0..90.0),
                age: 0.0,
                max_age: 1.5,
                speed: 13.0,
            });
        }

        for r in &mut self.ripples { r.age += dt; }
        self.ripples.retain(|r| r.age < r.max_age);

        for p in &mut self.pellets { p.age += dt; }
        self.pellets.retain(|p| p.age < 18.0);

        for b in &mut self.bubbles {
            b.x += b.vx * dt;
            b.y += b.vy * dt;
            b.life -= dt;
        }
        self.bubbles.retain(|b| b.life > 0.0 && b.y < 98.0);

        for f_idx in 0..self.fish.len() {
            let (fx, fy, f_ang, f_size, f_base) = {
                let f = &self.fish[f_idx];
                (f.x, f.y, f.ang, f.size, f.base_speed)
            };

            let mut sx = f_ang.cos() * 4.0;
            let mut sy = f_ang.sin() * 4.0;
            let mut target_spd = f_base + (audio.level as f64) * 5.0;

            // Chase nearest food pellet if present
            if let Some((pi, _)) = self.pellets.iter().enumerate().min_by(|(_, a), (_, b)| {
                let da = (a.x - fx).powi(2) + (a.y - fy).powi(2);
                let db = (b.x - fx).powi(2) + (b.y - fy).powi(2);
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            }) {
                let px = self.pellets[pi].x;
                let py = self.pellets[pi].y;
                let dx = px - fx;
                let dy = py - fy;
                let dist = (dx * dx + dy * dy).sqrt().max(0.1);
                if dist < 2.8 {
                    self.pellets.remove(pi);
                    self.ripples.push(Ripple { x: px, y: py, age: 0.0, max_age: 1.4, speed: 15.0 });
                    for _ in 0..5 {
                        if self.bubbles.len() < 40 {
                            self.bubbles.push(Bubble {
                                x: px, y: py,
                                vx: rng.gen_range(-4.0..4.0), vy: rng.gen_range(4.0..9.0),
                                life: 1.1,
                            });
                        }
                    }
                    self.fish[f_idx].speed = 21.0;
                } else if dist < 68.0 {
                    sx += (dx / dist) * 9.0;
                    sy += (dy / dist) * 9.0;
                    target_spd = 17.5;
                }
            } else if let Some((mx, my)) = mouse {
                let dx = mx - fx;
                let dy = my - fy;
                let d = (dx * dx + dy * dy).sqrt();
                if d > 5.0 && d < 38.0 {
                    sx += (dx / d) * 3.8;
                    sy += (dy / d) * 3.8;
                    target_spd = f_base + 3.5;
                }
            }

            // Gentle organic wander + border steering
            let wander = (self.time * 0.9 + f_idx as f64 * 2.1).sin() * 1.4;
            sx += (-f_ang.sin()) * wander;
            sy += (f_ang.cos()) * wander;

            if fx < 10.0 { sx += (10.0 - fx) * 1.8; }
            if fx > 90.0 { sx -= (fx - 90.0) * 1.8; }
            if fy < 10.0 { sy += (10.0 - fy) * 1.8; }
            if fy > 90.0 { sy -= (fy - 90.0) * 1.8; }

            if clock_box && (26.0..=74.0).contains(&fx) && (39.0..=61.0).contains(&fy) {
                let dx = fx - 50.0;
                let dy = fy - 50.0;
                let d = (dx * dx + dy * dy).sqrt().max(1.0);
                sx += (dx / d) * 12.0;
                sy += (dy / d) * 12.0;
            }

            let desired = sy.atan2(sx);
            let mut diff = desired - f_ang;
            while diff > std::f64::consts::PI { diff -= std::f64::consts::TAU; }
            while diff < -std::f64::consts::PI { diff += std::f64::consts::TAU; }

            let f = &mut self.fish[f_idx];
            f.ang += diff * (3.6 * dt).min(1.0);
            f.speed = f.speed * (1.0 - 2.4 * dt) + target_spd * (2.4 * dt);
            f.phase += dt * (f.speed * 0.72);
            f.x = (f.x + f.ang.cos() * f.speed * dt).clamp(2.0, 98.0);
            f.y = (f.y + f.ang.sin() * f.speed * dt).clamp(3.0, 97.0);
            f.segs[0] = (f.x, f.y);

            let seg_len = 0.92 * f_size;
            for s in 1..SEGS {
                let dx = f.segs[s].0 - f.segs[s - 1].0;
                let dy = f.segs[s].1 - f.segs[s - 1].1;
                let d = (dx * dx + dy * dy).sqrt().max(0.001);
                f.segs[s] = (
                    f.segs[s - 1].0 + (dx / d) * seg_len,
                    f.segs[s - 1].1 + (dy / d) * seg_len,
                );
            }
        }
    }

    pub fn draw_on(&self, ctx: &mut Context<'_>, pal: &Palette, audio: &AudioSnapshot) {
        // 1) Expanding water ripples
        let mut r_soft = Vec::new();
        let mut r_bright = Vec::new();
        for r in &self.ripples {
            if r.age < 0.0 { continue; }
            let rad = r.age * r.speed;
            let n = 28usize;
            let dst = if r.age < r.max_age * 0.45 { &mut r_bright } else { &mut r_soft };
            for k in 0..n {
                let a = (k as f64 / n as f64) * std::f64::consts::TAU;
                let px = r.x + a.cos() * rad;
                let py = r.y + a.sin() * (rad * 0.85);
                if (1.0..=99.0).contains(&px) && (2.0..=98.0).contains(&py) {
                    dst.push((px, py));
                }
            }
        }
        ctx.draw(&Points { coords: &r_soft, color: pal.bg_elevated.to_color() });
        ctx.draw(&Points { coords: &r_bright, color: pal.fg_muted1.to_color() });

        // 2) Floating lily pads & lotus blossoms
        let mut pad_pts = Vec::new();
        let mut flower_pts = Vec::new();
        let lotus_pulse = (audio.mids as f64) * 0.5;
        for p in &self.pads {
            let ox = p.x + (self.time * 0.6 + p.phase).sin() * 0.4;
            let oy = p.y + (self.time * 0.5 + p.phase).cos() * 0.35;
            for k in 0..24 {
                let a = p.notch + 0.35 + (k as f64 / 24.0) * (std::f64::consts::TAU - 0.7);
                let px = ox + a.cos() * p.rad;
                let py = oy + a.sin() * (p.rad * 0.82);
                if (1.0..=99.0).contains(&px) && (2.0..=98.0).contains(&py) {
                    pad_pts.push((px, py));
                }
            }
            pad_pts.push((ox + (p.notch + 0.35).cos() * p.rad * 0.5, oy + (p.notch + 0.35).sin() * p.rad * 0.41));
            pad_pts.push((ox + (p.notch - 0.35).cos() * p.rad * 0.5, oy + (p.notch - 0.35).sin() * p.rad * 0.41));

            if p.has_flower {
                let fr = 1.6 + lotus_pulse;
                for k in 0..8 {
                    let a = (k as f64 / 8.0) * std::f64::consts::TAU + self.time * 0.15;
                    flower_pts.push((ox + a.cos() * fr, oy + a.sin() * (fr * 0.82)));
                }
                flower_pts.push((ox, oy));
            }
        }
        ctx.draw(&Points { coords: &pad_pts, color: pal.ansi_green.to_color() });
        ctx.draw(&Points { coords: &flower_pts, color: pal.accent3.to_color() });

        // 3) Articulated undulating Koi fish
        for f in &self.fish {
            let main_col = match f.color_idx {
                0 => pal.accent1.to_color(),
                1 => pal.accent3.to_color(),
                2 => pal.fg_main.to_color(),
                _ => pal.accent2.to_color(),
            };
            let fin_col = pal.fg_muted2.to_color();
            let mut body_pts = Vec::with_capacity(SEGS * 3);
            let mut tail_pts = Vec::with_capacity(12);

            let mut spine = [(0.0f64, 0.0f64); SEGS];
            for i in 0..SEGS {
                let (tx, ty) = if i == 0 {
                    (f.ang.cos(), f.ang.sin())
                } else {
                    let dx = f.segs[i - 1].0 - f.segs[i].0;
                    let dy = f.segs[i - 1].1 - f.segs[i].1;
                    let d = (dx * dx + dy * dy).sqrt().max(0.001);
                    (dx / d, dy / d)
                };
                let (px, py) = (-ty, tx);
                let wave = (f.phase - i as f64 * 0.58).sin() * (0.08 + i as f64 * 0.095) * f.size;
                spine[i] = (f.segs[i].0 + px * wave, f.segs[i].1 + py * wave);
            }

            // Pectoral side fins near segment 2
            let (s2x, s2y) = spine[2];
            let fin_ang_off = 0.85 + (f.phase * 0.8).sin() * 0.15;
            for side in [-1.0f64, 1.0] {
                let fa = f.ang + std::f64::consts::PI + side * fin_ang_off;
                let fx2 = (s2x + fa.cos() * 2.4 * f.size).clamp(1.0, 99.0);
                let fy2 = (s2y + fa.sin() * 2.1 * f.size).clamp(2.0, 98.0);
                ctx.draw(&CanvasLine {
                    x1: s2x.clamp(1.0, 99.0),
                    y1: s2y.clamp(2.0, 98.0),
                    x2: fx2,
                    y2: fy2,
                    color: fin_col,
                });
            }

            for i in 0..SEGS {
                let u = i as f64 / (SEGS - 1) as f64;
                let (dx, dy) = if i == 0 {
                    (f.ang.cos(), f.ang.sin())
                } else {
                    let ddx = spine[i - 1].0 - spine[i].0;
                    let ddy = spine[i - 1].1 - spine[i].1;
                    let d = (ddx * ddx + ddy * ddy).sqrt().max(0.001);
                    (ddx / d, ddy / d)
                };
                let (nx, ny) = (-dy, dx);
                let half_w = if u < 0.25 {
                    (0.55 + u * 4.2) * f.size
                } else if u < 0.78 {
                    (1.60 - (u - 0.25) * 2.2) * f.size
                } else {
                    (0.42 + (u - 0.78) * 5.0) * f.size
                };

                let (cx, cy) = spine[i];
                let dst = if i >= SEGS - 2 { &mut tail_pts } else { &mut body_pts };
                for s in [-1.0f64, 0.0, 1.0] {
                    if i >= SEGS - 2 && s == 0.0 { continue; }
                    let bx = cx + nx * half_w * s;
                    let by = cy + ny * half_w * s * 0.85;
                    if (1.0..=99.0).contains(&bx) && (2.0..=98.0).contains(&by) {
                        dst.push((bx, by));
                    }
                }
            }
            ctx.draw(&Points { coords: &tail_pts, color: fin_col });
            ctx.draw(&Points { coords: &body_pts, color: main_col });
        }

        // 4) Food pellets & bubbles
        let ppts: Vec<(f64, f64)> = self.pellets.iter().map(|p| (p.x, p.y)).collect();
        let bpts: Vec<(f64, f64)> = self.bubbles.iter().map(|b| (b.x, b.y)).collect();
        ctx.draw(&Points { coords: &ppts, color: pal.ansi_yellow.to_color() });
        ctx.draw(&Points { coords: &bpts, color: pal.fg_main.to_color() });
    }
}
