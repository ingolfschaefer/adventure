//! The serializable game state (`World`). Only data; overlays definitions.

use super::defs::Defs;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

pub const WORLD_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dir {
    Left,
    #[default]
    Right,
    Front,
    Back,
}

impl Dir {
    pub fn name(self) -> &'static str {
        match self {
            Dir::Left => "left",
            Dir::Right => "right",
            Dir::Front => "front",
            Dir::Back => "back",
        }
    }
    pub fn parse(s: &str) -> Option<Dir> {
        Some(match s {
            "left" => Dir::Left,
            "right" => Dir::Right,
            "front" | "down" => Dir::Front,
            "back" | "up" => Dir::Back,
            _ => return None,
        })
    }
    /// Facing for a movement vector (horizontal preferred unless clearly vertical).
    pub fn from_vec(dx: f32, dy: f32) -> Dir {
        if dy.abs() > dx.abs() * 1.6 {
            if dy > 0.0 { Dir::Front } else { Dir::Back }
        } else if dx < 0.0 {
            Dir::Left
        } else {
            Dir::Right
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct World {
    pub version: u32,
    /// Game time in ms.
    pub time: u64,
    pub rng: u64,
    /// Room the camera shows.
    pub room: String,
    #[serde(rename = "activeActor")]
    pub active_actor: String,
    pub party: Vec<String>,
    pub actors: BTreeMap<String, ActorState>,
    /// Overrides keyed "room.object".
    pub objects: BTreeMap<String, ObjectState>,
    pub items: BTreeMap<String, ItemState>,
    pub rooms: BTreeMap<String, RoomState>,
    pub dialogs: BTreeMap<String, DialogState>,
    pub audio: AudioState,
    /// Counters for cycling string-array reactions, keyed by handler path.
    pub counters: BTreeMap<String, u32>,
    pub vars: Map<String, Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ActorState {
    pub room: Option<String>,
    pub pos: (f32, f32),
    pub facing: Dir,
    pub costume: Option<String>,
    pub follows: bool,
    pub inventory: Vec<String>,
    pub visible: bool,
    /// Standing animation override (e.g. "sit"), None = default.
    pub idle: Option<String>,
    pub vars: Map<String, Value>,
}

impl Default for ActorState {
    fn default() -> Self {
        ActorState {
            room: None,
            pos: (0.0, 0.0),
            facing: Dir::Right,
            costume: None,
            follows: true,
            inventory: Vec::new(),
            visible: true,
            idle: None,
            vars: Map::new(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ObjectState {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visible: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub touchable: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Map::is_empty")]
    pub vars: Map<String, Value>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ItemState {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Map::is_empty")]
    pub vars: Map<String, Value>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RoomState {
    /// Walk area id → enabled override.
    #[serde(rename = "walkAreas")]
    pub walk_areas: BTreeMap<String, bool>,
    pub visited: bool,
    #[serde(skip_serializing_if = "Map::is_empty")]
    pub vars: Map<String, Value>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DialogState {
    pub used: Vec<String>,
    #[serde(skip_serializing_if = "Map::is_empty")]
    pub vars: Map<String, Value>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AudioState {
    pub music: Option<String>,
    pub ambience: Option<String>,
}

pub fn object_key(room: &str, obj: &str) -> String {
    format!("{room}.{obj}")
}

impl World {
    /// A fresh world for the given definitions (start room, party, start items).
    pub fn new_game(defs: &Defs) -> World {
        let mut w = World { version: WORLD_VERSION, rng: 0x2545_F491_4F6C_DD1D, ..Default::default() };
        w.room = defs.game.start_room.clone();
        w.party = defs.game.party.clone();
        w.active_actor =
            defs.game.active_actor.clone().or_else(|| w.party.first().cloned()).unwrap_or_default();
        for a in &defs.actors {
            w.ensure_actor(defs, &a.id);
        }
        // party members start in the start room unless placed otherwise
        for id in w.party.clone() {
            let st = w.actors.entry(id).or_default();
            if st.room.is_none() {
                st.room = Some(defs.game.start_room.clone());
            }
        }
        w
    }

    /// Creates the state of an actor from its definition if it doesn't exist yet.
    pub fn ensure_actor(&mut self, defs: &Defs, id: &str) {
        if self.actors.contains_key(id) {
            return;
        }
        let mut st = ActorState::default();
        if let Some(d) = defs.actor(id) {
            st.room = d.start_room.clone();
            st.pos = d.start_pos.unwrap_or((160.0, 150.0));
            st.inventory = d.start_items.clone();
        }
        self.actors.insert(id.to_string(), st);
    }

    pub fn actor(&self, id: &str) -> Option<&ActorState> {
        self.actors.get(id)
    }

    pub fn actor_mut(&mut self, id: &str) -> &mut ActorState {
        self.actors.entry(id.to_string()).or_default()
    }

    pub fn object(&self, room: &str, obj: &str) -> Option<&ObjectState> {
        self.objects.get(&object_key(room, obj))
    }

    pub fn object_mut(&mut self, room: &str, obj: &str) -> &mut ObjectState {
        self.objects.entry(object_key(room, obj)).or_default()
    }

    /// Drops empty object overlays (keeps the saved state small).
    pub fn prune(&mut self) {
        self.objects.retain(|_, o| *o != ObjectState::default());
    }

    /// Deterministic random number in [lo, hi].
    pub fn rand_range(&mut self, lo: i64, hi: i64) -> i64 {
        // xorshift64*
        let mut x = self.rng.max(1);
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        let r = x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11;
        if hi <= lo { lo } else { lo + (r % (hi - lo + 1) as u64) as i64 }
    }

    pub fn owner_of(&self, item: &str) -> Option<&str> {
        self.actors.iter().find(|(_, a)| a.inventory.iter().any(|i| i == item)).map(|(k, _)| k.as_str())
    }

    /// Ids referenced by the state but not defined (orphans), for the inspector.
    pub fn orphans(&self, defs: &Defs) -> Vec<String> {
        let mut out = Vec::new();
        for (id, a) in &self.actors {
            if defs.actor(id).is_none() {
                out.push(format!("actor {id}"));
            }
            for i in &a.inventory {
                if defs.item(i).is_none() {
                    out.push(format!("item {i} (in {id}'s inventory)"));
                }
            }
            if let Some(r) = &a.room
                && defs.room(r).is_none()
            {
                out.push(format!("room {r} (of actor {id})"));
            }
        }
        for key in self.objects.keys() {
            if let Some((r, o)) = key.split_once('.')
                && defs.object(r, o).is_none()
            {
                out.push(format!("object {key}"));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_defaults() {
        let defs = Defs::from_json(
            r#"{"game":{"startRoom":"a","party":["x","y"]},"actors":[{"id":"x","startItems":["key"]},{"id":"y"},{"id":"npc","startRoom":"b"}],"rooms":[{"id":"a"},{"id":"b"}]}"#,
        )
        .unwrap();
        let mut w = World::new_game(&defs);
        assert_eq!(w.active_actor, "x");
        assert_eq!(w.actor("x").unwrap().room.as_deref(), Some("a"));
        assert_eq!(w.actor("npc").unwrap().room.as_deref(), Some("b"));
        assert_eq!(w.owner_of("key"), Some("x"));
        w.object_mut("a", "door").state = Some("open".into());
        w.vars.insert("flag".into(), Value::Bool(true));
        let s = serde_json::to_string(&w).unwrap();
        let w2: World = serde_json::from_str(&s).unwrap();
        assert_eq!(w2.object("a", "door").unwrap().state.as_deref(), Some("open"));
        assert_eq!(w2.vars["flag"], Value::Bool(true));
        // tolerant loading: missing fields default
        let w3: World = serde_json::from_str(r#"{"room":"a"}"#).unwrap();
        assert!(w3.actors.is_empty());
    }

    #[test]
    fn rng_is_deterministic() {
        let mut a = World { rng: 42, ..Default::default() };
        let mut b = World { rng: 42, ..Default::default() };
        for _ in 0..10 {
            let x = a.rand_range(3, 7);
            assert_eq!(x, b.rand_range(3, 7));
            assert!((3..=7).contains(&x));
        }
    }
}
