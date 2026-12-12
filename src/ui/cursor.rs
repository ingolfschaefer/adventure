//! The engine-drawn pixel cursor.

use crate::gfx::{Bitmap, rgb};

/// Draws a small crosshair centred on (x, y). `hot` highlights it (over a hotspot).
pub fn draw_crosshair(c: &mut Bitmap, x: i32, y: i32, hot: bool) {
    let fg = if hot { rgb(255, 230, 90) } else { rgb(235, 235, 235) };
    let sh = rgb(20, 14, 24);
    let arms: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    // shadow first, offset by one pixel
    for (dx, dy) in arms {
        for k in 2..=5 {
            c.plot(x + dx * k + 1, y + dy * k + 1, sh);
        }
    }
    for (dx, dy) in arms {
        for k in 2..=5 {
            c.plot(x + dx * k, y + dy * k, fg);
        }
    }
    if hot {
        c.plot(x, y, fg);
    }
}

/// The dev tools' arrow pointer: `#` outline, `.` fill, hotspot at the tip (0, 0).
#[rustfmt::skip]
const ARROW: [&str; 12] = [
    "#",
    "##",
    "#.#",
    "#..#",
    "#...#",
    "#....#",
    "#.....#",
    "#..####",
    "#.#.#",
    "## #.#",
    "    #.#",
    "     #",
];

/// Draws an arrow pointer with its tip at (x, y) (the dev tools' cursor).
pub fn draw_arrow(c: &mut Bitmap, x: i32, y: i32) {
    let (outline, fill) = (rgb(20, 14, 24), rgb(245, 245, 245));
    for (dy, row) in ARROW.iter().enumerate() {
        for (dx, ch) in row.chars().enumerate() {
            let col = match ch {
                '#' => outline,
                '.' => fill,
                _ => continue,
            };
            c.plot(x + dx as i32, y + dy as i32, col);
        }
    }
}
