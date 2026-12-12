//! Definitions: the data part of what scripts define (rooms, objects, actors, items, verbs).
//! The JS prelude serializes definitions to JSON (functions become `handlers` flags) and the
//! engine deserializes them into these structs on every (re)load.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

fn yes() -> bool {
    true
}
fn default_fps() -> f32 {
    8.0
}
fn default_walk_speed() -> f32 {
    60.0
}
fn default_talk_speed() -> f32 {
    0.06
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Defs {
    pub game: GameDef,
    pub rooms: Vec<RoomDef>,
    pub actors: Vec<ActorDef>,
    pub items: Vec<ItemDef>,
    pub dialogs: Vec<String>,
    pub tests: Vec<String>,
    #[serde(skip)]
    room_index: HashMap<String, usize>,
    #[serde(skip)]
    actor_index: HashMap<String, usize>,
    #[serde(skip)]
    item_index: HashMap<String, usize>,
}

impl Defs {
    pub fn from_json(s: &str) -> anyhow::Result<Defs> {
        let mut d: Defs = serde_json::from_str(s)?;
        d.reindex();
        Ok(d)
    }

    pub fn reindex(&mut self) {
        self.room_index = self.rooms.iter().enumerate().map(|(i, r)| (r.id.clone(), i)).collect();
        self.actor_index = self.actors.iter().enumerate().map(|(i, a)| (a.id.clone(), i)).collect();
        self.item_index = self.items.iter().enumerate().map(|(i, a)| (a.id.clone(), i)).collect();
        for r in &mut self.rooms {
            r.object_index = r.objects.iter().enumerate().map(|(i, o)| (o.id.clone(), i)).collect();
        }
    }

    pub fn room(&self, id: &str) -> Option<&RoomDef> {
        self.room_index.get(id).map(|&i| &self.rooms[i])
    }
    pub fn actor(&self, id: &str) -> Option<&ActorDef> {
        self.actor_index.get(id).map(|&i| &self.actors[i])
    }
    pub fn item(&self, id: &str) -> Option<&ItemDef> {
        self.item_index.get(id).map(|&i| &self.items[i])
    }
    pub fn object(&self, room: &str, id: &str) -> Option<&ObjectDef> {
        self.room(room).and_then(|r| r.object(id))
    }
    pub fn verb(&self, id: &str) -> Option<&VerbDef> {
        self.game.verbs.iter().find(|v| v.id == id)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GameDef {
    pub title: String,
    pub start_room: String,
    pub start_spawn: Option<String>,
    pub party: Vec<String>,
    pub active_actor: Option<String>,
    pub verbs: Vec<VerbDef>,
    pub verb_grid: Vec<Vec<String>>,
    pub default_verbs: DefaultVerbs,
    pub theme: HashMap<String, String>,
    #[serde(default = "default_talk_speed")]
    pub talk_speed: f32,
    /// Optional cursor image (assets path) and its hotspot.
    pub cursor: Option<String>,
    pub cursor_hotspot: (i32, i32),
    /// "rect" (default) or "pixels": hit test for objects without a hotspot polygon.
    pub hit_test: String,
    pub font: Option<String>,
}

impl Default for GameDef {
    fn default() -> Self {
        GameDef {
            title: "Untitled".into(),
            start_room: String::new(),
            start_spawn: None,
            party: Vec::new(),
            active_actor: None,
            verbs: Vec::new(),
            verb_grid: Vec::new(),
            default_verbs: DefaultVerbs::default(),
            theme: HashMap::new(),
            talk_speed: default_talk_speed(),
            cursor: None,
            cursor_hotspot: (0, 0),
            hit_test: "rect".into(),
            font: None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DefaultVerbs {
    pub object: String,
    pub actor: String,
    pub exit: String,
    pub item: String,
}

impl Default for DefaultVerbs {
    fn default() -> Self {
        DefaultVerbs {
            object: "lookAt".into(),
            actor: "talkTo".into(),
            exit: "walkTo".into(),
            item: "lookAt".into(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VerbDef {
    pub id: String,
    pub label: String,
    /// e.g. "Use {0} with {1}". Default: "<label> {0}".
    pub sentence: Option<String>,
    /// 1, 2 or "1or2" (sent as 3).
    pub targets: u8,
    pub hidden: bool,
}

impl VerbDef {
    pub fn two_targets(&self) -> bool {
        self.targets >= 2
    }
    pub fn optional_second(&self) -> bool {
        self.targets == 3
    }
    /// The sentence-line text for this verb with the given target names.
    pub fn sentence_text(&self, a: Option<&str>, b: Option<&str>) -> String {
        let tpl = self.sentence.clone().unwrap_or_else(|| format!("{} {{0}}", self.label));
        match (a, b) {
            (None, _) => self.label.clone(),
            (Some(a), None) => {
                // optional second target: cut after {0}; required: keep the connector ("Give x to")
                let t = match (tpl.find("{0}"), tpl.find("{1}")) {
                    (Some(i), Some(_)) if self.optional_second() => &tpl[..i + 3],
                    (_, Some(j)) => tpl[..j].trim_end(),
                    _ => tpl.as_str(),
                };
                t.replace("{0}", a)
            }
            (Some(a), Some(b)) => tpl.replace("{0}", a).replace("{1}", b),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RoomDef {
    pub id: String,
    pub name: String,
    pub background: Option<String>,
    pub music: Option<String>,
    pub ambience: Option<String>,
    pub objects: Vec<ObjectDef>,
    pub has_enter: bool,
    pub has_ambient: bool,
    #[serde(skip)]
    pub object_index: HashMap<String, usize>,
}

impl RoomDef {
    pub fn object(&self, id: &str) -> Option<&ObjectDef> {
        self.object_index
            .get(id)
            .map(|&i| &self.objects[i])
            .or_else(|| self.objects.iter().find(|o| o.id == id))
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ObjectDef {
    pub id: String,
    pub name: String,
    /// Default state id.
    pub state: Option<String>,
    pub states: Vec<StateDef>,
    pub default_verb: Option<String>,
    #[serde(default = "yes")]
    pub visible: bool,
    #[serde(default = "yes")]
    pub touchable: bool,
    pub exit: Option<ExitDef>,
    /// Draw order override when there is no baseline in the room data.
    pub z: Option<i32>,
    /// Verbs (and `useWith:<item>` keys) this object has handlers for (informational).
    pub handlers: Vec<String>,
}

impl ObjectDef {
    pub fn state_def(&self, id: Option<&str>) -> Option<&StateDef> {
        let id = id.or(self.state.as_deref())?;
        self.states.iter().find(|s| s.id == id)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StateDef {
    pub id: String,
    /// Still image (assets path), or the sprite sheet of an animation.
    pub image: Option<String>,
    /// Frame size if `image` is a horizontal strip / sheet.
    pub frame_size: Option<(i32, i32)>,
    pub frames: Option<Vec<usize>>,
    #[serde(default = "default_fps")]
    pub fps: f32,
    #[serde(rename = "loop", default = "yes")]
    pub looped: bool,
    /// Placeholder size if the image is missing.
    pub size: Option<(i32, i32)>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ExitDef {
    pub to: String,
    pub spawn: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ActorDef {
    pub id: String,
    pub name: String,
    pub costume: Option<String>,
    pub talk_color: Option<String>,
    #[serde(default = "default_walk_speed")]
    pub walk_speed: f32,
    pub portrait: Option<String>,
    pub start_items: Vec<String>,
    pub start_room: Option<String>,
    pub start_spawn: Option<String>,
    pub start_pos: Option<(f32, f32)>,
    pub footsteps: Option<String>,
    pub default_verb: Option<String>,
    /// Placeholder size (w, h) when the costume is missing.
    pub size: (i32, i32),
    /// Talk text offset above the head (px), default = top of the sprite.
    pub talk_offset: Option<i32>,
    #[serde(default = "yes")]
    pub touchable: bool,
    /// Babble sound per syllable.
    pub talk_sound: Option<String>,
    /// 0.0..1.0, for see-through actors (a gelatinous cube); the costume itself keeps binary alpha.
    #[serde(default = "one")]
    pub opacity: f32,
}

fn one() -> f32 {
    1.0
}

impl Default for ActorDef {
    fn default() -> Self {
        ActorDef {
            id: String::new(),
            name: String::new(),
            costume: None,
            talk_color: None,
            walk_speed: default_walk_speed(),
            portrait: None,
            start_items: Vec::new(),
            start_room: None,
            start_spawn: None,
            start_pos: None,
            footsteps: None,
            default_verb: None,
            size: (20, 44),
            talk_offset: None,
            touchable: true,
            talk_sound: None,
            opacity: 1.0,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ItemDef {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub state: Option<String>,
    pub states: Vec<ItemStateDef>,
    pub default_verb: Option<String>,
    /// "Use" on it runs at once: it has a `use` reaction and nothing it is used with
    /// (no `useWith` of its own, and no object, actor or item reacts to being used with it).
    pub use_alone: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ItemStateDef {
    pub id: String,
    pub name: Option<String>,
    pub icon: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sentence_templates() {
        let v = VerbDef {
            id: "use".into(),
            label: "Use".into(),
            sentence: Some("Use {0} with {1}".into()),
            targets: 3,
            hidden: false,
        };
        assert_eq!(v.sentence_text(None, None), "Use");
        assert_eq!(v.sentence_text(Some("mace"), None), "Use mace");
        assert_eq!(v.sentence_text(Some("mace"), Some("bell")), "Use mace with bell");
        let l = VerbDef { id: "lookAt".into(), label: "Look at".into(), ..Default::default() };
        assert_eq!(l.sentence_text(Some("bell"), None), "Look at bell");
        let g = VerbDef {
            id: "give".into(),
            label: "Give".into(),
            sentence: Some("Give {0} to {1}".into()),
            targets: 2,
            hidden: false,
        };
        assert_eq!(g.sentence_text(Some("gulden"), None), "Give gulden to");
    }

    #[test]
    fn parses_minimal_json() {
        let d = Defs::from_json(r#"{"game":{"title":"T","startRoom":"a"},"rooms":[{"id":"a","objects":[{"id":"door","name":"door","states":[{"id":"open","image":"x.png"}]}]}]}"#).unwrap();
        assert_eq!(d.object("a", "door").unwrap().states[0].fps, 8.0);
        assert!(d.object("a", "door").unwrap().visible);
    }
}
