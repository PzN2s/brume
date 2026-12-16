use crate::theme::{Palette, Rgb};
use ratatui::layout::Rect;

pub const CAT_W: u32 = 135;
pub const CAT_H: u32 = 108;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatMood {
    Sitting,
    Petting,
    PlayLie,
    Toast,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CatVisualKey {
    pub frame: usize,
    pub blink: bool,
    pub mood: CatMood,
    pub show_heart: bool,
    pub swatting: bool,
    pub swat_dir: i8,
    pub look_x: i8,
    pub look_y: i8,
    pub heart_phase: u8,
}

pub struct CatController {
    pub mood: CatMood,
    pub calm_toast: bool,
    pub mood_timer: f64,
    pub heart_timer: f64,
    pub swat_timer: f64,
    pub swat_dir: i8,
    pub look_x: i8,
    pub look_y: i8,
    pub click_streak: u8,
    pub last_click_at: f64,
    last_mouse_cell: Option<(u16, u16)>,
}

impl CatController {
    pub fn new() -> Self {
        Self {
            mood: CatMood::Sitting,
            calm_toast: false,
            mood_timer: 0.0,
            heart_timer: 0.0,
            swat_timer: 0.0,
            swat_dir: -1,
            look_x: 0,
            look_y: 0,
            click_streak: 0,
            last_click_at: -10.0,
            last_mouse_cell: None,
        }
    }

    pub fn set_calm_toast(&mut self, calm: bool) {
        self.calm_toast = calm;
        self.swat_timer = 0.0;
        self.click_streak = 0;
        self.mood = if calm { CatMood::Toast } else { CatMood::Sitting };
    }

    pub fn update(&mut self, dt: f64) {
        self.swat_timer = (self.swat_timer - dt).max(0.0);
        self.heart_timer = (self.heart_timer - dt).max(0.0);
        if self.calm_toast {
            self.mood = CatMood::Toast;
            self.swat_timer = 0.0;
            return;
        }
        if self.mood != CatMood::Sitting {
            self.mood_timer -= dt;
            if self.mood_timer <= 0.0 {
                self.mood = CatMood::Sitting;
                self.click_streak = 0;
            }
        }
    }

    pub fn on_mouse_move(&mut self, col: u16, row: u16, cat_rect: Rect, _time: f64) {
        if cat_rect.width == 0 || self.calm_toast {
            self.look_x = 0;
            self.look_y = 0;
            return;
        }
        let cx = cat_rect.x as f64 + cat_rect.width as f64 * 0.5;
        let cy = cat_rect.y as f64 + cat_rect.height as f64 * 0.5;
        let dx = col as f64 - cx;
        let dy = row as f64 - cy;

        if dx.abs() <= 20.0 && dy.abs() <= 10.0 {
            self.look_x = if dx < -2.2 { -1 } else if dx > 2.2 { 1 } else { 0 };
            self.look_y = if dy < -1.4 { -1 } else if dy > 1.4 { 1 } else { 0 };

            let moved = self.last_mouse_cell != Some((col, row));
            if moved && self.mood != CatMood::Petting && dx.abs() <= 10.0 && dy.abs() <= 4.5 && self.swat_timer <= 0.04 {
                self.swat_timer = 0.40;
                self.swat_dir = if dx < -1.5 { -1 } else if dx > 1.5 { 1 } else { 0 };
            }
            self.last_mouse_cell = Some((col, row));
        } else {
            self.look_x = 0;
            self.look_y = 0;
            self.last_mouse_cell = None;
        }
    }

    pub fn on_mouse_drag(&mut self, col: u16, row: u16, cat_rect: Rect) {
        if cat_rect.width == 0 {
            return;
        }
        let on_cat = col >= cat_rect.x.saturating_sub(1)
            && col <= cat_rect.x + cat_rect.width
            && row >= cat_rect.y.saturating_sub(1)
            && row <= cat_rect.y + cat_rect.height;
        if on_cat {
            self.heart_timer = 2.4;
            if !self.calm_toast {
                self.mood = CatMood::Petting;
                self.mood_timer = 2.6;
                self.swat_timer = 0.0;
            }
        }
    }

    pub fn on_mouse_click(
        &mut self,
        col: u16,
        row: u16,
        cat_rect: Rect,
        right_btn: bool,
        time: f64,
    ) -> Option<&'static str> {
        if cat_rect.width == 0 {
            return None;
        }
        let on_cat = col >= cat_rect.x.saturating_sub(1)
            && col <= cat_rect.x + cat_rect.width
            && row >= cat_rect.y.saturating_sub(1)
            && row <= cat_rect.y + cat_rect.height;

        if on_cat {
            self.heart_timer = 2.4;
            if self.calm_toast {
                return Some("cat: ♥");
            }
            if right_btn {
                if self.mood == CatMood::PlayLie {
                    self.mood = CatMood::Sitting;
                    return Some("cat: sitting");
                } else {
                    self.mood = CatMood::PlayLie;
                    self.mood_timer = 9.0;
                    self.swat_timer = 0.45;
                    return Some("cat: playful!");
                }
            }
            if (time - self.last_click_at) < 1.35 {
                self.click_streak = self.click_streak.saturating_add(1);
            } else {
                self.click_streak = 1;
            }
            self.last_click_at = time;

            if self.click_streak >= 2 {
                self.mood = CatMood::PlayLie;
                self.mood_timer = 9.0;
                self.swat_timer = 0.45;
                self.swat_dir = -1;
                return Some("cat: playful!");
            } else {
                self.mood = CatMood::Petting;
                self.mood_timer = 3.0;
                self.swat_timer = 0.0;
                return Some("cat: ♥");
            }
        }

        if self.calm_toast {
            return None;
        }
        let cx = cat_rect.x as f64 + cat_rect.width as f64 * 0.5;
        let cy = cat_rect.y as f64 + cat_rect.height as f64 * 0.5;
        let dx = col as f64 - cx;
        let dy = row as f64 - cy;
        if dx.abs() <= 20.0 && dy.abs() <= 11.0 {
            self.swat_timer = 0.50;
            self.swat_dir = if dx < -1.5 { -1 } else if dx > 1.5 { 1 } else { 0 };
            if self.mood == CatMood::PlayLie {
                self.mood_timer = 9.0;
            }
            return Some("cat: swat!");
        }
        None
    }

    pub fn visual_key(&self, time: f64, bass: f32, playing: bool) -> CatVisualKey {
        let blink = (time % 3.9) > 3.74;
        let frame = if self.calm_toast {
            let loaf_seq = [0usize, 1, 0, 3];
            let hz = if playing { 1.8 } else { 1.1 };
            loaf_seq[((time * hz) as usize) % loaf_seq.len()]
        } else if self.mood == CatMood::PlayLie {
            let seq = [0usize, 1, 2, 3, 2, 1];
            seq[((time * 4.5) as usize) % seq.len()]
        } else if !playing {
            let idle = [0usize, 0, 3, 0];
            idle[((time * 1.4) as usize) % idle.len()]
        } else {
            let pat_seq = [0usize, 1, 2, 1, 2, 3];
            let hz = 3.8 + (bass as f64) * 1.8;
            pat_seq[((time * hz) as usize) % pat_seq.len()]
        };
        CatVisualKey {
            frame,
            blink,
            mood: if self.calm_toast { CatMood::Toast } else { self.mood },
            show_heart: self.heart_timer > 0.0,
            swatting: !self.calm_toast && self.swat_timer > 0.0,
            swat_dir: self.swat_dir,
            look_x: self.look_x,
            look_y: self.look_y,
            heart_phase: ((time * 3.8) as u8) % 2,
        }
    }
}

const HEAD_ROWS: [&str; 19] = [
    ".......kkk...........kkk.....................",
    "......kooook.......kooook....................",
    "......kopppok.....kopppok....................",
    ".....kooppppok...kopppook....................",
    ".....kooppppokkkkkoopppok....................",
    ".....koooookooddoookooook....................",
    "....koooooodddoooodddoooook..................",
    "....kooooooodoooooodooooook..................",
    "...koooooooooodddooooooooook.................",
    "...kooooooowwwwwwwwwoooooook.................",
    "...kooooowwwwwwwwwwwwwoooook.................",
    "...koooowwkeewwwwweekwwwoook.................",
    "...koooowweeswwwwweeswwwoook.................",
    "...koooowweeewwwwweeewwwoook.................",
    "....kooowppwwwwppwwwppwwoook.................",
    "....kwwwwwwwwwwkkwwwwwwwwook.................",
    ".....kwwwwwwwkkwwkkwwwwwwok..................",
    "......kkwwwwwwwwwwwwwwwkk....................",
    "........kkkkkkkkkkkkkkk......................",
];

const BODY_ROWS: [&str; 19] = [
    "......kkwwwwwwwwwwwwwwwkkkkk.................",
    "........kkkkkkkkkkkkkkkoohook................",
    ".......koowwwwwwwwwwwwkooohook...............",
    "......koowwwwwwwwwwwwwkooddoook..............",
    "......kowwwwwwwwwwwwwwkooooodook.............",
    ".....koowwwwwwwwwwwwwwkoooooohook............",
    ".....koowwwwwwwwwwwwwwkoooddoohook...........",
    ".....koowwwwwwwwwwwwwwkooooddoohook..........",
    ".....koowwwwwwwwwwwwwwkoooooooohook..........",
    ".....koowwwwwwwwwwwwwwkoooddoooohok..........",
    ".....koowwwwwwwwwwwwwwkooooddoooook..........",
    "......kowwwwwwwwwwwwwwkoooooooooook..........",
    "......kkoowwwwwwwwwwwwkoooooddoooook.........",
    ".......kkoowwwwwwwwwwwkoooooddoooook.........",
    "........kkwwwwwwwwwwwwkooooooooooook.........",
    ".........kwwwwggggwwwwkooooooooooook.........",
    ".........kwwwggggggwwwkddddddddddook.........",
    ".........kwwwggggggwwwkooooooooooook.........",
    ".........kkkkkkkkkkkkkkkkkkkkkkkkkk..........",
];

const LYING_BODY_ROWS: [&str; 15] = [
    ".........................kkkkkk..............",
    "......................kkkoooohhhkkk..........",
    ".....................kooooddooooohook........",
    "....................koooodddooooooodok.......",
    "...................kkoooooooooooooohook......",
    "........kkkkkkkkkkkoooddoooooddooooohok......",
    ".......koowwwwwwwwkoooddoooooddooooook.......",
    "......koowwwwwwwwwkooooooooooooooooook.......",
    "......kowwwwwwwwwwkoooooddoooooddooook.......",
    ".....koowwwwwwwwwwkoooooddoooooddooook.......",
    ".....koowwwwwwwwwwkoooooooooooooooook........",
    ".....koowwwwggggwwkoooooowwwwoooooook........",
    "......kwwwggggggwwkddddowwwwwwoooodok........",
    "......kwwwggggggwwkoooowwwwwwwwoooook........",
    "......kkkkkkkkkkkkkkkkkkkkkkkkkkkkkk.........",
];

const TOAST_BODY_ROWS: [&str; 19] = [
    "...................kkkkkkkkkk................",
    ".................kkoooohhhhoookk.............",
    "................koooddooooooodoook...........",
    "...............kooooodddooooooddook..........",
    "..............kooooooooooooooooooook.........",
    ".............koooddooooooddooooooohok........",
    "............kkoooddooooooddooooooohook.......",
    "...........koooooooooooooooooooooohook.......",
    "..........koowwwwwwwkoooooddoooooohook.......",
    ".........koowwwwwwwwkoooooddooooooook........",
    "........koowwwwwwwwwkoooooooooooooook........",
    ".......koowwwwwwwwwwkoooooddooooooook........",
    ".......kowwwwwwwwwwwkoooooddooooooook........",
    "......koowwwwwwwwwwwkoooooooooooooook........",
    "......kowwwwwwwwwwwwkoooooooooooooook........",
    "......kowwwwgggggwwwkdddddddddddddook........",
    "......kwwgwwgggggwwgkoooooooooooooook........",
    "......kwwggwwgggwwggkoooooooooooooook........",
    ".......kkkkkkkkkkkkkkkkkkkkkkkkkkkkk.........",
];

fn rgba_of(c: Rgb) -> [u8; 4] {
    [c.r, c.g, c.b, 255]
}

fn color_for(ch: u8, pal: &Palette) -> [u8; 4] {
    match ch {
        b'k' => rgba_of(pal.accent1.lerp(pal.bg_deep, 0.70)),
        b'o' => rgba_of(pal.accent1),
        b'd' => rgba_of(pal.accent1.lerp(pal.bg_deep, 0.32)),
        b'h' => rgba_of(pal.accent2),
        b'p' => rgba_of(pal.ansi_red.lerp(pal.accent3, 0.45)),
        b'w' => rgba_of(pal.fg_main),
        b'g' => rgba_of(pal.fg_muted2.lerp(pal.fg_main, 0.35)),
        b'e' => rgba_of(pal.bg_deep.lerp(pal.accent1, 0.12)),
        b's' => [255, 255, 255, 255],
        _ => [0, 0, 0, 0],
    }
}

fn stamp(grid: &mut [[u8; 45]; 36], y: usize, x_off: usize, pat: &str) {
    if y >= 36 {
        return;
    }
    for (i, b) in pat.bytes().enumerate() {
        let x = x_off + i;
        if x < 45 && b != b'.' {
            grid[y][x] = b;
        }
    }
}

fn draw_heart_above(grid: &mut [[u8; 45]; 36], y: usize, x: usize) {
    stamp(grid, y, x, ".pp.pp.");
    stamp(grid, y + 1, x, "psppppp");
    stamp(grid, y + 2, x, "ppppppp");
    stamp(grid, y + 3, x, ".ppppp.");
    stamp(grid, y + 4, x, "..ppp..");
    stamp(grid, y + 5, x, "...p...");
}

pub fn render_cat_rgba(vk: &CatVisualKey, pal: &Palette) -> Vec<u8> {
    let mut grid = [[b'.'; 45]; 36];

    // 1) Body
    if vk.mood == CatMood::Toast {
        for (i, row) in TOAST_BODY_ROWS.iter().enumerate() {
            let y = 17 + i;
            for (x, b) in row.bytes().take(45).enumerate() {
                if b != b'.' {
                    grid[y][x] = b;
                }
            }
        }
    } else if vk.mood == CatMood::PlayLie {
        for (i, row) in LYING_BODY_ROWS.iter().enumerate() {
            let y = 21 + i;
            for (x, b) in row.bytes().take(45).enumerate() {
                if b != b'.' {
                    grid[y][x] = b;
                }
            }
        }
    } else {
        for (i, row) in BODY_ROWS.iter().enumerate() {
            let y = 17 + i;
            for (x, b) in row.bytes().take(45).enumerate() {
                if b != b'.' {
                    grid[y][x] = b;
                }
            }
        }
    }

    // 2) Head (tucked low & cozy in Toast / Petting / PlayLie so heart floats cleanly right above!)
    let head_dy = if vk.mood == CatMood::Toast {
        8usize
    } else if vk.mood == CatMood::PlayLie {
        7usize
    } else if vk.mood == CatMood::Petting {
        6usize
    } else if vk.frame == 2 {
        1usize
    } else {
        0usize
    };
    for (i, row) in HEAD_ROWS.iter().enumerate() {
        let y = i + head_dy;
        if y < 36 {
            for (x, b) in row.bytes().take(45).enumerate() {
                if b != b'.' {
                    grid[y][x] = b;
                }
            }
        }
    }

    // 3) Facial expressions
    if vk.mood == CatMood::Petting || (vk.mood == CatMood::Toast && vk.show_heart) {
        // Happy ^ ^ closed eyes + rosy cheeks!
        stamp(&mut grid, 11 + head_dy, 10, "wkwww");
        stamp(&mut grid, 11 + head_dy, 17, "wwwkw");
        stamp(&mut grid, 12 + head_dy, 10, "kek");
        stamp(&mut grid, 12 + head_dy, 18, "kek");
        stamp(&mut grid, 13 + head_dy, 10, "www");
        stamp(&mut grid, 13 + head_dy, 18, "www");
        stamp(&mut grid, 14 + head_dy, 8, "ppp");
        stamp(&mut grid, 14 + head_dy, 21, "ppp");
    } else if vk.mood == CatMood::Toast || vk.blink {
        // Peacefully closed eyes
        stamp(&mut grid, 11 + head_dy, 10, "www");
        stamp(&mut grid, 11 + head_dy, 18, "www");
        stamp(&mut grid, 12 + head_dy, 10, "eee");
        stamp(&mut grid, 12 + head_dy, 18, "eee");
        stamp(&mut grid, 13 + head_dy, 10, "www");
        stamp(&mut grid, 13 + head_dy, 18, "www");
    } else if vk.look_y < 0 {
        stamp(&mut grid, 11 + head_dy, 10, "eee");
        stamp(&mut grid, 11 + head_dy, 18, "eee");
        stamp(&mut grid, 12 + head_dy, 10, "ees");
        stamp(&mut grid, 12 + head_dy, 18, "ees");
        stamp(&mut grid, 13 + head_dy, 10, "www");
        stamp(&mut grid, 13 + head_dy, 18, "www");
    } else if vk.look_x < 0 {
        stamp(&mut grid, 11 + head_dy, 10, "ees");
        stamp(&mut grid, 11 + head_dy, 18, "ees");
        stamp(&mut grid, 12 + head_dy, 10, "eew");
        stamp(&mut grid, 12 + head_dy, 18, "eew");
        stamp(&mut grid, 13 + head_dy, 10, "eew");
        stamp(&mut grid, 13 + head_dy, 18, "eew");
    } else if vk.look_x > 0 {
        stamp(&mut grid, 11 + head_dy, 10, "see");
        stamp(&mut grid, 11 + head_dy, 18, "see");
        stamp(&mut grid, 12 + head_dy, 10, "wee");
        stamp(&mut grid, 12 + head_dy, 18, "wee");
        stamp(&mut grid, 13 + head_dy, 10, "wee");
        stamp(&mut grid, 13 + head_dy, 18, "wee");
    }

    // 4) Paws (tucked cleanly in Toast loaf! Active patting/swatting otherwise)
    if vk.mood != CatMood::Toast {
        stamp(&mut grid, 31, 10, "kkkkkk");
        stamp(&mut grid, 32, 9, "kwwwwwwk");
        stamp(&mut grid, 33, 9, "kwwwwwwk");
        stamp(&mut grid, 34, 9, "kwwppwwk");
        stamp(&mut grid, 35, 9, "kkkkkkkk");

        if vk.swatting {
            if vk.swat_dir > 0 {
                stamp(&mut grid, 17 + head_dy / 2, 29, "kkkkk");
                stamp(&mut grid, 18 + head_dy / 2, 28, "kwwppwk");
                stamp(&mut grid, 19 + head_dy / 2, 27, "kwwwwwwk");
                stamp(&mut grid, 20 + head_dy / 2, 26, "kwwwwwk");
                stamp(&mut grid, 21 + head_dy / 2, 26, "kkkkkk");
                stamp(&mut grid, 16 + head_dy / 2, 36, "h");
                stamp(&mut grid, 18 + head_dy / 2, 37, "h");
            } else {
                stamp(&mut grid, 17 + head_dy / 2, 1, "kkkkk");
                stamp(&mut grid, 18 + head_dy / 2, 0, "kppwwk");
                stamp(&mut grid, 19 + head_dy / 2, 0, "kppwwwk");
                stamp(&mut grid, 20 + head_dy / 2, 1, "kwwwwwk");
                stamp(&mut grid, 21 + head_dy / 2, 2, "kwwwwk");
                stamp(&mut grid, 22 + head_dy / 2, 3, "kkkkk");
                stamp(&mut grid, 14 + head_dy / 2, 1, "h");
                stamp(&mut grid, 15 + head_dy / 2, 0, "h");
            }
        } else if vk.mood == CatMood::PlayLie {
            stamp(&mut grid, 31, 1, "kkkkkkk");
            stamp(&mut grid, 32, 0, "kwwwwwwk");
            stamp(&mut grid, 33, 0, "kwwppwwk");
            stamp(&mut grid, 34, 0, "kwwggwwk");
            stamp(&mut grid, 35, 0, "kkkkkkkk");
        } else {
            match vk.frame {
                1 => {
                    stamp(&mut grid, 23, 3, "kkkkk");
                    stamp(&mut grid, 24, 2, "kwwppwk");
                    stamp(&mut grid, 25, 2, "kwwppwk");
                    stamp(&mut grid, 26, 2, "kwwwwwk");
                    stamp(&mut grid, 27, 3, "kwwwwk");
                    stamp(&mut grid, 28, 4, "kkkkk");
                }
                2 => {
                    stamp(&mut grid, 30, 3, "kkkkk");
                    stamp(&mut grid, 31, 2, "kwwwwk");
                    stamp(&mut grid, 32, 2, "kwwwwwk");
                    stamp(&mut grid, 33, 1, "kwwwwwwk");
                    stamp(&mut grid, 34, 1, "kwwggwwk");
                    stamp(&mut grid, 35, 1, "kkkkkkkk");
                    stamp(&mut grid, 33, 0, "h");
                    stamp(&mut grid, 31, 0, "h");
                }
                _ => {
                    stamp(&mut grid, 29, 4, "kkkkk");
                    stamp(&mut grid, 30, 3, "kwwwwk");
                    stamp(&mut grid, 31, 2, "kwwwwwk");
                    stamp(&mut grid, 32, 2, "kwwwwwk");
                    stamp(&mut grid, 33, 2, "kwwppwk");
                    stamp(&mut grid, 34, 2, "kwwggwk");
                    stamp(&mut grid, 35, 2, "kkkkkkk");
                }
            }
        }
    }

    // 5) Fluffy striped tabby tail waving gently on the right
    match vk.frame % 4 {
        0 => {
            stamp(&mut grid, 29, 35, "kkkk");
            stamp(&mut grid, 30, 35, "koook");
            stamp(&mut grid, 31, 35, "kddook");
            stamp(&mut grid, 32, 35, "koooook");
            stamp(&mut grid, 33, 35, "kddoook");
            stamp(&mut grid, 34, 34, "koooook");
            stamp(&mut grid, 35, 34, "kkkkkkk");
        }
        1 => {
            stamp(&mut grid, 24, 39, "kkk");
            stamp(&mut grid, 25, 38, "koook");
            stamp(&mut grid, 26, 38, "kdook");
            stamp(&mut grid, 27, 37, "koook");
            stamp(&mut grid, 28, 36, "kdook");
            stamp(&mut grid, 29, 35, "koook");
            stamp(&mut grid, 30, 35, "kdook");
            stamp(&mut grid, 31, 35, "koook");
            stamp(&mut grid, 32, 34, "koook");
            stamp(&mut grid, 33, 34, "kdook");
            stamp(&mut grid, 34, 34, "koook");
            stamp(&mut grid, 35, 34, "kkkk");
        }
        2 => {
            stamp(&mut grid, 20, 40, "kkk");
            stamp(&mut grid, 21, 39, "koook");
            stamp(&mut grid, 22, 39, "kdook");
            stamp(&mut grid, 23, 38, "koook");
            stamp(&mut grid, 24, 38, "kdook");
            stamp(&mut grid, 25, 37, "koook");
            stamp(&mut grid, 26, 37, "kdook");
            stamp(&mut grid, 27, 36, "koook");
            stamp(&mut grid, 28, 36, "kdook");
            stamp(&mut grid, 29, 35, "koook");
            stamp(&mut grid, 30, 35, "koook");
            stamp(&mut grid, 31, 35, "kdook");
            stamp(&mut grid, 32, 34, "koook");
            stamp(&mut grid, 33, 34, "koook");
            stamp(&mut grid, 34, 34, "kdook");
            stamp(&mut grid, 35, 34, "kkkk");
        }
        _ => {
            stamp(&mut grid, 22, 37, "kkk");
            stamp(&mut grid, 23, 36, "koook");
            stamp(&mut grid, 24, 36, "kdook");
            stamp(&mut grid, 25, 36, "koook");
            stamp(&mut grid, 26, 36, "kdook");
            stamp(&mut grid, 27, 35, "koook");
            stamp(&mut grid, 28, 35, "kdook");
            stamp(&mut grid, 29, 35, "koook");
            stamp(&mut grid, 30, 35, "koook");
            stamp(&mut grid, 31, 35, "kdook");
            stamp(&mut grid, 32, 34, "koook");
            stamp(&mut grid, 33, 34, "koook");
            stamp(&mut grid, 34, 34, "kdook");
            stamp(&mut grid, 35, 34, "kkkk");
        }
    }

    // 6) Cute glowing pink heart floating RIGHT ABOVE her head on click!
    if vk.show_heart {
        let hy = 1 - (vk.heart_phase as usize).min(1);
        draw_heart_above(&mut grid, hy, 12);
    }

    let mut rgba = vec![0u8; (CAT_W * CAT_H * 4) as usize];
    for sy in 0..36usize {
        for sx in 0..45usize {
            let c = color_for(grid[sy][sx], pal);
            for dy in 0..3usize {
                for dx in 0..3usize {
                    let py = sy * 3 + dy;
                    let px = sx * 3 + dx;
                    let idx = (py * CAT_W as usize + px) * 4;
                    rgba[idx..idx + 4].copy_from_slice(&c);
                }
            }
        }
    }
    rgba
}
