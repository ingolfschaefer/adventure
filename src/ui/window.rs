//! Small movable windows on the screen (immediate mode). The title bar moves a window and brings
//! it to the front, `▾` folds it to its title bar (as does a double click on the title), `×`
//! closes it, and the corner at the lower right resizes it.

use super::Ui;
use crate::gfx::Rect;
use crate::platform::{Input, LEFT, RIGHT};
use crate::text::Align;

#[derive(Clone, Debug)]
pub struct Window {
    pub title: String,
    /// The frame, title bar included.
    pub rect: Rect,
    pub open: bool,
    pub folded: bool,
    /// Smallest size when resizing.
    pub min: (i32, i32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Grab {
    Move,
    Resize,
}

/// The windows of one screen.
#[derive(Clone, Debug)]
pub struct Desk {
    pub wins: Vec<Window>,
    /// Indices into `wins`, back to front.
    order: Vec<usize>,
    /// The window being moved or resized and where it was grabbed (relative to its corner).
    grab: Option<(usize, Grab, (i32, i32))>,
    /// Where windows may be.
    pub bounds: Rect,
    pub title_h: i32,
}

/// Width of the fold and close buttons in the title bar.
const BUTTON_W: i32 = 8;
/// Size of the resize corner.
const GRIP: i32 = 5;

impl Desk {
    pub fn new(bounds: Rect, title_h: i32) -> Desk {
        Desk { wins: Vec::new(), order: Vec::new(), grab: None, bounds, title_h }
    }

    /// Adds a closed window; returns its index.
    pub fn add(&mut self, title: &str, rect: Rect) -> usize {
        let min = (60.min(rect.w), (self.title_h * 3).min(rect.h));
        self.wins.push(Window { title: title.into(), rect, open: false, folded: false, min });
        self.order.push(self.wins.len() - 1);
        self.wins.len() - 1
    }

    /// The frame as drawn: just the title bar when folded.
    pub fn frame(&self, i: usize) -> Rect {
        let w = &self.wins[i];
        if w.folded { Rect::new(w.rect.x, w.rect.y, w.rect.w, self.title_h + 1) } else { w.rect }
    }

    /// Open windows, back to front.
    pub fn visible(&self) -> Vec<usize> {
        self.order.iter().copied().filter(|&i| self.wins[i].open).collect()
    }

    /// The open window in front at `p`.
    pub fn at(&self, p: (i32, i32)) -> Option<usize> {
        self.visible().into_iter().rev().find(|&i| self.frame(i).contains(p.0, p.1))
    }

    /// Whether a window is being moved or resized.
    pub fn busy(&self) -> bool {
        self.grab.is_some()
    }

    pub fn raise(&mut self, i: usize) {
        self.order.retain(|&j| j != i);
        self.order.push(i);
    }

    /// Opens (in front) or closes window `i`.
    pub fn show(&mut self, i: usize, open: bool) {
        self.wins[i].open = open;
        if open {
            self.wins[i].folded = false;
            self.raise(i);
            self.clamp(i);
        }
    }

    pub fn toggle(&mut self, i: usize) {
        self.show(i, !self.wins[i].open);
    }

    /// Keeps the title bar on the screen and the window no larger than the screen.
    fn clamp(&mut self, i: usize) {
        let (b, th) = (self.bounds, self.title_h);
        let r = &mut self.wins[i].rect;
        r.w = r.w.min(b.w);
        r.h = r.h.min(b.h);
        r.x = r.x.clamp(b.x, b.right() - r.w);
        r.y = r.y.clamp(b.y, b.bottom() - th - 1);
    }

    /// Moving, resizing, folding, closing and bringing to the front; call before drawing.
    /// Returns true when the input was used for that.
    pub fn handle(&mut self, input: &Input) -> bool {
        let Some(p) = input.mouse else { return self.grab.take().is_some() };
        if let Some((i, g, off)) = self.grab {
            if !input.down[LEFT] {
                self.grab = None;
                return true;
            }
            let (min, r) = (self.wins[i].min, &mut self.wins[i].rect);
            match g {
                Grab::Move => (r.x, r.y) = (p.0 - off.0, p.1 - off.1),
                Grab::Resize => {
                    r.w = (p.0 + off.0 - r.x).clamp(min.0, self.bounds.right() - r.x);
                    r.h = (p.1 + off.1 - r.y).clamp(min.1, self.bounds.bottom() - r.y);
                }
            }
            self.clamp(i);
            return true;
        }
        if !input.pressed[LEFT] && !input.pressed[RIGHT] {
            return false;
        }
        let Some(i) = self.at(p) else { return false };
        self.raise(i);
        let f = self.frame(i);
        if !input.pressed[LEFT] {
            return false;
        }
        let w = &mut self.wins[i];
        if p.1 < f.y + self.title_h {
            if p.0 < f.x + BUTTON_W || input.double_click {
                w.folded = !w.folded;
            } else if p.0 >= f.right() - BUTTON_W {
                w.open = false;
            } else {
                self.grab = Some((i, Grab::Move, (p.0 - f.x, p.1 - f.y)));
            }
            return true;
        }
        if !w.folded && p.0 >= f.right() - GRIP && p.1 >= f.bottom() - GRIP {
            self.grab = Some((i, Grab::Resize, (f.right() - p.0, f.bottom() - p.1)));
            return true;
        }
        false
    }

    /// The input for the content of window `i`: without the mouse where another window is in
    /// front, over the title bar, or while a window is moved (clicks still take the keyboard
    /// focus away from text inputs).
    pub fn input_for(&self, i: usize, input: &Input) -> Input {
        let f = self.frame(i);
        let ours = input
            .mouse
            .is_some_and(|p| self.grab.is_none() && self.at(p) == Some(i) && p.1 >= f.y + self.title_h);
        if ours { input.clone() } else { Input { mouse: None, wheel: 0.0, ..input.clone() } }
    }

    /// Draws window `i`'s frame and title bar; returns its content area, or None when folded.
    pub fn draw(&self, ui: &mut Ui, i: usize) -> Option<Rect> {
        let (w, f, th) = (&self.wins[i], self.frame(i), self.title_h);
        let t = ui.theme;
        let front = self.order.last() == Some(&i);
        ui.panel(f, t.panel, Some(if front { t.accent } else { t.border }));
        let bar = Rect::new(f.x + 1, f.y + 1, f.w - 2, th - 1);
        ui.c.fill_rect(bar, if front { t.selection } else { t.button_bg });
        let fold = if w.folded { "▸" } else { "▾" };
        ui.label(Rect::new(f.x + 2, f.y, BUTTON_W, th), fold, t.text_dim, Align::Left);
        let title = Rect::new(f.x + BUTTON_W + 1, f.y, f.w - 2 * BUTTON_W - 2, th);
        ui.label(title, &w.title, if front { t.text_hover } else { t.text }, Align::Left);
        let close = Rect::new(f.right() - BUTTON_W, f.y, BUTTON_W - 1, th);
        let hover = ui.hover(close) && self.at(ui.input.mouse.unwrap_or_default()) == Some(i);
        ui.label(close, "×", if hover { t.error } else { t.text_dim }, Align::Center);
        if w.folded {
            return None;
        }
        for d in 0..3 {
            ui.c.plot(f.right() - 2 - d, f.bottom() - 4 + d, t.border);
            ui.c.plot(f.right() - 2, f.bottom() - 2 - d, t.border);
        }
        Some(Rect::new(f.x + 2, f.y + th + 1, f.w - 4, f.h - th - 3))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn click(x: i32, y: i32) -> Input {
        let mut i = Input { mouse: Some((x, y)), ..Default::default() };
        i.pressed[LEFT] = true;
        i.down[LEFT] = true;
        i
    }

    #[test]
    fn move_fold_close_and_front() {
        let mut d = Desk::new(Rect::new(0, 9, 320, 231), 9);
        let a = d.add("a", Rect::new(10, 20, 100, 80));
        let b = d.add("b", Rect::new(50, 40, 100, 80));
        d.show(a, true);
        d.show(b, true);
        assert_eq!(d.at((60, 50)), Some(b), "the window opened last is in front");
        // a click on a brings it to the front, its content gets the mouse, b's does not
        assert!(!d.handle(&click(20, 50)));
        assert_eq!(d.at((60, 50)), Some(a));
        assert!(d.input_for(a, &click(60, 50)).mouse.is_some());
        assert!(d.input_for(b, &click(60, 50)).mouse.is_none());
        // dragging the title bar moves it, but not off the screen
        assert!(d.handle(&click(40, 22)));
        let mut drag = click(400, 0);
        drag.pressed[LEFT] = false;
        d.handle(&drag);
        assert_eq!((d.wins[a].rect.x, d.wins[a].rect.y), (220, 9));
        d.handle(&Input { mouse: Some((400, 0)), ..Default::default() });
        // fold, then close
        d.handle(&click(222, 12));
        assert!(d.wins[a].folded);
        assert_eq!(d.frame(a).h, 10);
        d.handle(&click(316, 12));
        assert!(!d.wins[a].open);
        assert_eq!(d.at((230, 12)), None);
    }
}
