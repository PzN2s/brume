use crate::integrations::audio::{AudioSnapshot, TrackInfo, BANDS};
use crate::integrations::lyrics::TrackLyrics;
use crate::theme::Palette;
use crate::ui::bigfont::render_kinetic_words;
use rand::Rng;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::canvas::{Context, Line as CanvasLine, Points};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;

const BAR_SLOTS: usize = 44;

struct MistMote {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
    group: u8,
}

pub struct StageScene {
    pub has_art: bool,
    pub has_hd_lyric: bool,
    pub show_cat: bool,
    pub vis_style: u8,
    pub art_bounds: Option<(f64, f64, f64, f64)>,
    pub time: f64,
    spin: f64,
    cur_line_id: usize,
    line_anim_t: f64,
    peaks: [f64; BAR_SLOTS],
    peak_vel: [f64; BAR_SLOTS],
    mist: Vec<MistMote>,
}

fn fit_text(s: &str, max_chars: usize) -> String {
    if max_chars <= 2 { return String::new(); }
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = chars[..max_chars - 1].iter().collect();
        out.push('…');
        out
    }
}

fn sym_fft(audio: &AudioSnapshot, u: f64) -> f64 {
    let dist = ((u - 0.5).abs() * 2.0).clamp(0.0, 1.0);
    let pos = dist * (BANDS - 1) as f64;
    let i0 = (pos.floor() as usize).min(BANDS - 1);
    let i1 = (i0 + 1).min(BANDS - 1);
    let frac = pos - i0 as f64;
    let mu = (1.0 - (frac * std::f64::consts::PI).cos()) * 0.5;
    audio.bands[i0] as f64 * (1.0 - mu) + audio.bands[i1] as f64 * mu
}

impl StageScene {
    pub fn new() -> Self {
        Self {
            has_art: false,
            has_hd_lyric: false,
            show_cat: true,
            vis_style: 0,
            art_bounds: None,
            time: 0.0,
            spin: 0.0,
            cur_line_id: usize::MAX,
            line_anim_t: 1.0,
            peaks: [0.0; BAR_SLOTS],
            peak_vel: [0.0; BAR_SLOTS],
            mist: Vec::with_capacity(64),
        }
    }

    pub fn vis_name(&self) -> &'static str {
        match self.vis_style { 1 => "bars", 2 => "mist", _ => "silk" }
    }

    pub fn cycle_vis(&mut self) -> &'static str {
        self.vis_style = (self.vis_style + 1) % 3;
        self.vis_name()
    }

    pub fn sync_lyric_idx(&mut self, idx: usize) {
        if idx != self.cur_line_id {
            self.cur_line_id = idx;
            self.line_anim_t = 0.0;
        }
    }

    pub fn normalize_ascii_punct(s: &str) -> String {
        s.chars().map(|c| match c {
            '\u{2019}' | '\u{2018}' | '\u{02BC}' => '\'',
            '\u{201C}' | '\u{201D}' | '\u{201E}' => '"',
            '\u{2014}' | '\u{2013}' | '\u{2212}' => '-',
            '\u{2026}' => '.',
            '\u{00A0}' => ' ',
            _ => c,
        }).collect()
    }

    pub fn active_lyric_parts<'a>(lyrics: &'a TrackLyrics, pos_sec: f64, len_sec: f64) -> Option<(&'a str, &'a str, &'a str, f64)> {
        if !lyrics.synced.is_empty() {
            if pos_sec + 0.35 < lyrics.synced[0].time_sec { return Some(("...", "", lyrics.synced[0].text.as_str(), 0.0)); }
            let mut cur = 0usize;
            for (i, l) in lyrics.synced.iter().enumerate() { if l.time_sec <= pos_sec + 0.25 { cur = i; } else { break; } }
            let t0 = lyrics.synced[cur].time_sec;
            let t1 = lyrics.synced.get(cur + 1).map(|l| l.time_sec).unwrap_or(t0 + 4.0).max(t0 + 0.6);
            let prog = ((pos_sec - t0) / (t1 - t0)).clamp(0.0, 0.999);
            let prev = if cur > 0 { lyrics.synced[cur - 1].text.as_str() } else { "" };
            let next = lyrics.synced.get(cur + 1).map(|l| l.text.as_str()).unwrap_or("");
            Some((lyrics.synced[cur].text.as_str(), prev, next, prog))
        } else if !lyrics.plain.is_empty() {
            let ratio = if len_sec > 1.0 { (pos_sec / len_sec).clamp(0.0, 1.0) } else { 0.0 };
            let cur = ((ratio * lyrics.plain.len() as f64) as usize).min(lyrics.plain.len().saturating_sub(1));
            let prev = if cur > 0 { lyrics.plain[cur - 1].as_str() } else { "" };
            let next = lyrics.plain.get(cur + 1).map(|l| l.text_or_str()).unwrap_or("");
            Some((lyrics.plain[cur].as_str(), prev, next, (ratio * lyrics.plain.len() as f64).fract()))
        } else {
            None
        }
    }

    pub fn update(&mut self, dt: f64, audio: &AudioSnapshot, playing: bool) {
        self.time += dt;
        self.line_anim_t = (self.line_anim_t + dt / 0.30).min(1.0);
        if playing { self.spin += dt * (1.2 + audio.bass as f64 * 1.6); }

        for i in 0..BAR_SLOTS {
            let u = i as f64 / (BAR_SLOTS - 1) as f64;
            let val = sym_fft(audio, u);
            if val > self.peaks[i] {
                self.peaks[i] = val;
                self.peak_vel[i] = 0.0;
            } else {
                self.peak_vel[i] += dt * 0.95;
                self.peaks[i] = (self.peaks[i] - self.peak_vel[i] * dt).max(val);
            }
        }

        let mut rng = rand::thread_rng();
        let spawn_prob = (0.18 + audio.level as f64 * 0.7).clamp(0.15, 0.90);
        if rng.gen_bool(spawn_prob) && self.mist.len() < 60 {
            let u = rng.gen_range(0.12..0.88);
            self.mist.push(MistMote {
                x: u * 100.0,
                y: 8.5 + rng.gen_range(-1.2..1.2),
                vx: rng.gen_range(-2.2..2.2),
                vy: 3.0 + sym_fft(audio, u) * 8.5 + audio.bass as f64 * 4.0,
                life: 1.5,
                group: rng.gen_range(0..3u8),
            });
        }
        for m in &mut self.mist {
            m.x += (m.vx + (self.time * 1.8 + m.y * 0.25).sin() * 1.5) * dt;
            m.y += m.vy * dt;
            m.life -= dt;
        }
        self.mist.retain(|m| m.life > 0.0 && m.y < 22.0 && (10.0..=90.0).contains(&m.x));
    }

    pub fn compute_art_rect(stage_area: Rect, show_cat: bool) -> Rect {
        if stage_area.width < 38 || stage_area.height < 12 { return Rect::default(); }
        let rows = Layout::default().direction(Direction::Vertical).constraints([Constraint::Percentage(77), Constraint::Percentage(23)]).split(stage_area);
        let cols = Layout::default().direction(Direction::Horizontal).constraints([Constraint::Percentage(40), Constraint::Percentage(60)]).split(rows[0]);
        let left_rows = Layout::default().direction(Direction::Vertical).constraints([Constraint::Min(5), Constraint::Length(4)]).split(cols[0]);
        let slot = left_rows[0];
        if slot.width < 12 || slot.height < 6 { return Rect::default(); }
        let cat_headroom = if show_cat && slot.height >= 14 { 4u16 } else { 1u16 };
        let max_ah = slot.height.saturating_sub(cat_headroom).max(4);
        let aw = slot.width.saturating_sub(4).min(max_ah.saturating_mul(2)).clamp(8, 36);
        let ah = (aw / 2).clamp(4, max_ah);
        let aw = ah * 2;
        let extra_y = slot.height.saturating_sub(ah + cat_headroom);
        Rect { x: slot.x + slot.width.saturating_sub(aw) / 2, y: slot.y + cat_headroom + extra_y / 2, width: aw, height: ah }
    }

    pub fn compute_cat_rect(stage_area: Rect, art_rect: Rect) -> Rect {
        if art_rect.width >= 14 && art_rect.y >= stage_area.y + 4 {
            Rect { x: art_rect.x + art_rect.width.saturating_sub(10) / 2, y: art_rect.y - 4, width: 10, height: 4 }
        } else { Rect::default() }
    }

    pub fn compute_lyric_rect(stage_area: Rect) -> Rect {
        if stage_area.width < 38 || stage_area.height < 12 { return Rect::default(); }
        let rows = Layout::default().direction(Direction::Vertical).constraints([Constraint::Percentage(77), Constraint::Percentage(23)]).split(stage_area);
        let cols = Layout::default().direction(Direction::Horizontal).constraints([Constraint::Percentage(40), Constraint::Percentage(60)]).split(rows[0]);
        let r_inner = Rect { x: cols[1].x + 2, y: cols[1].y, width: cols[1].width.saturating_sub(4), height: cols[1].height };
        if r_inner.width < 12 || r_inner.height < 7 { return Rect::default(); }
        let big_h = r_inner.height.saturating_sub(6).clamp(5, 13);
        let r_chunks = Layout::default().direction(Direction::Vertical)
            .constraints([Constraint::Min(0), Constraint::Length(1), Constraint::Length(1), Constraint::Length(big_h), Constraint::Length(1), Constraint::Length(1), Constraint::Min(0)])
            .split(r_inner);
        r_chunks[3]
    }

    pub fn draw_on(&self, ctx: &mut Context<'_>, pal: &Palette, audio: &AudioSnapshot) {
        if !self.has_art {
            let (cx, cy) = (20.0, 68.0);
            let pulse = (audio.bass as f64) * 1.6;
            for (ri, r) in [5.5, 9.8, 13.8].iter().enumerate() {
                let mut pts = Vec::with_capacity(36);
                let rad = r + pulse * 0.7;
                for k in 0..36 {
                    let a = (k as f64 / 36.0) * std::f64::consts::TAU + self.spin * (1.0 + ri as f64 * 0.25);
                    if (k + ri * 3) % 10 < 7 {
                        let px = cx + a.cos() * rad;
                        let py = cy + a.sin() * (rad * 0.85);
                        if (2.0..=38.0).contains(&px) && (34.0..=96.0).contains(&py) { pts.push((px, py)); }
                    }
                }
                let col = if ri == 2 { pal.accent1.to_color() } else { pal.fg_muted1.to_color() };
                ctx.draw(&Points { coords: &pts, color: col });
            }
        }

        match self.vis_style {
            1 => {}
            2 => {
                let base_y = 8.5;
                let mut horizon = Vec::with_capacity(240);
                for s in 0..240 {
                    let u = s as f64 / 239.0;
                    let x = 14.0 + u * 72.0;
                    let env = (u * std::f64::consts::PI).sin().powf(1.1);
                    let ripple = (u * 12.0 - self.time * 3.0).sin() * (0.6 + audio.bass as f64 * 3.2) * env;
                    horizon.push((x, (base_y + ripple).clamp(2.0, 20.0)));
                }
                ctx.draw(&Points { coords: &horizon, color: pal.accent1.to_color() });
                let mut m0 = Vec::new();
                let mut m1 = Vec::new();
                let mut m2 = Vec::new();
                for m in &self.mist {
                    match m.group { 0 => m0.push((m.x, m.y)), 1 => m1.push((m.x, m.y)), _ => m2.push((m.x, m.y)) }
                }
                ctx.draw(&Points { coords: &m0, color: pal.fg_muted1.to_color() });
                ctx.draw(&Points { coords: &m1, color: pal.accent2.to_color() });
                ctx.draw(&Points { coords: &m2, color: pal.accent3.to_color() });
            }
            _ => {
                let base_y = 11.2;
                ctx.draw(&CanvasLine { x1: 14.0, y1: base_y, x2: 86.0, y2: base_y, color: pal.bg_card.to_color() });
                let pts_n = 320usize;
                let mut silk1 = Vec::with_capacity(pts_n * 2);
                let mut silk2 = Vec::with_capacity(pts_n);
                let mut silk3 = Vec::with_capacity(pts_n);
                for s in 0..pts_n {
                    let u = s as f64 / (pts_n - 1) as f64;
                    let x = 12.0 + u * 76.0;
                    let env = (u * std::f64::consts::PI).sin().powf(1.25);
                    let e_sym = sym_fft(audio, u);
                    let a1 = 0.8 + e_sym * 7.8 + audio.bass as f64 * 3.2;
                    let y1 = (base_y + (u * 10.5 - self.time * 3.5).sin() * a1 * env).clamp(2.2, 20.4);
                    silk1.push((x, y1));
                    silk1.push((x, (y1 + 0.35).min(20.6)));
                    let a2 = 0.6 + e_sym * 6.2 + audio.mids as f64 * 3.0;
                    let y2 = (base_y + (u * 15.0 + self.time * 2.7 + 1.1).sin() * a2 * env).clamp(2.2, 20.4);
                    silk2.push((x, y2));
                    let a3 = 0.5 + e_sym * 4.8 + audio.highs as f64 * 3.2;
                    let y3 = (base_y - (u * 11.5 - self.time * 3.5 + 0.6).sin() * a3 * env).clamp(2.2, 20.4);
                    silk3.push((x, y3));
                }
                ctx.draw(&Points { coords: &silk3, color: pal.accent2.to_color() });
                ctx.draw(&Points { coords: &silk2, color: pal.accent3.to_color() });
                ctx.draw(&Points { coords: &silk1, color: pal.accent1.to_color() });
            }
        }
    }

    fn render_solid_bars(&self, frame: &mut Frame, vis_area: Rect, audio: &AudioSnapshot, pal: &Palette) {
        if vis_area.width < 20 || vis_area.height < 3 { return; }
        let zone_w = (vis_area.width * 72 / 100).clamp(20, 88);
        let n_bars = ((zone_w / 2) as usize).clamp(10, BAR_SLOTS);
        let total_w = (n_bars * 2 - 1) as u16;
        let ox = vis_area.x + vis_area.width.saturating_sub(total_w) / 2;
        let h_cells = vis_area.height as i32;
        let mid_py = h_cells;
        let max_half = (h_cells - 1).max(1);
        let buf = frame.buffer_mut();
        for bi in 0..n_bars {
            let u = bi as f64 / (n_bars - 1).max(1) as f64;
            let val = sym_fft(audio, u);
            let taper = (u * std::f64::consts::PI).sin().powf(0.40);
            let live_px = ((val * max_half as f64 + 0.8) * taper).round() as i32;
            let peak_idx = (u * (BAR_SLOTS - 1) as f64).round() as usize;
            let peak_px = ((self.peaks[peak_idx.min(BAR_SLOTS - 1)] * max_half as f64 + 0.8) * taper).round() as i32;
            let dist = ((u - 0.5).abs() * 2.0).clamp(0.0, 1.0);
            let bar_col = if dist < 0.34 { pal.accent1.to_color() } else if dist < 0.68 { pal.accent3.to_color() } else { pal.accent2.to_color() };
            let x = ox + (bi * 2) as u16;
            for cy in 0..h_cells {
                let py0 = cy * 2;
                let py1 = cy * 2 + 1;
                let ch = match ((py0 - mid_py).abs() <= live_px, (py1 - mid_py).abs() <= live_px) {
                    (true, true) => '█', (true, false) => '▀', (false, true) => '▄', _ => ' ',
                };
                if ch != ' ' {
                    if let Some(cell) = buf.cell_mut((x, vis_area.y + cy as u16)) { cell.set_char(ch).set_fg(bar_col); }
                } else if peak_px > live_px + 1 {
                    let cap_ch = if py0 == mid_py - peak_px || py1 == mid_py + peak_px { '▀' } else if py1 == mid_py - peak_px || py0 == mid_py + peak_px { '▄' } else { ' ' };
                    if cap_ch != ' ' {
                        if let Some(cell) = buf.cell_mut((x, vis_area.y + cy as u16)) { cell.set_char(cap_ch).set_fg(pal.fg_main.to_color()); }
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_overlay(
        &self, frame: &mut Frame, area: Rect, pal: &Palette, track: &TrackInfo,
        lyrics: &TrackLyrics, pos_sec: f64, audio: &AudioSnapshot, searching_lyrics: bool,
    ) -> Rect {
        if area.width < 38 || area.height < 12 { return Rect::default(); }
        let rows = Layout::default().direction(Direction::Vertical).constraints([Constraint::Percentage(77), Constraint::Percentage(23)]).split(area);
        let cols = Layout::default().direction(Direction::Horizontal).constraints([Constraint::Percentage(40), Constraint::Percentage(60)]).split(rows[0]);
        let left_rows = Layout::default().direction(Direction::Vertical).constraints([Constraint::Min(5), Constraint::Length(4)]).split(cols[0]);
        let art_rect = Self::compute_art_rect(area, self.show_cat);

        if self.vis_style == 1 { self.render_solid_bars(frame, rows[1], audio, pal); }

        let info_box = Rect { x: left_rows[1].x + 2, y: left_rows[1].y, width: left_rows[1].width.saturating_sub(4), height: left_rows[1].height };
        let max_w = info_box.width as usize;
        let title_raw = if track.title.is_empty() { "no music playing".to_string() } else { format!("♪ {}", track.title) };
        let sub_raw = if track.artist.is_empty() { "play spotify / firefox / mpv".to_string() }
            else if track.album.is_empty() { track.artist.clone() }
            else { format!("{} · {}", track.artist, track.album) };
        let fmt = |s: f64| -> String { let v = s.max(0.0) as u64; format!("{:02}:{:02}", v / 60, v % 60) };
        let pw = info_box.width.saturating_sub(17).clamp(6, 26) as usize;
        let ratio = if track.len_sec > 1.0 { (pos_sec / track.len_sec).clamp(0.0, 1.0) } else { 0.0 };
        let filled = (ratio * pw as f64).round() as usize;
        let ico = if track.playing { "▶" } else { "⏸" };

        frame.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(fit_text(&title_raw, max_w), Style::default().fg(pal.accent1.to_color()).add_modifier(Modifier::BOLD))),
                Line::from(Span::styled(fit_text(&sub_raw, max_w), Style::default().fg(pal.fg_muted2.to_color()))),
                Line::from(""),
                Line::from(vec![
                    Span::styled(format!("{} {} ", ico, fmt(pos_sec)), Style::default().fg(pal.fg_main.to_color()).add_modifier(Modifier::BOLD)),
                    Span::styled("━".repeat(filled), Style::default().fg(pal.accent1.to_color())),
                    Span::styled("─".repeat(pw.saturating_sub(filled)), Style::default().fg(pal.bg_elevated.to_color())),
                    Span::styled(format!(" {}", fmt(track.len_sec)), Style::default().fg(pal.fg_muted2.to_color())),
                ]),
            ]).alignment(Alignment::Center),
            info_box,
        );

        let r_inner = Rect { x: cols[1].x + 2, y: cols[1].y, width: cols[1].width.saturating_sub(4), height: cols[1].height };
        if r_inner.width < 12 || r_inner.height < 7 { return art_rect; }

        let big_h = r_inner.height.saturating_sub(6).clamp(5, 13);
        let r_chunks = Layout::default().direction(Direction::Vertical)
            .constraints([Constraint::Min(0), Constraint::Length(1), Constraint::Length(1), Constraint::Length(big_h), Constraint::Length(1), Constraint::Length(1), Constraint::Min(0)])
            .split(r_inner);

        let Some((active_line_text, prev_text, next_text, line_prog)) = Self::active_lyric_parts(lyrics, pos_sec, track.len_sec) else {
            let msg = if track.title.is_empty() { "waiting for MPRIS audio stream..." }
                else if searching_lyrics { "searching LRCLIB lyrics..." }
                else { "no lyrics available on LRCLIB" };
            frame.render_widget(Paragraph::new(Line::from(Span::styled(msg, Style::default().fg(pal.fg_muted1.to_color())))).alignment(Alignment::Center), r_chunks[3]);
            return art_rect;
        };

        frame.render_widget(Paragraph::new(Line::from(Span::styled(prev_text, Style::default().fg(pal.fg_muted1.to_color())))).alignment(Alignment::Center), r_chunks[1]);
        frame.render_widget(Paragraph::new(Line::from(Span::styled(next_text, Style::default().fg(pal.fg_muted2.to_color())))).alignment(Alignment::Center), r_chunks[5]);

        let clean_active = Self::normalize_ascii_punct(active_line_text);
        let words: Vec<&str> = clean_active.split_whitespace().collect();
        let active_word = if words.is_empty() { 0 } else { ((line_prog * words.len() as f64) as usize).min(words.len() - 1) };

        if clean_active.is_ascii() && r_chunks[3].height >= 5 && r_chunks[3].width >= 16 {
            render_kinetic_words(frame, r_chunks[3], &words, active_word, self.line_anim_t, audio.bass, pal);
        } else if !self.has_hd_lyric {
            let spans: Vec<Span> = words.iter().enumerate().flat_map(|(wi, w)| {
                let st = if wi == active_word { Style::default().fg(pal.fg_main.to_color()).add_modifier(Modifier::BOLD) }
                    else if wi < active_word { Style::default().fg(pal.accent1.to_color()) }
                    else { Style::default().fg(pal.fg_muted1.to_color()) };
                [Span::styled((*w).to_string(), st), Span::raw(" ")]
            }).collect();
            let mid_y = r_chunks[3].y + r_chunks[3].height / 2;
            frame.render_widget(
                Paragraph::new(Line::from(spans)).alignment(Alignment::Center).wrap(Wrap { trim: true }),
                Rect { x: r_chunks[3].x + 1, y: mid_y.saturating_sub(1), width: r_chunks[3].width.saturating_sub(2), height: 3 },
            );
        }

        art_rect
    }
}

trait StrExt {
    fn text_or_str(&self) -> &str;
}
impl StrExt for String {
    fn text_or_str(&self) -> &str { self.as_str() }
}
