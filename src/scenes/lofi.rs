use crate::integrations::audio::AudioSnapshot;
use crate::theme::Palette;
use rand::Rng;
use ratatui::widgets::canvas::{Context, Line as CanvasLine, Points};

pub struct LofiScene {
    pub lamp_on: bool,
    pub cat_bounds: Option<(f64, f64, f64, f64)>,
    rain: Vec<(f64, f64, f64)>,
    drops: Vec<(f64, f64, f64)>,
    steam: Vec<(f64, f64, f64, f64)>,
    stars: Vec<(f64, f64, f64)>,
    time: f64,
}

impl LofiScene {
    pub fn new() -> Self {
        let mut rng = rand::thread_rng();
        let rain = (0..45)
            .map(|_| (rng.gen_range(15.0..85.0), rng.gen_range(16.0..87.0), rng.gen_range(26.0..48.0)))
            .collect();
        let drops = (0..12)
            .map(|_| (rng.gen_range(16.0..84.0), rng.gen_range(30.0..85.0), rng.gen_range(2.5..6.0)))
            .collect();
        let stars = (0..28)
            .map(|_| (rng.gen_range(16.0..84.0), rng.gen_range(52.0..86.0), rng.gen_range(0.0..6.28)))
            .collect();
        Self {
            lamp_on: true,
            cat_bounds: None,
            rain,
            drops,
            steam: Vec::with_capacity(32),
            stars,
            time: 0.0,
        }
    }

    pub fn on_click(&mut self, x: f64, y: f64) {
        let mut rng = rand::thread_rng();
        if (15.0..=30.0).contains(&x) && (15.0..=38.0).contains(&y) {
            self.lamp_on = !self.lamp_on;
        } else if (63.0..=76.0).contains(&x) && (14.0..=29.0).contains(&y) {
            for _ in 0..10 {
                if self.steam.len() < 36 {
                    self.steam.push((70.0 + rng.gen_range(-1.8..1.8), 22.0, rng.gen_range(0.0..6.28), 2.2));
                }
            }
        } else if !self.in_cat(x, y) && (15.0..=85.0).contains(&x) && (16.0..=87.0).contains(&y) {
            for _ in 0..6 {
                if self.drops.len() < 28 {
                    self.drops.push((
                        (x + rng.gen_range(-3.0..3.0)).clamp(16.0, 84.0),
                        (y + rng.gen_range(-2.0..2.0)).clamp(17.0, 86.0),
                        rng.gen_range(3.5..7.5),
                    ));
                }
            }
        }
    }

    pub fn update(&mut self, dt: f64, audio: &AudioSnapshot) {
        self.time += dt;
        let mut rng = rand::thread_rng();
        let spd_mul = 1.0 + audio.level as f64 * 0.4;

        for r in &mut self.rain {
            r.0 -= 6.5 * dt * spd_mul;
            r.1 -= r.2 * dt * spd_mul;
            if r.1 < 16.0 || r.0 < 15.0 {
                r.0 = rng.gen_range(16.0..85.0);
                r.1 = rng.gen_range(80.0..87.0);
            }
        }
        for d in &mut self.drops {
            d.1 -= d.2 * dt;
            if d.1 < 16.0 {
                d.0 = rng.gen_range(16.0..84.0);
                d.1 = rng.gen_range(65.0..86.0);
            }
        }
        if rng.gen_bool(0.14) && self.steam.len() < 26 {
            self.steam.push((70.0 + rng.gen_range(-1.4..1.4), 22.0, rng.gen_range(0.0..6.28), 2.0));
        }
        for s in &mut self.steam {
            s.1 += (5.0 + audio.level as f64 * 3.0) * dt;
            s.0 += (self.time * 2.5 + s.2).sin() * 2.2 * dt;
            s.3 -= dt;
        }
        self.steam.retain(|s| s.3 > 0.0 && s.1 < 44.0);
    }

    #[inline]
    fn in_cat(&self, x: f64, y: f64) -> bool {
        if let Some((x0, y0, x1, y1)) = self.cat_bounds {
            x >= x0 - 1.0 && x <= x1 + 1.0 && y >= y0 - 0.5 && y <= y1 + 0.8
        } else {
            false
        }
    }

    pub fn draw_on(&self, ctx: &mut Context<'_>, pal: &Palette, audio: &AudioSnapshot) {
        // Distant city skyline inside window
        let mut city = Vec::with_capacity(140);
        let mut city_lights = Vec::with_capacity(24);
        for s in 0..70 {
            let x = 15.5 + s as f64;
            let b = ((s / 5) as f64 * 1.7).sin().abs() * 11.0 + 18.0;
            city.push((x, b));
            if s % 5 == 2 && b > 22.0 {
                let ly = 18.0 + ((s * 3) % 5) as f64;
                if !self.in_cat(x, ly) { city_lights.push((x, ly)); }
            }
        }
        ctx.draw(&Points { coords: &city, color: pal.bg_elevated.to_color() });
        ctx.draw(&Points {
            coords: &city_lights,
            color: if audio.bass > 0.35 { pal.accent3.to_color() } else { pal.accent2.to_color() },
        });

        // Stars & Moon inside upper window
        let mut star_pts = Vec::new();
        for &(sx, sy, ph) in &self.stars {
            if (self.time * 1.6 + ph).sin() > -0.2 && !self.in_cat(sx, sy) {
                star_pts.push((sx, sy));
            }
        }
        ctx.draw(&Points { coords: &star_pts, color: pal.fg_muted1.to_color() });

        let mut moon = Vec::new();
        for iy in -8..=8 {
            for ix in -8..=8 {
                let px = 74.0 + ix as f64 * 0.5;
                let py = 74.0 + iy as f64 * 0.5;
                let d1 = ((px - 74.0).powi(2) + (py - 74.0).powi(2)).sqrt();
                let d2 = ((px - 75.8).powi(2) + (py - 75.0).powi(2)).sqrt();
                if d1 <= 4.0 && d2 >= 3.4 { moon.push((px, py)); }
            }
        }
        ctx.draw(&Points { coords: &moon, color: pal.accent2.to_color() });

        // Rain outside & glass droplets
        for &(rx, ry, _) in &self.rain {
            if self.in_cat(rx, ry) { continue; }
            ctx.draw(&CanvasLine {
                x1: rx, y1: ry,
                x2: (rx + 0.6).min(85.0), y2: (ry + 2.5).min(87.0),
                color: pal.accent2.to_color(),
            });
        }
        let dpts: Vec<(f64, f64)> = self.drops.iter()
            .filter(|&&(dx, dy, _)| !self.in_cat(dx, dy))
            .map(|&(dx, dy, _)| (dx, dy))
            .collect();
        ctx.draw(&Points { coords: &dpts, color: pal.accent1.to_color() });

        // Window Frame + Crossbars + Sill Ledge
        let frame_col = if self.lamp_on { pal.fg_muted2.to_color() } else { pal.bg_elevated.to_color() };
        for &(x1, y1, x2, y2) in &[
            (14.0, 15.0, 14.0, 88.0), (86.0, 15.0, 86.0, 88.0),
            (14.0, 88.0, 86.0, 88.0), (50.0, 15.0, 50.0, 88.0),
            (14.0, 52.0, 86.0, 52.0), (8.0, 15.0, 92.0, 15.0),
            (10.0, 12.5, 90.0, 12.5),
        ] {
            ctx.draw(&CanvasLine { x1, y1, x2, y2, color: frame_col });
        }

        // Desk Lamp (Left of sill: x=18..26)
        ctx.draw(&CanvasLine { x1: 19.0, y1: 15.0, x2: 24.0, y2: 15.0, color: pal.fg_muted2.to_color() });
        ctx.draw(&CanvasLine { x1: 21.5, y1: 15.0, x2: 20.5, y2: 25.0, color: pal.fg_muted2.to_color() });
        ctx.draw(&CanvasLine { x1: 20.5, y1: 25.0, x2: 25.0, y2: 28.5, color: pal.fg_muted2.to_color() });
        ctx.draw(&CanvasLine { x1: 22.5, y1: 29.0, x2: 27.5, y2: 27.0, color: pal.accent1.to_color() });
        if self.lamp_on {
            let mut glow = Vec::new();
            for r in 1..=6 {
                let fy = 26.0 - r as f64 * 1.7;
                let spread = r as f64 * 0.9;
                for k in 0..=4 {
                    let fx = 25.0 + (k as f64 - 2.0) * spread * 0.65;
                    glow.push((fx, fy));
                }
            }
            ctx.draw(&Points { coords: &glow, color: pal.ansi_yellow.to_color() });
        }

        // Steaming Coffee Mug (Right of sill: x=67..73)
        for &(x1, y1, x2, y2) in &[
            (67.5, 15.0, 72.5, 15.0), (67.5, 15.0, 67.5, 20.5),
            (72.5, 15.0, 72.5, 20.5), (67.5, 20.5, 72.5, 20.5),
            (72.5, 16.5, 74.2, 17.5), (74.2, 17.5, 72.5, 19.2),
        ] {
            ctx.draw(&CanvasLine { x1, y1, x2, y2, color: pal.accent3.to_color() });
        }
        let spts: Vec<(f64, f64)> = self.steam.iter().map(|s| (s.0, s.1)).collect();
        ctx.draw(&Points { coords: &spts, color: pal.fg_muted2.to_color() });

        // Small Potted Plant (Far right: x=79..84)
        ctx.draw(&CanvasLine { x1: 79.0, y1: 15.0, x2: 83.0, y2: 15.0, color: pal.accent2.to_color() });
        ctx.draw(&CanvasLine { x1: 78.5, y1: 19.5, x2: 83.5, y2: 19.5, color: pal.accent2.to_color() });
        ctx.draw(&CanvasLine { x1: 79.0, y1: 15.0, x2: 78.5, y2: 19.5, color: pal.accent2.to_color() });
        ctx.draw(&CanvasLine { x1: 83.0, y1: 15.0, x2: 83.5, y2: 19.5, color: pal.accent2.to_color() });
        let sway = (self.time * 1.4).sin() * (0.4 + audio.level as f64);
        for dx in [-2.2, 0.0, 2.2] {
            ctx.draw(&CanvasLine {
                x1: 81.0, y1: 19.5,
                x2: 81.0 + dx + sway, y2: 24.5 - dx.abs() * 0.4,
                color: pal.ansi_green.to_color(),
            });
        }
    }
}
