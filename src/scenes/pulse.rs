use crate::integrations::sysinfo::SysMetrics;
use crate::theme::Palette;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::symbols::Marker;
use ratatui::text::{Line, Span};
use ratatui::widgets::canvas::{Canvas, Context, Line as CanvasLine, Points};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

pub struct PulseScene {
    time: f64,
    ripples: Vec<(f64, f64, f64)>,
}

impl PulseScene {
    pub fn new() -> Self {
        Self {
            time: 0.0,
            ripples: Vec::new(),
        }
    }

    pub fn on_click(&mut self, x: f64, y: f64) {
        self.ripples.push((x, y, 0.0));
    }

    pub fn update(&mut self, dt: f64) {
        self.time += dt;
        for r in &mut self.ripples {
            r.2 += dt;
        }
        self.ripples.retain(|r| r.2 < 1.2);
    }

    fn push_ring(
        cx: f64,
        cy: f64,
        rad: f64,
        pct: f64,
        track: &mut Vec<(f64, f64)>,
        arc: &mut Vec<(f64, f64)>,
    ) {
        let steps = 48usize;
        let fill_steps = ((pct.clamp(0.0, 100.0) / 100.0) * steps as f64).round() as usize;
        for i in 0..steps {
            let ang = std::f64::consts::FRAC_PI_2 - (i as f64 / steps as f64) * std::f64::consts::TAU;
            let px = cx + ang.cos() * rad;
            let py = cy + ang.sin() * (rad * 1.15);
            if i < fill_steps {
                arc.push((px, py));
            } else {
                track.push((px, py));
            }
        }
    }

    pub fn draw_on(&self, ctx: &mut Context<'_>, pal: &Palette, sys: &SysMetrics, audio: f32) {
        let temp_pct = sys
            .temp_c
            .map(|c| ((c - 20.0) / 75.0 * 100.0).clamp(5.0, 100.0))
            .unwrap_or_else(|| sys.bat_pct.map(|b| b as f64).unwrap_or(40.0));

                // Grid horizon lines
                for gy in [15.0, 28.0, 41.0] {
                    ctx.draw(&CanvasLine {
                        x1: 6.0,
                        y1: gy,
                        x2: 94.0,
                        y2: gy,
                        color: pal.bg_card.to_color(),
                    });
                }

                // 3 Radial Rings in upper canvas
                let mut tracks = Vec::new();
                let mut arc_cpu = Vec::new();
                let mut arc_ram = Vec::new();
                let mut arc_th = Vec::new();

                Self::push_ring(24.0, 68.0, 10.5, sys.cpu_pct, &mut tracks, &mut arc_cpu);
                Self::push_ring(50.0, 68.0, 10.5, sys.ram_pct, &mut tracks, &mut arc_ram);
                Self::push_ring(76.0, 68.0, 10.5, temp_pct, &mut tracks, &mut arc_th);

                ctx.draw(&Points {
                    coords: &tracks,
                    color: pal.bg_elevated.to_color(),
                });
                ctx.draw(&Points {
                    coords: &arc_cpu,
                    color: pal.accent1.to_color(),
                });
                ctx.draw(&Points {
                    coords: &arc_ram,
                    color: pal.accent2.to_color(),
                });
                ctx.draw(&Points {
                    coords: &arc_th,
                    color: pal.accent3.to_color(),
                });

                // Scrolling CPU + Network waveforms
                let n_cpu = sys.cpu_hist.len().max(2);
                for i in 0..(n_cpu - 1) {
                    let x1 = 6.0 + (i as f64 / (n_cpu - 1) as f64) * 88.0;
                    let x2 = 6.0 + ((i + 1) as f64 / (n_cpu - 1) as f64) * 88.0;
                    let y1 = 15.0 + (sys.cpu_hist[i] / 100.0) * (25.0 + audio as f64 * 4.0);
                    let y2 = 15.0 + (sys.cpu_hist[i + 1] / 100.0) * (25.0 + audio as f64 * 4.0);
                    ctx.draw(&CanvasLine {
                        x1,
                        y1,
                        x2,
                        y2,
                        color: pal.accent1.to_color(),
                    });
                }

                let n_net = sys.net_hist.len().max(2);
                for i in 0..(n_net - 1) {
                    let x1 = 6.0 + (i as f64 / (n_net - 1) as f64) * 88.0;
                    let x2 = 6.0 + ((i + 1) as f64 / (n_net - 1) as f64) * 88.0;
                    let y1 = 15.0 + (sys.net_hist[i] / 100.0) * 18.0;
                    let y2 = 15.0 + (sys.net_hist[i + 1] / 100.0) * 18.0;
                    ctx.draw(&CanvasLine {
                        x1,
                        y1,
                        x2,
                        y2,
                        color: pal.accent2.to_color(),
                    });
                }

                // Ripples
                let mut r_pts = Vec::new();
                for &(rx, ry, age) in &self.ripples {
                    let rad = age * 18.0;
                    for k in 0..20 {
                        let a = (k as f64 / 20.0) * std::f64::consts::TAU;
                        r_pts.push((rx + a.cos() * rad, ry + a.sin() * rad));
                    }
                }
                ctx.draw(&Points {
                    coords: &r_pts,
                    color: pal.accent3.to_color(),
                });

    }

    pub fn render(
        &self,
        frame: &mut Frame,
        area: Rect,
        pal: &Palette,
        sys: &SysMetrics,
        audio: f32,
        clock: Option<&str>,
    ) {
        let _temp_pct = sys
            .temp_c
            .map(|c| ((c - 20.0) / 75.0 * 100.0).clamp(5.0, 100.0))
            .unwrap_or_else(|| sys.bat_pct.map(|b| b as f64).unwrap_or(40.0));

        let canvas = Canvas::default()
            .background_color(pal.bg_deep.to_color())
            .marker(Marker::Braille)
            .x_bounds([0.0, 100.0])
            .y_bounds([0.0, 100.0])
            .paint(|ctx| {
                self.draw_on(ctx, pal, sys, audio);
                if let Some(hhmm) = clock {
                    crate::ui::clock::draw_canvas_clock(ctx, pal, hhmm, self.time);
                }
            });
        frame.render_widget(canvas, area);

        if area.width >= 44 && area.height >= 12 {
            let cy = area.y + (area.height as f64 * 0.32).round() as u16;
            let centers = [0.24f64, 0.50, 0.76];
            let bw = 18u16.min(area.width / 4);

            let third_label = if let Some(c) = sys.temp_c {
                format!("temp {:.0}°C", c)
            } else if let Some(b) = sys.bat_pct {
                format!("bat {}%", b)
            } else {
                "temp --".to_string()
            };

            let labels = [
                (format!("cpu {:.0}%", sys.cpu_pct), pal.accent1.to_color()),
                (
                    format!("ram {:.1}/{:.0}G", sys.ram_used_gb, sys.ram_total_gb),
                    pal.accent2.to_color(),
                ),
                (third_label, pal.accent3.to_color()),
            ];

            for (i, (txt, col)) in labels.iter().enumerate() {
                let cx_abs = area.x + (area.width as f64 * centers[i]).round() as u16;
                let bx = cx_abs.saturating_sub(bw / 2).min(area.x + area.width.saturating_sub(bw));
                let r = Rect {
                    x: bx,
                    y: cy,
                    width: bw,
                    height: 1,
                };
                frame.render_widget(
                    Paragraph::new(Line::from(Span::styled(
                        txt.clone(),
                        Style::default().fg(*col).add_modifier(Modifier::BOLD),
                    )))
                    .alignment(Alignment::Center),
                    r,
                );
            }

            let info_y = area.y + area.height.saturating_sub(3);
            let sys_line = format!(
                "{} · linux {} · up {} · ↓ {:.0}K/s ↑ {:.0}K/s",
                sys.hostname, sys.kernel, sys.uptime_str, sys.rx_kbps, sys.tx_kbps
            );
            frame.render_widget(
                Paragraph::new(Line::from(Span::styled(
                    sys_line,
                    Style::default().fg(pal.fg_muted2.to_color()),
                )))
                .alignment(Alignment::Center),
                Rect {
                    x: area.x + 1,
                    y: info_y,
                    width: area.width.saturating_sub(2),
                    height: 1,
                },
            );
        }
    }
}
