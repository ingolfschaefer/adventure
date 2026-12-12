//! The console, dropping down from the top of the screen (`): engine messages and a JavaScript
//! line evaluated in the game context. Esc closes it.

use super::BUTTON_H;
use crate::app::Engine;
use crate::gfx::{Bitmap, Rect};
use crate::log::{Level, Msg};
use crate::platform::{Input, Key};
use crate::ui::Ui;

impl Engine {
    pub(crate) fn console_frame(&mut self, input: &Input, c: &mut Bitmap, r: Rect) {
        let theme = self.dev_theme.clone();
        let (line, text) = r.split_bottom(BUTTON_H, 0);
        let submitted = {
            let mut ui = Ui::new(c, &self.dev_font, input, &theme);
            let lines: Vec<(String, u32)> = self.console.iter().map(|m| theme.console_line(m)).collect();
            let follow = std::mem::replace(&mut self.dev.console_seen, lines.len()) != lines.len();
            ui.text_box(text, &lines, &mut self.console_scroll, follow);
            ui.text_input(line, &mut self.console_input, ">")
        };
        if self.console_input.focused && input.key(Key::Escape) {
            self.console_input.focused = false;
            self.dev.console_open = false;
        }
        if let Some(cmd) = submitted {
            let result = match self.eval(&cmd) {
                Ok(r) => Msg::info(r),
                Err(e) => Msg::error(e),
            };
            self.console.push(Msg::new(Level::Input, cmd));
            self.console.push(result);
        }
    }
}
