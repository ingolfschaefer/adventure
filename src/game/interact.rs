//! Verb/target interaction: sentence line state, clicks, walking to targets.

use super::{Game, GameEvent, OpId, Target};
use crate::assets::Assets;
use crate::gfx::bounds;
use crate::world::Dir;

/// What the player is building: "<verb> <first> [with <second>]".
#[derive(Clone, Debug, Default)]
pub struct Sentence {
    /// Selected verb; `None` = walk to (left click then uses the target's default verb).
    pub verb: Option<String>,
    /// First target of a two-target verb ("Use key with ...").
    pub first: Option<Target>,
    /// What the mouse is over right now.
    pub hover: Option<Target>,
}

/// An action that starts when the actor has arrived.
#[derive(Clone, Debug)]
pub struct PendingAction {
    pub actor: String,
    pub verb: String,
    pub target: Target,
    pub item: Option<Target>,
    pub walk_op: OpId,
    pub face: Option<Dir>,
}

/// How a mouse click on the stage or inventory is meant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    Left,
    Right,
    Double,
}

impl Game {
    pub fn verb_label(&self, id: &str) -> String {
        self.defs.verb(id).map(|v| v.label.clone()).unwrap_or_else(|| id.to_string())
    }

    /// Default verb of a target (left click without a selected verb, right click → lookAt).
    pub fn default_verb(&self, t: &Target) -> String {
        let dv = &self.defs.game.default_verbs;
        match t {
            Target::Object(o) => {
                let d = self.defs.object(&self.world.room, o);
                d.and_then(|d| d.default_verb.clone()).unwrap_or_else(|| {
                    if d.is_some_and(|d| d.exit.is_some()) { dv.exit.clone() } else { dv.object.clone() }
                })
            }
            Target::Actor(a) => {
                self.defs.actor(a).and_then(|d| d.default_verb.clone()).unwrap_or(dv.actor.clone())
            }
            Target::Item(i) => {
                self.defs.item(i).and_then(|d| d.default_verb.clone()).unwrap_or(dv.item.clone())
            }
        }
    }

    /// The text for the sentence line.
    pub fn sentence_text(&self) -> String {
        let s = &self.rt.sentence;
        let hover = s.hover.as_ref().map(|t| self.target_name(t));
        match &s.verb {
            None => match &s.hover {
                Some(t) => {
                    let v = self.default_verb(t);
                    let label = self.defs.verb(&v).map(|d| d.sentence_text(None, None)).unwrap_or(v);
                    format!("{label} {}", hover.unwrap_or_default())
                }
                None => {
                    self.defs.verb("walkTo").map(|d| d.sentence_text(None, None)).unwrap_or("Walk to".into())
                }
            },
            Some(v) => {
                let Some(def) = self.defs.verb(v) else { return v.clone() };
                match &s.first {
                    Some(f) => {
                        let a = self.target_name(f);
                        def.sentence_text(Some(&a), Some(hover.as_deref().unwrap_or("")))
                    }
                    None => match hover {
                        Some(h) => def.sentence_text(Some(&h), None),
                        None => def.sentence_text(None, None),
                    },
                }
                .trim_end()
                .to_string()
            }
        }
    }

    pub fn select_verb(&mut self, verb: Option<&str>) {
        self.rt.sentence.verb = verb.map(str::to_string);
        self.rt.sentence.first = None;
    }

    pub fn reset_sentence(&mut self) {
        self.rt.sentence.verb = None;
        self.rt.sentence.first = None;
    }

    /// Whether the player may give commands right now.
    pub fn accepts_input(&self) -> bool {
        !self.input_locked() && !self.rt.busy.contains(&self.world.active_actor)
    }

    /// A click on a target (stage object/actor or inventory item), or on empty floor (`target` None).
    pub fn click(&mut self, target: Option<Target>, room_pos: Option<(f32, f32)>, how: Click) {
        if !self.accepts_input() {
            if self.anyone_talking() {
                self.skip_line();
            }
            return;
        }
        let actor = self.world.active_actor.clone();
        if how == Click::Right {
            if self.rt.sentence.verb.is_some() || self.rt.sentence.first.is_some() {
                self.reset_sentence();
            } else if let Some(t) = target {
                let v = self.defs.game.default_verbs.item.clone();
                let v = if self.defs.verb("lookAt").is_some() { "lookAt".to_string() } else { v };
                self.perform(&actor, &v, t, None, room_pos, false);
            }
            return;
        }
        let Some(t) = target else {
            // walk to a point on the floor
            self.rt.pending = None;
            self.reset_sentence();
            if let Some(p) = room_pos {
                self.walk_actor(&actor, p, None);
            }
            return;
        };
        let verb = self.rt.sentence.verb.clone().unwrap_or_else(|| self.default_verb(&t));
        let def = self.defs.verb(&verb).cloned();
        if let Some(first) = self.rt.sentence.first.clone() {
            if first == t {
                return;
            }
            self.reset_sentence();
            self.perform(&actor, &verb, t, Some(first), room_pos, how == Click::Double);
            return;
        }
        if let Some(d) = &def
            && d.two_targets()
            && self.rt.sentence.verb.is_some()
            && let Target::Item(i) = &t
        {
            // "Use X" with an item that is used on its own runs at once
            let alone = d.optional_second() && self.defs.item(i).is_some_and(|d| d.use_alone);
            if !alone {
                self.rt.sentence.first = Some(t);
                return;
            }
        }
        if self.rt.sentence.verb.is_some() {
            self.reset_sentence();
        }
        self.perform(&actor, &verb, t, None, room_pos, how == Click::Double);
    }

    /// A test step played the way a player does it: the verb button (a hidden verb such as
    /// "walkTo" only as the target's default verb, i.e. a plain click), a click on the item in the
    /// inventory, then a click on the target where the hit test finds it. Errors say why a player
    /// could not do this.
    pub fn player_do(
        &mut self,
        assets: &mut Assets,
        actor: &str,
        verb: &str,
        target: &Target,
        item: Option<&Target>,
    ) -> Result<(), String> {
        if self.world.active_actor != actor {
            return Err(format!("{actor} is not the active hero"));
        }
        if !self.accepts_input() {
            return Err("the game takes no input right now".into());
        }
        self.reset_sentence();
        let def = self.defs.verb(verb).cloned().ok_or_else(|| format!("no verb '{verb}'"))?;
        if def.hidden {
            if item.is_some() || self.default_verb(target) != verb {
                return Err(format!(
                    "'{verb}' has no button, and a click on {} does '{}'",
                    self.target_name(target),
                    self.default_verb(target)
                ));
            }
        } else {
            self.select_verb(Some(verb));
        }
        if let Some(it) = item {
            self.ui_click(assets, it)?;
            if self.rt.sentence.first.as_ref() != Some(it) {
                return Err(format!(
                    "'{} {}' runs at once: it never waits for a second target",
                    def.label,
                    self.target_name(it)
                ));
            }
        }
        self.ui_click(assets, target)?;
        if item.is_none() && self.rt.sentence.first.as_ref() == Some(target) {
            self.reset_sentence();
            return Err(format!(
                "'{} {}' only builds half a sentence: it waits for a second target",
                def.label,
                self.target_name(target)
            ));
        }
        Ok(())
    }

    fn ui_click(&mut self, assets: &mut Assets, t: &Target) -> Result<(), String> {
        let pos = match t {
            Target::Item(i) => {
                let hero = self.world.active_actor.clone();
                if !self.world.actor(&hero).is_some_and(|a| a.inventory.contains(i)) {
                    return Err(format!("{} is not in {hero}'s inventory", self.target_name(t)));
                }
                None
            }
            _ => {
                let p = self.click_point(assets, t).ok_or_else(|| {
                    format!("no point on the stage where a click hits {}", self.target_name(t))
                })?;
                Some((p.0 as f32, p.1 as f32))
            }
        };
        self.click(Some(t.clone()), pos, Click::Left);
        Ok(())
    }

    /// Walks to the target if needed, then emits the action.
    pub fn perform(
        &mut self,
        actor: &str,
        verb: &str,
        target: Target,
        item: Option<Target>,
        click_pos: Option<(f32, f32)>,
        immediate: bool,
    ) {
        self.rt.pending = None;
        let is_self = |t: &Target| matches!(t, Target::Actor(a) if a == actor);
        // items and the actor itself are right at hand: no walking
        let needs_walk = |t: &Target| !matches!(t, Target::Item(_)) && !is_self(t);
        let walk_target =
            if needs_walk(&target) { Some(target.clone()) } else { item.clone().filter(needs_walk) };
        let Some(wt) = walk_target else {
            self.stop_actor(actor);
            if is_self(&target) || item.as_ref().is_some_and(is_self) {
                // turn to the player
                self.world.actor_mut(actor).facing = Dir::Front;
            }
            self.events.push(GameEvent::Action { actor: actor.into(), verb: verb.into(), target, item });
            return;
        };
        let room = self.actor_room(actor).unwrap_or_else(|| self.world.room.clone());
        let (pos, face) = self.approach(actor, &room, &wt, click_pos);
        // double click on an exit: no walking
        if immediate && let Target::Object(o) = &wt {
            let is_exit = self.defs.object(&self.world.room, o).is_some_and(|d| d.exit.is_some());
            if is_exit {
                self.events.push(GameEvent::Action { actor: actor.into(), verb: verb.into(), target, item });
                return;
            }
        }
        let op = self.walk_actor(actor, pos, None);
        self.rt.pending =
            Some(PendingAction { actor: actor.into(), verb: verb.into(), target, item, walk_op: op, face });
    }

    /// Where in `room` to stand and which way to face for interacting with a target.
    pub fn approach(
        &mut self,
        actor: &str,
        room: &str,
        t: &Target,
        click: Option<(f32, f32)>,
    ) -> ((f32, f32), Option<Dir>) {
        let me = self.world.actor(actor).map(|a| a.pos).unwrap_or((160.0, 150.0));
        match t {
            Target::Object(o) => {
                let geom = self.room_data(room).geom(o).cloned().unwrap_or_default();
                // below the middle of the hotspot
                let center = geom
                    .hotspot
                    .as_deref()
                    .and_then(bounds)
                    .map(|b| ((b.x * 2 + b.w - 1) as f32 / 2.0, (b.bottom() - 1) as f32))
                    .or(click)
                    .unwrap_or(me);
                let pos = match geom.walk_to {
                    Some(p) => (p.0 as f32, p.1 as f32),
                    None => self.mesh(room).nearest(center.0, center.1 + 2.0),
                };
                let face = geom.face.or_else(|| {
                    let dx = center.0 - pos.0;
                    if dx.abs() < 6.0 {
                        Some(Dir::Back)
                    } else {
                        Some(if dx < 0.0 { Dir::Left } else { Dir::Right })
                    }
                });
                (pos, face)
            }
            Target::Actor(a) => {
                let other = self.world.actor(a).map(|s| s.pos).unwrap_or(me);
                let side = if me.0 <= other.0 { -1.0 } else { 1.0 };
                let want = (other.0 + side * 26.0, other.1);
                let pos = self.mesh(room).nearest(want.0, want.1);
                (pos, Some(if side < 0.0 { Dir::Right } else { Dir::Left }))
            }
            Target::Item(_) => (me, None),
        }
    }

    pub(super) fn update_pending(&mut self) {
        let Some(p) = &self.rt.pending else { return };
        let rt = self.rt.actors.get(&p.actor);
        let arrived = rt.is_none_or(|r| r.walk_op != Some(p.walk_op) && !r.moving);
        if !arrived {
            return;
        }
        let p = self.rt.pending.take().unwrap();
        if let Some(f) = p.face {
            self.world.actor_mut(&p.actor).facing = f;
        }
        self.events.push(GameEvent::Action { actor: p.actor, verb: p.verb, target: p.target, item: p.item });
    }

    /// Moves an item into an actor's inventory (from wherever it is).
    pub fn give_item(&mut self, item: &str, to: &str) {
        self.remove_item(item);
        self.world.actor_mut(to).inventory.push(item.to_string());
    }

    pub fn remove_item(&mut self, item: &str) {
        for a in self.world.actors.values_mut() {
            a.inventory.retain(|i| i != item);
        }
    }

    /// Engine default reaction when no script handles an action (exits, look at, "can't do that").
    pub fn fallback_action(&mut self, actor: &str, verb: &str, target: &Target, item: Option<&Target>) {
        if let Target::Object(o) = target
            && let Some(exit) = self.defs.object(&self.world.room, o).and_then(|d| d.exit.clone())
            && (verb == self.defs.game.default_verbs.exit || verb == "walkTo" || verb == "open")
        {
            self.enter_room(&exit.to, exit.spawn.as_deref());
            return;
        }
        // "Give X to <hero>" moves the item between party inventories
        if verb == "give"
            && let (Target::Actor(to), Some(Target::Item(i))) = (target, item)
            && self.world.party.contains(to)
            && to != actor
            && self.actor_room(to) == self.actor_room(actor)
        {
            self.give_item(i, to);
            return;
        }
        let name = self.target_name(target);
        let line = match verb {
            "lookAt" => format!("It's {}.", with_article(&name)),
            "walkTo" => return,
            _ => match item {
                Some(_) => "That doesn't work.".to_string(),
                None => "I can't do that.".to_string(),
            },
        };
        // nobody awaits the engine's own lines
        self.talk(Some(actor), vec![line], None);
    }
}

fn with_article(name: &str) -> String {
    let lower = name.to_lowercase();
    if lower.starts_with("the ") || lower.starts_with("a ") || lower.starts_with("an ") {
        return name.to_string();
    }
    if name.chars().next().is_some_and(char::is_uppercase) {
        return name.to_string();
    }
    let vowel = lower.starts_with(['a', 'e', 'i', 'o', 'u']);
    format!("{} {name}", if vowel { "an" } else { "a" })
}
