//! Dev mode (`--dev`): tools on the game screen itself, in the 4×6 dev font. F2 shows or hides
//! them: a menu bar at the top, small windows (inspector, audio), the console that drops down from
//! the top (`) and the room editor (F3) in the panel below the stage. Overlays (F4) and Alt+click
//! selection are drawn into the stage.
//!
//! The dev tools come first: the game sees neither the mouse where they are (or while they are
//! dragged) nor the keyboard while one of their text fields has the focus.

pub mod audio;
pub mod console;
pub mod editor;
pub mod inspector;
pub mod overlay;

use crate::app::{Engine, SCREEN_H, SCREEN_W};
use crate::game::Target;
use crate::gfx::{Bitmap, Rect};
use crate::platform::{Input, Key};
use crate::text::Align;
use crate::ui::{ButtonOpts, Desk, Pick, PopupList, Ui, cursor};
use web_time::Instant;

/// Height of the menu bar and of window title bars.
pub(crate) const BAR_H: i32 = 9;
/// Height of framed buttons and text inputs: frame, capitals and descenders.
pub(crate) const BUTTON_H: i32 = 10;

/// The windows on the dev desk (indices into `DevState::desk`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Win {
    Inspector = 0,
    Audio = 1,
}

/// What choosing in a popup list does.
#[derive(Clone, Debug)]
pub enum PopupAction {
    /// The "Game" menu of the menu bar.
    GameMenu,
    GiveItem(String),
    /// First step of placing: which actor.
    PickActor,
    PlaceActor(String),
    GoToRoom,
    ObjState(String, String),
    LoadSnapshot,
}

/// Entries of the "Game" menu.
const GAME_MENU: [&str; 7] = [
    "Go to room…",
    "Place actor…",
    "Give item…",
    "New variable…",
    "Save snapshot…",
    "Load snapshot…",
    "Reload all  Ctrl+R",
];

pub struct DevState {
    /// The dev tools are shown (F2).
    pub open: bool,
    pub desk: Desk,
    pub console_open: bool,
    /// Console lines already shown: the console scrolls to the end when there are new ones.
    console_seen: usize,
    pub overlays: bool,
    pub inspector: inspector::Inspector,
    pub editor: editor::Editor,
    pub audio: audio::AudioPanel,
    pub popup: Option<(PopupList, PopupAction)>,
    /// Who a drag belongs to while a mouse button is held: the dev tools (true) or the game.
    grab: Option<bool>,
    /// The dev tools have the mouse this frame.
    has_mouse: bool,
    pub fps: f32,
    /// The fps shown in the menu bar, updated twice a second so it does not change every frame.
    pub fps_shown: f32,
    pub fps_at: Instant,
    last: Option<Instant>,
    /// Selected by Alt+click on the stage (framed there).
    pub selected: Option<Target>,
}

impl Default for DevState {
    fn default() -> Self {
        let mut desk = Desk::new(Rect::new(0, BAR_H, SCREEN_W, SCREEN_H - BAR_H), BAR_H);
        desk.add("Inspector", Rect::new(140, BAR_H + 2, 178, 150));
        desk.add("Audio", Rect::new(60, 40, 200, 118));
        DevState {
            open: true,
            desk,
            console_open: false,
            console_seen: 0,
            overlays: false,
            inspector: Default::default(),
            editor: Default::default(),
            audio: Default::default(),
            popup: None,
            grab: None,
            has_mouse: false,
            fps: 0.0,
            fps_shown: 0.0,
            fps_at: Instant::now(),
            last: None,
            selected: None,
        }
    }
}

impl Engine {
    /// Where the console drops down to.
    const CONSOLE: Rect = Rect::new(0, BAR_H, SCREEN_W, 100);

    /// Whether the dev tools are at `p` (and the game does not get the mouse there).
    fn dev_covers(&self, p: (i32, i32)) -> bool {
        let d = &self.dev;
        d.popup.is_some()
            || p.1 < BAR_H
            || d.desk.at(p).is_some()
            || (d.console_open && Self::CONSOLE.contains(p.0, p.1))
            || (d.editor.active && self.layout.panel.contains(p.0, p.1))
    }

    /// One of the dev tools' text fields has the keyboard.
    fn dev_typing(&self) -> bool {
        let d = &self.dev;
        (d.console_open && self.console_input.focused)
            || d.inspector.edit.is_some()
            || (d.editor.active && (d.editor.id_input.focused || d.editor.surface_input.focused))
    }

    /// Dev shortcuts; then the input that is left for the game.
    pub(crate) fn dev_game_input(&mut self, input: &Input) -> Input {
        if input.key(Key::F2) {
            self.dev.open = !self.dev.open;
            if !self.dev.open && self.dev.editor.active {
                self.editor_close();
            }
        }
        if input.key(Key::F3) {
            if self.dev.editor.active { self.editor_close() } else { self.editor_open() }
        }
        if input.key(Key::F4) {
            self.dev.overlays = !self.dev.overlays;
        }
        if !self.dev.open {
            self.dev.has_mouse = false;
            return input.clone();
        }
        // a drag belongs to where it started
        let over = input.mouse.is_some_and(|p| self.dev_covers(p));
        if input.pressed.iter().any(|b| *b) {
            self.dev.grab = Some(over);
        }
        self.dev.has_mouse = self.dev.grab.unwrap_or(over) && input.mouse.is_some();
        if !input.down.iter().any(|b| *b) {
            self.dev.grab = None;
        }
        let mut game = input.clone();
        if self.dev.has_mouse {
            game.mouse = Some((-1000, -1000));
            game.pressed = [false; 3];
            game.double_click = false;
            game.wheel = 0.0;
        }
        if self.dev_typing() || self.dev.popup.is_some() {
            game.keys.clear();
            game.chars.clear();
        }
        game
    }

    /// Shows the dev tools with one of them open: inspector, editor, audio or console.
    pub fn dev_show(&mut self, tool: &str) {
        self.dev.open = true;
        match tool {
            "editor" => self.editor_open(),
            "audio" => self.dev.desk.show(Win::Audio as usize, true),
            "console" => self.dev.console_open = true,
            _ => self.dev.desk.show(Win::Inspector as usize, true),
        }
    }

    /// Alt+click on the stage shows a hotspot or actor in the inspector.
    pub(crate) fn dev_select(&mut self, t: Target) {
        self.dev.inspector.select_target(&self.game, &t);
        self.dev.selected = Some(t);
        self.dev.open = true;
        self.dev.desk.show(Win::Inspector as usize, true);
    }

    /// Frame around the Alt+click selection on the stage.
    pub(crate) fn draw_selection(&mut self, c: &mut Bitmap) {
        let Some(t) = self.dev.selected.clone() else { return };
        let room = self.game.world.room.clone();
        let r = match &t {
            Target::Actor(a) => self.game.actor_look(&mut self.assets, a).map(|l| l.rect),
            Target::Object(o) => {
                let g = self.game.room_data(&room).geom(o).cloned().unwrap_or_default();
                match (g.hotspot.as_deref().and_then(crate::gfx::bounds), g.pos) {
                    (Some(r), _) => Some(r),
                    (_, Some(p)) => {
                        let (_, size) = self.game.object_image(&mut self.assets, &room, o);
                        let (w, h) = size.unwrap_or((16, 16));
                        Some(Rect::new(p.0, p.1, w, h))
                    }
                    _ => None,
                }
            }
            Target::Item(_) => None,
        };
        if let Some(r) = r {
            let (x, y) = self.view.to_screen(r.x, r.y);
            let blink = if (self.ticks / 15).is_multiple_of(2) { 0xffffffff } else { 0xffff40ff };
            c.stroke_rect(Rect::new(x - 1, y - 1, r.w + 2, r.h + 2), blink);
        }
    }

    /// Measures the frame rate for the menu bar (called once per frame).
    pub(crate) fn measure_fps(&mut self) {
        let now = Instant::now();
        if let Some(l) = self.dev.last {
            let dt = now.duration_since(l).as_secs_f32().max(1e-4);
            self.dev.fps = self.dev.fps * 0.9 + (1.0 / dt) * 0.1;
        }
        self.dev.last = Some(now);
        if now.duration_since(self.dev.fps_at).as_secs_f32() >= 0.5 {
            self.dev.fps_shown = self.dev.fps.round();
            self.dev.fps_at = now;
        }
    }

    /// Draws the dev tools over the game frame and handles their input.
    pub(crate) fn dev_frame(&mut self, input: &Input, c: &mut Bitmap) {
        if !self.dev.open {
            return;
        }
        c.reset_clip();
        let mut input =
            if self.dev.has_mouse { input.clone() } else { Input { mouse: None, ..input.clone() } };
        // ` opens and closes the console (and is typed in it only after other text)
        let typed_on =
            self.dev.console_open && self.console_input.focused && !self.console_input.text.is_empty();
        if input.chars.contains(&'`') && !typed_on {
            self.dev.console_open = !self.dev.console_open;
            self.console_input.focused = self.dev.console_open;
            input.chars.retain(|ch| *ch != '`');
        }
        // an open popup takes all input; then the windows are moved before anything is drawn
        let mut body = input.clone();
        if self.dev.popup.is_some() {
            body = Input { mouse: None, ..Default::default() };
        } else if self.dev.desk.handle(&body) {
            body.mouse = None;
        }
        // what lies below the windows gets the mouse only where no window is
        let mut below = body.clone();
        if below.mouse.is_some_and(|p| self.dev.desk.at(p).is_some()) {
            below.mouse = None;
        }
        if self.dev.editor.active {
            self.editor_panel(&below, c);
        }
        if self.dev.console_open {
            self.console_frame(&below, c, Self::CONSOLE);
        }
        for i in self.dev.desk.visible() {
            let win_input = self.dev.desk.input_for(i, &body);
            let theme = self.dev_theme.clone();
            let area = self.dev.desk.draw(&mut Ui::new(c, &self.dev_font, &win_input, &theme), i);
            if let Some(r) = area {
                let old = c.set_clip(r);
                if i == Win::Inspector as usize {
                    self.inspector_window(&win_input, c, r);
                } else {
                    self.audio_window(&win_input, c, r);
                }
                c.set_clip(old);
            }
        }
        self.menu_bar(&below, c);
        self.popup_frame(&input, c);
        if self.dev.has_mouse
            && let Some((mx, my)) = input.mouse
        {
            c.reset_clip();
            cursor::draw_arrow(c, mx, my);
        }
    }

    /// The menu bar: windows and tools on and off, the "Game" menu, and a status on the right.
    fn menu_bar(&mut self, input: &Input, c: &mut Bitmap) {
        let theme = self.dev_theme.clone();
        let mut ui = Ui::new(c, &self.dev_font, input, &theme);
        let bar = Rect::new(0, 0, SCREEN_W, BAR_H);
        ui.panel(bar, theme.panel, None);
        ui.c.hline(0, SCREEN_W - 1, BAR_H - 1, theme.border);
        let d = &self.dev;
        let items = [
            ("Inspector", d.desk.wins[Win::Inspector as usize].open),
            ("Audio", d.desk.wins[Win::Audio as usize].open),
            ("Console", d.console_open),
            ("Editor", d.editor.active),
            ("Overlays", d.overlays),
            ("Game▾", d.popup.as_ref().is_some_and(|(_, a)| matches!(a, PopupAction::GameMenu))),
        ];
        let mut x = 2;
        let mut clicked = None;
        let mut game_menu = Rect::default();
        for (i, (name, on)) in items.into_iter().enumerate() {
            let r = Rect::new(x, 0, ui.font.width(name) + 4, BAR_H - 1);
            if on {
                ui.c.fill_rect(r, theme.selection);
            }
            if ui.button(r, name, ButtonOpts { highlight: on, align: Align::Center, ..Default::default() }) {
                clicked = Some(i);
            }
            game_menu = r;
            x = r.right() + 2;
        }
        // status: what and where the mouse is on the stage (else the room) and the frame rate;
        // what does not fit is left out from the front (the hovered id, which the sentence line
        // names too, before the room coordinates)
        let (mx, my) = self.mouse;
        let mut parts = Vec::new();
        if self.layout.stage.contains(mx, my) && !self.dev.has_mouse {
            let (rx, ry) = self.view.to_room(mx, my);
            parts.extend(self.game.rt.sentence.hover.as_ref().map(|t| t.id().to_string()));
            parts.push(format!("{rx},{ry}"));
        } else {
            parts.push(self.game.world.room.clone());
        }
        parts.push(format!("{:.0}fps", self.dev.fps_shown));
        let room = Rect::new(x + 4, 0, SCREEN_W - x - 6, BAR_H - 1);
        let mut status = parts.join(" ");
        while ui.font.width(&status) > room.w && parts.len() > 1 {
            parts.remove(0);
            status = parts.join(" ");
        }
        let error = self.last_error.as_ref().is_some_and(|(_, t)| self.ticks.saturating_sub(*t) < 600);
        let col = if error { theme.error } else { theme.text_dim };
        ui.label(room, &status, col, Align::Right);
        match clicked {
            Some(0) => self.dev.desk.toggle(Win::Inspector as usize),
            Some(1) => self.dev.desk.toggle(Win::Audio as usize),
            Some(2) => {
                self.dev.console_open = !self.dev.console_open;
                self.console_input.focused = self.dev.console_open;
            }
            Some(3) => {
                if self.dev.editor.active {
                    self.editor_close()
                } else {
                    self.editor_open()
                }
            }
            Some(4) => self.dev.overlays = !self.dev.overlays,
            Some(_) => {
                self.open_popup("", GAME_MENU.map(String::from).to_vec(), game_menu, PopupAction::GameMenu)
            }
            None => {}
        }
    }

    pub(crate) fn open_popup(
        &mut self,
        title: &str,
        options: Vec<String>,
        anchor: Rect,
        action: PopupAction,
    ) {
        self.dev.popup = Some((PopupList::new(title, options, anchor), action));
    }

    fn popup_frame(&mut self, input: &Input, c: &mut Bitmap) {
        let Some((mut p, action)) = self.dev.popup.take() else { return };
        let theme = self.dev_theme.clone();
        let screen = Rect::new(0, 0, SCREEN_W, SCREEN_H);
        match p.show(&mut Ui::new(c, &self.dev_font, input, &theme), screen) {
            Pick::Nothing => self.dev.popup = Some((p, action)),
            Pick::Closed => {}
            Pick::Picked(i) => {
                let choice = p.options[i].clone();
                self.popup_apply(action, i, &choice, p.anchor);
            }
        }
    }

    /// The "Game" menu.
    fn game_menu(&mut self, i: usize, anchor: Rect) {
        let inspector = Win::Inspector as usize;
        match i {
            0 => {
                let opts = self.place_options();
                self.open_popup("Go to room", opts, anchor, PopupAction::GoToRoom);
            }
            1 => {
                let actors: Vec<String> = self.game.defs.actors.iter().map(|a| a.id.clone()).collect();
                self.open_popup("Place actor", actors, anchor, PopupAction::PickActor);
            }
            2 => {
                let items: Vec<String> = self.game.defs.items.iter().map(|i| i.id.clone()).collect();
                let to = self.game.world.active_actor.clone();
                self.open_popup(&format!("Give to {to}"), items, anchor, PopupAction::GiveItem(to));
            }
            3 | 4 => {
                self.dev.desk.show(inspector, true);
                let what = if i == 3 { "+var" } else { "+snap" };
                let mut ti = crate::ui::TextInput::default();
                if i == 4 {
                    ti.set(&format!("{} {}", self.game.world.room, self.game.world.time / 1000));
                }
                self.dev.inspector.edit = Some((what.into(), ti));
            }
            5 => {
                let s = self.list_snapshots();
                if s.is_empty() {
                    self.notify("no snapshots yet (saves/snapshots/)");
                } else {
                    self.open_popup("Load snapshot", s, anchor, PopupAction::LoadSnapshot);
                }
            }
            _ => self.reload_all(),
        }
    }
}
