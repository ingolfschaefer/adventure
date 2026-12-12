//! Immediate-mode widgets. State that must survive between frames (scroll offsets,
//! text input contents) lives in small structs owned by the caller.

use super::Theme;
use crate::gfx::{Bitmap, BlitOpts, Rect, shade};
use crate::platform::{Input, Key, LEFT, RIGHT};
use crate::text::{Align, Font, Style};

pub struct Ui<'a> {
    pub c: &'a mut Bitmap,
    pub font: &'a Font,
    pub input: &'a Input,
    pub theme: &'a Theme,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ButtonOpts {
    /// Drawn highlighted (e.g. the default verb of the hovered hotspot).
    pub highlight: bool,
    pub disabled: bool,
    /// Draw a frame and background (dev style) instead of bare text (verb style).
    pub framed: bool,
    pub align: Align,
}

/// Vertical scroll position in lines or items.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scroll {
    pub offset: i32,
}

impl Scroll {
    pub fn clamp(&mut self, max: i32) {
        self.offset = self.offset.clamp(0, max.max(0));
    }
}

#[derive(Clone, Debug, Default)]
pub struct ListItem {
    pub text: String,
    pub color: Option<u32>,
    pub dim: bool,
    /// Optional prefix drawn in the left gutter (e.g. "1." or "▸").
    pub bullet: Option<String>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ListResponse {
    pub hovered: Option<usize>,
    pub clicked: Option<usize>,
    pub right_clicked: Option<usize>,
}

/// Single-line text input with cursor and history.
#[derive(Clone, Debug, Default)]
pub struct TextInput {
    pub text: String,
    /// Cursor position in chars.
    pub cursor: usize,
    pub history: Vec<String>,
    hist_pos: Option<usize>,
    pub focused: bool,
}

impl TextInput {
    pub fn set(&mut self, s: &str) {
        self.text = s.to_string();
        self.cursor = self.text.chars().count();
    }

    fn byte_at(&self, ch: usize) -> usize {
        self.text.char_indices().nth(ch).map(|(i, _)| i).unwrap_or(self.text.len())
    }

    /// Applies keyboard input; returns `Some(text)` when Enter was pressed.
    pub fn handle(&mut self, input: &Input) -> Option<String> {
        if !self.focused {
            return None;
        }
        for &ch in &input.chars {
            if ch == '\r' || ch == '\n' || ch == '\u{7f}' || ch == '\u{8}' {
                continue;
            }
            let b = self.byte_at(self.cursor);
            self.text.insert(b, ch);
            self.cursor += 1;
        }
        let len = self.text.chars().count();
        for k in &input.keys {
            match k {
                Key::Backspace if self.cursor > 0 => {
                    let b = self.byte_at(self.cursor - 1);
                    self.text.remove(b);
                    self.cursor -= 1;
                }
                Key::Delete if self.cursor < len => {
                    let b = self.byte_at(self.cursor);
                    self.text.remove(b);
                }
                Key::Left => self.cursor = self.cursor.saturating_sub(1),
                Key::Right => self.cursor = (self.cursor + 1).min(self.text.chars().count()),
                Key::Home => self.cursor = 0,
                Key::End => self.cursor = self.text.chars().count(),
                Key::Up if !self.history.is_empty() => {
                    let p = match self.hist_pos {
                        None => self.history.len() - 1,
                        Some(p) => p.saturating_sub(1),
                    };
                    self.hist_pos = Some(p);
                    let h = self.history[p].clone();
                    self.set(&h);
                }
                Key::Down => {
                    if let Some(p) = self.hist_pos {
                        if p + 1 < self.history.len() {
                            self.hist_pos = Some(p + 1);
                            let h = self.history[p + 1].clone();
                            self.set(&h);
                        } else {
                            self.hist_pos = None;
                            self.set("");
                        }
                    }
                }
                Key::Enter => {
                    let t = std::mem::take(&mut self.text);
                    self.cursor = 0;
                    self.hist_pos = None;
                    if !t.trim().is_empty() && self.history.last() != Some(&t) {
                        self.history.push(t.clone());
                    }
                    return Some(t);
                }
                _ => {}
            }
        }
        None
    }
}

impl<'a> Ui<'a> {
    pub fn new(c: &'a mut Bitmap, font: &'a Font, input: &'a Input, theme: &'a Theme) -> Self {
        Ui { c, font, input, theme }
    }

    pub fn hover(&self, r: Rect) -> bool {
        self.input.mouse.is_some_and(|(x, y)| r.contains(x, y))
    }

    /// Width of a scroll bar column (and size of its arrow buttons): one line of the font.
    pub fn bar_w(&self) -> i32 {
        self.font.line_h
    }

    pub fn clicked(&self, r: Rect) -> bool {
        self.input.pressed[LEFT] && self.hover(r)
    }

    pub fn right_clicked(&self, r: Rect) -> bool {
        self.input.pressed[RIGHT] && self.hover(r)
    }

    pub fn panel(&mut self, r: Rect, bg: u32, border: Option<u32>) {
        self.c.fill_rect(r, bg);
        if let Some(b) = border {
            self.c.stroke_rect(r, b);
        }
    }

    /// Single-line text, vertically centred in `r`, clipped.
    pub fn label(&mut self, r: Rect, text: &str, color: u32, align: Align) {
        let y = r.y + (r.h - self.font.line_h).div_euclid(2) + 1;
        // clipped left and right only: descenders may reach below a label that is lower than a line
        let top = y.min(r.y);
        let line = Rect::new(r.x, top, r.w, (y + self.font.line_h).max(r.bottom()) - top);
        let old = self.c.set_clip(line.intersect(&self.c.clip()));
        self.font.draw_lines(self.c, r.x, y, r.w, &[text.to_string()], color, align, Style::Plain);
        self.c.set_clip(old);
    }

    /// Wrapped text in `r`; returns its height.
    pub fn text(&mut self, r: Rect, text: &str, color: u32, align: Align, style: Style) -> i32 {
        self.font.draw_in(self.c, r, text, color, align, style)
    }

    /// A text button. Returns true when clicked.
    pub fn button(&mut self, r: Rect, label: &str, o: ButtonOpts) -> bool {
        let hover = self.hover(r) && !o.disabled;
        let t = self.theme;
        if o.framed {
            let bg = if hover { t.button_bg_hover } else { t.button_bg };
            let frame = if o.highlight {
                t.highlight
            } else if hover {
                t.text_dim
            } else {
                t.border
            };
            self.panel(r, bg, Some(frame));
        }
        let color = if o.disabled {
            t.text_dim
        } else if hover {
            if o.framed { t.text_hover } else { t.verb_hover }
        } else if o.highlight {
            if o.framed { t.highlight } else { t.verb_highlight }
        } else if o.framed {
            t.text
        } else {
            t.verb
        };
        // inside the frame: 2 px padding left and right, but only 1 px above and below so that
        // capitals and descenders fit (framed buttons in the dev UI are one line plus the frame)
        let inner = if o.framed { Rect::new(r.x + 2, r.y + 1, r.w - 4, r.h - 2) } else { r };
        let old = self.c.set_clip(inner.intersect(&self.c.clip()));
        self.label(inner, label, color, o.align);
        self.c.set_clip(old);
        hover && self.input.pressed[LEFT]
    }

    /// An image button (portraits, icons). Returns true when clicked.
    pub fn image_button(&mut self, r: Rect, img: Option<&Bitmap>, selected: bool, fallback: &str) -> bool {
        let hover = self.hover(r);
        let t = self.theme;
        self.c.fill_rect(r, if hover { t.button_bg_hover } else { t.slot_bg });
        match img {
            Some(i) => {
                let x = r.x + (r.w - i.w) / 2;
                let y = r.y + (r.h - i.h) / 2;
                let old = self.c.set_clip(r);
                self.c.blit(i, x, y);
                self.c.set_clip(old);
            }
            None => {
                let col = crate::gfx::color_for_name(fallback);
                self.c.fill_rect(r.inset(2), shade(col, 160));
                let short: String = fallback.chars().take(3).collect();
                self.label(r, &short, t.text, Align::Center);
            }
        }
        if selected {
            self.c.stroke_rect(r, t.highlight);
        } else if hover {
            self.c.stroke_rect(r, t.border);
        }
        hover && self.input.pressed[LEFT]
    }

    /// A small up or down arrow button. Returns true when clicked.
    pub fn arrow(&mut self, r: Rect, up: bool, enabled: bool) -> bool {
        let hover = self.hover(r) && enabled;
        let t = self.theme;
        let col = if !enabled {
            shade(t.verb, 110)
        } else if hover {
            t.verb_hover
        } else {
            t.verb
        };
        let cx = r.x + r.w / 2;
        let cy = r.y + r.h / 2;
        let n = (self.font.line_h / 2 - 1).clamp(2, 4);
        for i in 0..n {
            let y = if up { cy - n / 2 + i } else { cy + n / 2 - 1 - i };
            self.c.hline(cx - i, cx + i, y, col);
        }
        hover && self.input.pressed[LEFT]
    }

    /// Scrollable wrapped text. `lines` are (text, color). Returns total wrapped line count.
    pub fn text_box(&mut self, r: Rect, lines: &[(String, u32)], scroll: &mut Scroll, follow: bool) -> i32 {
        let t = self.theme;
        self.panel(r, t.panel, Some(t.border));
        let b = self.bar_w();
        let inner = Rect::new(r.x + 3, r.y + 2, r.w - 5 - b, r.h - 4);
        let mut wrapped: Vec<(String, u32)> = Vec::new();
        for (text, col) in lines {
            for l in self.font.wrap(text, inner.w) {
                wrapped.push((l, *col));
            }
        }
        let visible = (inner.h / self.font.line_h).max(1);
        let max = wrapped.len() as i32 - visible;
        if self.hover(r) && self.input.wheel != 0.0 {
            scroll.offset -= self.input.wheel.signum() as i32 * 2;
        }
        if follow {
            scroll.offset = max;
        }
        let up = Rect::new(r.right() - b - 1, r.y + 1, b, b);
        let down = Rect::new(r.right() - b - 1, r.bottom() - b - 1, b, b);
        if self.arrow(up, true, scroll.offset > 0) {
            scroll.offset -= 1;
        }
        if self.arrow(down, false, scroll.offset < max) {
            scroll.offset += 1;
        }
        scroll.clamp(max);
        let old = self.c.set_clip(inner.intersect(&self.c.clip()));
        for (i, (l, col)) in
            wrapped.iter().skip(scroll.offset as usize).take(visible as usize + 1).enumerate()
        {
            self.font.draw(self.c, inner.x, inner.y + i as i32 * self.font.line_h, l, *col);
        }
        self.c.set_clip(old);
        wrapped.len() as i32
    }

    /// A list of wrapping entries with hover highlight. Scroll offset is in items.
    pub fn list(
        &mut self,
        r: Rect,
        items: &[ListItem],
        scroll: &mut Scroll,
        colors: (u32, u32, u32),
    ) -> ListResponse {
        let (normal, hover_col, dim) = colors;
        let mut resp = ListResponse::default();
        let gutter = items.iter().filter_map(|i| i.bullet.as_ref()).map(|b| self.font.width(b) + 4).max();
        let gutter = gutter.unwrap_or(0);
        let arrows = self.bar_w();
        let text_w = r.w - gutter - arrows;
        let heights: Vec<i32> =
            items.iter().map(|i| self.font.wrap(&i.text, text_w).len() as i32 * self.font.line_h).collect();
        // how many items fit from the end -> max scroll
        let mut max = items.len() as i32;
        let mut acc = 0;
        for h in heights.iter().rev() {
            acc += h;
            if acc > r.h {
                break;
            }
            max -= 1;
        }
        if self.hover(r) && self.input.wheel != 0.0 {
            scroll.offset -= self.input.wheel.signum() as i32;
        }
        let up = Rect::new(r.right() - arrows, r.y, arrows, arrows);
        let down = Rect::new(r.right() - arrows, r.bottom() - arrows, arrows, arrows);
        if max > 0 {
            if self.arrow(up, true, scroll.offset > 0) {
                scroll.offset -= 1;
            }
            if self.arrow(down, false, scroll.offset < max) {
                scroll.offset += 1;
            }
        }
        scroll.clamp(max);
        let old = self.c.set_clip(r.intersect(&self.c.clip()));
        let mut y = r.y;
        for (idx, item) in items.iter().enumerate().skip(scroll.offset as usize) {
            let h = heights[idx];
            if y >= r.bottom() {
                break;
            }
            let ir = Rect::new(r.x, y, r.w - arrows, h);
            let hovered = self.hover(ir);
            if hovered {
                resp.hovered = Some(idx);
                if self.input.pressed[LEFT] {
                    resp.clicked = Some(idx);
                }
                if self.input.pressed[RIGHT] {
                    resp.right_clicked = Some(idx);
                }
            }
            let col = if hovered {
                hover_col
            } else if item.dim {
                dim
            } else {
                item.color.unwrap_or(normal)
            };
            if let Some(b) = &item.bullet {
                self.font.draw(self.c, r.x, y, b, col);
            }
            let lines = self.font.wrap(&item.text, text_w);
            self.font.draw_lines(self.c, r.x + gutter, y, text_w, &lines, col, Align::Left, Style::Plain);
            y += h;
        }
        self.c.set_clip(old);
        resp
    }

    /// Text input field; returns submitted text on Enter. Clicking focuses it.
    pub fn text_input(&mut self, r: Rect, ti: &mut TextInput, prompt: &str) -> Option<String> {
        if self.input.pressed[LEFT] {
            ti.focused = self.hover(r);
        }
        let submitted = ti.handle(self.input);
        let t = self.theme;
        self.panel(r, t.input_bg, Some(if ti.focused { t.accent } else { t.border }));
        let inner = Rect::new(r.x + 2, r.y + 1, r.w - 4, r.h - 2);
        let old = self.c.set_clip(inner.intersect(&self.c.clip()));
        let pw = if prompt.is_empty() { 0 } else { self.font.width(prompt) + 2 };
        let y = inner.y + (inner.h - self.font.line_h).div_euclid(2) + 1;
        self.font.draw(self.c, inner.x, y, prompt, t.text_dim);
        let before: String = ti.text.chars().take(ti.cursor).collect();
        let cx_rel = self.font.width(&before);
        let avail = inner.w - pw - 2;
        let shift = (cx_rel - avail).max(0);
        self.font.draw(self.c, inner.x + pw - shift, y, &ti.text, t.text);
        if ti.focused {
            let cx = inner.x + pw - shift + cx_rel;
            self.c.vline(cx, y - 1, y + self.font.line_h - 2, t.accent);
        }
        self.c.set_clip(old);
        submitted
    }

    /// Slider for a 0..=1 value: horizontal, or vertical (0 at the bottom) in a rect higher than
    /// wide. Returns true if changed.
    pub fn slider(&mut self, r: Rect, value: &mut f32) -> bool {
        let t = self.theme;
        let hover = self.hover(r);
        let knob = if hover { t.verb_hover } else { t.verb };
        let v = value.clamp(0.0, 1.0);
        let vertical = r.h > r.w;
        if vertical {
            let cx = r.x + r.w / 2;
            self.c.vline(cx, r.y, r.bottom() - 1, t.border);
            let ky = r.bottom() - 1 - ((r.h - 1) as f32 * v) as i32;
            self.c.fill_rect(Rect::new(cx - 3, ky - 2, 7, 5), knob);
        } else {
            let cy = r.y + r.h / 2;
            self.c.hline(r.x, r.right() - 1, cy, t.border);
            let kx = r.x + ((r.w - 1) as f32 * v) as i32;
            self.c.fill_rect(Rect::new(kx - 2, cy - 3, 5, 7), knob);
        }
        if hover
            && self.input.down[LEFT]
            && let Some((mx, my)) = self.input.mouse
        {
            let v = if vertical {
                (r.bottom() - 1 - my) as f32 / (r.h - 1).max(1) as f32
            } else {
                (mx - r.x) as f32 / (r.w - 1).max(1) as f32
            };
            let v = v.clamp(0.0, 1.0);
            if (v - *value).abs() > f32::EPSILON {
                *value = v;
                return true;
            }
        }
        false
    }

    /// A grid of item icons. Returns (hovered index, clicked index, right-clicked index) into `icons`.
    pub fn inventory(
        &mut self,
        slots: &[Rect],
        icons: &[(Option<&Bitmap>, &str)],
        first: usize,
        selected: Option<usize>,
    ) -> ListResponse {
        let t = self.theme;
        let mut resp = ListResponse::default();
        for (i, slot) in slots.iter().enumerate() {
            let idx = first + i;
            let hover = self.hover(*slot);
            self.c.fill_rect(*slot, if hover { t.button_bg_hover } else { t.slot_bg });
            if let Some((img, name)) = icons.get(idx) {
                match img {
                    Some(img) => {
                        let s = (img.w.max(img.h)).max(1);
                        let fit = (slot.w - 2).min(slot.h - 2);
                        let (w, h) =
                            if s > fit { (img.w * fit / s, img.h * fit / s) } else { (img.w, img.h) };
                        let x = slot.x + (slot.w - w) / 2;
                        let y = slot.y + (slot.h - h) / 2;
                        self.c.draw(img, x, y, BlitOpts { size: Some((w, h)), ..Default::default() });
                    }
                    None => {
                        let col = crate::gfx::color_for_name(name);
                        self.c.fill_rect(slot.inset(4), col);
                        self.c.stroke_rect(slot.inset(4), shade(col, 140));
                        let lines = self.font.wrap(name, slot.w - 4);
                        let first_line = lines.first().cloned().unwrap_or_default();
                        let short: String = first_line.chars().take(6).collect();
                        let tr = Rect::new(slot.x, slot.y, slot.w, slot.h);
                        let old = self.c.set_clip(tr.intersect(&self.c.clip()));
                        self.font.draw_lines(
                            self.c,
                            tr.x,
                            tr.y + (tr.h - self.font.line_h) / 2,
                            tr.w,
                            &[short],
                            t.text,
                            Align::Center,
                            Style::Outline(t.outline),
                        );
                        self.c.set_clip(old);
                    }
                }
                if selected == Some(idx) {
                    self.c.stroke_rect(*slot, t.highlight);
                }
                if hover {
                    resp.hovered = Some(idx);
                    if self.input.pressed[LEFT] {
                        resp.clicked = Some(idx);
                    }
                    if self.input.pressed[RIGHT] {
                        resp.right_clicked = Some(idx);
                    }
                }
            }
        }
        resp
    }
}
