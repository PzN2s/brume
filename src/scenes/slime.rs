use crate::theme::Palette;
use rand::Rng;
use ratatui::layout::Rect;
use ratatui::symbols::Marker;
use ratatui::widgets::canvas::{Canvas, Context, Points};
use ratatui::Frame;

const SW: usize = 160;
const SH: usize = 80;

struct Agent {
    x: f64,
    y: f64,
    ang: f64,
}

pub struct SlimeScene {
    agents: Vec<Agent>,
    trail: Vec<f32>,
    next_trail: Vec<f32>,
    time: f64,
}

impl SlimeScene {
    pub fn new() -> Self {
        let mut s = Self {
            agents: Vec::with_capacity(440),
            trail: vec![0.0; SW * SH],
            next_trail: vec![0.0; SW * SH],
            time: 0.0,
        };
        s.reseed();
        s
    }

    pub fn reseed(&mut self) {
        self.agents.clear();
        self.trail.fill(0.0);
        let mut rng = rand::thread_rng();
        for i in 0..440 {
            let a = (i as f64 / 440.0) * std::f64::consts::TAU;
            let rad = rng.gen_range(8.0..32.0);
            let x = (SW as f64 * 0.5 + a.cos() * rad * 1.6).clamp(2.0, (SW - 3) as f64);
            let y = (SH as f64 * 0.5 + a.sin() * rad * 0.85).clamp(2.0, (SH - 3) as f64);
            self.agents.push(Agent {
                x,
                y,
                ang: a + std::f64::consts::PI + rng.gen_range(-0.35..0.35),
            });
        }
    }

    pub fn on_click(&mut self, cx: f64, cy: f64) {
        let gx = (cx / 100.0) * (SW as f64);
        let gy = (cy / 100.0) * (SH as f64);
        let mut rng = rand::thread_rng();
        for a in &mut self.agents {
            let dx = a.x - gx;
            let dy = a.y - gy;
            if dx * dx + dy * dy < 24.0 * 24.0 {
                a.ang = dy.atan2(dx) + rng.gen_range(-0.4..0.4);
            }
        }
        for dy in -3isize..=3 {
            for dx in -3isize..=3 {
                if dx * dx + dy * dy <= 9 {
                    let nx = (gx as isize + dx).clamp(0, (SW - 1) as isize) as usize;
                    let ny = (gy as isize + dy).clamp(0, (SH - 1) as isize) as usize;
                    self.trail[ny * SW + nx] = 1.0;
                }
            }
        }
    }

    fn sense(trail: &[f32], x: f64, y: f64, ang: f64, dist: f64) -> f32 {
        let sx = (x + ang.cos() * dist).round() as isize;
        let sy = (y + ang.sin() * dist).round() as isize;
        if sx < 1 || sx >= (SW - 1) as isize || sy < 1 || sy >= (SH - 1) as isize {
            return -1.0;
        }
        trail[(sy as usize) * SW + (sx as usize)]
    }

    pub fn update(&mut self, dt: f64, audio: f32, mouse: Option<(f64, f64)>, clock_box: bool) {
        self.time += dt;
        let mut rng = rand::thread_rng();
        let sensor_ang = 0.48;
        let sensor_dist = 4.5;
        let turn_spd = 0.42;
        let spd = (22.0 + audio as f64 * 20.0) * dt;

        if let Some((mx, my)) = mouse {
            let gx = ((mx / 100.0) * (SW as f64)).round() as isize;
            let gy = ((my / 100.0) * (SH as f64)).round() as isize;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let nx = (gx + dx).clamp(0, (SW - 1) as isize) as usize;
                    let ny = (gy + dy).clamp(0, (SH - 1) as isize) as usize;
                    self.trail[ny * SW + nx] = (self.trail[ny * SW + nx] + 0.55).min(1.0);
                }
            }
        }

        for a in &mut self.agents {
            let f_c = Self::sense(&self.trail, a.x, a.y, a.ang, sensor_dist);
            let f_l = Self::sense(&self.trail, a.x, a.y, a.ang + sensor_ang, sensor_dist);
            let f_r = Self::sense(&self.trail, a.x, a.y, a.ang - sensor_ang, sensor_dist);

            if f_c > f_l && f_c > f_r {
                // straight
            } else if f_c < f_l && f_c < f_r {
                a.ang += if rng.gen_bool(0.5) { turn_spd } else { -turn_spd };
            } else if f_l > f_r {
                a.ang += turn_spd;
            } else if f_r > f_l {
                a.ang -= turn_spd;
            }

            let nx = a.x + a.ang.cos() * spd;
            let ny = a.y + a.ang.sin() * spd;

            let hit_wall = nx < 1.5 || nx >= (SW - 2) as f64 || ny < 1.5 || ny >= (SH - 2) as f64;
            let hit_clock = clock_box && (44.0..=116.0).contains(&nx) && (32.0..=48.0).contains(&ny);

            if hit_wall || hit_clock {
                a.ang += std::f64::consts::PI * 0.75 + rng.gen_range(-0.4..0.4);
            } else {
                a.x = nx;
                a.y = ny;
            }

            let ix = (a.x.round() as usize).min(SW - 1);
            let iy = (a.y.round() as usize).min(SH - 1);
            self.trail[iy * SW + ix] = (self.trail[iy * SW + ix] + 0.42).min(1.0);
        }

        let decay = 0.935f32;
        for y in 1..(SH - 1) {
            let row = y * SW;
            for x in 1..(SW - 1) {
                let sum = self.trail[row - SW + x - 1]
                    + self.trail[row - SW + x]
                    + self.trail[row - SW + x + 1]
                    + self.trail[row + x - 1]
                    + self.trail[row + x]
                    + self.trail[row + x + 1]
                    + self.trail[row + SW + x - 1]
                    + self.trail[row + SW + x]
                    + self.trail[row + SW + x + 1];
                self.next_trail[row + x] = (sum / 9.0) * decay;
            }
        }
        std::mem::swap(&mut self.trail, &mut self.next_trail);
    }

    pub fn draw_on(&self, ctx: &mut Context<'_>, pal: &Palette) {
        let mut t0 = Vec::new();
        let mut t1 = Vec::new();
        let mut t2 = Vec::new();
        let mut t3 = Vec::new();
        let sx = 100.0 / SW as f64;
        let sy = 100.0 / SH as f64;

        for y in 1..(SH - 1) {
            for x in 1..(SW - 1) {
                let v = self.trail[y * SW + x];
                if v < 0.06 {
                    continue;
                }
                let pt = ((x as f64 + 0.5) * sx, (y as f64 + 0.5) * sy);
                if v > 0.58 {
                    t3.push(pt);
                } else if v > 0.30 {
                    t2.push(pt);
                } else if v > 0.14 {
                    t1.push(pt);
                } else {
                    t0.push(pt);
                }
            }
        }

        ctx.draw(&Points { coords: &t0, color: pal.fg_muted1.to_color() });
        ctx.draw(&Points { coords: &t1, color: pal.accent2.to_color() });
        ctx.draw(&Points { coords: &t2, color: pal.accent1.to_color() });
        ctx.draw(&Points { coords: &t3, color: pal.accent3.to_color() });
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
