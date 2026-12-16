use crate::integrations::audio::{AudioSnapshot, BANDS};
use crate::theme::Palette;
use ratatui::widgets::canvas::{Context, Points};

pub struct FerroScene {
    mouse: Option<(f64, f64)>,
    pulse: f64,
    time: f64,
}

impl FerroScene {
    pub fn new() -> Self {
        Self { mouse: None, pulse: 0.0, time: 0.0 }
    }

    pub fn on_click(&mut self, _x: f64, _y: f64) {
        self.pulse = 1.0;
    }

    pub fn update(&mut self, dt: f64, audio: &AudioSnapshot, mouse: Option<(f64, f64)>) {
        self.time += dt * (1.0 + audio.bass as f64 * 1.4);
        self.mouse = mouse;
        self.pulse = (self.pulse - dt * 1.6).max(0.0);
    }

    pub fn draw_on(&self, ctx: &mut Context<'_>, pal: &Palette, audio: &AudioSnapshot) {
        let base_r = 15.0 + (audio.bass as f64) * 5.0 + self.pulse * 4.0;
        let (m_ang, m_pull) = if let Some((mx, my)) = self.mouse {
            let dx = mx - 50.0;
            let dy = my - 50.0;
            let dist = (dx * dx + dy * dy).sqrt().max(4.0);
            let pull = (1.0 - ((dist - 12.0).max(0.0) / 48.0)).clamp(0.0, 1.0);
            (dy.atan2(dx), pull)
        } else {
            (self.time * 0.6, 0.35)
        };

        let mut outer = Vec::with_capacity(240);
        let mut mid = Vec::with_capacity(240);
        let mut inner = Vec::with_capacity(240);

        for i in 0..240 {
            let ang = (i as f64 / 240.0) * std::f64::consts::TAU;
            let b_idx = ((i * BANDS) / 240) % BANDS;
            let audio_mod = audio.bands[b_idx] as f64 * 7.5;

            let mut diff = ang - m_ang;
            while diff > std::f64::consts::PI { diff -= std::f64::consts::TAU; }
            while diff < -std::f64::consts::PI { diff += std::f64::consts::TAU; }

            let mag_env = (-diff * diff / 0.18).exp() * m_pull;
            let needle = (0.5 + 0.5 * (diff * 18.0 + self.time * 2.0).cos()).powf(2.2);
            let base_spike = (0.5 + 0.5 * (ang * 10.0 - self.time * 1.8).sin()).powf(2.0) * (2.2 + self.pulse * 8.0 + audio_mod);
            let mag_spike = mag_env * (12.0 + needle * 14.0);

            let r = (base_r + base_spike + mag_spike).clamp(8.0, 44.0);
            let px = (50.0 + ang.cos() * r).clamp(1.0, 99.0);
            let py = (50.0 + ang.sin() * (r * 0.86)).clamp(2.0, 98.0);
            outer.push((px, py));

            let r2 = r * 0.76;
            mid.push((50.0 + ang.cos() * r2, 50.0 + ang.sin() * (r2 * 0.86)));
            let r3 = r * 0.52;
            inner.push((50.0 + ang.cos() * r3, 50.0 + ang.sin() * (r3 * 0.86)));
        }

        ctx.draw(&Points { coords: &inner, color: pal.accent3.to_color() });
        ctx.draw(&Points { coords: &mid, color: pal.accent2.to_color() });
        ctx.draw(&Points { coords: &outer, color: pal.accent1.to_color() });

        // Magnetic field flux droplets pulled toward cursor magnet
        if let Some((mx, my)) = self.mouse {
            let mut flux = Vec::with_capacity(14);
            for k in 1..=10 {
                let t = k as f64 / 11.0;
                let jx = (self.time * 4.0 + k as f64).sin() * 1.1 * (1.0 - t);
                let jy = (self.time * 3.5 + k as f64).cos() * 1.1 * (1.0 - t);
                let fx = 50.0 + (mx - 50.0) * (0.35 + t * 0.62) + jx;
                let fy = 50.0 + (my - 50.0) * (0.35 + t * 0.62) + jy;
                if (1.0..=99.0).contains(&fx) && (2.0..=98.0).contains(&fy) {
                    flux.push((fx, fy));
                }
            }
            ctx.draw(&Points { coords: &flux, color: pal.fg_main.to_color() });
        }
    }
}
