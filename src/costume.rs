//! Costumes: actor animations per direction, loaded from `assets/costumes/<id>/costume.json`,
//! with the fallback chain that lets a game get by with very few frames.

use crate::assets::Assets;
use crate::gfx::{Bitmap, Rect};
use crate::world::Dir;
use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum FrameRef {
    Index(usize),
    File(String),
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnimJson {
    #[serde(default)]
    frames: Vec<FrameRef>,
    sheet: Option<String>,
    frame_size: Option<(i32, i32)>,
    fps: Option<f32>,
    #[serde(rename = "loop")]
    looped: Option<bool>,
    anchor: Option<(i32, i32)>,
    #[serde(default)]
    events: HashMap<String, String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CostumeJson {
    anchor: Option<(i32, i32)>,
    fps: Option<f32>,
    animations: HashMap<String, AnimJson>,
}

#[derive(Clone, Debug)]
pub struct Anim {
    pub frames: Vec<Rc<Bitmap>>,
    pub fps: f32,
    pub looped: bool,
    pub anchor: (i32, i32),
    /// What reaching a frame triggers, by frame index.
    pub events: HashMap<usize, FrameEvent>,
}

/// What a frame of an animation triggers (`events` in costume.json).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrameEvent {
    /// `step`: a footstep sound (by the surface under the actor).
    Step,
    /// `sfx:<id>`: a sound effect.
    Sfx(String),
    /// Any other name, for scripts (`await actor.untilEvent(name)`).
    Custom(String),
}

impl FrameEvent {
    pub fn parse(name: &str) -> FrameEvent {
        match name {
            "step" => FrameEvent::Step,
            _ => match name.strip_prefix("sfx:") {
                Some(id) => FrameEvent::Sfx(id.to_string()),
                None => FrameEvent::Custom(name.to_string()),
            },
        }
    }
}

impl Anim {
    pub fn duration(&self) -> f32 {
        self.frames.len() as f32 / self.fps.max(0.1)
    }
    /// Frame index at time `t` seconds.
    pub fn frame_at(&self, t: f32) -> usize {
        let n = self.frames.len().max(1);
        let f = (t * self.fps).max(0.0) as usize;
        if self.looped { f % n } else { f.min(n - 1) }
    }
}

#[derive(Clone, Debug)]
pub struct Costume {
    pub id: String,
    pub anims: HashMap<String, Anim>,
    /// Bounding size of the standing frame (for hit tests / talk position).
    pub size: (i32, i32),
}

/// Result of choosing an animation for an actor.
#[derive(Clone, Debug)]
pub struct AnimChoice<'a> {
    pub anim: &'a Anim,
    pub name: String,
    pub flip: bool,
    /// No real walk/talk frames: bob the standing frame procedurally.
    pub bob: bool,
    /// The costume has no such animation: this is the standing one instead.
    pub fallback: bool,
}

impl Costume {
    pub fn load(assets: &mut Assets, id: &str) -> Result<Costume> {
        let dir = format!("costumes/{id}");
        let path = assets.path(&format!("{dir}/costume.json"));
        let src = crate::vfs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        let cj: CostumeJson =
            serde_json::from_str(&src).with_context(|| format!("parsing {}", path.display()))?;
        let mut anims = HashMap::new();
        for (name, a) in cj.animations {
            let fps = a.fps.or(cj.fps).unwrap_or(8.0);
            let mut frames = Vec::new();
            match &a.sheet {
                Some(sheet) => {
                    let img = assets
                        .image(&format!("{dir}/{sheet}"))
                        .with_context(|| format!("costume {id}: missing sheet {sheet}"))?;
                    let (fw, fh) = a.frame_size.unwrap_or((img.h, img.h));
                    let cols = (img.w / fw.max(1)).max(1);
                    let count = (cols * (img.h / fh.max(1)).max(1)) as usize;
                    let idx: Vec<usize> = if a.frames.is_empty() {
                        (0..count).collect()
                    } else {
                        a.frames
                            .iter()
                            .filter_map(|f| if let FrameRef::Index(i) = f { Some(*i) } else { None })
                            .collect()
                    };
                    for i in idx {
                        let r = Rect::new((i as i32 % cols) * fw, (i as i32 / cols) * fh, fw, fh);
                        frames.push(Rc::new(img.crop(r)));
                    }
                }
                None => {
                    for f in &a.frames {
                        if let FrameRef::File(file) = f {
                            let img = assets
                                .image(&format!("{dir}/{file}"))
                                .with_context(|| format!("costume {id}: missing frame {file}"))?;
                            frames.push(img);
                        }
                    }
                }
            }
            if frames.is_empty() {
                continue;
            }
            let anchor = a.anchor.or(cj.anchor).unwrap_or((frames[0].w / 2, frames[0].h - 1));
            let events =
                a.events.iter().filter_map(|(k, v)| Some((k.parse().ok()?, FrameEvent::parse(v)))).collect();
            anims.insert(name, Anim { frames, fps, looped: a.looped.unwrap_or(true), anchor, events });
        }
        let size = ["stand_right", "stand_front", "stand_left"]
            .iter()
            .find_map(|n| anims.get(*n))
            .or_else(|| anims.values().next())
            .map(|a| (a.frames[0].w, a.frames[0].h))
            .unwrap_or((20, 44));
        Ok(Costume { id: id.to_string(), anims, size })
    }

    fn get(&self, name: &str) -> Option<&Anim> {
        self.anims.get(name)
    }

    /// Finds `<base>_<dir>` with mirroring and direction fallbacks.
    fn directional(&self, base: &str, dir: Dir) -> Option<(String, bool)> {
        let try_ = |d: &str| {
            let n = format!("{base}_{d}");
            self.get(&n).map(|_| n)
        };
        match dir {
            Dir::Left => try_("left").map(|n| (n, false)).or_else(|| try_("right").map(|n| (n, true))),
            Dir::Right => try_("right").map(|n| (n, false)).or_else(|| try_("left").map(|n| (n, true))),
            Dir::Front => try_("front").map(|n| (n, false)).or_else(|| try_("right").map(|n| (n, false))),
            Dir::Back => try_("back").map(|n| (n, false)).or_else(|| try_("right").map(|n| (n, false))),
        }
        .or_else(|| self.get(base).map(|_| (base.to_string(), dir == Dir::Left)))
    }

    /// Chooses an animation: `kind` is "stand", "walk", "talk" or a custom animation name.
    pub fn choose(&self, kind: &str, dir: Dir) -> Option<AnimChoice<'_>> {
        let mk = |(name, flip): (String, bool), bob: bool, fallback: bool| {
            self.anims.get(&name).map(|anim| AnimChoice { anim, name, flip, bob, fallback })
        };
        if let Some(c) = self.directional(kind, dir).and_then(|x| mk(x, false, false)) {
            return Some(c);
        }
        let stand = || {
            self.directional("stand", dir)
                .or_else(|| self.directional("stand", Dir::Front))
                .or_else(|| self.anims.keys().next().map(|k| (k.clone(), dir == Dir::Left)))
        };
        // walking and talking without frames of their own stand; walking bobs
        stand().and_then(|x| mk(x, kind == "walk", true))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_costume(dir: &std::path::Path, json: &str, files: &[(&str, i32, i32)]) {
        let cdir = dir.join("assets/costumes/hero");
        std::fs::create_dir_all(&cdir).unwrap();
        std::fs::write(cdir.join("costume.json"), json).unwrap();
        for (f, w, h) in files {
            Bitmap::filled(*w, *h, 0xff112233).save_png(&cdir.join(f)).unwrap();
        }
    }

    #[test]
    fn fallback_chain() {
        let dir = std::env::temp_dir().join("gaukler_costume_test");
        let _ = std::fs::remove_dir_all(&dir);
        write_costume(
            &dir,
            r#"{"anchor":[8,31],"animations":{
                "stand_right":{"frames":["s.png"]},
                "walk_right":{"sheet":"w.png","frameSize":[16,32],"events":{"1":"step"}},
                "swing_right":{"frames":["s.png"],"loop":false}}}"#,
            &[("s.png", 16, 32), ("w.png", 64, 32)],
        );
        let mut assets = Assets::new(&dir);
        let c = Costume::load(&mut assets, "hero").unwrap();
        assert_eq!(c.anims["walk_right"].frames.len(), 4);
        assert_eq!(c.anims["walk_right"].events.get(&1), Some(&FrameEvent::Step));
        assert_eq!(FrameEvent::parse("sfx:bell"), FrameEvent::Sfx("bell".into()));
        assert_eq!(FrameEvent::parse("hit"), FrameEvent::Custom("hit".into()));
        let w = c.choose("walk", Dir::Left).unwrap();
        assert!(w.flip && !w.bob && w.name == "walk_right");
        let wf = c.choose("walk", Dir::Front).unwrap();
        assert_eq!(wf.name, "walk_right");
        let t = c.choose("talk", Dir::Right).unwrap();
        assert_eq!(t.name, "stand_right");
        assert!(!t.bob);
        assert!(t.fallback);
        let x = c.choose("cast", Dir::Right).unwrap();
        assert!(x.name == "stand_right" && x.fallback);
        // a directional animation of its own, mirrored
        let s = c.choose("swing", Dir::Left).unwrap();
        assert!(s.name == "swing_right" && s.flip && !s.fallback);
    }
}
