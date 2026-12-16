use crate::integrations::audio::AudioSnapshot;
use crate::theme::Palette;
use rand::Rng;
use ratatui::layout::Rect;
use ratatui::symbols::Marker;
use ratatui::widgets::canvas::{Canvas, Context, Line as CanvasLine, Points};
use ratatui::Frame;

struct Photon {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    band: u8,
    life: f64,
}

pub struct PrismScene {
    time: f64,
    mouse: Option<(f64, f64)>,
    photons: Vec<Photon>,
}

impl PrismScene {
    pub fn new() -> Self {
        Self {
            time: 0.0,
            mouse: None,
            photons: Vec::with_capacity(96),
        }
    }

    pub fn on_click(&mut self, _x: f64, _y: f64) {
        let mut rng = rand::thread_rng();
        for band in 0..6u8 {
            for _ in 0..5 {
                let spread = (band as f64 - 2.5) * 0.14 + rng.gen_range(-0.04..0.04);
                let spd = rng.gen_range(34.0..58.0);
                self.photons.push(Photon {
                    x: 56.0,
                    y: 52.0 + rng.gen_range(-2.5..2.5),
                    vx: spread.cos() * spd,
                    vy: spread.sin() * spd - 6.0,
                    band,
                    life: 1.6,
                });
            }
        }
    }

    pub fn update(&mut self, dt: f64, audio: &AudioSnapshot, mouse: Option<(f64, f64)>) {
        self.time += dt;
        self.mouse = mouse;
        let mut rng = rand::thread_rng();

        let (hx, hy, tilt) = self.beam_geometry();
        if rng.gen_bool(0.45) && self.photons.len() < 120 {
            let band = rng.gen_range(0..6u8);
            let disp = 0.095 + (audio.bass as f64) * 0.06;
            let ang = tilt - 0.20 - (band as f64 - 2.5) * disp;
            let spd = 28.0 + (audio.level as f64) * 26.0;
            let ex = hx + (50.0 - hx) * 0.9 + 5.0;
            let ey = hy - 1.5;
            self.photons.push(Photon {
                x: ex,
                y: ey,
                vx: ang.cos() * spd,
                vy: ang.sin() * spd,
                band,
                life: 1.4,
            });
        }

        for p in &mut self.photons {
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.life -= dt;
        }
        self.photons
            .retain(|p| p.life > 0.0 && (0.0..=100.0).contains(&p.x) && (0.0..=100.0).contains(&p.y));
    }

    fn beam_geometry(&self) -> (f64, f64, f64) {
        let (u, tilt) = if let Some((mx, my)) = self.mouse {
            let u = ((my - 32.0) / 36.0).clamp(0.22, 0.78);
            let t = ((my - 50.0) / 50.0) * 0.28 + ((mx - 50.0) / 100.0) * 0.12;
            (u, t)
        } else {
            let u = 0.52 + (self.time * 0.55).sin() * 0.16;
            let t = (self.time * 0.42).cos() * 0.14;
            (u, t)
        };
        let hx = 33.0 + u * 17.0;
        let hy = 35.0 + u * 37.0;
        (hx, hy, tilt)
    }

    pub fn draw_on(&self, ctx: &mut Context<'_>, pal: &Palette, audio: &AudioSnapshot) {
        let (ax, ay) = (50.0, 72.0);
        let (bx, by) = (33.0, 35.0);
        let (cx, cy) = (67.0, 35.0);

        let (hx, hy, tilt) = self.beam_geometry();
        let in_slope = tilt + 0.18;
        let src_x = 2.0;
        let src_y = (hy - in_slope.tan() * (hx - src_x)).clamp(10.0, 92.0);

        ctx.draw(&CanvasLine {
            x1: src_x,
            y1: src_y,
            x2: hx,
            y2: hy,
            color: pal.fg_main.to_color(),
        });
        ctx.draw(&CanvasLine {
            x1: src_x,
            y1: (src_y + 0.5).min(98.0),
            x2: hx,
            y2: hy + 0.3,
            color: pal.fg_muted2.to_color(),
        });

        let colors = [
            pal.ansi_red.to_color(),
            pal.ansi_yellow.to_color(),
            pal.ansi_green.to_color(),
            pal.ansi_cyan.to_color(),
            pal.accent1.to_color(),
            pal.ansi_magenta.to_color(),
        ];

        let disp = 0.095 + (audio.bass as f64) * 0.06;
        let right_u = ((hy - 35.0) / 37.0).clamp(0.18, 0.85);

        for (i, &col) in colors.iter().enumerate() {
            let frac = i as f64 - 2.5;
            let ex_u = (right_u - 0.12 - frac * 0.045).clamp(0.10, 0.90);
            let ex = 50.0 + (1.0 - ex_u) * 17.0;
            let ey = 35.0 + ex_u * 37.0;

            ctx.draw(&CanvasLine {
                x1: hx,
                y1: hy,
                x2: ex,
                y2: ey,
                color: pal.fg_muted1.to_color(),
            });

            let out_ang = tilt - 0.20 - frac * disp;
            let dx = out_ang.cos();
            let dy = out_ang.sin();
            let len = if dx > 0.05 { (99.0 - ex) / dx } else { 45.0 };
            let ox = (ex + dx * len).clamp(1.0, 99.0);
            let oy = (ey + dy * len).clamp(2.0, 98.0);
            ctx.draw(&CanvasLine {
                x1: ex,
                y1: ey,
                x2: ox,
                y2: oy,
                color: col,
            });
        }

        let mut buckets: [Vec<(f64, f64)>; 6] = Default::default();
        for p in &self.photons {
            buckets[(p.band as usize).min(5)].push((p.x, p.y));
        }
        for (i, pts) in buckets.iter().enumerate() {
            if !pts.is_empty() {
                ctx.draw(&Points {
                    coords: pts,
                    color: colors[i],
                });
            }
        }

        let pulse = audio.bass as f64 * 1.4;
        ctx.draw(&CanvasLine { x1: bx, y1: by, x2: ax, y2: ay + pulse, color: pal.accent2.to_color() });
        ctx.draw(&CanvasLine { x1: ax, y1: ay + pulse, x2: cx, y2: cy, color: pal.accent1.to_color() });
        ctx.draw(&CanvasLine { x1: cx, y1: cy, x2: bx, y2: by, color: pal.bg_elevated.to_color() });
        ctx.draw(&CanvasLine {
            x1: bx + 3.0,
            y1: by + 2.5,
            x2: ax,
            y2: ay - 3.5,
            color: pal.bg_elevated.to_color(),
        });
    }

    pub fn render(
        &self,
        frame: &mut Frame,
        area: Rect,
        pal: &Palette,
        audio: &AudioSnapshot,
        clock: Option<&str>,
    ) {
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
