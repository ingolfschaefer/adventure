//! A list that pops up below a button (dropdown menus, choosing from many): a click picks an
//! entry, a click elsewhere or Esc closes it.

use super::{Scroll, Ui};
use crate::gfx::Rect;
use crate::platform::{Key, LEFT, RIGHT};
use crate::text::{Align, Font};

#[derive(Clone, Debug)]
pub struct PopupList {
    /// Shown above the entries when not empty.
    pub title: String,
    pub options: Vec<String>,
    /// The button it belongs to.
    pub anchor: Rect,
    scroll: Scroll,
    /// Opened during this frame: the click that opened it does not close it again.
    fresh: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Nothing,
    Picked(usize),
    Closed,
}

impl PopupList {
    pub fn new(title: impl Into<String>, options: Vec<String>, anchor: Rect) -> PopupList {
        PopupList { title: title.into(), options, anchor, scroll: Scroll::default(), fresh: true }
    }

    /// Below the anchor, or above it when there is no room below; within `bounds`.
    pub fn rect(&self, font: &Font, bounds: Rect) -> Rect {
        let rows = self.options.len() as i32 + i32::from(!self.title.is_empty());
        let text_w = self.options.iter().chain([&self.title]).map(|s| font.width(s)).max().unwrap_or(0);
        let w = (text_w + 6 + font.line_h).max(self.anchor.w).min(bounds.w);
        let h = (rows * font.line_h + 4).min(bounds.h);
        let below = self.anchor.bottom() + h <= bounds.bottom();
        let y = if below { self.anchor.bottom() } else { (self.anchor.y - h).max(bounds.y) };
        Rect::new(self.anchor.x.clamp(bounds.x, bounds.right() - w), y, w, h)
    }

    /// Draws the list and handles its input (all of it: nothing below should see the mouse).
    pub fn show(&mut self, ui: &mut Ui, bounds: Rect) -> Pick {
        let input = ui.input;
        let fresh = std::mem::take(&mut self.fresh);
        let (t, lh) = (ui.theme, ui.font.line_h);
        let r = self.rect(ui.font, bounds);
        ui.panel(r, t.panel, Some(t.accent));
        let mut y = r.y + 2;
        if !self.title.is_empty() {
            ui.label(Rect::new(r.x + 3, y, r.w - 6, lh), &self.title, t.accent, Align::Left);
            y += lh;
        }
        let rows = Rect::new(r.x + 1, y, r.w - 2, r.bottom() - 2 - y);
        let visible = (rows.h / lh).max(1);
        let max = self.options.len() as i32 - visible;
        if ui.hover(r) && input.wheel != 0.0 {
            self.scroll.offset -= input.wheel.signum() as i32;
        }
        let bar = Rect::new(rows.right() - lh, rows.y, lh, rows.h);
        if max > 0 {
            if ui.arrow(Rect::new(bar.x, bar.y, lh, lh), true, self.scroll.offset > 0) && !fresh {
                self.scroll.offset -= 1;
            }
            if ui.arrow(Rect::new(bar.x, bar.bottom() - lh, lh, lh), false, self.scroll.offset < max)
                && !fresh
            {
                self.scroll.offset += 1;
            }
        }
        self.scroll.clamp(max);
        let text_w = if max > 0 { rows.w - lh } else { rows.w };
        let mut pick = Pick::Nothing;
        for (k, opt) in
            self.options.iter().enumerate().skip(self.scroll.offset as usize).take(visible as usize)
        {
            let row = Rect::new(rows.x, y, text_w, lh);
            let hover = ui.hover(row);
            if hover {
                ui.c.fill_rect(row, t.selection);
                if input.pressed[LEFT] && !fresh {
                    pick = Pick::Picked(k);
                }
            }
            ui.label(
                Rect::new(row.x + 2, row.y, row.w - 4, lh),
                opt,
                if hover { t.text_hover } else { t.text },
                Align::Left,
            );
            y += lh;
        }
        let elsewhere = (input.pressed[LEFT] || input.pressed[RIGHT]) && !ui.hover(r);
        if pick == Pick::Nothing && (input.key(Key::Escape) || (elsewhere && !fresh)) {
            pick = Pick::Closed;
        }
        pick
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::Bitmap;
    use crate::platform::Input;
    use crate::ui::Theme;

    #[test]
    fn opens_below_picks_and_closes() {
        let (font, theme) = (Font::dev(), Theme::dev());
        let mut c = Bitmap::new(320, 240);
        let bounds = Rect::new(0, 0, 320, 240);
        let opts: Vec<String> = ["one", "two", "three"].map(String::from).to_vec();
        let mut p = PopupList::new("", opts, Rect::new(300, 0, 20, 9));
        let r = p.rect(&font, bounds);
        assert_eq!((r.y, r.right()), (9, 320), "below the button, inside the screen");
        let mut click = Input { mouse: Some((r.x + 4, r.y + 2 + 8 + 3)), ..Default::default() };
        click.pressed[LEFT] = true;
        // the click that opened it does nothing
        assert_eq!(p.show(&mut Ui::new(&mut c, &font, &click, &theme), bounds), Pick::Nothing);
        assert_eq!(p.show(&mut Ui::new(&mut c, &font, &click, &theme), bounds), Pick::Picked(1));
        click.mouse = Some((10, 200));
        assert_eq!(p.show(&mut Ui::new(&mut c, &font, &click, &theme), bounds), Pick::Closed);
    }
}
