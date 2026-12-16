use crate::theme::Palette;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use ratatui::Frame;
use std::process::{Command, Stdio};

pub fn copy_swatch_hex(idx: usize, pal: &Palette) -> Option<String> {
    let sw = pal.swatches();
    let (_, rgb) = sw.get(idx)?;
    let hex = rgb.to_hex();
    let _ = Command::new("wl-copy")
        .arg(&hex)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    Some(hex)
}

pub fn render_palette_lab(frame: &mut Frame, area: Rect, pal: &Palette) {
    if area.width < 32 || area.height < 12 {
        return;
    }
    let w = 44u16.min(area.width.saturating_sub(4));
    let h = 14u16.min(area.height.saturating_sub(2));
    let popup = Rect {
        x: area.x + (area.width.saturating_sub(w)) / 2,
        y: area.y + (area.height.saturating_sub(h)) / 2,
        width: w,
        height: h,
    };

    frame.render_widget(Clear, popup);

    let sw = pal.swatches();
    let mut lines = Vec::new();
    lines.push(Line::from(""));
    for (idx, (name, rgb)) in sw.iter().enumerate() {
        lines.push(Line::from(vec![
            Span::styled(
                format!("  [{}] ", idx + 1),
                Style::default().fg(pal.fg_muted1.to_color()),
            ),
            Span::styled("████ ", Style::default().fg(rgb.to_color())),
            Span::styled(
                format!("{:<12} ", name),
                Style::default().fg(pal.fg_muted2.to_color()),
            ),
            Span::styled(
                rgb.to_hex(),
                Style::default()
                    .fg(pal.fg_main.to_color())
                    .add_modifier(Modifier::BOLD),
            ),
        ]));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::styled("  ansi: ", Style::default().fg(pal.fg_muted1.to_color())),
        Span::styled("██ ", Style::default().fg(pal.ansi_red.to_color())),
        Span::styled("██ ", Style::default().fg(pal.ansi_green.to_color())),
        Span::styled("██ ", Style::default().fg(pal.ansi_yellow.to_color())),
        Span::styled("██ ", Style::default().fg(pal.ansi_blue.to_color())),
        Span::styled("██ ", Style::default().fg(pal.ansi_magenta.to_color())),
        Span::styled("██", Style::default().fg(pal.ansi_cyan.to_color())),
    ]));

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(pal.accent1.to_color()))
        .style(Style::default().bg(pal.bg_bar.to_color()).fg(pal.fg_main.to_color()))
        .title(Line::from(Span::styled(
            " rehamprism palette · press 1-8 to copy ",
            Style::default()
                .fg(pal.accent1.to_color())
                .add_modifier(Modifier::BOLD),
        )))
        .title_alignment(Alignment::Left);

    frame.render_widget(Paragraph::new(lines).block(block), popup);
}
