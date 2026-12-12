//! Audio window: the sounds of one kind (a click plays them), three volume sliders, what plays,
//! music and sound on or off.

use super::BUTTON_H;
use crate::app::Engine;
use crate::audio::Kind;
use crate::gfx::{Bitmap, Rect};
use crate::platform::Input;
use crate::text::Align;
use crate::ui::{ButtonOpts, ListItem, Scroll, Ui};

const KINDS: [(Kind, &str); 3] =
    [(Kind::Music, "Music"), (Kind::Ambience, "Ambience"), (Kind::Sfx, "Effects")];

#[derive(Default)]
pub struct AudioPanel {
    /// Which kind of sounds the list shows (index into `KINDS`).
    pub kind: usize,
    pub scroll: [Scroll; 3],
}

impl Engine {
    pub(crate) fn audio_window(&mut self, input: &Input, c: &mut Bitmap, r: Rect) {
        let theme = self.dev_theme.clone();
        let (kind, _) = KINDS[self.dev.audio.kind];
        let list = self.audio.list(kind);
        let current = self.audio.current(kind).map(str::to_string);
        let playing = self.audio.playing();
        let mut settings = self.audio.settings.clone();
        let (play, stop);
        let mut tab = None;
        {
            let mut ui = Ui::new(c, &self.dev_font, input, &theme);
            let lh = ui.font.line_h;
            let (left, right) = r.split_left(r.w - 50, 2);
            // kinds, the list of that kind, and what plays now
            let (tabs, rest) = left.split_top(lh, 1);
            let mut x = tabs.x;
            for (i, (_, name)) in KINDS.iter().enumerate() {
                let b = Rect::new(x, tabs.y, ui.font.width(name) + 4, lh);
                let on = i == self.dev.audio.kind;
                if ui.button(b, name, ButtonOpts { highlight: on, ..Default::default() }) {
                    tab = Some(i);
                }
                x = b.right() + 3;
            }
            let (now, lr) = rest.split_bottom(3 * lh, 1);
            let items: Vec<ListItem> = list
                .iter()
                .map(|id| ListItem {
                    text: id.clone(),
                    color: (current.as_deref() == Some(id)).then_some(theme.highlight),
                    ..Default::default()
                })
                .collect();
            ui.panel(lr, theme.input_bg, Some(theme.border));
            let resp = ui.list(
                lr.inset(1),
                &items,
                &mut self.dev.audio.scroll[self.dev.audio.kind],
                (theme.text, theme.text_hover, theme.text_dim),
            );
            play = resp.clicked.map(|i| list[i].clone());
            for (i, (_, id, t, level)) in playing.iter().take(3).enumerate() {
                let y = now.y + i as i32 * lh;
                let meter = Rect::new(now.right() - 30, y + 2, 30, 4);
                ui.label(
                    Rect::new(now.x, y, now.w - 32, lh),
                    &format!("{id} {t:.1}"),
                    theme.text,
                    Align::Left,
                );
                ui.c.stroke_rect(meter, theme.border);
                let col = if *level > 0.9 { theme.error } else { theme.accent };
                ui.c.fill_rect(
                    Rect::new(meter.x + 1, meter.y + 1, (level.clamp(0.0, 1.0) * 28.0) as i32, 2),
                    col,
                );
            }
            // volume sliders (music, ambience, effects), mute and stop
            let (sliders, buttons) = right.split_top(right.h - 3 * (BUTTON_H + 1), 1);
            let (labels, track) = sliders.split_bottom(lh, 0);
            for (i, (label, v)) in
                [("M", &mut settings.music), ("A", &mut settings.ambience), ("S", &mut settings.sfx)]
                    .into_iter()
                    .enumerate()
            {
                let col = Rect::new(track.x + i as i32 * 16, track.y + 3, 14, track.h - 6);
                ui.slider(col, v);
                ui.label(Rect::new(col.x, labels.y, col.w, lh), label, theme.text_dim, Align::Center);
            }
            let fb = ButtonOpts { framed: true, align: Align::Center, ..Default::default() };
            let row = |k: i32| Rect::new(buttons.x, buttons.y + k * (BUTTON_H + 1), buttons.w, BUTTON_H);
            // the buttons name the state (as in the player's options) and are highlighted while on
            let music = if settings.music_off { "music off" } else { "music on" };
            if ui.button(row(0), music, ButtonOpts { highlight: !settings.music_off, ..fb }) {
                settings.music_off = !settings.music_off;
            }
            let sound = if settings.muted { "sound off" } else { "sound on" };
            if ui.button(row(1), sound, ButtonOpts { highlight: !settings.muted, ..fb }) {
                settings.muted = !settings.muted;
            }
            stop = ui.button(row(2), "stop", ButtonOpts { disabled: playing.is_empty(), ..fb });
        }
        if let Some(i) = tab {
            self.dev.audio.kind = i;
        }
        if settings != self.audio.settings {
            self.audio.set_settings(settings);
        }
        if stop {
            self.audio.stop_all();
        }
        if let Some(id) = play {
            self.audio.preview(kind, &id);
        }
    }
}
