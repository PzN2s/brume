use crate::integrations::audio::AudioSnapshot;
use crate::integrations::netinfo::NetSnap;
use crate::integrations::sysinfo::SysMetrics;
use crate::theme::Palette;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::canvas::{Context, Line as CanvasLine, Points};

pub struct NetScene {
    time: f64,
    pulse_phase: f64,
}

impl NetScene {
    pub fn new() -> Self {
        Self { time: 0.0, pulse_phase: 0.0 }
    }

    pub fn update(&mut self, dt: f64, sys: &SysMetrics) {
        self.time += dt;
        let traffic = ((sys.rx_kbps + sys.tx_kbps) / 256.0).clamp(0.15, 2.5);
        self.pulse_phase = (self.pulse_phase + dt * traffic).fract();
    }

    pub fn draw_on(&self, ctx: &mut Context<'_>, pal: &Palette, net: &NetSnap, sys: &SysMetrics, audio: &AudioSnapshot) {
        for r in [16.0, 29.0, 40.0] {
            let mut ring = Vec::with_capacity(48);
            for k in 0..48 {
                let a = (k as f64 / 48.0) * std::f64::consts::TAU;
                ring.push((50.0 + a.cos() * r, 50.0 + a.sin() * (r * 0.85)));
            }
            ctx.draw(&Points { coords: &ring, color: pal.bg_card.to_color() });
        }

        let sweep = self.time * 1.1;
        ctx.draw(&CanvasLine {
            x1: 50.0, y1: 50.0,
            x2: 50.0 + sweep.cos() * 40.0, y2: 50.0 + sweep.sin() * 34.0,
            color: pal.bg_elevated.to_color(),
        });

        let core_r = 3.2 + (audio.bass as f64) * 1.4;
        let mut core = Vec::new();
        for k in 0..16 {
            let a = (k as f64 / 16.0) * std::f64::consts::TAU;
            core.push((50.0 + a.cos() * core_r, 50.0 + a.sin() * (core_r * 0.85)));
        }
        ctx.draw(&Points { coords: &core, color: pal.accent1.to_color() });

        let n = net.nodes.len().max(1);
        let mut packets = Vec::new();
        let mut nodes_pts = Vec::new();
        for (i, node) in net.nodes.iter().enumerate() {
            let ang = (i as f64 / n as f64) * std::f64::consts::TAU + self.time * 0.08;
            let rad = if i % 2 == 0 { 26.0 } else { 37.0 };
            let nx = 50.0 + ang.cos() * rad;
            let ny = 50.0 + ang.sin() * (rad * 0.82);

            ctx.draw(&CanvasLine { x1: 50.0, y1: 50.0, x2: nx, y2: ny, color: pal.bg_elevated.to_color() });
            let t = (self.pulse_phase + i as f64 * 0.19).fract();
            packets.push((50.0 + (nx - 50.0) * t, 50.0 + (ny - 50.0) * t));
            nodes_pts.push((nx, ny));
            nodes_pts.push((nx + 0.5, ny));
            nodes_pts.push((nx, ny + 0.5));

            let txt = if node.count > 1 { format!("{} ({})", node.label, node.count) } else { format!("{} :{}", node.label, node.port) };
            let lx = (nx - txt.len() as f64 * 0.35).clamp(2.0, 84.0);
            let ly = (ny - 2.6).clamp(4.0, 95.0);
            ctx.print(lx, ly, Line::from(Span::styled(txt, Style::default().fg(pal.fg_muted2.to_color()).add_modifier(Modifier::BOLD))));
        }
        ctx.draw(&Points { coords: &nodes_pts, color: pal.accent2.to_color() });
        ctx.draw(&Points { coords: &packets, color: pal.accent3.to_color() });

        let rate = format!("{} · ↓{:.0}K ↑{:.0}K · {} links", sys.hostname, sys.rx_kbps, sys.tx_kbps, net.total_conns);
        ctx.print(36.0, 6.0, Line::from(Span::styled(rate, Style::default().fg(pal.accent1.to_color()))));
    }
}
