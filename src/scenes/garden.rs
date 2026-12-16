use crate::theme::Palette;
use rand::Rng;
use ratatui::layout::Rect;
use ratatui::symbols::Marker;
use ratatui::widgets::canvas::{Canvas, Context, Line as CanvasLine, Points};
use ratatui::Frame;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

struct Petal {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
}

#[derive(Serialize, Deserialize, Default)]
struct GardenStats {
    sessions: u32,
    total_minutes: u32,
}

fn stats_path() -> PathBuf {
    let base = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join(".local/share/brume");
    let _ = fs::create_dir_all(&dir);
    dir.join("garden.json")
}

pub struct GardenScene {
    pub focus_running: bool,
    pub focus_started: bool,
    pub focus_elapsed: f64,
    pub focus_duration: f64,
    pub sessions: u32,
    pub total_minutes: u32,
    just_completed: bool,
    time: f64,
    petals: Vec<Petal>,
}

impl GardenScene {
    pub fn new() -> Self {
        let stats: GardenStats = fs::read_to_string(stats_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();

        Self {
            focus_running: false,
            focus_started: false,
            focus_elapsed: 0.0,
            focus_duration: 25.0 * 60.0,
            sessions: stats.sessions,
            total_minutes: stats.total_minutes,
            just_completed: false,
            time: 0.0,
            petals: Vec::new(),
        }
    }

    fn save_stats(&self) {
        let st = GardenStats {
            sessions: self.sessions,
            total_minutes: self.total_minutes,
        };
        if let Ok(json) = serde_json::to_string_pretty(&st) {
            let _ = fs::write(stats_path(), json);
        }
    }

    pub fn toggle_focus(&mut self) {
        self.focus_started = true;
        self.focus_running = !self.focus_running;
    }

    pub fn start_with_minutes(&mut self, mins: u32) {
        self.focus_duration = (mins.clamp(1, 180) as f64) * 60.0;
        self.focus_elapsed = 0.0;
        self.focus_started = true;
        self.focus_running = true;
        self.just_completed = false;
    }

    pub fn reset_focus(&mut self) {
        self.focus_running = false;
        self.focus_started = false;
        self.focus_elapsed = 0.0;
        self.just_completed = false;
    }

    pub fn adjust_minutes(&mut self, delta: i32) {
        let mins = (self.focus_duration / 60.0).round() as i32 + delta;
        self.focus_duration = (mins.clamp(5, 90) as f64) * 60.0;
    }

    pub fn take_completed(&mut self) -> bool {
        if self.just_completed {
            self.just_completed = false;
            self.sessions = self.sessions.saturating_add(1);
            let mins = (self.focus_duration / 60.0).round() as u32;
            self.total_minutes = self.total_minutes.saturating_add(mins);
            self.save_stats();
            true
        } else {
            false
        }
    }

    pub fn progress(&self) -> f64 {
        if !self.focus_started {
            0.82
        } else {
            (self.focus_elapsed / self.focus_duration.max(1.0)).clamp(0.04, 1.0)
        }
    }

    pub fn remaining_text(&self) -> String {
        let rem = (self.focus_duration - self.focus_elapsed).max(0.0).ceil() as u64;
        let m = rem / 60;
        let s = rem % 60;
        format!("{:02}:{:02}", m, s)
    }

    pub fn on_click(&mut self, x: f64, y: f64) {
        let mut rng = rand::thread_rng();
        for _ in 0..14 {
            self.petals.push(Petal {
                x: x + rng.gen_range(-4.0..4.0),
                y: y + rng.gen_range(-2.0..4.0),
                vx: rng.gen_range(-8.0..8.0),
                vy: rng.gen_range(-4.0..5.0),
                life: 3.5,
            });
        }
    }

    pub fn update(&mut self, dt: f64, _audio: f32, _mouse: Option<(f64, f64)>) {
        self.time += dt;
        if self.focus_running {
            self.focus_elapsed = (self.focus_elapsed + dt).min(self.focus_duration);
            if self.focus_elapsed >= self.focus_duration {
                self.focus_running = false;
                self.just_completed = true;
                let mut rng = rand::thread_rng();
                for _ in 0..28 {
                    self.petals.push(Petal {
                        x: 50.0 + rng.gen_range(-18.0..18.0),
                        y: 62.0 + rng.gen_range(-8.0..12.0),
                        vx: rng.gen_range(-9.0..9.0),
                        vy: rng.gen_range(-2.0..6.0),
                        life: 4.5,
                    });
                }
            }
        }
        for p in &mut self.petals {
            p.x += (p.vx + (self.time * 2.0 + p.y * 0.2).sin() * 3.0) * dt;
            p.y += (p.vy - 4.5) * dt;
            p.life -= dt;
        }
        self.petals.retain(|p| p.life > 0.0 && p.y > 2.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn collect_branch(
        x: f64,
        y: f64,
        angle: f64,
        len: f64,
        depth: u8,
        growth: f64,
        time: f64,
        audio: f32,
        branches: &mut Vec<(f64, f64, f64, f64, u8)>,
        blossoms: &mut Vec<(f64, f64, u8)>,
    ) {
        if (depth as f64) >= growth || depth > 6 {
            return;
        }
        let frac = (growth - depth as f64).clamp(0.0, 1.0);
        let sway = (time * 1.3 + depth as f64 * 0.7).sin() * (0.025 + audio as f64 * 0.04) * (depth as f64);
        let ang = angle + sway;
        let nx = x + ang.cos() * len * frac;
        let ny = y + ang.sin() * len * frac;
        branches.push((x, y, nx, ny, depth));

        if depth >= 3 && frac > 0.65 {
            blossoms.push((nx, ny, depth));
        }

        if frac > 0.45 {
            let spread = 0.42;
            Self::collect_branch(nx, ny, ang - spread, len * 0.74, depth + 1, growth, time, audio, branches, blossoms);
            Self::collect_branch(nx, ny, ang + spread, len * 0.74, depth + 1, growth, time, audio, branches, blossoms);
        }
    }

    pub fn draw_on(&self, ctx: &mut Context<'_>, pal: &Palette, audio: f32) {
        let prog = self.progress();
        let growth = prog * 6.2;

        if self.focus_running {
            let mut halo = Vec::with_capacity(28);
            let r = 10.0 + (self.time * 2.0).sin() * 0.8;
            for i in 0..28 {
                let a = (i as f64 / 28.0) * std::f64::consts::TAU;
                halo.push((50.0 + a.cos() * r, 82.0 + a.sin() * (r * 0.65)));
            }
            ctx.draw(&Points {
                coords: &halo,
                color: pal.bg_elevated.to_color(),
            });
        }

        ctx.draw(&CanvasLine {
            x1: 16.0,
            y1: 5.0,
            x2: 84.0,
            y2: 5.0,
            color: pal.bg_elevated.to_color(),
        });

        let shown = self.sessions.min(18) as usize;
        if shown > 0 {
            let mut f_heads = Vec::with_capacity(shown);
            for i in 0..shown {
                let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                let step = (i / 2 + 1) as f64;
                let fx = (50.0 + side * (4.5 + step * 3.1)).clamp(17.0, 83.0);
                let sway = (self.time * 1.8 + i as f64 * 0.9).sin() * 0.6;
                let fy = 7.4 + (i % 3) as f64 * 0.9;
                ctx.draw(&CanvasLine {
                    x1: fx,
                    y1: 5.0,
                    x2: fx + sway,
                    y2: fy,
                    color: pal.ansi_green.to_color(),
                });
                f_heads.push((fx + sway, fy));
            }
            ctx.draw(&Points {
                coords: &f_heads,
                color: pal.accent3.to_color(),
            });
        }

        let mut branches = Vec::new();
        let mut blossoms = Vec::new();
        Self::collect_branch(
            50.0,
            5.0,
            std::f64::consts::FRAC_PI_2,
            22.0,
            0,
            growth,
            self.time,
            audio,
            &mut branches,
            &mut blossoms,
        );

        for (x1, y1, x2, y2, depth) in branches {
            let col = if depth <= 1 {
                pal.fg_muted2.to_color()
            } else if depth <= 3 {
                pal.accent2.to_color()
            } else {
                pal.accent1.to_color()
            };
            ctx.draw(&CanvasLine { x1, y1, x2, y2, color: col });
        }

        let mut b1 = Vec::new();
        let mut b2 = Vec::new();
        for (bx, by, d) in blossoms {
            if d % 2 == 0 {
                b1.push((bx, by));
            } else {
                b2.push((bx, by));
            }
        }
        ctx.draw(&Points { coords: &b1, color: pal.accent1.to_color() });
        ctx.draw(&Points { coords: &b2, color: pal.accent3.to_color() });

        let petal_pts: Vec<(f64, f64)> = self.petals.iter().map(|p| (p.x, p.y)).collect();
        ctx.draw(&Points { coords: &petal_pts, color: pal.accent2.to_color() });
    }

    pub fn render(&self, frame: &mut Frame, area: Rect, pal: &Palette, audio: f32, clock: Option<&str>) {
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
