//! Game files. Natively the file system. In the browser (no file system) game files come from a pack
//! mounted at start (`mount_pack`), and what the game writes (saves, settings) goes to the page's
//! `localStorage`. A mounted pack is asked first, on every platform.

use std::collections::HashMap;
use std::io;
use std::path::{Component, Path};
use std::sync::OnceLock;

static PACK: OnceLock<HashMap<String, &'static [u8]>> = OnceLock::new();

/// Pack format: `GPAK`, then per file a u32 LE name length, the UTF-8 name (a `/` path), a u32 LE
/// data length and the data. Names get `prefix/` in front. Returns the number of files.
pub fn mount_pack(prefix: &str, pack: &'static [u8]) -> io::Result<usize> {
    let bad = |what: &str| io::Error::new(io::ErrorKind::InvalidData, format!("pack: {what}"));
    let mut rest = pack.strip_prefix(b"GPAK").ok_or_else(|| bad("no GPAK header"))?;
    let mut take = |n: usize| -> io::Result<&'static [u8]> {
        if rest.len() < n {
            return Err(bad("truncated"));
        }
        let (a, b) = rest.split_at(n);
        rest = b;
        Ok(a)
    };
    let mut files = HashMap::new();
    while let Ok(len) = take(4) {
        let n = u32::from_le_bytes(len.try_into().unwrap()) as usize;
        let name = std::str::from_utf8(take(n)?).map_err(|_| bad("name is not UTF-8"))?;
        let n = u32::from_le_bytes(take(4)?.try_into().unwrap()) as usize;
        files.insert(format!("{prefix}/{name}"), take(n)?);
    }
    let count = files.len();
    PACK.set(files).map_err(|_| io::Error::other("pack: already mounted"))?;
    Ok(count)
}

/// `a/./b/../c` → `a/c`, separators as `/`.
fn key(p: &Path) -> String {
    let mut parts: Vec<String> = Vec::new();
    for c in p.components() {
        match c {
            Component::Normal(s) => parts.push(s.to_string_lossy().into_owned()),
            Component::ParentDir => {
                parts.pop();
            }
            _ => {}
        }
    }
    parts.join("/")
}

fn packed(p: &Path) -> Option<&'static [u8]> {
    PACK.get().and_then(|f| f.get(&key(p)).copied())
}

pub fn read(p: &Path) -> io::Result<Vec<u8>> {
    if let Some(b) = packed(p) {
        return Ok(b.to_vec());
    }
    #[cfg(target_arch = "wasm32")]
    if let Some(b) = storage::get(&key(p)) {
        return Ok(b);
    }
    std::fs::read(p)
}

pub fn read_to_string(p: &Path) -> io::Result<String> {
    String::from_utf8(read(p)?).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// Writes a file the game keeps (saves, settings). Natively atomically (a crash while writing does
/// not destroy the old file), creating the directory; in the browser to `localStorage`.
pub fn write(p: &Path, data: &[u8]) -> io::Result<()> {
    #[cfg(target_arch = "wasm32")]
    {
        storage::set(&key(p), data)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Some(dir) = p.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut tmp = p.as_os_str().to_owned();
        tmp.push(".tmp");
        std::fs::write(&tmp, data)?;
        std::fs::rename(&tmp, p)
    }
}

/// Packed files below `dir` (a mounted pack only): their paths relative to `dir`, sorted.
pub fn packed_below(dir: &Path) -> Vec<String> {
    let prefix = format!("{}/", key(dir));
    let mut out: Vec<String> = PACK
        .get()
        .map(|f| f.keys().filter_map(|k| k.strip_prefix(&prefix)).map(str::to_string).collect())
        .unwrap_or_default();
    out.sort();
    out
}

pub fn exists(p: &Path) -> bool {
    #[cfg(target_arch = "wasm32")]
    if storage::get(&key(p)).is_some() {
        return true;
    }
    packed(p).is_some() || p.exists()
}

/// `localStorage` holds strings: UTF-8 files as `t:<text>` (readable in the browser's tools),
/// others (PNG previews) as `b:<base64>`. Keys are `gaukler:<path>`.
#[cfg(target_arch = "wasm32")]
mod storage {
    use std::io;
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen(inline_js = r#"
export function storageGet(k) {
  try { return localStorage.getItem(k); } catch (_) { return null; }
}
export function storageSet(k, v) {
  localStorage.setItem(k, v);
}
"#)]
    extern "C" {
        #[wasm_bindgen(js_name = storageGet)]
        fn storage_get(k: &str) -> Option<String>;
        #[wasm_bindgen(catch, js_name = storageSet)]
        fn storage_set(k: &str, v: &str) -> Result<(), JsValue>;
    }

    pub fn get(key: &str) -> Option<Vec<u8>> {
        let v = storage_get(&format!("gaukler:{key}"))?;
        if let Some(t) = v.strip_prefix("t:") {
            Some(t.as_bytes().to_vec())
        } else {
            v.strip_prefix("b:").and_then(super::base64_decode)
        }
    }

    pub fn set(key: &str, data: &[u8]) -> io::Result<()> {
        let v = match std::str::from_utf8(data) {
            Ok(t) => format!("t:{t}"),
            Err(_) => format!("b:{}", super::base64_encode(data)),
        };
        // full storage (a few MB per site) or storage switched off
        storage_set(&format!("gaukler:{key}"), &v)
            .map_err(|e| io::Error::other(format!("localStorage: {e:?}")))
    }
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                out.push(B64[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let (mut n, mut bits) = (0u32, 0);
    for b in s.bytes().take_while(|&b| b != b'=') {
        n = n << 6 | B64.iter().position(|&x| x == b)? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((n >> bits) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_round_trip() {
        for data in [&b""[..], b"f", b"fo", b"foo", b"foob", b"fooba", b"foobar", &[0, 255, 128, 7]] {
            let e = base64_encode(data);
            assert_eq!(base64_decode(&e).as_deref(), Some(data), "{e}");
        }
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
    }

    #[test]
    fn writes_atomically_into_new_dirs() {
        let dir = std::env::temp_dir().join("gaukler_vfs_write");
        let _ = std::fs::remove_dir_all(&dir);
        let p = dir.join("saves/x.json");
        write(&p, b"{}").unwrap();
        write(&p, b"[1]").unwrap();
        assert_eq!(read_to_string(&p).unwrap(), "[1]");
        assert!(!dir.join("saves/x.json.tmp").exists());
    }

    #[test]
    fn keys_are_normalized() {
        assert_eq!(key(Path::new("game/./assets/../rooms/a.json")), "game/rooms/a.json");
    }
}
