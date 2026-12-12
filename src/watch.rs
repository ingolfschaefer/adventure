//! File watching for hot reload: debounced (~150 ms) changes below the game
//! directory and, in dev mode, `engine/`.

use notify_debouncer_mini::notify::RecursiveMode;
use notify_debouncer_mini::{DebounceEventResult, Debouncer, new_debouncer};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

pub struct Watcher {
    _debouncer: Debouncer<notify_debouncer_mini::notify::RecommendedWatcher>,
    rx: Receiver<DebounceEventResult>,
    /// Content hashes of files the engine wrote itself (no reload for those).
    own: HashMap<PathBuf, u64>,
}

pub fn hash(bytes: &[u8]) -> u64 {
    // FNV-1a
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x0100_0000_01b3))
}

impl Watcher {
    pub fn new(dirs: &[&Path]) -> anyhow::Result<Watcher> {
        let (tx, rx) = channel();
        let mut d = new_debouncer(Duration::from_millis(150), tx)?;
        for dir in dirs {
            if dir.exists() {
                d.watcher().watch(dir, RecursiveMode::Recursive)?;
            }
        }
        Ok(Watcher { _debouncer: d, rx, own: HashMap::new() })
    }

    /// Remembers a file the engine is about to write (e.g. the room editor saving geometry).
    pub fn note_own_write(&mut self, path: &Path, bytes: &[u8]) {
        self.own.insert(canon(path), hash(bytes));
    }

    /// Changed files since the last call (deduplicated, without the engine's own writes and saves).
    pub fn poll(&mut self) -> Vec<PathBuf> {
        let mut out = BTreeSet::new();
        while let Ok(res) = self.rx.try_recv() {
            let Ok(notify_debouncer_mini::DebouncedEventBatch::Events(events)) = res else { continue };
            for e in events {
                let p = canon(&e.path);
                let s = p.to_string_lossy();
                if s.contains("/saves/") || s.contains("/raw/") || s.contains("/.") || s.ends_with('~') {
                    continue;
                }
                if let Some(h) = self.own.get(&p)
                    && std::fs::read(&p).map(|b| hash(&b)).ok() == Some(*h)
                {
                    continue;
                }
                out.insert(p);
            }
        }
        out.into_iter().collect()
    }
}

/// Canonical path; for files that don't exist yet, the canonical parent plus the name.
fn canon(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| match (p.parent(), p.file_name()) {
        (Some(dir), Some(name)) => {
            std::fs::canonicalize(dir).map(|d| d.join(name)).unwrap_or(p.to_path_buf())
        }
        _ => p.to_path_buf(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait_for(w: &mut Watcher, want: impl Fn(&[PathBuf]) -> bool) -> Vec<PathBuf> {
        let mut all = Vec::new();
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(50));
            all.extend(w.poll());
            if want(&all) {
                break;
            }
        }
        all
    }

    #[test]
    fn reports_changes_but_not_own_writes() {
        let dir = std::env::temp_dir().join(format!("gaukler_watch_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("scripts")).unwrap();
        std::fs::create_dir_all(dir.join("saves")).unwrap();
        let mut w = Watcher::new(&[&dir]).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        let js = dir.join("scripts/a.js");
        std::fs::write(&js, "// hi").unwrap();
        std::fs::write(dir.join("saves/x.json"), "{}").unwrap();
        let got = wait_for(&mut w, |c| c.iter().any(|p| p.ends_with("a.js")));
        assert!(got.iter().any(|p| p.ends_with("a.js")), "{got:?}");
        assert!(!got.iter().any(|p| p.to_string_lossy().contains("/saves/")));
        let room = dir.join("r.room.json");
        w.note_own_write(&room, b"{}");
        std::fs::write(&room, b"{}").unwrap();
        let got = wait_for(&mut w, |_| false);
        assert!(!got.iter().any(|p| p.ends_with("r.room.json")), "{got:?}");
    }
}
