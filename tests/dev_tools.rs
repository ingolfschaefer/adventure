//! Dev tools on the game screen: room editor, inspector, menu bar and windows.

use gaukler::app::{Engine, SCREEN_H, SCREEN_W};
use gaukler::cli::Options;
use gaukler::dev::editor::Tool;
use gaukler::game::Target;
use gaukler::gfx::Bitmap;
use gaukler::platform::{Input, Key, LEFT};
use serde_json::json;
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
    let dir = std::env::temp_dir().join(format!("gaukler_dev_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("games/sandbox"), &dir);
    dir
}

fn engine(dir: &Path) -> Engine {
    let opts = Options { game_dir: dir.to_path_buf(), headless: true, dev: true, ..Default::default() };
    Engine::new(&opts).unwrap()
}

fn at(x: i32, y: i32) -> Input {
    Input { mouse: Some((x, y)), focused: true, ..Default::default() }
}

#[test]
fn draw_hotspot_save_and_click() {
    let dir = sandbox_copy("editor");
    let mut e = engine(&dir);
    let mut c = Bitmap::new(SCREEN_W, SCREEN_H);
    for _ in 0..30 {
        e.tick();
    }
    let mut f3 = at(10, 10);
    f3.keys.push(Key::F3);
    e.frame(&f3, &mut c);
    assert!(e.dev.editor.active, "F3 opens the editor");
    e.game.rt.camera.x = 0.0;
    let time = e.game.world.time;
    for _ in 0..30 {
        e.tick();
    }
    assert_eq!(e.game.world.time, time, "game time stands still in the editor");

    // the sign gets a new rectangular hotspot
    e.dev.editor.cur_obj = Some("sign".into());
    e.dev.editor.tool = Tool::RectHotspot;
    let mut down = at(200, 20);
    down.pressed[LEFT] = true;
    down.down[LEFT] = true;
    e.frame(&down, &mut c);
    let mut drag = at(240, 40);
    drag.down[LEFT] = true;
    e.frame(&drag, &mut c);
    let mut up = at(240, 40);
    up.released[LEFT] = true;
    e.frame(&up, &mut c);
    let mut save = at(240, 40);
    save.ctrl = true;
    save.keys.push(Key::S);
    e.frame(&save, &mut c);

    let saved = std::fs::read_to_string(dir.join("rooms/street.room.json")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(v["objects"]["sign"]["hotspot"], json!([[200, 20], [240, 20], [240, 40], [200, 40]]));
    assert!(saved.contains("[200, 20]"), "points on one line:\n{saved}");

    // play: immediately clickable
    let mut f3 = at(10, 10);
    f3.keys.push(Key::F3);
    e.frame(&f3, &mut c);
    assert!(!e.dev.editor.active);
    e.game.rt.camera.follow = None;
    e.game.rt.camera.x = 0.0;
    assert_eq!(e.game.hit_test(&mut e.assets, 220, 30), Some(Target::Object("sign".into())));
    assert_eq!(e.game.hit_test(&mut e.assets, 140, 60), None);

    // undo restores the old hotspot
    e.editor_open();
    let mut undo = at(10, 10);
    undo.ctrl = true;
    undo.keys.push(Key::Z);
    e.frame(&undo, &mut c);
    e.editor_close();
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("rooms/street.room.json")).unwrap()).unwrap();
    assert_eq!(v["objects"]["sign"]["hotspot"][0], json!([120, 50]));
}

#[test]
fn editor_walk_area_and_spawn_tools() {
    let dir = sandbox_copy("areas");
    let mut e = engine(&dir);
    let mut c = Bitmap::new(SCREEN_W, SCREEN_H);
    e.editor_open();
    e.game.rt.camera.x = 0.0;
    e.frame(&at(0, 0), &mut c);
    // a new walk area with three points
    e.dev.editor.tool = Tool::WalkArea;
    e.dev.editor.cur_area = None;
    for (x, y) in [(20, 20), (60, 20), (40, 50)] {
        let mut i = at(x, y);
        i.pressed[LEFT] = true;
        i.down[LEFT] = true;
        e.frame(&i, &mut c);
        let mut u = at(x, y);
        u.released[LEFT] = true;
        e.frame(&u, &mut c);
    }
    let areas = &e.dev.editor.data.walk_areas;
    assert_eq!(areas.len(), 2);
    assert_eq!(areas[1].outer.len(), 3);
    // a point on an edge is inserted, not appended
    let mut i = at(40, 20);
    i.pressed[LEFT] = true;
    i.down[LEFT] = true;
    e.frame(&i, &mut c);
    let mut u = at(40, 20);
    u.released[LEFT] = true;
    e.frame(&u, &mut c);
    let outer: Vec<(i32, i32)> = e.dev.editor.data.walk_areas[1].outer.iter().map(|p| (p.0, p.1)).collect();
    assert_eq!(outer, vec![(20, 20), (40, 20), (60, 20), (40, 50)]);
    // arrow keys move the selected point by one pixel
    let mut k = at(0, 0);
    k.keys.push(Key::Down);
    e.frame(&k, &mut c);
    assert_eq!(e.dev.editor.data.walk_areas[1].outer[1].1, 21);
    // spawn
    e.dev.editor.tool = Tool::Spawn;
    e.dev.editor.id_input.set("well");
    let mut i = at(100, 130);
    i.pressed[LEFT] = true;
    i.down[LEFT] = true;
    e.frame(&i, &mut c);
    let mut u = at(100, 130);
    u.released[LEFT] = true;
    e.frame(&u, &mut c);
    assert!(e.dev.editor.data.spawns.contains_key("well"));
    // the walk mesh in the game follows at once
    assert!(e.game.mesh("street").contains(40.0, 30.0));
    e.editor_save();
    let saved = std::fs::read_to_string(dir.join("rooms/street.room.json")).unwrap();
    assert!(saved.contains("\"well\""));
}

#[test]
fn inspector_edits_and_snapshots() {
    let dir = sandbox_copy("inspector");
    let mut e = engine(&dir);
    assert!(e.inspector_set("w/vars/answer", json!(42)));
    assert_eq!(e.console_eval("vars.answer"), "42");
    // invalid values are refused, the state stays
    assert!(!e.inspector_set("w/actors/elowen/pos", json!("nowhere")));
    assert!(e.inspector_set("w/actors/elowen/inventory", json!(["key"])));
    assert!(e.game.world.actor("elowen").unwrap().inventory.contains(&"key".to_string()));
    assert!(e.inspector_delete("w/actors/elowen/inventory/0"));
    assert!(e.game.world.actor("elowen").unwrap().inventory.is_empty());
    assert!(e.inspector_delete("w/vars/answer"));
    assert_eq!(e.console_eval("vars.answer"), "undefined");

    // snapshots: save, change, jump back
    e.game.world.vars.insert("before".into(), json!(true));
    e.save_snapshot("before wabbel").unwrap();
    assert_eq!(e.list_snapshots(), vec!["before wabbel".to_string()]);
    e.game.world.vars.insert("before".into(), json!(false));
    e.game.set_object_state("street", "barrel", "empty");
    e.load_snapshot("before wabbel").unwrap();
    assert_eq!(e.game.world.vars["before"], json!(true));
    assert_eq!(e.game.object_state("street", "barrel").as_deref(), Some("full"));
    // the scripts still work after the reset
    assert_eq!(e.console_eval("rooms.street.objects.barrel.state"), "\"full\"");

    // Alt+click in the game window selects in the inspector instead of acting
    let mut c = Bitmap::new(SCREEN_W, SCREEN_H);
    e.game.rt.camera.follow = None;
    e.game.rt.camera.x = 0.0;
    let mut f4 = at(0, 0);
    f4.keys.push(Key::F4);
    e.frame(&f4, &mut c);
    assert!(e.dev.overlays);
    let mut alt = at(140, 60);
    alt.alt = true;
    alt.pressed[LEFT] = true;
    alt.down[LEFT] = true;
    e.frame(&alt, &mut c);
    assert_eq!(e.dev.selected, Some(Target::Object("sign".into())));
    assert_eq!(e.dev.inspector.selected.as_deref(), Some("here/sign"));
    assert!(e.game.rt.pending.is_none(), "no walk started");
    assert!(e.dev.desk.wins[gaukler::dev::Win::Inspector as usize].open, "the inspector opens");
    e.frame(&at(0, 0), &mut c);
    assert_eq!(e.dev.inspector.path, "here");
}

#[test]
fn game_menu_stays_open_after_the_opening_click() {
    let dir = sandbox_copy("popup");
    let mut e = engine(&dir);
    let mut c = Bitmap::new(SCREEN_W, SCREEN_H);
    // "Game▾" is the last entry of the menu bar
    let game = (210, 4);
    e.frame(&at(game.0, game.1), &mut c);
    let mut click = at(game.0, game.1);
    click.pressed[LEFT] = true;
    click.down[LEFT] = true;
    e.frame(&click, &mut c);
    assert!(e.dev.popup.is_some(), "the click opens the menu and does not close it again");
    e.frame(&at(game.0, game.1), &mut c);
    assert!(e.dev.popup.is_some(), "it stays open");
    // a later click outside closes it, and does not reach the game
    let mut outside = at(60, 120);
    outside.pressed[LEFT] = true;
    outside.down[LEFT] = true;
    e.frame(&outside, &mut c);
    assert!(e.dev.popup.is_none());
    assert!(e.game.rt.pending.is_none() && e.game.rt.actors["elowen"].path.is_empty(), "no walk");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn windows_keep_the_mouse_from_the_game_and_f2_hides_them() {
    let dir = sandbox_copy("windows");
    let mut e = engine(&dir);
    let mut c = Bitmap::new(SCREEN_W, SCREEN_H);
    e.dev_show("inspector");
    let w = e.dev.desk.wins[gaukler::dev::Win::Inspector as usize].rect;
    let mut click = at(w.x + 20, w.y + 40);
    click.pressed[LEFT] = true;
    click.down[LEFT] = true;
    e.frame(&click, &mut c);
    assert!(e.game.rt.actors["elowen"].path.is_empty(), "a click into the window does not walk");
    let mut f2 = at(0, 0);
    f2.keys.push(Key::F2);
    e.frame(&f2, &mut c);
    assert!(!e.dev.open);
    e.frame(&at(0, 0), &mut c);
    e.frame(&click, &mut c);
    assert!(!e.game.rt.actors["elowen"].path.is_empty(), "with the tools hidden it does");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hover_uses_the_camera_of_this_frame() {
    let dir = sandbox_copy("hover");
    let mut e = engine(&dir);
    let mut c = Bitmap::new(SCREEN_W, SCREEN_H);
    e.frame(&at(160, 100), &mut c);
    // the camera moves between two frames (a script pans it, a hero walks)
    e.game.rt.camera.follow = None;
    let cam = 60;
    e.game.rt.camera.x = cam as f32;
    let (sx, sy, want) = (0..SCREEN_W)
        .step_by(2)
        .flat_map(|x| (20..150).step_by(4).map(move |y| (x, y)))
        .find_map(|(x, y)| {
            let now = e.game.hit_test(&mut e.assets, x + cam, y)?;
            (e.game.hit_test(&mut e.assets, x, y).as_ref() != Some(&now)).then_some((x, y, now))
        })
        .expect("a point that hits something else once the camera moved");
    e.frame(&at(sx, sy), &mut c);
    assert_eq!(e.game.rt.sentence.hover, Some(want));
}
