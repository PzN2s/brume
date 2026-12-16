use crate::integrations::lyrics::TrackLyrics;
use crate::integrations::procs::AppPlanet;
use crate::integrations::sysinfo::SysMetrics;
use crate::integrations::weather::WeatherInfo;
use crate::scenes::SceneKind;
use crate::theme::Palette;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use ratatui::Frame;

fn audio_bars(level: f32) -> &'static str {
    if level > 0.60 { "▂▄▆█" } else if level > 0.30 { "▁▂▄▆" } else if level > 0.10 { "▁▂▃▁" } else if level > 0.015 { "▁▁▂▁" } else { "♪" }
}

#[allow(clippy::too_many_arguments)]
pub fn render_hud(
    frame: &mut Frame, area: Rect, pal: &Palette, active_scene: SceneKind, blend: Option<SceneKind>,
    auto_mode: bool, audio_mode: u8, studio_mode: bool, show_sys: bool, show_lyrics: bool,
    lyrics: &TrackLyrics, track_pos: f64, sand_el: Option<&str>, warp_mode: Option<&str>,
    orbit_sel: Option<&AppPlanet>, weather: &WeatherInfo, sys: &SysMetrics, track: &str,
    audio_lvl: f32, focus_status: Option<(&str, bool, u32)>, toast: Option<&str>,
) {
    if area.width < 32 || area.height < 6 { return; }
    let top_row = Rect { x: area.x + 1, y: area.y, width: area.width.saturating_sub(2), height: 1 };

    let mut left_spans = vec![Span::styled(" brume ", Style::default().bg(pal.accent1.to_color()).fg(pal.bg_deep.to_color()).add_modifier(Modifier::BOLD))];
    if studio_mode { left_spans.push(Span::styled(" studio", Style::default().fg(pal.accent3.to_color()))); }
    if auto_mode { left_spans.push(Span::styled(" auto", Style::default().fg(pal.accent2.to_color()))); }
    if audio_mode == 2 { left_spans.push(Span::styled(" ♪+", Style::default().fg(pal.accent3.to_color()))); }
    else if audio_mode == 0 { left_spans.push(Span::styled(" ♪×", Style::default().fg(pal.fg_muted1.to_color()))); }
    if let Some(b) = blend { left_spans.push(Span::styled(format!(" +{}", b.name()), Style::default().fg(pal.accent3.to_color()))); }

    let left_len: u16 = 7 + if studio_mode { 7 } else { 0 } + if auto_mode { 5 } else { 0 } + if audio_mode != 1 { 3 } else { 0 } + blend.map(|b| b.name().len() as u16 + 2).unwrap_or(0);
    let right_text = format!("{} · {}", weather.temp, weather.clock_hhmm);
    let side_w = left_len.max(right_text.chars().count() as u16).min(top_row.width / 3);
    let mid_avail = top_row.width.saturating_sub(side_w * 2);

    let mut center_spans = Vec::new();
    let compact = mid_avail < 86;
    for (idx, kind) in SceneKind::ALL.iter().enumerate() {
        if !compact && (idx == 4 || idx == 7 || idx == 10 || idx == 12 || idx == 16 || idx == 20) {
            center_spans.push(Span::styled("·", Style::default().fg(pal.bg_elevated.to_color())));
        }
        if *kind == active_scene {
            center_spans.push(Span::styled(format!(" {} {} ", kind.key_label(), kind.name()), Style::default().bg(pal.bg_card.to_color()).fg(pal.accent1.to_color()).add_modifier(Modifier::BOLD)));
        } else if !compact {
            center_spans.push(Span::styled(format!(" {} ", kind.key_label()), Style::default().fg(pal.fg_muted1.to_color())));
        }
    }

    let top_chunks = Layout::default().direction(Direction::Horizontal).constraints([Constraint::Length(side_w), Constraint::Min(0), Constraint::Length(side_w)]).split(top_row);
    frame.render_widget(Paragraph::new(Line::from(left_spans)), top_chunks[0]);
    frame.render_widget(Paragraph::new(Line::from(center_spans)).alignment(Alignment::Center), top_chunks[1]);
    frame.render_widget(Paragraph::new(Line::from(Span::styled(right_text, Style::default().fg(pal.fg_muted2.to_color()).add_modifier(Modifier::BOLD)))).alignment(Alignment::Right), top_chunks[2]);

    if show_lyrics && !studio_mode && active_scene != SceneKind::Stage && area.height >= 12 {
        let ly_rect = Rect { x: area.x + 2, y: area.y + area.height.saturating_sub(5), width: area.width.saturating_sub(4), height: 3 };
        let ly_lines = if !lyrics.synced.is_empty() {
            let mut cur = 0usize;
            for (i, l) in lyrics.synced.iter().enumerate() { if l.time_sec <= track_pos + 0.25 { cur = i; } else { break; } }
            let prev = if cur > 0 { lyrics.synced[cur - 1].text.as_str() } else { "" };
            let next = lyrics.synced.get(cur + 1).map(|l| l.text.as_str()).unwrap_or("");
            vec![
                Line::from(Span::styled(prev, Style::default().fg(pal.fg_muted1.to_color()))),
                Line::from(Span::styled(format!("♪ {}", lyrics.synced[cur].text), Style::default().fg(pal.accent1.to_color()).add_modifier(Modifier::BOLD))),
                Line::from(Span::styled(next, Style::default().fg(pal.fg_muted2.to_color()))),
            ]
        } else if !track.is_empty() {
            vec![Line::from(""), Line::from(Span::styled(format!("♪ {} (press y for stage)", track), Style::default().fg(pal.fg_muted2.to_color()))), Line::from("")]
        } else {
            vec![Line::from(""), Line::from(Span::styled("lyrics: waiting for music", Style::default().fg(pal.fg_muted1.to_color()))), Line::from("")]
        };
        frame.render_widget(Paragraph::new(ly_lines).alignment(Alignment::Center), ly_rect);
    }

    let bot_row = Rect { x: area.x + 1, y: area.y + area.height.saturating_sub(1), width: area.width.saturating_sub(2), height: 1 };
    let left_info = if let Some(msg) = toast {
        Line::from(Span::styled(format!(" {} ", msg), Style::default().bg(pal.bg_card.to_color()).fg(pal.accent1.to_color()).add_modifier(Modifier::BOLD)))
    } else if let Some(proc_item) = orbit_sel {
        Line::from(vec![
            Span::styled(format!(" {} ", proc_item.name), Style::default().bg(pal.bg_card.to_color()).fg(pal.accent1.to_color()).add_modifier(Modifier::BOLD)),
            Span::styled(format!(" cpu {:.1}% · ram {:.0}MB · k/r-click kill", proc_item.cpu_pct, proc_item.ram_mb), Style::default().fg(pal.fg_muted2.to_color())),
        ])
    } else if let Some(wm) = warp_mode {
        Line::from(Span::styled(format!("mode: {} (v/r-click switch · click boost)", wm), Style::default().fg(pal.accent1.to_color())))
    } else if active_scene == SceneKind::Lofi {
        Line::from(Span::styled("click glass rain · lamp (e) · mug steam · click cat", Style::default().fg(pal.accent1.to_color())))
    } else if active_scene == SceneKind::Sakura {
        Line::from(Span::styled("move wind · click push lantern · R sakura", Style::default().fg(pal.accent1.to_color())))
    } else if active_scene == SceneKind::Ferro {
        Line::from(Span::styled("move magnet · click pulse · E ferro", Style::default().fg(pal.accent1.to_color())))
    } else if active_scene == SceneKind::Koi {
        Line::from(Span::styled("move lure · click feed · r-click splash · F koi", Style::default().fg(pal.accent1.to_color())))
    } else if active_scene == SceneKind::Cosmos {
        Line::from(Span::styled("drag & release: slingshot planet · r/x reset · a audio", Style::default().fg(pal.accent1.to_color())))
    } else if show_sys {
        let mut s = format!("cpu {:.0}% · ram {:.1}/{:.0}G", sys.cpu_pct, sys.ram_used_gb, sys.ram_total_gb);
        if let Some(c) = sys.temp_c { s.push_str(&format!(" · {:.0}°C", c)); }
        if let Some(b) = sys.bat_pct { s.push_str(&format!(" · bat {}%", b)); }
        s.push_str(&format!(" · up {}", sys.uptime_str));
        Line::from(Span::styled(s, Style::default().fg(pal.accent2.to_color())))
    } else if let Some(el) = sand_el {
        Line::from(Span::styled(format!("element: {} (e/r-click switch · x clear)", el), Style::default().fg(pal.accent1.to_color())))
    } else if let Some((rem, running, sessions)) = focus_status {
        Line::from(vec![
            Span::styled(format!(" {} {} ", if running { "focus" } else { "paused" }, rem), Style::default().bg(pal.bg_card.to_color()).fg(pal.accent1.to_color()).add_modifier(Modifier::BOLD)),
            Span::styled(format!("  🌱 {} · (+/- min, r reset)", sessions), Style::default().fg(pal.fg_muted1.to_color())),
        ])
    } else if !track.is_empty() {
        Line::from(vec![
            Span::styled(format!(" {} ", audio_bars(audio_lvl)), Style::default().fg(pal.accent1.to_color()).add_modifier(Modifier::BOLD)),
            Span::styled(track.to_string(), Style::default().fg(pal.accent2.to_color())),
        ])
    } else if audio_lvl > 0.015 {
        Line::from(Span::styled(format!(" {} audio active", audio_bars(audio_lvl)), Style::default().fg(pal.accent2.to_color())))
    } else {
        Line::from(Span::styled(": cmd · D studio · y stage · L lofi · F koi · ? help", Style::default().fg(pal.fg_muted2.to_color())))
    };

    let hints_str = if bot_row.width >= 106 {
        ": cmd · D studio · a audio · b/B blend · y stage · c clock · n notes · S silq · ?"
    } else {
        ": cmd · D studio · ? help · q"
    };
    let hints_w = (hints_str.chars().count() as u16 + 1).min(bot_row.width / 2);
    let bot_chunks = Layout::default().direction(Direction::Horizontal).constraints([Constraint::Min(0), Constraint::Length(hints_w)]).split(bot_row);
    frame.render_widget(Paragraph::new(left_info), bot_chunks[0]);
    frame.render_widget(Paragraph::new(Line::from(Span::styled(hints_str, Style::default().fg(pal.fg_muted1.to_color())))).alignment(Alignment::Right), bot_chunks[1]);
}

pub fn render_help_popup(frame: &mut Frame, area: Rect, pal: &Palette) {
    if area.width < 52 || area.height < 18 { return; }
    let w = 64u16.min(area.width.saturating_sub(4));
    let h = 19u16.min(area.height.saturating_sub(2));
    let popup = Rect { x: area.x + (area.width.saturating_sub(w)) / 2, y: area.y + (area.height.saturating_sub(h)) / 2, width: w, height: h };
    frame.render_widget(Clear, popup);
    let mut lines = vec![Line::from("")];
    let rows = [
        ("1 rain / 2 flies", "rain + clock splash · moon & fireflies"),
        ("3 waves / 4 garden", "ocean waves · focus tree + persistent garden"),
        ("5 stars / 6 sand", "constellation · sand/water/ember (clock ledge)"),
        ("7 aurora / 8 pulse", "northern lights · cpu/ram/temp/net visualizer"),
        ("9 sonic / 0 jelly", "360° fft spectrum · bioluminescent jellyfish"),
        ("o orbit / w warp", "process solar (k kill) · 3d tunnel / lorenz"),
        ("i prism / s slime", "rehamprism beam · neural slime (r reseed)"),
        ("d flock / u chaos", "boids flock · 4 double pendulums (e/r reset)"),
        ("y stage / F koi", "lyrics + cat (v vis · j cat · k toast) · koi"),
        ("g cosmos / z net", "black hole slingshot · live net radar"),
        ("L lofi / R sakura", "rainy window + lamp · hanging lantern + petals"),
        ("E ferro / D studio", "magnetic ferrofluid · 4-panel studio"),
        (": / a / b / B / S", "cmd · audio-react · blend / off · open in silq"),
        ("l / c / t / n / p / h", "lyrics · clock · sys · notes · palette · hud"),
    ];
    for (k, desc) in rows {
        lines.push(Line::from(vec![
            Span::styled(format!("  {:<21} ", k), Style::default().fg(pal.accent1.to_color()).add_modifier(Modifier::BOLD)),
            Span::styled(desc, Style::default().fg(pal.fg_muted2.to_color())),
        ]));
    }
    let block = Block::default().borders(Borders::ALL).border_style(Style::default().fg(pal.accent1.to_color()))
        .style(Style::default().bg(pal.bg_bar.to_color()).fg(pal.fg_main.to_color()))
        .title(Line::from(Span::styled(" brume v1.0.0-stable · press ? or esc ", Style::default().fg(pal.accent1.to_color()).add_modifier(Modifier::BOLD))));
    frame.render_widget(Paragraph::new(lines).block(block), popup);
}
