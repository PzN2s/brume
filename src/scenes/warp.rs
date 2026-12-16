use crate::integrations::audio::AudioSnapshot;
use crate::theme::Palette;
use rand::Rng;
use ratatui::layout::Rect;
use ratatui::symbols::Marker;
use ratatui::widgets::canvas::{Canvas, Line as CanvasLine, Points};
use ratatui::Frame;
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WarpMode {
    Tunnel,
    Lorenz,
}

impl WarpMode {
    pub fn name(self) -> &'static str {
        match self {
            WarpMode::Tunnel => "3d tunnel",
            WarpMode::Lorenz => "lorenz chaos",
        }
    }
}

pub struct WarpScene {
    pub mode: WarpMode,
    time: f64,
    cam_x: f64,
    cam_y: f64,
    boost: f64,
    rings_z: Vec<f64>,
    stars: Vec<(f64, f64, f64)>,
    // Lorenz attractor state
    lx: f64,
    ly: f64,
    lz: f64,
    trail: VecDeque<(f64, f64, f64)>,
    yaw: f64,
    pitch: f64,
}

impl WarpScene {
    pub fn new() -> Self {
        let mut rng = rand::thread_rng();
        let rings_z = (0..12).map(|i| 0.8 + i as f64 * 1.1).collect();
        let mut stars = Vec::with_capacity(65);
        for _ in 0..65 {
            stars.push((
                rng.gen_range(-1.8..1.8),
                rng.gen_range(-1.8..1.8),
                rng.gen_range(0.5..14.0),
            ));
        }
        let mut trail = VecDeque::with_capacity(700);
        let (mut x, mut y, mut z) = (0.1f64, 0.0, 0.0);
        for _ in 0..400 {
            let dt = 0.007;
            let dx = 10.0 * (y - x);
            let dy = x * (28.0 - z) - y;
            let dz = x * y - (8.0 / 3.0) * z;
            x += dx * dt;
            y += dy * dt;
            z += dz * dt;
            trail.push_back((x, y, z));
        }

        Self {
            mode: WarpMode::Tunnel,
            time: 0.0,
            cam_x: 0.0,
            cam_y: 0.0,
            boost: 0.0,
            rings_z,
            stars,
            lx: x,
            ly: y,
            lz: z,
            trail,
            yaw: 0.4,
            pitch: 0.25,
        }
    }

    pub fn toggle_mode(&mut self) -> WarpMode {
        self.mode = match self.mode {
            WarpMode::Tunnel => WarpMode::Lorenz,
            WarpMode::Lorenz => WarpMode::Tunnel,
        };
        self.mode
    }

    pub fn on_click(&mut self, _x: f64, _y: f64) {
        if self.mode == WarpMode::Tunnel {
            self.boost = 1.0;
        } else {
            self.toggle_mode();
        }
    }

    pub fn update(&mut self, dt: f64, audio: &AudioSnapshot, mouse: Option<(f64, f64)>) {
        self.time += dt;
        self.boost = (self.boost - dt * 1.1).max(0.0);

        if let Some((mx, my)) = mouse {
            let tx = (mx - 50.0) / 50.0;
            let ty = (my - 50.0) / 50.0;
            self.cam_x = self.cam_x * (1.0 - 5.0 * dt) + tx * (5.0 * dt);
            self.cam_y = self.cam_y * (1.0 - 5.0 * dt) + ty * (5.0 * dt);
            self.yaw = tx * 2.4;
            self.pitch = ty * 1.6;
        } else {
            self.yaw += dt * 0.35;
            self.pitch = (self.time * 0.3).sin() * 0.35;
        }

        let spd = 2.8 + (audio.bass as f64) * 5.5 + self.boost * 9.5;
        let mut rng = rand::thread_rng();

        for z in &mut self.rings_z {
            *z -= spd * dt;
            if *z < 0.35 {
                *z += 13.2;
            }
        }
        for s in &mut self.stars {
            s.2 -= spd * 1.4 * dt;
            if s.2 < 0.3 {
                s.0 = rng.gen_range(-1.8..1.8);
                s.1 = rng.gen_range(-1.8..1.8);
                s.2 = 13.5;
            }
        }

        // Step Lorenz ODE
        let rho = 28.0 + (audio.bass as f64) * 4.5;
        for _ in 0..5 {
            let h = 0.0055;
            let dx = 10.0 * (self.ly - self.lx);
            let dy = self.lx * (rho - self.lz) - self.ly;
            let dz = self.lx * self.ly - (8.0 / 3.0) * self.lz;
            self.lx += dx * h;
            self.ly += dy * h;
            self.lz += dz * h;
            if self.trail.len() >= 700 {
                self.trail.pop_front();
            }
            self.trail.push_back((self.lx, self.ly, self.lz));
        }
    }

    pub fn draw_on(&self, ctx: &mut ratatui::widgets::canvas::Context<'_>, pal: &Palette, audio: &AudioSnapshot) {
        match self.mode {
            WarpMode::Tunnel => {
                // 3D Star streaks
                for &(sx, sy, sz) in &self.stars {
                    let pz1 = sz.max(0.25);
                    let pz2 = (sz + 0.45 + self.boost * 1.1).max(0.3);
                    let x1 = 50.0 + (sx - self.cam_x * 0.8) / pz1 * 36.0;
                    let y1 = 50.0 + (sy - self.cam_y * 0.8) / pz1 * 36.0;
                    let x2 = 50.0 + (sx - self.cam_x * 0.8) / pz2 * 36.0;
                    let y2 = 50.0 + (sy - self.cam_y * 0.8) / pz2 * 36.0;
                    if (0.0..=100.0).contains(&x1) && (0.0..=100.0).contains(&y1) {
                        ctx.draw(&CanvasLine {
                            x1: x1.clamp(0.0, 100.0),
                            y1: y1.clamp(0.0, 100.0),
                            x2: x2.clamp(0.0, 100.0),
                            y2: y2.clamp(0.0, 100.0),
                            color: if sz < 4.0 { pal.accent2.to_color() } else { pal.fg_muted1.to_color() },
                        });
                    }
                }

                // 3D Perspective Octagon Rings
                let sides = 8usize;
                for &z in &self.rings_z {
                    let scale = 36.0 / z.max(0.3);
                    let curve_x = (z * 0.14).powi(2) * self.cam_x * 3.5;
                    let curve_y = (z * 0.14).powi(2) * self.cam_y * 3.5;
                    let cx = 50.0 + curve_x;
                    let cy = 50.0 + curve_y;
                    let rad = (1.1 + (audio.bass as f64) * 0.25) * scale;
                    let rot = self.time * 0.4 + z * 0.22;

                    let col = if z < 3.2 {
                        pal.accent1.to_color()
                    } else if z < 7.0 {
                        pal.accent2.to_color()
                    } else {
                        pal.bg_elevated.to_color()
                    };

                    for k in 0..sides {
                        let a1 = rot + (k as f64 / sides as f64) * std::f64::consts::TAU;
                        let a2 = rot + ((k + 1) as f64 / sides as f64) * std::f64::consts::TAU;
                        let x1 = cx + a1.cos() * rad;
                        let y1 = cy + a1.sin() * rad;
                        let x2 = cx + a2.cos() * rad;
                        let y2 = cy + a2.sin() * rad;
                        if (x1 >= -20.0 && x1 <= 120.0) && (y1 >= -20.0 && y1 <= 120.0) {
                            ctx.draw(&CanvasLine {
                                x1: x1.clamp(0.0, 100.0),
                                y1: y1.clamp(0.0, 100.0),
                                x2: x2.clamp(0.0, 100.0),
                                y2: y2.clamp(0.0, 100.0),
                                color: col,
                            });
                        }
                    }
                }
            }
            WarpMode::Lorenz => {
                let (cy, sy) = (self.yaw.cos(), self.yaw.sin());
                let (cp, sp) = (self.pitch.cos(), self.pitch.sin());
                let n = self.trail.len();
                let mut g0 = Vec::new();
                let mut g1 = Vec::new();
                let mut g2 = Vec::new();

                for (i, &(x, y, z)) in self.trail.iter().enumerate() {
                    let zc = z - 25.0;
                    // Yaw around Y/Z, pitch around X
                    let rx = x * cy - zc * sy;
                    let rz0 = x * sy + zc * cy;
                    let ry = y * cp - rz0 * sp;
                    let rz = y * sp + rz0 * cp;

                    let persp = 95.0 / (68.0 + rz).max(12.0);
                    let px = 50.0 + rx * persp * 1.15;
                    let py = 50.0 + ry * persp * 1.05;
                    if (1.0..=99.0).contains(&px) && (2.0..=98.0).contains(&py) {
                        if i * 3 < n {
                            g0.push((px, py));
                        } else if i * 3 < n * 2 {
                            g1.push((px, py));
                        } else {
                            g2.push((px, py));
                        }
                    }
                }

                ctx.draw(&Points { coords: &g0, color: pal.fg_muted1.to_color() });
                ctx.draw(&Points { coords: &g1, color: pal.accent2.to_color() });
                ctx.draw(&Points { coords: &g2, color: pal.accent1.to_color() });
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
