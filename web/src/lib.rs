//! Gaukler in the browser: scripts run in the browser's JS engine, sound goes through WebAudio.
//! `web/build.sh` packs the game files into `game.pak`, which is compiled in.
//!
//! The crate exists only for wasm32; on any other target it is empty, so `cargo check --workspace`
//! (and rust-analyzer, which checks the workspace for the host) need neither `runner::spawn` nor
//! `game.pak`.
#![cfg(target_arch = "wasm32")]

use gaukler::cli::Options;
use wasm_bindgen::prelude::*;

static PACK: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/build/game.pak"));

/// The game's directory name (set by build.sh): its files appear below it, and the keys of its saves
/// in `localStorage` start with it, so two games on one site keep their own saves.
const GAME: &str = match option_env!("GAUKLER_GAME") {
    Some(g) => g,
    None => "game",
};

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    console_error_panic_hook::set_once();
    gaukler::vfs::mount_pack(GAME, PACK).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let opts = Options { game_dir: GAME.into(), ..Default::default() };
    gaukler::runner::spawn(opts).map_err(|e| JsValue::from_str(&format!("{e:#}")))
}
