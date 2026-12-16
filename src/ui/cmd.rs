use crate::theme::Palette;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use ratatui::Frame;

pub fn render_command_bar(frame: &mut Frame, area: Rect, pal: &Palette, buf: &str) {
    if area.width < 28 || area.height < 6 { return; }
    let w = (area.width * 76 / 100).clamp(32, 78);
    let popup = Rect { x: area.x + (area.width.saturating_sub(w)) / 2, y: area.y + area.height.saturating_sub(4), width: w, height: 3 };
    frame.render_widget(Clear, popup);
    let hint = "  lofi | sakura | ferro | stage | koi | cat | toast | cosmos | net | studio | prism | slime | blend <s|off> | focus <m>";
    let line = Line::from(vec![
        Span::styled(" : ", Style::default().fg(pal.accent1.to_color()).add_modifier(Modifier::BOLD)),
        Span::styled(buf.to_string(), Style::default().fg(pal.fg_main.to_color())),
        Span::styled(" ", Style::default().bg(pal.accent1.to_color()).fg(pal.bg_deep.to_color())),
        Span::styled(if buf.is_empty() { hint } else { "" }, Style::default().fg(pal.fg_muted1.to_color())),
    ]);
    let block = Block::default().borders(Borders::ALL).border_style(Style::default().fg(pal.accent1.to_color()))
        .style(Style::default().bg(pal.bg_bar.to_color()).fg(pal.fg_main.to_color()))
        .title(Line::from(Span::styled(" command · Enter run · Esc cancel ", Style::default().fg(pal.fg_muted2.to_color()))))
        .title_alignment(Alignment::Right);
    frame.render_widget(Paragraph::new(line).block(block), popup);
}
