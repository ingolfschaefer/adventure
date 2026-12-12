//! Hot reload keeps the game state.

use gaukler::app::Engine;
use gaukler::cli::Options;
use std::path::{Path, PathBuf};

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let p = e.path();
        let name = e.file_name();
        if name == "saves" {
            continue;
        }
        if p.is_dir() {
            copy_dir(&p, &to.join(&name));
        } else {
            std::fs::copy(&p, to.join(&name)).unwrap();
        }
    }
}

fn sandbox_copy(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gaukler_reload_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("games/sandbox"), &dir);
    dir
}

fn engine(dir: &Path) -> Engine {
    let opts = Options { game_dir: dir.to_path_buf(), headless: true, ..Default::default() };
    Engine::new(&opts).unwrap()
}

#[test]
fn script_change_keeps_state() {
    let dir = sandbox_copy("js");
    let mut e = engine(&dir);
    for _ in 0..120 {
        e.tick();
    }
    e.console_eval(
        "vars.answer = 42; actors.elowen.give('key'); rooms.street.objects.barrel.state = 'empty'",
    );
    let world_before = serde_json::to_value(&e.game.world).unwrap();
    let street = dir.join("scripts/rooms/street.js");
    let src = std::fs::read_to_string(&street).unwrap().replace("Sandbox Street", "Renamed Street");
    std::fs::write(&street, src).unwrap();
    e.handle_changes(std::slice::from_ref(&street));
    assert_eq!(e.game.defs.room("street").unwrap().name, "Renamed Street");
    let world_after = serde_json::to_value(&e.game.world).unwrap();
    assert_eq!(world_before, world_after, "state unchanged by reload");
    assert_eq!(e.console_eval("vars.answer"), "42");
    // a broken script keeps the old context running
    std::fs::write(&street, "room('street', { oops").unwrap();
    assert!(!e.reload_scripts("street.js"));
    assert_eq!(e.console_eval("here.name"), "\"Renamed Street\"");
    assert!(e.console.iter().any(|m| m.text.contains("reload failed")));
}

#[test]
fn song_and_room_changes() {
    let dir = sandbox_copy("song");
    let mut e = engine(&dir);
    for _ in 0..10 {
        e.tick();
    }
    assert_eq!(e.audio.current(gaukler::audio::Kind::Music), Some("street"));
    let song = dir.join("assets/music/street.song");
    let src = std::fs::read_to_string(&song).unwrap().replace("tempo: 96", "tempo: 120");
    std::fs::write(&song, src).unwrap();
    e.handle_changes(&[song]);
    assert_eq!(e.audio.current(gaukler::audio::Kind::Music), Some("street"));
    assert!(e.console.iter().any(|m| m.text.contains("street.song reloaded")), "{:?}", e.console);
    // room geometry: move the walk area; actors standing outside are moved onto it
    let room = dir.join("rooms/street.room.json");
    let mut data = gaukler::room::RoomData::load(&room).unwrap();
    for p in &mut data.walk_areas[0].outer {
        p.1 = p.1.max(150);
    }
    data.walk_areas[0].holes.clear();
    std::fs::write(&room, data.to_json()).unwrap();
    e.handle_changes(&[room]);
    let p = e.game.world.actor("elowen").unwrap().pos;
    assert!(p.1 >= 149.0, "actor moved into the new walk area: {p:?}");
}
