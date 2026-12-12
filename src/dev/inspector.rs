//! Inspector window: the whole state, one level at a time. A path line on top leads back up;
//! branches lead in, values are edited in place (bools toggle), right click deletes.

use super::{BUTTON_H, PopupAction};
use crate::app::Engine;
use crate::game::Target;
use crate::gfx::{Bitmap, Rect};
use crate::log::Msg;
use crate::platform::{Input, Key, LEFT, RIGHT};
use crate::text::Align;
use crate::ui::{ButtonOpts, TextInput, Ui};
use crate::world::World;
use serde_json::Value;
use std::collections::{BTreeSet, HashSet};

#[derive(Default)]
pub struct Inspector {
    /// The level shown: a row path ("" is the top, "w/actors" the actors of the world).
    pub path: String,
    /// First visible row.
    pub scroll: i32,
    /// Path of the selected row.
    pub selected: Option<String>,
    scroll_to: bool,
    /// Edit line: (what, input). `what` is a row path, `+var` or `+snap`.
    pub edit: Option<(String, TextInput)>,
}

#[derive(Clone, Debug, PartialEq)]
enum RowKind {
    /// Expandable node.
    Branch,
    /// World value at a JSON pointer (`path` = "w" + pointer).
    Value(Value),
    ObjState(String, String),
    ObjFlag(String, String, &'static str),
    Info,
}

#[derive(Clone, Debug)]
struct Row {
    path: String,
    depth: i32,
    label: String,
    value: String,
    color: Option<u32>,
    kind: RowKind,
}

/// A map key as a path segment (JSON pointer escaping).
fn esc(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

/// A path segment as the map key.
fn unesc(seg: &str) -> String {
    seg.replace("~1", "/").replace("~0", "~")
}

/// What a row path shows on the stage: an object of the room or an actor.
fn stage_target(path: &str) -> Option<Target> {
    let first = |rest: &str| unesc(rest.split('/').next().unwrap_or(rest));
    if let Some(o) = path.strip_prefix("here/") {
        Some(Target::Object(first(o)))
    } else {
        path.strip_prefix("w/actors/").map(|a| Target::Actor(first(a)))
    }
}

fn short(v: &Value) -> String {
    let s = match v {
        Value::String(s) => format!("\"{s}\""),
        Value::Object(m) => format!("{{{}}}", m.len()),
        Value::Array(a) => format!("[{}]", a.len()),
        _ => v.to_string(),
    };
    if s.chars().count() > 48 { s.chars().take(46).collect::<String>() + "…" } else { s }
}

impl Inspector {
    /// Shows `t` (Alt+click on the stage): the level with its entry, which is selected.
    pub fn select_target(&mut self, game: &crate::game::Game, t: &Target) {
        let path = match t {
            Target::Object(o) => format!("here/{o}"),
            Target::Actor(a) => format!("w/actors/{}", esc(a)),
            Target::Item(i) => format!("w/actors/{}", esc(game.world.owner_of(i).unwrap_or_default())),
        };
        self.go(path.rsplit_once('/').map_or("", |p| p.0));
        self.selected = Some(path);
        self.scroll_to = true;
    }

    /// Shows the level at `path`.
    pub fn go(&mut self, path: &str) {
        self.path = path.to_string();
        self.scroll = 0;
    }

    /// The levels from the top to the current one: (path, name).
    fn trail(&self) -> Vec<(String, String)> {
        let mut out = vec![(String::new(), "top".to_string())];
        let mut p = String::new();
        for seg in self.path.split('/').filter(|s| !s.is_empty()) {
            p = if p.is_empty() { seg.to_string() } else { format!("{p}/{seg}") };
            let name = match p.as_str() {
                "w" => "world".to_string(),
                "rt" => "runtime".to_string(),
                _ => unesc(seg),
            };
            out.push((p.clone(), name));
        }
        out
    }
}

impl Engine {
    fn inspector_rows(&mut self) -> Vec<Row> {
        let mut rows = Vec::new();
        // the levels on the way to the current one are expanded
        let ex: BTreeSet<String> = self.dev.inspector.trail().into_iter().map(|(p, _)| p).collect();
        let warn = self.dev_theme.warning;
        let err = self.dev_theme.error;
        let dim = self.dev_theme.text_dim;
        let room = self.game.world.room.clone();
        // objects of the current room
        rows.push(Row {
            path: "here".into(),
            depth: 0,
            label: format!("here: {room}"),
            value: String::new(),
            color: Some(self.dev_theme.accent),
            kind: RowKind::Branch,
        });
        if ex.contains("here") {
            let objs: Vec<String> = self
                .game
                .defs
                .room(&room)
                .map(|r| r.objects.iter().map(|o| o.id.clone()).collect())
                .unwrap_or_default();
            for o in objs {
                let path = format!("here/{o}");
                let state = self.game.object_state(&room, &o).unwrap_or_else(|| "-".into());
                let vis = self.game.object_visible(&room, &o);
                let touch = self.game.object_touchable(&room, &o);
                let flags = format!(
                    "{}{}",
                    if vis { "" } else { " hidden" },
                    if touch { "" } else { " untouchable" }
                );
                rows.push(Row {
                    path: path.clone(),
                    depth: 1,
                    label: o.clone(),
                    value: format!("{state}{flags}"),
                    color: (!vis || !touch).then_some(dim),
                    kind: RowKind::Branch,
                });
                if ex.contains(&path) {
                    rows.push(Row {
                        path: format!("{path}/state"),
                        depth: 2,
                        label: "state".into(),
                        value: state,
                        color: None,
                        kind: RowKind::ObjState(room.clone(), o.clone()),
                    });
                    for (flag, on) in [("visible", vis), ("touchable", touch)] {
                        rows.push(Row {
                            path: format!("{path}/{flag}"),
                            depth: 2,
                            label: flag.into(),
                            value: on.to_string(),
                            color: None,
                            kind: RowKind::ObjFlag(room.clone(), o.clone(), flag),
                        });
                    }
                }
            }
        }
        // the world, generically
        let orphans = self.orphan_paths();
        let v = serde_json::to_value(&self.game.world).unwrap_or(Value::Null);
        rows.push(Row {
            path: "w".into(),
            depth: 0,
            label: "world".into(),
            value: String::new(),
            color: Some(self.dev_theme.accent),
            kind: RowKind::Branch,
        });
        if ex.contains("w") {
            fn walk(
                v: &Value,
                path: &str,
                depth: i32,
                ex: &BTreeSet<String>,
                orphans: &HashSet<String>,
                err: u32,
                rows: &mut Vec<Row>,
            ) {
                let children: Vec<(String, &Value)> = match v {
                    Value::Object(m) => m.iter().map(|(k, v)| (k.clone(), v)).collect(),
                    Value::Array(a) => a.iter().enumerate().map(|(i, v)| (i.to_string(), v)).collect(),
                    _ => return,
                };
                for (k, c) in children {
                    let p = format!("{path}/{}", esc(&k));
                    let container = matches!(c, Value::Object(_) | Value::Array(_));
                    let orphan = orphans.contains(&p);
                    let label = if let (Value::Array(_), Value::String(s)) = (v, c) {
                        format!("{k}: {s}")
                    } else {
                        k
                    };
                    rows.push(Row {
                        path: p.clone(),
                        depth,
                        label,
                        value: short(c),
                        color: orphan.then_some(err),
                        kind: if container { RowKind::Branch } else { RowKind::Value(c.clone()) },
                    });
                    if container && ex.contains(&p) {
                        walk(c, &p, depth + 1, ex, orphans, err, rows);
                    }
                }
            }
            walk(&v, "w", 1, &ex, &orphans, err, &mut rows);
        }
        // runtime (read only)
        rows.push(Row {
            path: "rt".into(),
            depth: 0,
            label: "runtime".into(),
            value: String::new(),
            color: Some(self.dev_theme.accent),
            kind: RowKind::Branch,
        });
        if ex.contains("rt") {
            let info = |label: String, value: String, color: Option<u32>| Row {
                path: String::new(),
                depth: 1,
                label,
                value,
                color,
                kind: RowKind::Info,
            };
            let tasks: Vec<Value> = match &self.script {
                Some(sc) => serde_json::from_str(&sc.tasks(&mut self.game)).unwrap_or_default(),
                None => Vec::new(),
            };
            rows.push(info("tasks".into(), tasks.len().to_string(), None));
            for t in tasks {
                let s = |k: &str| {
                    t.get(k)
                        .map(|v| v.as_str().map(str::to_string).unwrap_or(v.to_string()))
                        .unwrap_or_default()
                };
                rows.push(Row {
                    depth: 2,
                    ..info(format!("#{} {}", s("id"), s("owner")), s("name"), Some(dim))
                });
            }
            let mut ids: Vec<&String> = self.game.rt.actors.keys().collect();
            ids.sort();
            for id in ids {
                let a = &self.game.rt.actors[id];
                let mut what = Vec::new();
                if !a.path.is_empty() {
                    what.push("walking".to_string());
                }
                if let Some(p) = &a.anim {
                    what.push(format!("anim {}", p.name));
                }
                if a.talk.is_some() {
                    what.push("talking".into());
                }
                rows.push(info(format!("actor {id}"), what.join(", "), None));
            }
            let playing = self.audio.playing();
            rows.push(info("sounds".into(), playing.len().to_string(), None));
            for (k, id, t, _) in playing {
                rows.push(Row { depth: 2, ..info(format!("{k:?}"), format!("{id} {t:.1} s"), Some(dim)) });
            }
            for o in self.game.world.orphans(&self.game.defs) {
                rows.push(info("orphan".into(), o, Some(err)));
            }
            if self.game.rt.cutscene > 0 {
                rows.push(info("cutscene".into(), self.game.rt.cutscene.to_string(), Some(warn)));
            }
        }
        rows
    }

    /// Row paths of state entries without definition.
    fn orphan_paths(&self) -> HashSet<String> {
        let d = &self.game.defs;
        let mut out = HashSet::new();
        for (id, a) in &self.game.world.actors {
            if d.actor(id).is_none() {
                out.insert(format!("w/actors/{}", esc(id)));
            }
            for (i, item) in a.inventory.iter().enumerate() {
                if d.item(item).is_none() {
                    out.insert(format!("w/actors/{}/inventory/{i}", esc(id)));
                }
            }
        }
        for key in self.game.world.objects.keys() {
            if let Some((r, o)) = key.split_once('.')
                && d.object(r, o).is_none()
            {
                out.insert(format!("w/objects/{}", esc(key)));
            }
        }
        for id in self.game.world.items.keys() {
            if d.item(id).is_none() {
                out.insert(format!("w/items/{}", esc(id)));
            }
        }
        out
    }

    /// Changes the world through its JSON form; the result must still be a valid `World`.
    pub(crate) fn modify_world(&mut self, f: impl FnOnce(&mut Value) -> Result<(), String>) -> bool {
        let mut v = match serde_json::to_value(&self.game.world) {
            Ok(v) => v,
            Err(e) => {
                self.log(Msg::error(format!("inspector: {e}")));
                return false;
            }
        };
        if let Err(e) = f(&mut v) {
            self.log(Msg::error(format!("inspector: {e}")));
            return false;
        }
        match serde_json::from_value::<World>(v) {
            Ok(w) => {
                self.game.world = w;
                true
            }
            Err(e) => {
                self.log(Msg::error(format!("inspector: invalid value: {e}")));
                false
            }
        }
    }

    /// Sets a world value by row path ("w/…").
    pub fn inspector_set(&mut self, path: &str, value: Value) -> bool {
        let ptr = path.strip_prefix('w').unwrap_or(path).to_string();
        self.modify_world(|v| {
            if let Some(slot) = v.pointer_mut(&ptr) {
                *slot = value;
                return Ok(());
            }
            // new key in an existing map
            let (parent, key) = ptr.rsplit_once('/').ok_or("bad path")?;
            match v.pointer_mut(parent) {
                Some(Value::Object(m)) => {
                    m.insert(unesc(key), value);
                    Ok(())
                }
                _ => Err(format!("no such entry {ptr}")),
            }
        })
    }

    /// Deletes a map entry or array element by row path.
    pub fn inspector_delete(&mut self, path: &str) -> bool {
        let ptr = path.strip_prefix('w').unwrap_or(path).to_string();
        let Some((parent, key)) = ptr.rsplit_once('/') else { return false };
        let key = unesc(key);
        let parent = parent.to_string();
        self.modify_world(|v| match v.pointer_mut(&parent) {
            Some(Value::Object(m)) => m.remove(&key).map(|_| ()).ok_or_else(|| "no such key".to_string()),
            Some(Value::Array(a)) => match key.parse::<usize>() {
                Ok(i) if i < a.len() => {
                    a.remove(i);
                    Ok(())
                }
                _ => Err("no such index".into()),
            },
            _ => Err(format!("cannot delete {ptr}")),
        })
    }

    pub fn snapshot_dir(&self) -> std::path::PathBuf {
        self.opts.game_dir.join("saves/snapshots")
    }

    pub fn save_snapshot(&mut self, name: &str) -> anyhow::Result<std::path::PathBuf> {
        let dir = self.snapshot_dir();
        std::fs::create_dir_all(&dir)?;
        let safe: String = name
            .chars()
            .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' { c } else { '_' })
            .collect();
        let p = dir.join(format!("{}.json", safe.trim()));
        let json = serde_json::to_string_pretty(&self.game.world)?;
        if let Some(w) = &mut self.watcher {
            w.note_own_write(&p, json.as_bytes());
        }
        std::fs::write(&p, json)?;
        Ok(p)
    }

    pub fn list_snapshots(&self) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(self.snapshot_dir())
            .map(|d| {
                d.flatten()
                    .filter_map(|e| {
                        e.file_name().to_str().and_then(|n| n.strip_suffix(".json")).map(str::to_string)
                    })
                    .collect()
            })
            .unwrap_or_default();
        v.sort();
        v
    }

    pub fn load_snapshot(&mut self, name: &str) -> anyhow::Result<()> {
        let p = self.snapshot_dir().join(format!("{name}.json"));
        let s = std::fs::read_to_string(&p)?;
        let w: World = serde_json::from_str(&s)?;
        self.load_world(w);
        Ok(())
    }

    /// "room:spawn" choices for placing actors.
    pub(crate) fn place_options(&mut self) -> Vec<String> {
        let rooms: Vec<String> = self.game.defs.rooms.iter().map(|r| r.id.clone()).collect();
        let mut out = Vec::new();
        for r in rooms {
            let spawns: Vec<String> = self.game.room_data(&r).spawns.keys().cloned().collect();
            if spawns.is_empty() {
                out.push(r);
            } else {
                out.extend(spawns.into_iter().map(|s| format!("{r}:{s}")));
            }
        }
        out
    }

    /// Applies a popup choice.
    pub(crate) fn popup_apply(&mut self, action: PopupAction, index: usize, choice: &str, anchor: Rect) {
        match action {
            PopupAction::GameMenu => self.game_menu(index, anchor),
            PopupAction::GiveItem(actor) => {
                self.game.give_item(choice, &actor);
                self.notify(format!("{choice} → {actor}"));
            }
            PopupAction::PickActor => {
                let opts = self.place_options();
                self.open_popup(
                    &format!("Place {choice} in"),
                    opts,
                    anchor,
                    PopupAction::PlaceActor(choice.to_string()),
                );
            }
            PopupAction::PlaceActor(actor) => {
                let (room, spawn) = choice.split_once(':').unwrap_or((choice, ""));
                let (pos, face) = match self.game.spawn(room, spawn) {
                    Some((p, f)) => (p, Some(f)),
                    None => {
                        let s = self.game.room_data(room).size;
                        ((s.0 as f32 / 2.0, s.1 as f32 * 0.85), None)
                    }
                };
                self.game.world.ensure_actor(&self.game.defs, &actor);
                self.game.place_actor(&actor, room, pos, face);
                self.notify(format!("{actor} → {choice}"));
            }
            PopupAction::GoToRoom => {
                let (room, spawn) = match choice.split_once(':') {
                    Some((r, s)) => (r, Some(s)),
                    None => (choice, None),
                };
                self.game.enter_room(room, spawn);
            }
            PopupAction::ObjState(room, obj) => self.game.set_object_state(&room, &obj, choice),
            PopupAction::LoadSnapshot => match self.load_snapshot(choice) {
                Ok(()) => self.notify(format!("snapshot {choice} loaded")),
                Err(e) => self.log(Msg::error(format!("snapshot {choice}: {e:#}"))),
            },
        }
        self.pump();
    }

    /// The rows of the current level: the entries below it (runtime infos with their details).
    fn inspector_level(&mut self) -> Vec<Row> {
        let rows = self.inspector_rows();
        let path = self.dev.inspector.path.clone();
        let depth = path.split('/').filter(|s| !s.is_empty()).count() as i32;
        let start = if path.is_empty() {
            0
        } else {
            match rows.iter().position(|r| r.path == path) {
                Some(i) => i + 1,
                None => {
                    // the level is gone (a deleted entry): back to the top
                    self.dev.inspector.go("");
                    return self.inspector_level();
                }
            }
        };
        rows.into_iter()
            .skip(start)
            .take_while(|r| r.depth >= depth)
            .filter(|r| r.depth == depth || r.kind == RowKind::Info)
            .map(|r| Row { depth: r.depth - depth, ..r })
            .collect()
    }

    pub(crate) fn inspector_window(&mut self, input: &Input, c: &mut Bitmap, r: Rect) {
        let theme = self.dev_theme.clone();
        let rows = self.inspector_level();
        let trail = self.dev.inspector.trail();
        let lh = self.dev_font.line_h;
        let edit_h = if self.dev.inspector.edit.is_some() { BUTTON_H + 1 } else { 0 };
        let (top, rest) = r.split_top(lh, 1);
        let (_, list) = rest.split_bottom(edit_h, 0);
        let visible = list.h / lh;
        let insp = &mut self.dev.inspector;
        if std::mem::take(&mut insp.scroll_to)
            && let Some(i) = rows.iter().position(|row| Some(&row.path) == insp.selected.as_ref())
        {
            let i = i as i32;
            if i < insp.scroll || i >= insp.scroll + visible {
                insp.scroll = (i - visible / 3).max(0);
            }
        }
        if input.mouse.is_some_and(|(x, y)| list.contains(x, y)) && input.wheel != 0.0 {
            insp.scroll -= input.wheel.signum() as i32 * 2;
        }
        insp.scroll = insp.scroll.clamp(0, (rows.len() as i32 - visible).max(0));
        let scroll = insp.scroll;

        enum Act {
            Go(String),
            Select(Row),
            Delete(String),
            Submit(String, String),
            CancelEdit,
        }
        let mut acts = Vec::new();
        {
            let mut ui = Ui::new(c, &self.dev_font, input, &theme);
            // the path: every level leads back there
            let mut x = top.x;
            for (k, (p, name)) in trail.iter().enumerate() {
                let last = k + 1 == trail.len();
                let w = ui.font.width(name);
                let o = ButtonOpts { highlight: last, ..Default::default() };
                if ui.button(Rect::new(x, top.y, w, lh), name, o) && !last {
                    acts.push(Act::Go(p.clone()));
                }
                x += w;
                if !last {
                    ui.label(Rect::new(x, top.y, 10, lh), "/", theme.text_dim, Align::Center);
                    x += 10;
                }
            }
            ui.c.fill_rect(list, theme.input_bg);
            let value_x = list.x + list.w * 2 / 5;
            for (i, row) in rows.iter().enumerate().skip(scroll as usize).take(visible as usize) {
                let y = list.y + (i as i32 - scroll) * lh;
                let rr = Rect::new(list.x, y, list.w, lh);
                let selected =
                    !row.path.is_empty() && self.dev.inspector.selected.as_deref() == Some(row.path.as_str());
                let hover = ui.hover(rr) && row.kind != RowKind::Info;
                if selected || hover {
                    ui.c.fill_rect(rr, if selected { theme.selection } else { theme.button_bg_hover });
                }
                let x = list.x + 1 + row.depth * 6;
                let branch = row.kind == RowKind::Branch;
                let label_w = if branch { list.w - 8 } else { value_x - x - 2 };
                let col = row.color.unwrap_or(theme.text);
                ui.label(Rect::new(x, y, label_w, lh), &row.label, col, Align::Left);
                let vcol = match &row.kind {
                    RowKind::Value(Value::String(_)) => theme.highlight,
                    RowKind::Value(_) | RowKind::ObjState(..) | RowKind::ObjFlag(..) => theme.accent,
                    _ => row.color.unwrap_or(theme.text_dim),
                };
                if branch {
                    let vx = x + ui.font.width(&row.label) + 5;
                    ui.label(Rect::new(vx, y, list.right() - 8 - vx, lh), &row.value, vcol, Align::Left);
                    ui.label(Rect::new(list.right() - 6, y, 5, lh), "▸", theme.text_dim, Align::Left);
                } else {
                    ui.label(
                        Rect::new(value_x, y, list.right() - value_x, lh),
                        &row.value,
                        vcol,
                        Align::Left,
                    );
                }
                if hover && input.pressed[LEFT] {
                    acts.push(if branch && !input.alt {
                        Act::Go(row.path.clone())
                    } else {
                        Act::Select(row.clone())
                    });
                } else if hover
                    && input.pressed[RIGHT]
                    && row.path.starts_with("w/")
                    && row.path.matches('/').count() >= 2
                {
                    acts.push(Act::Delete(row.path.clone()));
                }
            }
            if rows.is_empty() {
                ui.label(Rect::new(list.x + 2, list.y, list.w, lh), "(empty)", theme.text_dim, Align::Left);
            }
            // edit line
            if let Some((what, ti)) = &mut self.dev.inspector.edit {
                let er = Rect::new(r.x, r.bottom() - BUTTON_H, r.w, BUTTON_H);
                let prompt = match what.as_str() {
                    "+var" => "name = value:".to_string(),
                    "+snap" => "snapshot:".to_string(),
                    p => format!("{}:", p.rsplit('/').next().unwrap_or(p)),
                };
                ti.focused = true;
                if let Some(text) = ui.text_input(er, ti, &prompt) {
                    acts.push(Act::Submit(what.clone(), text));
                } else if input.key(Key::Escape) {
                    acts.push(Act::CancelEdit);
                }
            }
        }
        for a in acts {
            match a {
                Act::Go(p) => {
                    if let Some(t) = stage_target(&p) {
                        self.dev.selected = Some(t);
                    }
                    self.dev.inspector.go(&p);
                }
                Act::Select(row) => self.inspector_select(row, r),
                Act::Delete(p) => {
                    if self.inspector_delete(&p) {
                        self.notify(format!("deleted {}", unesc(p.rsplit('/').next().unwrap_or(&p))));
                    }
                }
                Act::CancelEdit => self.dev.inspector.edit = None,
                Act::Submit(what, text) => {
                    self.dev.inspector.edit = None;
                    let parse = |t: &str| {
                        serde_json::from_str::<Value>(t.trim()).unwrap_or(Value::String(t.to_string()))
                    };
                    match what.as_str() {
                        "+var" => {
                            let (name, val) = text.split_once('=').unwrap_or((text.as_str(), "true"));
                            let name = name.trim().to_string();
                            if !name.is_empty() {
                                self.game.world.vars.insert(name.clone(), parse(val));
                                self.dev.inspector.go("w/vars");
                                self.dev.inspector.selected = Some(format!("w/vars/{}", esc(&name)));
                                self.dev.inspector.scroll_to = true;
                            }
                        }
                        "+snap" => match self.save_snapshot(&text) {
                            Ok(p) => self.notify(format!("snapshot saved: {}", p.display())),
                            Err(e) => self.log(Msg::error(format!("snapshot: {e:#}"))),
                        },
                        path => {
                            self.inspector_set(path, parse(&text));
                        }
                    }
                }
            }
        }
    }

    /// A click on a value: edit it, toggle it, or choose from a list (object states).
    fn inspector_select(&mut self, row: Row, window: Rect) {
        self.dev.inspector.selected = Some(row.path.clone());
        match row.kind {
            RowKind::Value(Value::Bool(b)) => {
                self.inspector_set(&row.path, Value::Bool(!b));
            }
            RowKind::Value(v) => {
                let mut ti = TextInput::default();
                ti.set(&match v {
                    Value::String(s) => s,
                    v => v.to_string(),
                });
                self.dev.inspector.edit = Some((row.path.clone(), ti));
            }
            RowKind::ObjState(room, obj) => {
                let states: Vec<String> = self
                    .game
                    .defs
                    .object(&room, &obj)
                    .map(|o| o.states.iter().map(|s| s.id.clone()).collect())
                    .unwrap_or_default();
                if states.is_empty() {
                    self.notify(format!("{obj} has no states"));
                } else {
                    let anchor = Rect::new(window.x, window.y, window.w, 0);
                    self.open_popup(
                        &format!("State of {obj}"),
                        states,
                        anchor,
                        PopupAction::ObjState(room, obj),
                    );
                }
            }
            RowKind::ObjFlag(room, obj, flag) => {
                if flag == "visible" {
                    let now = self.game.object_visible(&room, &obj);
                    self.game.world.object_mut(&room, &obj).visible = Some(!now);
                } else {
                    let now = self.game.object_touchable(&room, &obj);
                    self.game.world.object_mut(&room, &obj).touchable = Some(!now);
                }
            }
            RowKind::Branch | RowKind::Info => {}
        }
        if let Some(t) = stage_target(&row.path) {
            self.dev.selected = Some(t);
        }
    }
}
