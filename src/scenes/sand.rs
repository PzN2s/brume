use crate::theme::Palette;
use rand::Rng;
use ratatui::layout::Rect;
use ratatui::symbols::Marker;
use ratatui::widgets::canvas::{Canvas, Context, Points};
use ratatui::Frame;

const W: usize = 160;
const H: usize = 80;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Element {
    Sand,
    Water,
    Ember,
    Erase,
}

impl Element {
    pub fn name(self) -> &'static str {
        match self {
            Element::Sand => "sand",
            Element::Water => "water",
            Element::Ember => "ember",
            Element::Erase => "erase",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Element::Sand => Element::Water,
            Element::Water => Element::Ember,
            Element::Ember => Element::Erase,
            Element::Erase => Element::Sand,
        }
    }
}

pub struct SandScene {
    grid: Vec<u8>,
    pub element: Element,
    step_acc: f64,
    time: f64,
}

impl SandScene {
    pub fn new() -> Self {
        let mut s = Self {
            grid: vec![0; W * H],
            element: Element::Sand,
            step_acc: 0.0,
            time: 0.0,
        };
        s.paint_brush(50.0, 38.0, Element::Sand, 6);
        s
    }

    pub fn clear(&mut self) {
        self.grid.fill(0);
    }

    pub fn cycle_element(&mut self) -> Element {
        self.element = self.element.next();
        self.element
    }

    pub fn paint_at(&mut self, cx: f64, cy: f64) {
        self.paint_brush(cx, cy, self.element, 2);
    }

    #[inline]
    fn is_clock_cell(x: usize, y: usize, clock_box: bool) -> bool {
        clock_box && (45..=115).contains(&x) && (33..=47).contains(&y)
    }

    fn paint_brush(&mut self, cx: f64, cy: f64, el: Element, radius: isize) {
        let gx = ((cx / 100.0) * (W as f64)).round().clamp(0.0, (W - 1) as f64) as isize;
        let gy = ((cy / 100.0) * (H as f64)).round().clamp(0.0, (H - 1) as f64) as isize;
        let val = match el {
            Element::Erase => 0,
            Element::Sand => 1,
            Element::Water => 2,
            Element::Ember => 3,
        };
        let r = if el == Element::Erase { radius + 2 } else { radius };
        let mut rng = rand::thread_rng();
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy > r * r {
                    continue;
                }
                if val != 0 && rng.gen_bool(0.35) {
                    continue;
                }
                let nx = gx + dx;
                let ny = gy + dy;
                if nx >= 0 && nx < W as isize && ny >= 1 && ny < H as isize {
                    self.grid[(ny as usize) * W + (nx as usize)] = val;
                }
            }
        }
    }

    pub fn on_click(&mut self, x: f64, y: f64) {
        self.paint_brush(x, y, self.element, 4);
    }

    pub fn update(&mut self, dt: f64, audio: f32, mouse_down_pos: Option<(f64, f64)>, clock_box: bool) {
        self.time += dt;
        if let Some((mx, my)) = mouse_down_pos {
            self.paint_at(mx, my);
        }

        if audio > 0.28 {
            let sway = (self.time * 2.5).sin() * 14.0;
            self.paint_brush(50.0 + sway, 92.0, self.element, 1);
        }

        self.step_acc += dt;
        while self.step_acc >= 0.025 {
            self.step_acc -= 0.025;
            self.step_physics(clock_box);
        }
    }

    fn step_physics(&mut self, clock_box: bool) {
        let mut rng = rand::thread_rng();

        for y in 1..H {
            let left_first = rng.gen_bool(0.5);
            for ix in 0..W {
                let x = if left_first { ix } else { W - 1 - ix };
                let idx = y * W + x;
                let cell = self.grid[idx];
                if cell == 1 {
                    let below = (y - 1) * W + x;
                    let can_below = !Self::is_clock_cell(x, y - 1, clock_box)
                        && (self.grid[below] == 0 || self.grid[below] == 2);
                    if can_below {
                        self.grid.swap(idx, below);
                    } else {
                        let d1 = if rng.gen_bool(0.5) { -1isize } else { 1 };
                        for dx in [d1, -d1] {
                            let nx = x as isize + dx;
                            if nx >= 0 && nx < W as isize {
                                let ux = nx as usize;
                                let diag = (y - 1) * W + ux;
                                if !Self::is_clock_cell(ux, y - 1, clock_box)
                                    && (self.grid[diag] == 0 || self.grid[diag] == 2)
                                {
                                    self.grid.swap(idx, diag);
                                    break;
                                }
                            }
                        }
                    }
                } else if cell == 2 {
                    let below = (y - 1) * W + x;
                    if !Self::is_clock_cell(x, y - 1, clock_box) && self.grid[below] == 0 {
                        self.grid.swap(idx, below);
                    } else {
                        let d1 = if rng.gen_bool(0.5) { -1isize } else { 1 };
                        let mut moved = false;
                        for dx in [d1, -d1] {
                            let nx = x as isize + dx;
                            if nx >= 0 && nx < W as isize {
                                let ux = nx as usize;
                                let diag = (y - 1) * W + ux;
                                if !Self::is_clock_cell(ux, y - 1, clock_box) && self.grid[diag] == 0 {
                                    self.grid.swap(idx, diag);
                                    moved = true;
                                    break;
                                }
                            }
                        }
                        if !moved {
                            for dx in [d1, -d1] {
                                let nx = x as isize + dx;
                                if nx >= 0 && nx < W as isize {
                                    let ux = nx as usize;
                                    let side = y * W + ux;
                                    if !Self::is_clock_cell(ux, y, clock_box) && self.grid[side] == 0 {
                                        self.grid.swap(idx, side);
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        for y in (0..H - 1).rev() {
            for x in 0..W {
                let idx = y * W + x;
                if self.grid[idx] == 3 {
                    if rng.gen_bool(0.03) {
                        self.grid[idx] = 0;
                        continue;
                    }
                    let dx: isize = rng.gen_range(-1..=1);
                    let nx = (x as isize + dx).clamp(0, (W - 1) as isize) as usize;
                    let up = (y + 1) * W + nx;
                    if !Self::is_clock_cell(nx, y + 1, clock_box) && self.grid[up] == 0 {
                        self.grid.swap(idx, up);
                    }
                }
            }
        }
    }

    pub fn draw_on(&self, ctx: &mut Context<'_>, pal: &Palette) {
        let mut sand_pts = Vec::new();
        let mut water_pts = Vec::new();
        let mut ember_pts = Vec::new();
        let sx = 100.0 / W as f64;
        let sy = 100.0 / H as f64;

        for y in 0..H {
            for x in 0..W {
                let c = self.grid[y * W + x];
                if c == 0 {
                    continue;
                }
                let pt = ((x as f64 + 0.5) * sx, (y as f64 + 0.5) * sy);
                match c {
                    1 => sand_pts.push(pt),
                    2 => water_pts.push(pt),
                    _ => ember_pts.push(pt),
                }
            }
        }

        ctx.draw(&Points { coords: &sand_pts, color: pal.accent1.to_color() });
        ctx.draw(&Points { coords: &water_pts, color: pal.accent2.to_color() });
        ctx.draw(&Points { coords: &ember_pts, color: pal.accent3.to_color() });
    }

    pub fn render(&self, frame: &mut Frame, area: Rect, pal: &Palette, clock: Option<&str>) {
        let canvas = Canvas::default()
            .background_color(pal.bg_deep.to_color())
            .marker(Marker::Braille)
            .x_bounds([0.0, 100.0])
            .y_bounds([0.0, 100.0])
            .paint(|ctx| {
                self.draw_on(ctx, pal);
                if let Some(hhmm) = clock {
                    crate::ui::clock::draw_canvas_clock(ctx, pal, hhmm, self.time);
                }
            });
        frame.render_widget(canvas, area);
    }
}
