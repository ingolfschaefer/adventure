//! Asset cache: images and costumes, loaded lazily by path
//! relative to the game's `assets/` directory, invalidated on file changes.

use crate::costume::Costume;
use crate::gfx::Bitmap;
use crate::log::Msg;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub struct Assets {
    /// The game directory (contains `assets/`).
    pub game_dir: PathBuf,
    images: HashMap<String, Option<Rc<Bitmap>>>,
    costumes: HashMap<String, Option<Rc<Costume>>>,
    warned: HashSet<String>,
    /// Messages for the dev console (missing files etc.).
    pub messages: Vec<Msg>,
    /// Bumped on every invalidation so dependents can refresh derived data.
    pub generation: u64,
}

impl Assets {
    pub fn new(game_dir: &Path) -> Self {
        Assets {
            game_dir: game_dir.to_path_buf(),
            images: HashMap::new(),
            costumes: HashMap::new(),
            warned: HashSet::new(),
            messages: Vec::new(),
            generation: 0,
        }
    }

    /// Resolves an asset path (relative to `assets/`).
    pub fn path(&self, rel: &str) -> PathBuf {
        self.game_dir.join("assets").join(rel)
    }

    /// Returns the image at `assets/<rel>`, or `None` if missing (warns once).
    pub fn image(&mut self, rel: &str) -> Option<Rc<Bitmap>> {
        if let Some(e) = self.images.get(rel) {
            return e.clone();
        }
        let path = self.path(rel);
        let loaded = if crate::vfs::exists(&path) {
            match Bitmap::load_png(&path) {
                Ok(b) => {
                    let n = b.count_colors();
                    if n > 256 {
                        self.messages.push(Msg::warning(format!("{rel} has {n} colors (limit 256)")));
                    }
                    Some(Rc::new(b))
                }
                Err(e) => {
                    self.messages.push(Msg::error(format!("{e:#}")));
                    None
                }
            }
        } else {
            if self.warned.insert(rel.to_string()) {
                self.messages.push(Msg::info(format!("missing image: assets/{rel} (placeholder shown)")));
            }
            None
        };
        self.images.insert(rel.to_string(), loaded.clone());
        loaded
    }

    /// Returns the costume `assets/costumes/<id>/`, or `None` if missing/broken (reported once).
    pub fn costume(&mut self, id: &str) -> Option<Rc<Costume>> {
        if let Some(c) = self.costumes.get(id) {
            return c.clone();
        }
        let c = match Costume::load(self, id) {
            Ok(c) => Some(Rc::new(c)),
            Err(e) => {
                if self.path(&format!("costumes/{id}")).exists() {
                    self.messages.push(Msg::error(format!("costume {id}: {e:#}")));
                } else if self.warned.insert(format!("costume:{id}")) {
                    self.messages.push(Msg::info(format!(
                        "missing costume: assets/costumes/{id}/ (placeholder shown)"
                    )));
                }
                None
            }
        };
        self.costumes.insert(id.to_string(), c.clone());
        c
    }

    /// Drops a cached file (absolute or relative path). Returns true if it was cached.
    pub fn invalidate(&mut self, abs: &Path) -> bool {
        self.generation += 1;
        let root = self.game_dir.join("assets");
        let root_c = std::fs::canonicalize(&root).unwrap_or(root.clone());
        let abs_c = std::fs::canonicalize(abs).unwrap_or(abs.to_path_buf());
        let rel = abs_c
            .strip_prefix(&root_c)
            .or_else(|_| abs.strip_prefix(&root))
            .unwrap_or(abs)
            .to_string_lossy()
            .replace('\\', "/");
        self.warned.remove(&rel);
        if let Some(rest) = rel.strip_prefix("costumes/") {
            let id = rest.split('/').next().unwrap_or("");
            self.costumes.remove(id);
            self.warned.remove(&format!("costume:{id}"));
        }
        let had_costume = rel.starts_with("costumes/");
        self.images.remove(&rel).is_some() || had_costume
    }

    pub fn clear(&mut self) {
        self.generation += 1;
        self.images.clear();
        self.costumes.clear();
        self.warned.clear();
    }

    pub fn take_messages(&mut self) -> Vec<Msg> {
        std::mem::take(&mut self.messages)
    }
}
