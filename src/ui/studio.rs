use crate::integrations::audio::{AudioSnapshot, TrackInfo};
use crate::integrations::lyrics::TrackLyrics;
use crate::integrations::netinfo::NetSnap;
use crate::integrations::notes::NotesPad;
use crate::integrations::procs::AppPlanet;
use crate::integrations::sysinfo::SysMetrics;
use crate::integrations::weather::WeatherInfo;
use crate::scenes::SceneEngine;
use crate::theme::Palette;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
use ratatui::Frame;

#[allow(clippy::too_many_arguments)]
pub fn render_studio(
    frame: &mut Frame, area: Rect, pal: &Palette, engine: &SceneEngine, audio: &AudioSnapshot,
    sys: &SysMetrics, procs: &[AppPlanet], net: &NetSnap, weather: &WeatherInfo,
    track: &TrackInfo, lyrics: &TrackLyrics, pos_sec: f64, notes: &NotesPad, clock: Option<&str>,
) {
    if area.width < 58 || area.height < 14 {
        engine.render(frame, area, pal, audio, sys, procs, net, clock);
        return;
    }
    let work = Rect { x: area.x, y: area.y + 1, width: area.width, height: area.height.saturating_sub(2) };
    let cols = Layout::default().direction(Direction::Horizontal).constraints([Constraint::Percentage(56), Constraint::Percentage(44)]).split(work);
    engine.render(frame, cols[0], pal, audio, sys, procs, net, clock);

    let panels = Layout::default().direction(Direction::Vertical).constraints([Constraint::Percentage(28), Constraint::Percentage(42), Constraint::Percentage(30)]).split(cols[1]);

    let mut sys_lines = vec![
        Line::from(vec![
            Span::styled(format!("{} ", sys.hostname), Style::default().fg(pal.accent1.to_color()).add_modifier(Modifier::BOLD)),
            Span::styled(format!("· {} · {}", weather.temp, weather.clock_hhmm), Style::default().fg(pal.fg_main.to_color())),
        ]),
        Line::from(Span::styled(format!("cpu {:>4.0}%  ·  ram {:.1}/{:.0}G", sys.cpu_pct, sys.ram_used_gb, sys.ram_total_gb), Style::default().fg(pal.accent2.to_color()))),
        Line::from(Span::styled(format!("net ↓{:.0}K ↑{:.0}K · {} links", sys.rx_kbps, sys.tx_kbps, net.total_conns), Style::default().fg(pal.fg_muted2.to_color()))),
    ];
    let mut extra = format!("up {}", sys.uptime_str);
    if let Some(c) = sys.temp_c { extra.push_str(&format!(" · {:.0}°C", c)); }
    if let Some(b) = sys.bat_pct { extra.push_str(&format!(" · bat {}%", b)); }
    sys_lines.push(Line::from(Span::styled(extra, Style::default().fg(pal.fg_muted1.to_color()))));
    let b_sys = Block::default().borders(Borders::ALL).border_style(Style::default().fg(pal.bg_elevated.to_color()))
        .style(Style::default().bg(pal.bg_deep.to_color())).title(Span::styled(" system ", Style::default().fg(pal.accent1.to_color()).add_modifier(Modifier::BOLD)));
    frame.render_widget(Paragraph::new(sys_lines).block(b_sys), panels[0]);

    let mut mlines = Vec::new();
    let title = if track.title.is_empty() { "no music playing".into() } else { format!("♪ {} - {}", track.artist, track.title) };
    mlines.push(Line::from(Span::styled(title, Style::default().fg(pal.accent1.to_color()).add_modifier(Modifier::BOLD))));
    let avail = panels[1].height.saturating_sub(4) as usize;
    if !lyrics.synced.is_empty() {
        let mut cur = 0usize;
        for (i, l) in lyrics.synced.iter().enumerate() { if l.time_sec <= pos_sec + 0.25 { cur = i; } else { break; } }
        let start = cur.saturating_sub(avail / 2);
        for i in start..(start + avail).min(lyrics.synced.len()) {
            let st = if i == cur { Style::default().fg(pal.accent2.to_color()).add_modifier(Modifier::BOLD) } else { Style::default().fg(pal.fg_muted1.to_color()) };
            mlines.push(Line::from(Span::styled(format!("{}{}", if i == cur { "▸ " } else { "  " }, lyrics.synced[i].text), st)));
        }
    } else if !lyrics.plain.is_empty() {
        let ratio = if track.len_sec > 1.0 { (pos_sec / track.len_sec).clamp(0.0, 1.0) } else { 0.0 };
        let cur = ((ratio * lyrics.plain.len() as f64) as usize).min(lyrics.plain.len().saturating_sub(1));
        let start = cur.saturating_sub(avail / 2);
        for i in start..(start + avail).min(lyrics.plain.len()) {
            let st = if i == cur { Style::default().fg(pal.accent2.to_color()).add_modifier(Modifier::BOLD) } else { Style::default().fg(pal.fg_muted2.to_color()) };
            mlines.push(Line::from(Span::styled(format!("{}{}", if i == cur { "▸ " } else { "  " }, lyrics.plain[i]), st)));
        }
    } else {
        mlines.push(Line::from(Span::styled("  waiting for lyrics...", Style::default().fg(pal.fg_muted1.to_color()))));
    }
    let b_mus = Block::default().borders(Borders::ALL).border_style(Style::default().fg(pal.bg_elevated.to_color()))
        .style(Style::default().bg(pal.bg_deep.to_color())).title(Span::styled(" stage ", Style::default().fg(pal.accent2.to_color()).add_modifier(Modifier::BOLD)));
    frame.render_widget(Paragraph::new(mlines).block(b_mus).wrap(Wrap { trim: true }), panels[1]);

    let tlines: Vec<Line> = notes.lines.iter().take(panels[2].height.saturating_sub(2) as usize).map(|ln| {
        if let Some(rest) = ln.strip_prefix("- [x] ").or_else(|| ln.strip_prefix("- [X] ")) {
            Line::from(vec![Span::styled("✓ ", Style::default().fg(pal.ansi_green.to_color())), Span::styled(rest.to_string(), Style::default().fg(pal.fg_muted1.to_color()).add_modifier(Modifier::CROSSED_OUT))])
        } else if let Some(rest) = ln.strip_prefix("- [ ] ") {
            Line::from(vec![Span::styled("○ ", Style::default().fg(pal.accent1.to_color())), Span::styled(rest.to_string(), Style::default().fg(pal.fg_main.to_color()))])
        } else {
            Line::from(Span::styled(ln.clone(), Style::default().fg(pal.fg_muted2.to_color())))
        }
    }).collect();
    let b_not = Block::default().borders(Borders::ALL).border_style(Style::default().fg(pal.bg_elevated.to_color()))
        .style(Style::default().bg(pal.bg_deep.to_color())).title(Span::styled(" tasks (n edit) ", Style::default().fg(pal.accent3.to_color()).add_modifier(Modifier::BOLD)));
    frame.render_widget(Paragraph::new(tlines).block(b_not).wrap(Wrap { trim: false }), panels[2]);
}
