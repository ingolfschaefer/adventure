//! Room geometry (`rooms/<id>.room.json`), written by the room editor.

use crate::gfx::{Point, Polygon};
use crate::path::WalkArea;
use crate::world::Dir;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct RoomData {
    pub size: (i32, i32),
    pub walk_areas: Vec<WalkArea>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<ScaleDef>,
    pub objects: BTreeMap<String, ObjGeom>,
    pub spawns: BTreeMap<String, Spawn>,
    #[serde(skip_serializing_if = "RoomSounds::is_empty")]
    pub sounds: RoomSounds,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<Layer>,
}

impl Default for RoomData {
    fn default() -> Self {
        RoomData {
            size: (crate::app::SCREEN_W, crate::app::STAGE_H),
            walk_areas: Vec::new(),
            scale: None,
            objects: BTreeMap::new(),
            spawns: BTreeMap::new(),
            sounds: RoomSounds::default(),
            layers: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct ScalePoint {
    pub y: i32,
    pub scale: f32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct ScaleDef {
    pub far: ScalePoint,
    pub near: ScalePoint,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ObjGeom {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hotspot: Option<Polygon>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pos: Option<Point>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub walk_to: Option<Point>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub face: Option<Dir>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub baseline: Option<i32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Spawn {
    pub pos: Point,
    pub face: Dir,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct RoomSounds {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub footsteps: Option<String>,
}

impl RoomSounds {
    pub fn is_empty(&self) -> bool {
        self.footsteps.is_none()
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Layer {
    pub image: String,
    pub pos: Point,
    /// Drawn in front of actors standing above this y; `None` = behind everything (parallax background).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub baseline: Option<i32>,
    /// Horizontal scroll factor relative to the camera (1 = room speed).
    pub parallax: f32,
}

impl RoomData {
    pub fn load(path: &Path) -> Result<RoomData> {
        let s = crate::vfs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        serde_json::from_str(&s).with_context(|| format!("parsing {}", path.display()))
    }

    /// Stable, pretty JSON (git-friendly).
    pub fn to_json(&self) -> String {
        let mut s = serde_json::to_string_pretty(self).expect("room data serializes");
        s.push('\n');
        compact_points(&s)
    }

    /// Actor scale factor at a y position.
    pub fn scale_at(&self, y: f32) -> f32 {
        match &self.scale {
            None => 1.0,
            Some(s) => {
                let (y0, y1) = (s.far.y as f32, s.near.y as f32);
                if (y1 - y0).abs() < 1.0 {
                    return s.near.scale;
                }
                let t = ((y - y0) / (y1 - y0)).clamp(0.0, 1.0);
                s.far.scale + (s.near.scale - s.far.scale) * t
            }
        }
    }

    pub fn geom(&self, obj: &str) -> Option<&ObjGeom> {
        self.objects.get(obj)
    }
}

/// Puts `[x, y]` pairs on one line in pretty-printed JSON.
fn compact_points(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let lines: Vec<&str> = s.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];
        if l.trim_end().ends_with('[') && i + 3 < lines.len() {
            let a = lines[i + 1].trim();
            let b = lines[i + 2].trim();
            let c = lines[i + 3].trim();
            let num = |t: &str| t.trim_end_matches(',').parse::<f64>().is_ok();
            if num(a) && a.ends_with(',') && num(b) && !b.ends_with(',') && c.starts_with(']') {
                out.push_str(l.trim_end());
                out.push_str(a);
                out.push(' ');
                out.push_str(b);
                out.push_str(c);
                out.push('\n');
                i += 4;
                continue;
            }
        }
        out.push_str(l);
        out.push('\n');
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_pretty() {
        let mut r = RoomData::default();
        r.objects.insert(
            "door".into(),
            ObjGeom {
                hotspot: Some(vec![Point(1, 2), Point(3, 4), Point(5, 6)]),
                walk_to: Some(Point(10, 150)),
                face: Some(Dir::Back),
                ..Default::default()
            },
        );
        r.scale = Some(ScaleDef {
            far: ScalePoint { y: 100, scale: 0.5 },
            near: ScalePoint { y: 150, scale: 1.0 },
        });
        let s = r.to_json();
        assert!(s.contains("[1, 2]"), "{s}");
        let back: RoomData = serde_json::from_str(&s).unwrap();
        assert_eq!(back, r);
        assert!((r.scale_at(125.0) - 0.75).abs() < 1e-4);
        assert_eq!(r.scale_at(0.0), 0.5);
    }
}
