use notify::{Event, EventKind, RecursiveMode, Watcher};
use ratatui::style::Color;
use serde::Deserialize;
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::Sender;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn from_hex(s: &str) -> Option<Self> {
        let hex = s.trim().trim_start_matches('#');
        if hex.len() < 6 {
            return None;
        }
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        Some(Self { r, g, b })
    }

    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    pub fn to_color(self) -> Color {
        Color::Rgb(self.r, self.g, self.b)
    }

    pub fn lerp(self, other: Self, t: f64) -> Self {
        let t = t.clamp(0.0, 1.0);
        let mix = |a: u8, b: u8| -> u8 {
            ((a as f64) + ((b as f64) - (a as f64)) * t).round().clamp(0.0, 255.0) as u8
        };
        Self {
            r: mix(self.r, other.r),
            g: mix(self.g, other.g),
            b: mix(self.b, other.b),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Palette {
    pub bg_deep: Rgb,
    pub bg_bar: Rgb,
    pub bg_card: Rgb,
    pub bg_elevated: Rgb,
    pub bg_border: Rgb,
    pub fg_main: Rgb,
    pub fg_muted1: Rgb,
    pub fg_muted2: Rgb,
    pub accent1: Rgb,
    pub accent2: Rgb,
    pub accent3: Rgb,
    pub ansi_red: Rgb,
    pub ansi_green: Rgb,
    pub ansi_yellow: Rgb,
    pub ansi_blue: Rgb,
    pub ansi_magenta: Rgb,
    pub ansi_cyan: Rgb,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            bg_deep: Rgb::new(0x0d, 0x12, 0x1a),
            bg_bar: Rgb::new(0x10, 0x14, 0x1d),
            bg_card: Rgb::new(0x1f, 0x26, 0x33),
            bg_elevated: Rgb::new(0x33, 0x3e, 0x52),
            bg_border: Rgb::new(0x0d, 0x46, 0x70),
            fg_main: Rgb::new(0xe2, 0xec, 0xfa),
            fg_muted1: Rgb::new(0x55, 0x64, 0x7c),
            fg_muted2: Rgb::new(0x88, 0x96, 0xad),
            accent1: Rgb::new(0x8c, 0xc4, 0xfa),
            accent2: Rgb::new(0xb8, 0xdc, 0xff),
            accent3: Rgb::new(0xde, 0xea, 0xd7),
            ansi_red: Rgb::new(0xf3, 0x8b, 0xa8),
            ansi_green: Rgb::new(0xa6, 0xe3, 0xa1),
            ansi_yellow: Rgb::new(0xf9, 0xe2, 0xaf),
            ansi_blue: Rgb::new(0x89, 0xb4, 0xfa),
            ansi_magenta: Rgb::new(0xcb, 0xa6, 0xf7),
            ansi_cyan: Rgb::new(0x94, 0xe2, 0xd5),
        }
    }
}

#[derive(Deserialize)]
struct JsonAnsi {
    red: Option<String>,
    green: Option<String>,
    yellow: Option<String>,
    blue: Option<String>,
    magenta: Option<String>,
    cyan: Option<String>,
}

#[derive(Deserialize)]
struct JsonColors {
    bg_deep: Option<String>,
    bg_bar: Option<String>,
    bg_card: Option<String>,
    bg_elevated: Option<String>,
    bg_border: Option<String>,
    fg_main: Option<String>,
    fg_muted1: Option<String>,
    fg_muted2: Option<String>,
    accent1: Option<String>,
    accent2: Option<String>,
    accent3: Option<String>,
    ansi: Option<JsonAnsi>,
}

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

impl Palette {
    pub fn load() -> Self {
        let mut pal = Self::default();
        let home = home_dir();

        let state_path = home.join(".config/rehamprism/palette.state");
        if let Ok(txt) = fs::read_to_string(&state_path) {
            let cols: Vec<Rgb> = txt.lines().filter_map(Rgb::from_hex).collect();
            if cols.len() >= 11 {
                pal.bg_deep = cols[0];
                pal.bg_bar = cols[1];
                pal.bg_card = cols[2];
                pal.bg_elevated = cols[3];
                pal.bg_border = cols[4];
                pal.fg_main = cols[5];
                pal.fg_muted1 = cols[6];
                pal.fg_muted2 = cols[7];
                pal.accent1 = cols[8];
                pal.accent2 = cols[9];
                pal.accent3 = cols[10];
            }
        }

        let json_path = home.join(".cache/rehamprism/colors.json");
        if let Ok(txt) = fs::read_to_string(&json_path) {
            if let Ok(j) = serde_json::from_str::<JsonColors>(&txt) {
                let set = |dst: &mut Rgb, src: Option<String>| {
                    if let Some(hex) = src.and_then(|s| Rgb::from_hex(&s)) {
                        *dst = hex;
                    }
                };
                set(&mut pal.bg_deep, j.bg_deep);
                set(&mut pal.bg_bar, j.bg_bar);
                set(&mut pal.bg_card, j.bg_card);
                set(&mut pal.bg_elevated, j.bg_elevated);
                set(&mut pal.bg_border, j.bg_border);
                set(&mut pal.fg_main, j.fg_main);
                set(&mut pal.fg_muted1, j.fg_muted1);
                set(&mut pal.fg_muted2, j.fg_muted2);
                set(&mut pal.accent1, j.accent1);
                set(&mut pal.accent2, j.accent2);
                set(&mut pal.accent3, j.accent3);
                if let Some(a) = j.ansi {
                    set(&mut pal.ansi_red, a.red);
                    set(&mut pal.ansi_green, a.green);
                    set(&mut pal.ansi_yellow, a.yellow);
                    set(&mut pal.ansi_blue, a.blue);
                    set(&mut pal.ansi_magenta, a.magenta);
                    set(&mut pal.ansi_cyan, a.cyan);
                }
            }
        }
        pal
    }

    pub fn lerp(&self, target: &Self, t: f64) -> Self {
        Self {
            bg_deep: self.bg_deep.lerp(target.bg_deep, t),
            bg_bar: self.bg_bar.lerp(target.bg_bar, t),
            bg_card: self.bg_card.lerp(target.bg_card, t),
            bg_elevated: self.bg_elevated.lerp(target.bg_elevated, t),
            bg_border: self.bg_border.lerp(target.bg_border, t),
            fg_main: self.fg_main.lerp(target.fg_main, t),
            fg_muted1: self.fg_muted1.lerp(target.fg_muted1, t),
            fg_muted2: self.fg_muted2.lerp(target.fg_muted2, t),
            accent1: self.accent1.lerp(target.accent1, t),
            accent2: self.accent2.lerp(target.accent2, t),
            accent3: self.accent3.lerp(target.accent3, t),
            ansi_red: self.ansi_red.lerp(target.ansi_red, t),
            ansi_green: self.ansi_green.lerp(target.ansi_green, t),
            ansi_yellow: self.ansi_yellow.lerp(target.ansi_yellow, t),
            ansi_blue: self.ansi_blue.lerp(target.ansi_blue, t),
            ansi_magenta: self.ansi_magenta.lerp(target.ansi_magenta, t),
            ansi_cyan: self.ansi_cyan.lerp(target.ansi_cyan, t),
        }
    }

    pub fn swatches(&self) -> [(&'static str, Rgb); 8] {
        [
            ("bg_deep", self.bg_deep),
            ("bg_card", self.bg_card),
            ("fg_main", self.fg_main),
            ("accent1", self.accent1),
            ("accent2", self.accent2),
            ("accent3", self.accent3),
            ("ansi_blue", self.ansi_blue),
            ("ansi_magenta", self.ansi_magenta),
        ]
    }
}

pub struct ThemeState {
    pub current: Palette,
    pub target: Palette,
}

impl ThemeState {
    pub fn new() -> Self {
        let p = Palette::load();
        Self {
            current: p.clone(),
            target: p,
        }
    }

    pub fn reload(&mut self) {
        self.target = Palette::load();
    }

    pub fn step(&mut self, dt: f64) {
        let t = (dt * 6.5).clamp(0.0, 1.0);
        self.current = self.current.lerp(&self.target, t);
    }
}

pub fn spawn_theme_watcher(tx: Sender<()>) -> Option<notify::RecommendedWatcher> {
    let home = home_dir();
    let cache_dir = home.join(".cache/rehamprism");
    let cfg_dir = home.join(".config/rehamprism");
    let _ = fs::create_dir_all(&cache_dir);
    let _ = fs::create_dir_all(&cfg_dir);

    let mut watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
        if let Ok(ev) = res {
            if matches!(ev.kind, EventKind::Modify(_) | EventKind::Create(_)) {
                let _ = tx.send(());
            }
        }
    })
    .ok()?;

    let _ = watcher.watch(&cache_dir, RecursiveMode::NonRecursive);
    let _ = watcher.watch(&cfg_dir, RecursiveMode::NonRecursive);
    Some(watcher)
}
