//! Native functions called from `prelude.js` via `__host(name, argsJson)`.
//! Every call reads or changes the Rust `Game`; JS keeps no state of its own.
//!
//! The functions are grouped by area; [`call`] asks one group after the other.

use crate::game::{Game, SoundEvent, Target};
use crate::world::{Dir, object_key};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

/// Why a native call did not return a value.
enum Fail {
    /// Not a function of this group (the next group is asked).
    Unknown,
    Error(String),
}

impl From<String> for Fail {
    fn from(e: String) -> Fail {
        Fail::Error(e)
    }
}

impl From<&str> for Fail {
    fn from(e: &str) -> Fail {
        Fail::Error(e.to_string())
    }
}

type R = Result<Value, Fail>;

const OK: R = Ok(Value::Null);

/// The positional arguments of a call (JSON values from JS).
struct Args<'a>(&'a [Value]);

impl Args<'_> {
    /// Argument `i` as `T`; a missing argument is `null` (so `Option<T>` makes it optional).
    fn get<T: DeserializeOwned>(&self, i: usize) -> Result<T, String> {
        serde_json::from_value(self.value(i).clone()).map_err(|e| format!("argument {}: {e}", i + 1))
    }

    fn str(&self, i: usize) -> Result<String, String> {
        self.get(i)
    }

    /// A string argument, or None (also for other types).
    fn opt_str(&self, i: usize) -> Option<String> {
        self.0.get(i).and_then(Value::as_str).map(str::to_string)
    }

    fn num(&self, i: usize) -> Result<f64, String> {
        self.get(i)
    }

    /// Truthiness of a flag: booleans as they are, everything else but `null` is true.
    fn flag(&self, i: usize) -> bool {
        self.0.get(i).is_some_and(|v| v.as_bool().unwrap_or(!v.is_null()))
    }

    fn value(&self, i: usize) -> &Value {
        self.0.get(i).unwrap_or(&Value::Null)
    }

    /// A list of strings; missing means empty, other entries become "".
    fn strings(&self, i: usize) -> Vec<String> {
        let list = self.value(i).as_array().map(Vec::as_slice).unwrap_or_default();
        list.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()
    }

    fn point(&self, i: usize) -> Option<(f32, f32)> {
        point(self.value(i))
    }

    fn target(&self, i: usize) -> Option<Target> {
        let v = self.value(i);
        let id = v.get("id")?.as_str()?.to_string();
        Some(match v.get("kind")?.as_str()? {
            "object" => Target::Object(id),
            "actor" => Target::Actor(id),
            "item" => Target::Item(id),
            _ => return None,
        })
    }
}

fn point(v: &Value) -> Option<(f32, f32)> {
    let a = v.as_array()?;
    Some((a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32))
}

fn op(id: u64) -> R {
    Ok(Value::from(id))
}

fn opt(v: Option<impl Into<Value>>) -> Value {
    v.map(Into::into).unwrap_or(Value::Null)
}

fn need_actor(g: &Game, id: &str) -> Result<(), String> {
    if g.world.actor(id).is_some() || g.defs.actor(id).is_some() {
        Ok(())
    } else {
        Err(format!("unknown actor '{id}'"))
    }
}

/// Variable maps by scope ("global", "actor:id", "obj:room.id", "item:id", "room:id", "dialog:id").
fn vars_mut<'a>(g: &'a mut Game, scope: &str) -> Result<&'a mut Map<String, Value>, String> {
    let w = &mut g.world;
    if scope == "global" {
        return Ok(&mut w.vars);
    }
    let (kind, id) = scope.split_once(':').ok_or_else(|| format!("bad scope {scope}"))?;
    Ok(match kind {
        "actor" => &mut w.actor_mut(id).vars,
        "obj" => {
            let (r, o) = id.split_once('.').ok_or_else(|| format!("bad object scope {id}"))?;
            &mut w.object_mut(r, o).vars
        }
        "item" => &mut w.items.entry(id.to_string()).or_default().vars,
        "room" => &mut w.rooms.entry(id.to_string()).or_default().vars,
        "dialog" => &mut w.dialogs.entry(id.to_string()).or_default().vars,
        _ => return Err(format!("bad scope {scope}")),
    })
}

/// Where a walk target string/array/object lies in `room` (point, facing).
fn resolve_place(
    g: &mut Game,
    actor: &str,
    room: &str,
    v: &Value,
) -> Result<((f32, f32), Option<Dir>), String> {
    if let Some(p) = point(v) {
        return Ok((p, None));
    }
    if let Some(other) = v.get("actor").and_then(|x| x.as_str()) {
        return Ok(g.approach(actor, room, &Target::Actor(other.to_string()), None));
    }
    let name = v.as_str().ok_or_else(|| format!("bad walk target {v}"))?;
    if let Some((p, d)) = g.spawn(room, name) {
        return Ok((p, Some(d)));
    }
    if g.room_data(room).geom(name).is_some() || g.defs.object(room, name).is_some() {
        return Ok(g.approach(actor, room, &Target::Object(name.to_string()), None));
    }
    Err(format!("'{name}' is neither a spawn point nor an object in room {room}"))
}

/// The groups of native functions, asked in this order.
const GROUPS: [fn(&mut Game, &str, &Args) -> R; 7] =
    [console_call, flow_call, query_call, actor_call, object_call, room_call, action_call];

pub fn call(g: &mut Game, name: &str, args: &[Value]) -> Result<Value, String> {
    let a = Args(args);
    for group in GROUPS {
        match group(g, name, &a) {
            Err(Fail::Unknown) => continue,
            Err(Fail::Error(e)) => return Err(e),
            Ok(v) => return Ok(v),
        }
    }
    Err(format!("unknown engine function '{name}'"))
}

/// Console lines and script errors.
fn console_call(g: &mut Game, name: &str, a: &Args) -> R {
    match name {
        "log" => g.log(a.opt_str(0).unwrap_or_default()),
        "warn" => g.warn(a.str(0)?),
        "error" => {
            let msg = a.str(0)?;
            let stack = a.opt_str(1).unwrap_or_default();
            let stack = stack.lines().take(4).collect::<Vec<_>>().join("\n");
            g.error(if stack.is_empty() { msg } else { format!("{msg}\n{stack}") });
        }
        _ => return Err(Fail::Unknown),
    }
    OK
}

/// Time, randomness, cutscenes, dialogs and choices.
fn flow_call(g: &mut Game, name: &str, a: &Args) -> R {
    match name {
        "wait" => op(g.wait(a.num(0)? as f32)),
        "rnd" => Ok(Value::from(g.world.rand_range(a.num(0)? as i64, a.num(1)? as i64))),
        "message" => op(g.say(None, vec![a.str(0)?])),
        "cutsceneBegin" => {
            g.cutscene_begin();
            OK
        }
        "cutsceneEnd" => Ok(Value::Bool(g.cutscene_end())),
        "dialogActive" => {
            g.rt.dialog = if a.flag(0) { g.rt.dialog + 1 } else { g.rt.dialog.saturating_sub(1) };
            OK
        }
        "setBusy" => {
            let id = a.str(0)?;
            if a.flag(1) {
                g.rt.busy.insert(id);
            } else {
                g.rt.busy.remove(&id);
            }
            OK
        }
        "dialogUsed" => {
            let id = a.str(0)?;
            Ok(json!(g.world.dialogs.get(&id).map(|d| d.used.clone()).unwrap_or_default()))
        }
        "dialogMark" => {
            let (id, choice) = (a.str(0)?, a.str(1)?);
            let d = g.world.dialogs.entry(id).or_default();
            if !d.used.contains(&choice) {
                d.used.push(choice);
            }
            OK
        }
        "choose" => {
            let used = a.value(1).as_array().map(Vec::as_slice).unwrap_or_default();
            let used = used.iter().filter_map(|x| x.as_u64().map(|i| i as usize)).collect();
            op(g.choose(a.strings(0), used))
        }
        "chooseAnswer" => {
            if g.rt.choice.as_ref().is_some_and(|c| a.value(0).as_u64() == Some(c.op)) {
                g.answer_choice(a.num(1)? as usize);
            }
            OK
        }
        "credits" => op(g.credits(a.strings(0))),
        "showText" => op(g.show_text(a.str(0)?, a.str(1)?)),
        "counter" => {
            let c = g.world.counters.entry(a.str(0)?).or_insert(0);
            let n = *c;
            *c += 1;
            Ok(Value::from(n))
        }
        _ => Err(Fail::Unknown),
    }
}

/// Questions about the world, and script variables.
fn query_call(g: &mut Game, name: &str, a: &Args) -> R {
    match name {
        "room" => Ok(Value::from(g.world.room.clone())),
        "active" => Ok(Value::from(g.world.active_actor.clone())),
        "party" => Ok(json!(g.world.party)),
        "isParty" => Ok(Value::Bool(g.world.party.contains(&a.str(0)?))),
        "owner" => Ok(opt(g.world.owner_of(&a.str(0)?))),
        "roomVisited" => Ok(Value::Bool(g.world.rooms.get(&a.str(0)?).is_some_and(|r| r.visited))),
        "idle" => Ok(Value::Bool(g.idle())),
        "name" => {
            let id = a.str(1)?;
            let t = match a.str(0)?.as_str() {
                "actor" => Target::Actor(id),
                "item" => Target::Item(id),
                _ => Target::Object(id),
            };
            Ok(Value::from(g.target_name(&t)))
        }
        "getVar" => {
            let (scope, key) = (a.str(0)?, a.str(1)?);
            Ok(vars_mut(g, &scope)?.get(&key).cloned().unwrap_or(Value::Null))
        }
        "setVar" => {
            let (scope, key) = (a.str(0)?, a.str(1)?);
            let v = a.value(2).clone();
            let m = vars_mut(g, &scope)?;
            if v.is_null() {
                m.remove(&key);
            } else {
                m.insert(key, v);
            }
            g.world.prune();
            OK
        }
        "varKeys" => Ok(json!(vars_mut(g, &a.str(0)?)?.keys().cloned().collect::<Vec<_>>())),
        _ => Err(Fail::Unknown),
    }
}

/// Actors: properties, speech, walking, animations, inventory.
fn actor_call(g: &mut Game, name: &str, a: &Args) -> R {
    match name {
        "actorGet" => {
            let id = a.str(0)?;
            need_actor(g, &id)?;
            g.world.ensure_actor(&g.defs, &id);
            let st = &g.world.actors[&id];
            Ok(match a.str(1)?.as_str() {
                "room" => opt(st.room.clone()),
                "pos" => json!([st.pos.0.round(), st.pos.1.round()]),
                "facing" => Value::from(st.facing.name()),
                "costume" => opt(g.actor_costume(&id)),
                "follows" => Value::Bool(st.follows),
                "visible" => Value::Bool(st.visible),
                "idle" => opt(st.idle.clone()),
                "inventory" => json!(st.inventory),
                p => return Err(format!("unknown actor property {p}").into()),
            })
        }
        "actorSet" => {
            let id = a.str(0)?;
            need_actor(g, &id)?;
            g.world.ensure_actor(&g.defs, &id);
            let v = a.value(2);
            let st = g.world.actor_mut(&id);
            match a.str(1)?.as_str() {
                "costume" => st.costume = v.as_str().map(str::to_string),
                "follows" => st.follows = v.as_bool().unwrap_or(true),
                "visible" => st.visible = v.as_bool().unwrap_or(true),
                "idle" => st.idle = v.as_str().map(str::to_string),
                p => return Err(format!("actor property {p} is read-only or unknown").into()),
            }
            OK
        }
        "say" => {
            let id = a.str(0)?;
            need_actor(g, &id)?;
            let lines = a.strings(1);
            if g.actor_room(&id).as_deref() != Some(g.world.room.as_str()) {
                // not visible: log only, don't block
                for l in &lines {
                    g.log(format!("({id}, off-screen) {l}"));
                }
                return op(g.done_op());
            }
            op(g.say(Some(&id), lines))
        }
        "walkTo" => {
            let id = a.str(0)?;
            need_actor(g, &id)?;
            let room = g.actor_room(&id).ok_or_else(|| format!("{id} is in no room"))?;
            let (p, face) = resolve_place(g, &id, &room, a.value(1))?;
            op(g.walk_actor(&id, p, face))
        }
        "face" => {
            let id = a.str(0)?;
            need_actor(g, &id)?;
            let v = a.value(1);
            let me = g.world.actor(&id).map(|x| x.pos).unwrap_or_default();
            // to the left or right of the actor, as seen from x
            let side = |x: f32| if x < me.0 { Dir::Left } else { Dir::Right };
            let dir = if let Some(d) = v.as_str().and_then(Dir::parse) {
                d
            } else if let Some(o) = v.get("actor").and_then(|x| x.as_str()) {
                side(g.world.actor(o).map_or(me.0, |x| x.pos.0))
            } else if let Some(o) = v.get("object").and_then(|x| x.as_str()) {
                let room = g.world.room.clone();
                let geom = g.room_data(&room).geom(o).cloned().unwrap_or_default();
                let corner =
                    geom.hotspot.as_ref().and_then(|h| h.first().map(|p| p.0)).or(geom.pos.map(|p| p.0));
                side(corner.map_or(me.0, |x| x as f32))
            } else {
                return Err(format!("bad direction {v}").into());
            };
            g.world.actor_mut(&id).facing = dir;
            OK
        }
        "play" => {
            let id = a.str(0)?;
            need_actor(g, &id)?;
            op(g.play(&id, &a.str(1)?, a.flag(2)))
        }
        "stopAnim" => {
            g.stop_anim(&a.str(0)?);
            OK
        }
        "untilEvent" => op(g.until_event(&a.str(0)?, &a.str(1)?)),
        "place" => {
            let id = a.str(0)?;
            need_actor(g, &id)?;
            let room = a.str(1)?;
            let (p, face) = match a.value(2) {
                Value::Null => match g.spawn(&room, "start") {
                    Some((p, d)) => (p, Some(d)),
                    None => {
                        let (w, h) = g.room_data(&room).size;
                        (g.mesh(&room).nearest(w as f32 / 2.0, h as f32 - 10.0), None)
                    }
                },
                at => resolve_place(g, &id, &room, at)?,
            };
            g.place_actor(&id, &room, p, face);
            OK
        }
        "leave" => {
            g.remove_actor(&a.str(0)?);
            OK
        }
        "stop" => {
            g.stop_actor(&a.str(0)?);
            OK
        }
        "give" => {
            let (id, item) = (a.str(0)?, a.str(1)?);
            need_actor(g, &id)?;
            if g.defs.item(&item).is_none() {
                g.warn(format!("give: unknown item '{item}'"));
            }
            g.give_item(&item, &id);
            OK
        }
        "take" => {
            let (id, item) = (a.str(0)?, a.str(1)?);
            g.world.actor_mut(&id).inventory.retain(|i| *i != item);
            OK
        }
        "switchActor" => {
            g.switch_actor(&a.str(0)?);
            OK
        }
        _ => Err(Fail::Unknown),
    }
}

/// Objects in rooms, and inventory items.
fn object_call(g: &mut Game, name: &str, a: &Args) -> R {
    match name {
        "objGet" => {
            let (room, obj) = (a.str(0)?, a.str(1)?);
            Ok(match a.str(2)?.as_str() {
                "state" => opt(g.object_state(&room, &obj)),
                "visible" => Value::Bool(g.object_visible(&room, &obj)),
                "touchable" => Value::Bool(g.object_touchable(&room, &obj)),
                "name" => Value::from(g.object_name(&room, &obj)),
                p => return Err(format!("unknown object property {p}").into()),
            })
        }
        "objPos" => {
            let (room, obj) = (a.str(0)?, a.str(1)?);
            Ok(opt(g.object_center(&room, &obj).map(|(x, y)| json!([x.round(), y.round()]))))
        }
        "objSet" => {
            let (room, obj, prop) = (a.str(0)?, a.str(1)?, a.str(2)?);
            let v = a.value(3);
            if g.defs.object(&room, &obj).is_none() {
                g.warn(format!("{}: no such object", object_key(&room, &obj)));
            }
            match prop.as_str() {
                "state" => {
                    let st = v.as_str().ok_or("state must be a string")?.to_string();
                    let known =
                        g.defs.object(&room, &obj).is_none_or(|d| d.states.iter().any(|x| x.id == st));
                    if !known {
                        g.warn(format!("{}: unknown state '{st}'", object_key(&room, &obj)));
                    }
                    g.set_object_state(&room, &obj, &st);
                }
                "visible" => g.world.object_mut(&room, &obj).visible = v.as_bool(),
                "touchable" => g.world.object_mut(&room, &obj).touchable = v.as_bool(),
                "name" => g.world.object_mut(&room, &obj).name = v.as_str().map(str::to_string),
                p => return Err(format!("unknown object property {p}").into()),
            }
            g.world.prune();
            OK
        }
        "itemGet" => {
            let id = a.str(0)?;
            Ok(match a.str(1)?.as_str() {
                "name" => Value::from(g.item_name(&id)),
                "state" => opt(g.item_state(&id)),
                p => return Err(format!("unknown item property {p}").into()),
            })
        }
        "itemSet" => {
            let id = a.str(0)?;
            let v = a.opt_str(2);
            let st = g.world.items.entry(id).or_default();
            match a.str(1)?.as_str() {
                "name" => st.name = v,
                "state" => st.state = v,
                p => return Err(format!("unknown item property {p}").into()),
            }
            OK
        }
        _ => Err(Fail::Unknown),
    }
}

/// Rooms, walk areas, the camera and audio (played by the audio system from `world.audio` and
/// sound events).
fn room_call(g: &mut Game, name: &str, a: &Args) -> R {
    match name {
        "goTo" => {
            let room = a.str(0)?;
            if g.defs.room(&room).is_none() {
                return Err(format!("goTo: unknown room '{room}'").into());
            }
            g.enter_room(&room, a.opt_str(1).as_deref());
        }
        "walkAreaGet" => {
            let (room, area) = (a.str(0)?, a.str(1)?);
            let over = g.world.rooms.get(&room).and_then(|r| r.walk_areas.get(&area)).copied();
            let def = g.room_data(&room).walk_areas.iter().find(|w| w.id == area).map(|w| w.enabled);
            return Ok(Value::Bool(over.or(def).unwrap_or(false)));
        }
        "walkAreaSet" => g.set_walk_area_enabled(&a.str(0)?, &a.str(1)?, a.flag(2)),
        "cameraFollow" => {
            g.rt.camera.follow = a.opt_str(0);
            g.rt.camera.pan = None;
        }
        "cameraPan" => return op(g.camera_pan(a.num(0)? as f32)),
        "cameraSnap" => g.snap_camera(),
        "music" => {
            g.world.audio.music = a.opt_str(0);
            g.rt.music_fade = a.get(1)?;
        }
        "ambience" => {
            g.world.audio.ambience = a.opt_str(0);
            g.rt.ambience_fade = a.get(1)?;
        }
        "sound" => {
            let id = a.str(0)?;
            if g.rt.skipping {
                return op(g.done_op());
            }
            let volume = a.value(2).as_f64().unwrap_or(1.0) as f32;
            g.sound_log.push(id.clone());
            // a waited sound's handle completes after its length (the audio system knows it)
            let wait = a.flag(4);
            let handle = if wait { g.new_op() } else { g.done_op() };
            g.sounds.push(SoundEvent::Play { id, pos: a.point(1), volume, handle: Some(handle), wait });
            return op(handle);
        }
        "stopSound" => g.sounds.push(SoundEvent::Stop(a.get(0)?)),
        _ => return Err(Fail::Unknown),
    }
    OK
}

/// Player actions and engine defaults, and the hooks of headless tests.
fn action_call(g: &mut Game, name: &str, a: &Args) -> R {
    match name {
        "fallback" => {
            let (actor, verb) = (a.str(0)?, a.str(1)?);
            let t = a.target(2).ok_or("fallback: bad target")?;
            g.fallback_action(&actor, &verb, &t, a.target(3).as_ref());
        }
        "perform" => {
            let (actor, verb) = (a.str(0)?, a.str(1)?);
            let t = a.target(2).ok_or("perform: bad target")?;
            g.reset_sentence();
            g.perform(&actor, &verb, t, a.target(3), None, false);
        }
        "playerDo" => {
            let (actor, verb) = (a.str(0)?, a.str(1)?);
            let target = a.target(2).ok_or("playerDo: bad target")?;
            g.player_result = None;
            g.player_steps.push(crate::game::PlayerStep { actor, verb, target, item: a.target(3) });
        }
        "playerResult" => {
            return Ok(match &g.player_result {
                None => Value::Null,
                Some(Ok(())) => json!("ok"),
                Some(Err(e)) => json!(e),
            });
        }
        "testDone" => g.test_result = Some((a.flag(0), a.opt_str(1).unwrap_or_default())),
        "testFail" => {
            let m = a.str(0)?;
            g.error(format!("FAILED: {m}"));
            g.test_failures.push(m);
        }
        "shot" => g.shots.push(a.str(0)?),
        "sounds" => return Ok(json!(std::mem::take(&mut g.sound_log))),
        _ => return Err(Fail::Unknown),
    }
    OK
}
