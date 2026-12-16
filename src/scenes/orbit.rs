use crate::integrations::audio::AudioSnapshot;
use crate::integrations::procs::{terminate_app, AppPlanet};
use crate::theme::Palette;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::symbols::Marker;
use ratatui::text::{Line, Span};
use ratatui::widgets::canvas::{Canvas, Context, Points};
use ratatui::Frame;

pub struct OrbitScene {
    time: f64,
    pub selected: usize,
    mouse: Option<(f64, f64)>,
}

impl OrbitScene {
    pub fn new() -> Self {
        Self {
            time: 0.0,
            selected: 0,
            mouse: None,
        }
    }

    pub fn move_sel(&mut self, delta: isize, len: usize) {
        if len == 0 {
            self.selected = 0;
            return;
        }
        let n = (self.selected as isize + delta).rem_euclid(len as isize);
        self.selected = n as usize;
    }

    fn planet_pos(&self, idx: usize, proc_item: &AppPlanet) -> (f64, f64, f64) {
        let r = 13.0 + (idx as f64) * 4.4;
        let speed = 0.22 + (proc_item.cpu_pct.min(100.0) * 0.009);
        let phase = (idx as f64) * 1.37;
        let ang = self.time * speed + phase;
        let px = 50.0 + ang.cos() * r;
        let py = 50.0 + ang.sin() * (r * 0.84);
        let size = (1.6 + (proc_item.ram_mb / 500.0).sqrt() * 1.4).clamp(1.6, 4.5);
        (px, py, size)
    }

    pub fn update(&mut self, dt: f64, procs: &[AppPlanet], mouse: Option<(f64, f64)>) {
        self.time += dt;
        self.mouse = mouse;
        if !procs.is_empty() && self.selected >= procs.len() {
            self.selected = procs.len() - 1;
        }
        if let Some((mx, my)) = mouse {
            let mut best = None;
            let mut best_d = 9.0f64;
            for (i, p) in procs.iter().enumerate() {
                let (px, py, _) = self.planet_pos(i, p);
                let d = ((px - mx).powi(2) + (py - my).powi(2)).sqrt();
                if d < best_d {
                    best_d = d;
                    best = Some(i);
                }
            }
            if let Some(i) = best {
                self.selected = i;
            }
        }
    }

    pub fn kill_selected(&self, procs: &[AppPlanet]) -> Option<String> {
        let p = procs.get(self.selected)?;
        terminate_app(&p.pids);
        Some(p.name.clone())
    }

    pub fn draw_on(&self, ctx: &mut Context<'_>, pal: &Palette, procs: &[AppPlanet], audio: &AudioSnapshot) {
        // Central Kernel Core
        let sun_r = 4.2 + (audio.bass as f64) * 1.8 + (self.time * 2.2).sin() * 0.35;
        let mut sun_pts = Vec::new();
        for iy in -8..=8 {
            for ix in -8..=8 {
                let px = 50.0 + ix as f64 * 0.55;
                let py = 50.0 + iy as f64 * 0.55;
                if ((px - 50.0).powi(2) + (py - 50.0).powi(2)).sqrt() <= sun_r {
                    sun_pts.push((px, py));
                }
            }
        }
        ctx.draw(&Points {
            coords: &sun_pts,
            color: pal.accent1.to_color(),
        });

        for (i, proc_item) in procs.iter().enumerate() {
            let orbit_r = 13.0 + (i as f64) * 4.4;
            let is_sel = i == self.selected;

            // Orbit ring
            let mut ring = Vec::with_capacity(48);
            for k in 0..48 {
                let a = (k as f64 / 48.0) * std::f64::consts::TAU;
                let ox = 50.0 + a.cos() * orbit_r;
                let oy = 50.0 + a.sin() * (orbit_r * 0.84);
                if (1.0..=99.0).contains(&ox) && (3.0..=97.0).contains(&oy) {
                    ring.push((ox, oy));
                }
            }
            ctx.draw(&Points {
                coords: &ring,
                color: if is_sel {
                    pal.bg_elevated.to_color()
                } else {
                    pal.bg_card.to_color()
                },
            });

            let (px, py, size) = self.planet_pos(i, proc_item);
            let mut body = Vec::new();
            let steps = (size * 2.2).ceil() as isize;
            for iy in -steps..=steps {
                for ix in -steps..=steps {
                    let dx = ix as f64 * 0.5;
                    let dy = iy as f64 * 0.5;
                    if (dx * dx + dy * dy).sqrt() <= size {
                        let bx = px + dx;
                        let by = py + dy;
                        if (1.0..=99.0).contains(&bx) && (3.0..=97.0).contains(&by) {
                            body.push((bx, by));
                        }
                    }
                }
            }
            let pcol = if is_sel {
                pal.accent1.to_color()
            } else if i % 2 == 0 {
                pal.accent2.to_color()
            } else {
                pal.accent3.to_color()
            };
            ctx.draw(&Points { coords: &body, color: pcol });

            if is_sel {
                let mut halo = Vec::with_capacity(18);
                for k in 0..18 {
                    let a = (k as f64 / 18.0) * std::f64::consts::TAU;
                    halo.push((px + a.cos() * (size + 1.8), py + a.sin() * (size + 1.8)));
                }
                ctx.draw(&Points {
                    coords: &halo,
                    color: pal.fg_main.to_color(),
                });
            }

            let lbl_y = (py - size - 2.2).clamp(4.0, 95.0);
            let lbl_x = (px - (proc_item.name.len() as f64 * 0.4)).clamp(2.0, 86.0);
            let lbl_style = if is_sel {
                Style::default()
                    .fg(pal.fg_main.to_color())
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(pal.fg_muted2.to_color())
            };
            ctx.print(lbl_x, lbl_y, Line::from(Span::styled(proc_item.name.clone(), lbl_style)));
        }
    }

    pub fn render(
        &self,
        frame: &mut Frame,
        area: Rect,
        pal: &Palette,
        procs: &[AppPlanet],
        audio: &AudioSnapshot,
        clock: Option<&str>,
    ) {
        let canvas = Canvas::default()
            .background_color(pal.bg_deep.to_color())
            .marker(Marker::Braille)
            .x_bounds([0.0, 100.0])
            .y_bounds([0.0, 100.0])
            .paint(|ctx| {
                self.draw_on(ctx, pal, procs, audio);
                if let Some(hhmm) = clock {
                    crate::ui::clock::draw_canvas_clock(ctx, pal, hhmm, self.time);
                }
            });
        frame.render_widget(canvas, area);
    }
}
