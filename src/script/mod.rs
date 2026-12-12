//! Game scripts: the engine side of the bridge (`host`), the messages sent to JS,
//! and the JS runtime itself: QuickJS natively (feature `scripting`; without it games run on
//! `defs.json`), the browser's own engine on wasm.

#[cfg(target_arch = "wasm32")]
mod browser;
pub mod host;
#[cfg(all(feature = "scripting", not(target_arch = "wasm32")))]
mod quickjs;

#[cfg(target_arch = "wasm32")]
pub use browser::{Script, browser_console};
#[cfg(all(not(feature = "scripting"), not(target_arch = "wasm32")))]
pub use off::Script;
#[cfg(all(feature = "scripting", not(target_arch = "wasm32")))]
pub use quickjs::Script;

use crate::game::{Game, GameEvent, Target};
use crate::world::Defs;
use serde_json::{Value, json};
use std::cell::Cell;
use std::path::Path;

thread_local! {
    /// The game the native functions work on: set while JS runs (QuickJS); in the browser it stays
    /// set between calls, for the promise continuations that run after Rust has returned.
    static HOST: Cell<*mut Game> = const { Cell::new(std::ptr::null_mut()) };
}

/// Makes `g` available to native functions for the duration of `f`.
#[cfg_attr(not(feature = "scripting"), allow(dead_code))]
fn with_host<R>(g: &mut Game, f: impl FnOnce() -> R) -> R {
    let prev = HOST.with(|h| h.replace(g as *mut Game));
    let r = f();
    HOST.with(|h| h.set(prev));
    r
}

/// The native side of `__host(name, argsJson)`: the result as JSON, errors as `{"__error": msg}`
/// (the JS wrapper turns them into exceptions).
#[cfg_attr(not(feature = "scripting"), allow(dead_code))]
fn host_raw(name: &str, args: &str) -> String {
    match host_call(name, args) {
        Ok(s) => s,
        Err(e) => format!("{{\"__error\":{}}}", Value::from(e)),
    }
}

#[cfg_attr(not(feature = "scripting"), allow(dead_code))]
fn host_call(name: &str, args: &str) -> Result<String, String> {
    let ptr = HOST.with(|h| h.get());
    if ptr.is_null() {
        return Err(format!("{name}: the engine is not available here (module top level?)"));
    }
    let args: Vec<Value> = serde_json::from_str(args).map_err(|e| format!("{name}: bad arguments: {e}"))?;
    // SAFETY: the pointer comes from a live `&mut Game` that no Rust code uses while JS runs: QuickJS
    // calls back only during `with_host`; in the browser, JS runs only when no Rust frame is active
    // (see browser.rs). Native calls do not re-enter JS.
    let g = unsafe { &mut *ptr };
    host::call(g, name, &args).map(|v| v.to_string()).map_err(|e| format!("{name}: {e}"))
}

pub const EMBEDDED_PRELUDE: &str = include_str!("../../engine/prelude.js");

/// A game event as JS dispatch message (`__dispatch` in prelude.js).
pub fn event_json(ev: &GameEvent) -> Value {
    let t = |t: &Target| json!({"kind": t.kind(), "id": t.id()});
    match ev {
        GameEvent::Action { actor, verb, target, item } => json!({
            "type": "action", "actor": actor, "verb": verb, "target": t(target),
            "item": item.as_ref().map(t),
        }),
        GameEvent::RoomEntered { room, from } => json!({"type": "roomEntered", "room": room, "from": from}),
    }
}

/// Checks definitions against files and each other; returns the warnings.
pub fn validate(defs: &Defs, game_dir: &Path) -> Vec<String> {
    let mut w = Vec::new();
    let asset = |p: &str| crate::vfs::exists(&game_dir.join("assets").join(p));
    if defs.room(&defs.game.start_room).is_none() {
        w.push(format!("game.startRoom '{}' is not defined", defs.game.start_room));
    }
    for p in &defs.game.party {
        if defs.actor(p).is_none() {
            w.push(format!("party member '{p}' is not defined"));
        }
    }
    for row in &defs.game.verb_grid {
        for v in row {
            if defs.verb(v).is_none() {
                w.push(format!("verbGrid: unknown verb '{v}'"));
            }
        }
    }
    for r in &defs.rooms {
        if let Some(b) = &r.background
            && !asset(b)
        {
            w.push(format!("room {}: missing background {b}", r.id));
        }
        let geom_path = game_dir.join("rooms").join(format!("{}.room.json", r.id));
        let geom = crate::room::RoomData::load(&geom_path).ok();
        if geom.is_none() {
            w.push(format!("room {}: no geometry file rooms/{}.room.json", r.id, r.id));
        }
        for o in &r.objects {
            if let Some(e) = &o.exit
                && defs.room(&e.to).is_none()
            {
                w.push(format!("{}.{}: exit to unknown room '{}'", r.id, o.id, e.to));
            }
            if let Some(g) = &geom
                && g.objects.get(&o.id).is_none_or(|x| x.hotspot.is_none() && x.pos.is_none())
            {
                w.push(format!("{}.{}: no hotspot or position in the room file", r.id, o.id));
            }
            for s in &o.states {
                if let Some(img) = &s.image
                    && !asset(img)
                {
                    w.push(format!("{}.{}: missing image {img} (state {})", r.id, o.id, s.id));
                }
            }
        }
        if let Some(g) = &geom {
            for id in g.objects.keys() {
                if r.object(id).is_none() {
                    w.push(format!("{}: geometry for undefined object '{id}'", r.id));
                }
            }
        }
    }
    for a in &defs.actors {
        if let Some(c) = &a.costume
            && !asset(&format!("costumes/{c}/costume.json"))
        {
            w.push(format!("actor {}: missing costume {c}", a.id));
        }
        for i in &a.start_items {
            if defs.item(i).is_none() {
                w.push(format!("actor {}: unknown start item '{i}'", a.id));
            }
        }
    }
    for i in &defs.items {
        if let Some(icon) = &i.icon
            && !asset(icon)
        {
            w.push(format!("item {}: missing icon {icon}", i.id));
        }
    }
    w
}

/// Native builds without a JS runtime: `Script::load` fails, so the engine never holds a `Script`.
#[cfg(all(not(feature = "scripting"), not(target_arch = "wasm32")))]
mod off {
    use crate::game::{Game, OpId};
    use crate::world::Defs;
    use anyhow::{Result, bail};
    use serde_json::Value;
    use std::path::Path;

    pub enum Script {}

    impl Script {
        pub fn load(_game_dir: &Path, _prelude: &str, _g: &mut Game) -> Result<(Script, Defs, Vec<String>)> {
            bail!("this build has no script runtime")
        }
        pub fn complete(&self, _g: &mut Game, _op: OpId, _v: &Value) -> Result<(), String> {
            match *self {}
        }
        pub fn dispatch(&self, _g: &mut Game, _ev: &Value) -> Result<(), String> {
            match *self {}
        }
        pub fn eval(&self, _g: &mut Game, _src: &str) -> Result<String, String> {
            match *self {}
        }
        pub fn tasks(&self, _g: &mut Game) -> String {
            match *self {}
        }
        pub fn shutdown(&self, _g: &mut Game) {
            match *self {}
        }
    }
}
