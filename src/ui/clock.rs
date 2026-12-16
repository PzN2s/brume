use crate::theme::Palette;
use ratatui::widgets::canvas::{Context, Line as CanvasLine, Points};

fn digit_segments(d: char) -> [bool; 7] {
    // 0:top, 1:top-l, 2:top-r, 3:mid, 4:bot-l, 5:bot-r, 6:bot
    match d {
        '0' => [true, true, true, false, true, true, true],
        '1' => [false, false, true, false, false, true, false],
        '2' => [true, false, true, true, true, false, true],
        '3' => [true, false, true, true, false, true, true],
        '4' => [false, true, true, true, false, true, false],
        '5' => [true, true, false, true, false, true, true],
        '6' => [true, true, false, true, true, true, true],
        '7' => [true, false, true, false, false, true, false],
        '8' => [true, true, true, true, true, true, true],
        '9' => [true, true, true, true, false, true, true],
        _ => [false; 7],
    }
}

pub fn draw_canvas_clock(ctx: &mut Context<'_>, pal: &Palette, hhmm: &str, time: f64) {
    let chars: Vec<char> = hhmm.chars().take(5).collect();
    if chars.len() < 5 {
        return;
    }

    // Center bounds: x in [29..71], y in [41..59]
    let digit_w = 7.0;
    let digit_h = 16.0;
    let y0 = 42.0;
    let y_mid = y0 + digit_h * 0.5;
    let y1 = y0 + digit_h;

    let x_slots = [30.0, 40.0, 50.0, 53.0, 63.0];
    let col_on = pal.accent1.to_color();
    let col_off = pal.bg_elevated.to_color();

    for (idx, &ch) in chars.iter().enumerate() {
        let x0 = x_slots[idx];
        if ch == ':' {
            if (time * 2.0).sin() > -0.3 {
                let dots = [(x0, y0 + 5.0), (x0, y0 + 11.0)];
                ctx.draw(&Points {
                    coords: &dots,
                    color: pal.accent2.to_color(),
                });
            }
            continue;
        }

        let segs = digit_segments(ch);
        let x1 = x0 + digit_w;
        let seg_coords = [
            (x0 + 0.8, y1, x1 - 0.8, y1),       // 0 top
            (x0, y1 - 0.8, x0, y_mid + 0.6),   // 1 top-left
            (x1, y1 - 0.8, x1, y_mid + 0.6),   // 2 top-right
            (x0 + 0.8, y_mid, x1 - 0.8, y_mid), // 3 middle
            (x0, y_mid - 0.6, x0, y0 + 0.8),   // 4 bot-left
            (x1, y_mid - 0.6, x1, y0 + 0.8),   // 5 bot-right
            (x0 + 0.8, y0, x1 - 0.8, y0),       // 6 bottom
        ];

        for (si, &(sx1, sy1, sx2, sy2)) in seg_coords.iter().enumerate() {
            if segs[si] {
                ctx.draw(&CanvasLine {
                    x1: sx1,
                    y1: sy1,
                    x2: sx2,
                    y2: sy2,
                    color: col_on,
                });
            } else {
                ctx.draw(&CanvasLine {
                    x1: sx1,
                    y1: sy1,
                    x2: sx2,
                    y2: sy2,
                    color: col_off,
                });
            }
        }
    }
}
