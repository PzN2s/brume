use crate::integrations::audio::{AudioSnapshot, BANDS};
use crate::theme::Palette;
use ratatui::layout::Rect;
use ratatui::symbols::Marker;
use ratatui::widgets::canvas::{Context, Canvas, Line as CanvasLine, Points};
use ratatui::Frame;

const RAYS: usize = BANDS * 2;

pub struct SonicScene {
    peaks: [f64; RAYS],
    peak_vel: [f64; RAYS],
    shockwaves: Vec<f64>,
    mouse: Option<(f64, f64)>,
    time: f64,
}

impl SonicScene {
    pub fn new() -> Self {
        Self {
            peaks: [0.0; RAYS],
            peak_vel: [0.0; RAYS],
            shockwaves: Vec::new(),
            mouse: None,
            time: 0.0,
        }
    }

    pub fn on_click(&mut self, _x: f64, _y: f64) {
        self.shockwaves.push(0.0);
    }

    pub fn update(&mut self, dt: f64, audio: &AudioSnapshot, mouse: Option<(f64, f64)>) {
        self.time += dt;
        self.mouse = mouse;

        for i in 0..RAYS {
            let b_idx = if i < BANDS { i } else { RAYS - 1 - i };
            let live = audio.bands[b_idx] as f64;
            let idle = if audio.level < 0.015 {
                ((self.time * 1.6 + i as f64 * 0.28).sin() * 0.5 + 0.5) * 0.14
            } else {
                0.0
            };
            let target = (live + idle).clamp(0.0, 1.0);
            if target > self.peaks[i] {
                self.peaks[i] = target;
                self.peak_vel[i] = 0.0;
            } else {
                self.peak_vel[i] += dt * 1.15;
                self.peaks[i] = (self.peaks[i] - self.peak_vel[i] * dt).max(target);
            }
        }

        for s in &mut self.shockwaves {
            *s += dt;
        }
        self.shockwaves.retain(|&s| s < 1.3);
    }

    pub fn draw_on(&self, ctx: &mut Context<'_>, pal: &Palette, audio: &AudioSnapshot) {
                let (tilt_x, tilt_y) = if let Some((mx, my)) = self.mouse {
                    (((mx - 50.0) / 50.0) * 0.35, ((my - 50.0) / 50.0) * 0.35)
                } else {
                    (0.0, 0.0)
                };

                let cx = 50.0 + tilt_x * 6.0;
                let cy = 50.0 + tilt_y * 6.0;
                let squash_x = 1.0 - tilt_x.abs() * 0.25;
                let squash_y = 1.0 - tilt_y.abs() * 0.25;

                let bass_r = 13.0 + (audio.bass as f64) * 9.5 + (self.time * 2.0).sin() * 0.6;

                // Inner pulsing bass halo ring
                let mut core_pts = Vec::with_capacity(48);
                let mut mid_pts = Vec::with_capacity(48);
                for i in 0..48 {
                    let a = (i as f64 / 48.0) * std::f64::consts::TAU + self.time * 0.25;
                    core_pts.push((
                        cx + a.cos() * (bass_r * 0.62) * squash_x,
                        cy + a.sin() * (bass_r * 0.62) * squash_y,
                    ));
                    mid_pts.push((
                        cx + a.cos() * bass_r * squash_x,
                        cy + a.sin() * bass_r * squash_y,
                    ));
                }
                ctx.draw(&Points {
                    coords: &core_pts,
                    color: pal.accent2.to_color(),
                });
                ctx.draw(&Points {
                    coords: &mid_pts,
                    color: pal.accent1.to_color(),
                });

                // 360-degree radial FFT spectrum rays + falling peak sparks
                let mut peak_pts = Vec::with_capacity(RAYS);
                for i in 0..RAYS {
                    let b_idx = if i < BANDS { i } else { RAYS - 1 - i };
                    let val = (audio.bands[b_idx] as f64)
                        + if audio.level < 0.015 {
                            ((self.time * 1.6 + i as f64 * 0.28).sin() * 0.5 + 0.5) * 0.14
                        } else {
                            0.0
                        };

                    let ang = (i as f64 / RAYS as f64) * std::f64::consts::TAU - std::f64::consts::FRAC_PI_2;
                    let r0 = bass_r + 1.2;
                    let r1 = r0 + val.clamp(0.02, 1.0) * 26.0;
                    let rp = r0 + self.peaks[i].clamp(0.03, 1.0) * 26.0 + 1.5;

                    let x1 = cx + ang.cos() * r0 * squash_x;
                    let y1 = cy + ang.sin() * r0 * squash_y;
                    let x2 = (cx + ang.cos() * r1 * squash_x).clamp(1.0, 99.0);
                    let y2 = (cy + ang.sin() * r1 * squash_y).clamp(1.0, 99.0);

                    let col = if val > 0.55 {
                        pal.accent3.to_color()
                    } else if val > 0.22 {
                        pal.accent1.to_color()
                    } else {
                        pal.accent2.to_color()
                    };
                    ctx.draw(&CanvasLine { x1, y1, x2, y2, color: col });

                    let px = cx + ang.cos() * rp * squash_x;
                    let py = cy + ang.sin() * rp * squash_y;
                    if (1.0..=99.0).contains(&px) && (1.0..=99.0).contains(&py) {
                        peak_pts.push((px, py));
                    }
                }
                ctx.draw(&Points {
                    coords: &peak_pts,
                    color: pal.accent3.to_color(),
                });

                // Expanding shockwaves on click
                let mut sw_pts = Vec::new();
                for &age in &self.shockwaves {
                    let rad = bass_r + age * 36.0;
                    for k in 0..36 {
                        let a = (k as f64 / 36.0) * std::f64::consts::TAU;
                        let px = cx + a.cos() * rad * squash_x;
                        let py = cy + a.sin() * rad * squash_y;
                        if (1.0..=99.0).contains(&px) && (1.0..=99.0).contains(&py) {
                            sw_pts.push((px, py));
                        }
                    }
                }
                ctx.draw(&Points {
                    coords: &sw_pts,
                    color: pal.fg_main.to_color(),
                });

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
