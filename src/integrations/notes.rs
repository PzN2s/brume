use crate::theme::Palette;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};
use ratatui::Frame;
use std::fs;
use std::path::PathBuf;

pub struct NotesPad {
    pub open: bool,
    pub lines: Vec<String>,
    pub row: usize,
    pub col: usize,
    path: PathBuf,
}

impl NotesPad {
    pub fn load() -> Self {
        let base = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let dir = base.join(".local/share/brume");
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("notes.md");
        let lines = fs::read_to_string(&path)
            .map(|s| {
                let mut v: Vec<String> = s.lines().map(|l| l.to_string()).collect();
                if v.is_empty() {
                    v.push(String::new());
                }
                v
            })
            .unwrap_or_else(|_| vec!["# brume notes".to_string(), "- [ ] ".to_string()]);
        let row = lines.len().saturating_sub(1);
        let col = lines[row].chars().count();
        Self {
            open: false,
            lines,
            row,
            col,
            path,
        }
    }

    pub fn save(&self) {
        let body = self.lines.join("\n");
        let _ = fs::write(&self.path, body);
    }

    fn byte_idx(s: &str, char_idx: usize) -> usize {
        s.char_indices()
            .nth(char_idx)
            .map(|(i, _)| i)
            .unwrap_or(s.len())
    }

    pub fn insert_char(&mut self, ch: char) {
        if let Some(line) = self.lines.get_mut(self.row) {
            let b = Self::byte_idx(line, self.col);
            line.insert(b, ch);
            self.col += 1;
        }
    }

    pub fn insert_todo(&mut self) {
        if let Some(line) = self.lines.get_mut(self.row) {
            if line.trim().is_empty() {
                *line = "- [ ] ".to_string();
                self.col = line.chars().count();
            } else {
                self.row += 1;
                self.lines.insert(self.row, "- [ ] ".to_string());
                self.col = 6;
            }
        }
    }

    pub fn toggle_todo(&mut self) {
        if let Some(line) = self.lines.get_mut(self.row) {
            if line.starts_with("- [ ] ") {
                line.replace_range(0..6, "- [x] ");
            } else if line.starts_with("- [x] ") || line.starts_with("- [X] ") {
                line.replace_range(0..6, "- [ ] ");
            } else {
                let updated = format!("- [ ] {}", line);
                *line = updated;
                self.col += 6;
            }
        }
    }

    pub fn delete_line(&mut self) {
        if self.lines.len() > 1 {
            self.lines.remove(self.row);
            if self.row >= self.lines.len() {
                self.row = self.lines.len() - 1;
            }
        } else {
            self.lines[0].clear();
        }
        let max_c = self.lines[self.row].chars().count();
        self.col = self.col.min(max_c);
    }

    pub fn newline(&mut self) {
        if let Some(line) = self.lines.get_mut(self.row) {
            let auto_todo = line.starts_with("- [ ] ") || line.starts_with("- [x] ") || line.starts_with("- [X] ");
            let b = Self::byte_idx(line, self.col);
            let rest = line.split_off(b);
            self.row += 1;
            if auto_todo && rest.is_empty() && !self.lines[self.row - 1].trim_start_matches("- [ ] ").trim_start_matches("- [x] ").is_empty() {
                self.lines.insert(self.row, "- [ ] ".to_string());
                self.col = 6;
            } else {
                self.lines.insert(self.row, rest);
                self.col = 0;
            }
        }
    }

    pub fn backspace(&mut self) {
        if self.col > 0 {
            if let Some(line) = self.lines.get_mut(self.row) {
                let b_start = Self::byte_idx(line, self.col - 1);
                let b_end = Self::byte_idx(line, self.col);
                line.replace_range(b_start..b_end, "");
                self.col -= 1;
            }
        } else if self.row > 0 {
            let cur = self.lines.remove(self.row);
            self.row -= 1;
            let prev_chars = self.lines[self.row].chars().count();
            self.lines[self.row].push_str(&cur);
            self.col = prev_chars;
        }
    }

    pub fn move_left(&mut self) {
        if self.col > 0 {
            self.col -= 1;
        } else if self.row > 0 {
            self.row -= 1;
            self.col = self.lines[self.row].chars().count();
        }
    }

    pub fn move_right(&mut self) {
        let len = self.lines[self.row].chars().count();
        if self.col < len {
            self.col += 1;
        } else if self.row + 1 < self.lines.len() {
            self.row += 1;
            self.col = 0;
        }
    }

    pub fn move_up(&mut self) {
        if self.row > 0 {
            self.row -= 1;
            let len = self.lines[self.row].chars().count();
            self.col = self.col.min(len);
        }
    }

    pub fn move_down(&mut self) {
        if self.row + 1 < self.lines.len() {
            self.row += 1;
            let len = self.lines[self.row].chars().count();
            self.col = self.col.min(len);
        }
    }

    pub fn render(&self, frame: &mut Frame, area: Rect, pal: &Palette) {
        if !self.open || area.width < 24 || area.height < 8 {
            return;
        }
        let w = (area.width * 65 / 100).clamp(36, 78);
        let h = (area.height * 60 / 100).clamp(10, 24);
        let popup = Rect {
            x: area.x + (area.width.saturating_sub(w)) / 2,
            y: area.y + (area.height.saturating_sub(h)) / 2,
            width: w,
            height: h,
        };

        frame.render_widget(Clear, popup);

        let inner_h = h.saturating_sub(2) as usize;
        let scroll = self.row.saturating_sub(inner_h.saturating_sub(1));
        let mut text_lines: Vec<Line> = Vec::with_capacity(inner_h);
        for (idx, line) in self.lines.iter().enumerate().skip(scroll).take(inner_h) {
            if idx == self.row {
                let b = Self::byte_idx(line, self.col);
                let (left, right) = line.split_at(b);
                let mut r_chars = right.chars();
                let cur_ch = r_chars.next().unwrap_or(' ');
                let tail: String = r_chars.collect();
                text_lines.push(Line::from(vec![
                    Span::styled(left.to_string(), Style::default().fg(pal.fg_main.to_color())),
                    Span::styled(
                        cur_ch.to_string(),
                        Style::default()
                            .bg(pal.accent1.to_color())
                            .fg(pal.bg_deep.to_color())
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(tail, Style::default().fg(pal.fg_main.to_color())),
                ]));
            } else if line.starts_with("- [x] ") || line.starts_with("- [X] ") {
                text_lines.push(Line::from(vec![
                    Span::styled(
                        "✓ ",
                        Style::default()
                            .fg(pal.ansi_green.to_color())
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        line[6..].to_string(),
                        Style::default()
                            .fg(pal.fg_muted1.to_color())
                            .add_modifier(Modifier::CROSSED_OUT),
                    ),
                ]));
            } else if line.starts_with("- [ ] ") {
                text_lines.push(Line::from(vec![
                    Span::styled(
                        "○ ",
                        Style::default()
                            .fg(pal.accent1.to_color())
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        line[6..].to_string(),
                        Style::default().fg(pal.fg_main.to_color()),
                    ),
                ]));
            } else if line.starts_with('#') {
                text_lines.push(Line::from(Span::styled(
                    line.clone(),
                    Style::default()
                        .fg(pal.accent2.to_color())
                        .add_modifier(Modifier::BOLD),
                )));
            } else {
                text_lines.push(Line::from(Span::styled(
                    line.clone(),
                    Style::default().fg(pal.fg_muted2.to_color()),
                )));
            }
        }

        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(pal.accent1.to_color()))
            .style(Style::default().bg(pal.bg_bar.to_color()).fg(pal.fg_main.to_color()))
            .title(Line::from(Span::styled(
                " notes · Ctrl+T todo · Tab toggle · Ctrl+D del · Esc save ",
                Style::default()
                    .fg(pal.accent1.to_color())
                    .add_modifier(Modifier::BOLD),
            )))
            .title_alignment(Alignment::Left);

        let para = Paragraph::new(text_lines)
            .block(block)
            .wrap(Wrap { trim: false });
        frame.render_widget(para, popup);
    }
}
