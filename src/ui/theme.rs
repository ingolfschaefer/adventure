use crate::gfx::{parse_color, rgb};
use crate::log::{Level, Msg};

/// Colors used by widgets. Games override parts via `game({ theme: {...} })`.
#[derive(Clone, Debug)]
pub struct Theme {
    pub background: u32,
    pub panel: u32,
    pub border: u32,
    pub text: u32,
    pub text_dim: u32,
    pub text_hover: u32,
    pub highlight: u32,
    pub verb: u32,
    pub verb_hover: u32,
    pub verb_highlight: u32,
    pub button_bg: u32,
    pub button_bg_hover: u32,
    pub sentence: u32,
    pub inventory_bg: u32,
    pub slot_bg: u32,
    pub selection: u32,
    pub input_bg: u32,
    pub error: u32,
    pub warning: u32,
    pub accent: u32,
    pub dialog: u32,
    pub dialog_hover: u32,
    pub dialog_used: u32,
    pub outline: u32,
}

impl Theme {
    /// Default in-game theme (SCUMM-like green verbs on dark purple).
    pub fn game() -> Theme {
        Theme {
            background: rgb(0, 0, 0),
            panel: rgb(26, 16, 32),
            border: rgb(70, 52, 84),
            text: rgb(235, 230, 215),
            text_dim: rgb(130, 120, 140),
            text_hover: rgb(255, 255, 255),
            highlight: rgb(255, 220, 110),
            verb: rgb(92, 138, 60),
            verb_hover: rgb(181, 227, 90),
            verb_highlight: rgb(150, 200, 80),
            button_bg: rgb(26, 16, 32),
            button_bg_hover: rgb(40, 28, 50),
            sentence: rgb(255, 255, 255),
            inventory_bg: rgb(26, 16, 32),
            slot_bg: rgb(38, 26, 46),
            selection: rgb(60, 44, 80),
            input_bg: rgb(12, 8, 16),
            error: rgb(255, 90, 80),
            warning: rgb(255, 190, 80),
            accent: rgb(120, 180, 255),
            dialog: rgb(180, 120, 220),
            dialog_hover: rgb(255, 220, 255),
            dialog_used: rgb(120, 90, 140),
            outline: rgb(8, 4, 12),
        }
    }

    /// Theme of the dev tools.
    pub fn dev() -> Theme {
        Theme {
            background: rgb(22, 22, 28),
            panel: rgb(32, 32, 40),
            border: rgb(64, 64, 80),
            text: rgb(210, 210, 220),
            text_dim: rgb(120, 120, 140),
            text_hover: rgb(255, 255, 255),
            highlight: rgb(255, 210, 90),
            verb: rgb(150, 170, 200),
            verb_hover: rgb(230, 240, 255),
            verb_highlight: rgb(255, 210, 90),
            button_bg: rgb(44, 44, 56),
            button_bg_hover: rgb(60, 60, 78),
            sentence: rgb(255, 255, 255),
            inventory_bg: rgb(32, 32, 40),
            slot_bg: rgb(40, 40, 50),
            selection: rgb(52, 70, 110),
            input_bg: rgb(14, 14, 18),
            error: rgb(255, 100, 90),
            warning: rgb(255, 190, 80),
            accent: rgb(120, 190, 255),
            dialog: rgb(180, 180, 220),
            dialog_hover: rgb(255, 255, 255),
            dialog_used: rgb(110, 110, 130),
            outline: rgb(0, 0, 0),
        }
    }

    /// The in-game theme with a game's overrides (`game({ theme })`); unknown keys are ignored.
    pub fn game_with<'a>(overrides: impl IntoIterator<Item = (&'a String, &'a String)>) -> Theme {
        let mut theme = Theme::game();
        for (k, v) in overrides {
            theme.apply(k, v);
        }
        theme
    }

    /// A console line as text and color.
    pub fn console_line(&self, m: &Msg) -> (String, u32) {
        let color = match m.level {
            Level::Info => self.text,
            Level::Warning => self.warning,
            Level::Error => self.error,
            Level::Input => self.accent,
        };
        (m.to_string(), color)
    }

    /// Applies `key: "#rrggbb"` overrides (keys in camelCase, as in game.js).
    pub fn apply(&mut self, key: &str, value: &str) -> bool {
        let Some(c) = parse_color(value) else { return false };
        let slot = match key {
            "background" => &mut self.background,
            "panel" => &mut self.panel,
            "border" => &mut self.border,
            "text" => &mut self.text,
            "textDim" => &mut self.text_dim,
            "textHover" => &mut self.text_hover,
            "highlight" => &mut self.highlight,
            "verb" => &mut self.verb,
            "verbHover" => &mut self.verb_hover,
            "verbHighlight" => &mut self.verb_highlight,
            "buttonBg" => &mut self.button_bg,
            "buttonBgHover" => &mut self.button_bg_hover,
            "sentence" => &mut self.sentence,
            "inventoryBg" => &mut self.inventory_bg,
            "slotBg" => &mut self.slot_bg,
            "selection" => &mut self.selection,
            "dialog" => &mut self.dialog,
            "dialogHover" => &mut self.dialog_hover,
            "dialogUsed" => &mut self.dialog_used,
            "outline" => &mut self.outline,
            _ => return false,
        };
        *slot = c;
        true
    }
}
