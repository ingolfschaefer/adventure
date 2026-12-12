//! Save games: `saves/<slot>.json` = metadata + `World`, preview `saves/<slot>.png`
//! (in the browser in `localStorage`, see `vfs`).

use crate::gfx::Bitmap;
use crate::world::World;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Player slots in the menu; `quick` is used by F5/F9.
pub const SLOTS: usize = 8;
pub const QUICK: &str = "quick";
pub const PREVIEW_W: i32 = 80;
pub const PREVIEW_H: i32 = 60;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SaveMeta {
    pub title: String,
    pub room: String,
    pub room_name: String,
    /// Game time in ms.
    pub time: u64,
    /// Local wall-clock date "YYYY-MM-DD HH:MM" (UTC).
    pub date: String,
    pub version: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SaveFile {
    pub meta: SaveMeta,
    pub world: World,
}

/// Slot names: "1".."8", "quick", or any other name.
pub fn slot_name(i: usize) -> String {
    (i + 1).to_string()
}

pub fn dir(game_dir: &Path) -> PathBuf {
    game_dir.join("saves")
}

pub fn path(game_dir: &Path, slot: &str) -> PathBuf {
    dir(game_dir).join(format!("slot-{slot}.json"))
}

pub fn preview_path(game_dir: &Path, slot: &str) -> PathBuf {
    dir(game_dir).join(format!("slot-{slot}.png"))
}

pub fn write(
    game_dir: &Path,
    slot: &str,
    meta: SaveMeta,
    world: &World,
    preview: Option<&Bitmap>,
) -> Result<()> {
    let file = SaveFile { meta, world: world.clone() };
    let json = serde_json::to_string_pretty(&file)?;
    // atomically (natively): a crash while saving must not destroy the old save
    let p = path(game_dir, slot);
    crate::vfs::write(&p, json.as_bytes()).with_context(|| format!("writing {}", p.display()))?;
    if let Some(img) = preview {
        let p = preview_path(game_dir, slot);
        crate::vfs::write(&p, &img.clone().opaque().encode_png()?)
            .with_context(|| format!("writing {}", p.display()))?;
    }
    Ok(())
}

/// Reads a save; a bare `World` JSON (dev autosave, snapshots) is accepted as well.
pub fn read_file(p: &Path) -> Result<SaveFile> {
    let s = crate::vfs::read_to_string(p).with_context(|| format!("reading {}", p.display()))?;
    let v: serde_json::Value =
        serde_json::from_str(&s).with_context(|| format!("parsing {}", p.display()))?;
    if v.get("world").is_some() {
        Ok(serde_json::from_value(v).with_context(|| format!("loading {}", p.display()))?)
    } else {
        let world: World = serde_json::from_value(v).with_context(|| format!("loading {}", p.display()))?;
        Ok(SaveFile {
            meta: SaveMeta { room: world.room.clone(), time: world.time, ..Default::default() },
            world,
        })
    }
}

pub fn read(game_dir: &Path, slot: &str) -> Result<SaveFile> {
    let p = path(game_dir, slot);
    if !crate::vfs::exists(&p) {
        anyhow::bail!("no save game in slot {slot}");
    }
    read_file(&p)
}

pub fn meta(game_dir: &Path, slot: &str) -> Option<SaveMeta> {
    read(game_dir, slot).ok().map(|f| f.meta)
}

/// 80×60 preview from a full 320×240 frame (box filter).
pub fn thumbnail(frame: &Bitmap) -> Bitmap {
    let mut out = Bitmap::new(PREVIEW_W, PREVIEW_H);
    let fx = (frame.w / PREVIEW_W).max(1);
    let fy = (frame.h / PREVIEW_H).max(1);
    for y in 0..PREVIEW_H {
        for x in 0..PREVIEW_W {
            let (mut r, mut g, mut b) = (0u32, 0u32, 0u32);
            for dy in 0..fy {
                for dx in 0..fx {
                    let c = frame.get(x * fx + dx, y * fy + dy);
                    r += (c >> 16) & 0xff;
                    g += (c >> 8) & 0xff;
                    b += c & 0xff;
                }
            }
            let n = (fx * fy) as u32;
            out.set(x, y, 0xff00_0000 | ((r / n) << 16) | ((g / n) << 8) | (b / n));
        }
    }
    out
}

/// "YYYY-MM-DD HH:MM" (UTC) for now.
pub fn now_string() -> String {
    let secs =
        web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let days = (secs / 86400) as i64;
    let (y, m, d) = civil_from_days(days);
    let t = secs % 86400;
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", t / 3600, (t / 60) % 60)
}

/// Days since 1970-01-01 → (year, month, day) (Howard Hinnant's algorithm).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Game time as "h:mm:ss".
pub fn play_time(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_roundtrip() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_454), (2026, 1, 1));
        assert_eq!(play_time(3_723_000), "1:02:03");
        let dir = std::env::temp_dir().join(format!("gaukler_saves_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let w = World { room: "street".into(), time: 5000, ..Default::default() };
        let frame = Bitmap::filled(320, 240, 0xff336699);
        let meta = SaveMeta { room: "street".into(), time: 5000, ..Default::default() };
        write(&dir, "3", meta, &w, Some(&thumbnail(&frame))).unwrap();
        let back = read(&dir, "3").unwrap();
        assert_eq!(back.world.room, "street");
        assert_eq!(back.meta.time, 5000);
        let img = Bitmap::load_png(&preview_path(&dir, "3")).unwrap();
        assert_eq!((img.w, img.h), (80, 60));
        assert_eq!(img.get(10, 10) & 0xffffff, 0x336699);
        assert!(read(&dir, "4").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
