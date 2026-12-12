//! End-to-end tests through the script layer (headless).

use gaukler::app::Engine;
use gaukler::cli::Options;
use std::path::PathBuf;

fn engine(test: Option<&str>) -> Engine {
    let opts = Options {
        game_dir: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("games/sandbox"),
        headless: true,
        test: test.map(str::to_string),
        ..Default::default()
    };
    Engine::new(&opts).expect("engine starts")
}

#[test]
fn sandbox_walkthrough_passes() {
    let mut e = engine(Some("walkthrough"));
    assert!(e.script.is_some(), "scripts load: {:?}", e.console);
    let code = gaukler::headless::run_test(&mut e, "walkthrough").unwrap();
    assert_eq!(code, 0);
    assert_eq!(e.game.world.vars.get("won"), Some(&serde_json::Value::Bool(true)));
    // music follows the room (street → shop → street), ambience belongs to the room
    assert_eq!(e.audio.current(gaukler::audio::Kind::Music), Some("street"));
    assert_eq!(e.audio.current(gaukler::audio::Kind::Ambience), Some("street"));
    assert!(e.audio.played.iter().any(|s| s == "music:shop"), "{:?}", e.audio.played);
    assert!(e.audio.played.iter().any(|s| s == "steps/wood"), "footsteps on wood in the shop");
    assert!(e.audio.played.iter().any(|s| s == "steps/stone"), "footsteps on stone in the street");
}

#[test]
fn console_eval_and_runaway_scripts() {
    let mut e = engine(None);
    assert_eq!(e.console_eval("1 + 2"), "3");
    assert_eq!(e.console_eval("active.id"), "\"elowen\"");
    let r = e.console_eval("while (true) {}");
    assert!(r.starts_with("error"), "infinite loop interrupted: {r}");
    // the context still works afterwards
    assert_eq!(e.console_eval("vars.x = 5; vars.x"), "5");
    assert_eq!(e.game.world.vars.get("x"), Some(&serde_json::Value::from(5)));
    let r = e.console_eval("actors.nobody.say('hi')");
    assert!(r.starts_with("error"), "{r}");
}

#[test]
fn reaction_arrays_cycle_and_state_lives_in_rust() {
    let mut e = engine(None);
    for _ in 0..3 {
        e.console_eval("__internals.host('perform', 'elowen', 'lookAt', {kind:'object', id:'sign'}, null)");
        for _ in 0..600 {
            e.tick();
        }
    }
    assert_eq!(e.game.world.counters.get("street.sign.lookAt"), Some(&3));
    assert_eq!(e.console_eval("rooms.street.objects.barrel.state"), "\"full\"");
    e.console_eval("rooms.street.objects.barrel.state = 'empty'");
    assert_eq!(e.game.object_state("street", "barrel").as_deref(), Some("empty"));
}

/// Runs the barrel cutscene; with `skip` Esc is pressed as soon as it starts.
fn barrel_cutscene(skip: bool) -> serde_json::Value {
    use gaukler::game::Target;
    let mut e = engine(None);
    e.console_eval("actors.elowen.give('key')");
    e.game.perform(
        "elowen",
        "use",
        Target::Object("barrel".into()),
        Some(Target::Item("key".into())),
        None,
        false,
    );
    let mut skipped = false;
    for _ in 0..60 * 60 {
        e.tick();
        if skip && !skipped && e.game.rt.cutscene > 0 {
            e.game.skip_cutscene();
            skipped = true;
        }
        if e.game.world.vars.get("won").is_some() && e.game.idle() {
            break;
        }
    }
    assert_eq!(skipped, skip);
    assert!(e.game.idle(), "cutscene finished");
    let mut w = serde_json::to_value(&e.game.world).unwrap();
    // time passes differently; ambient chatter draws random numbers by time
    for k in ["time", "rng"] {
        w.as_object_mut().unwrap().remove(k);
    }
    w
}

#[test]
fn skipping_a_cutscene_gives_the_same_state_as_watching() {
    let watched = barrel_cutscene(false);
    let skipped = barrel_cutscene(true);
    assert_eq!(watched["vars"]["won"], serde_json::json!(true));
    assert_eq!(watched, skipped);
}

#[test]
fn dialog_panel_stays_until_the_dialog_ends() {
    let mut e = engine(None);
    let r = e.console_eval(
        "dialog('chat', { options: [ \
           { id: 'hi', text: 'Hello.', run: async () => { await active.say('Nice weather.', 'Really nice.'); } }, \
           { id: 'bye', text: 'Bye.', exit: true } ] }); \
         dialog.run('chat'); 'started'",
    );
    assert_eq!(r, "\"started\"");
    let tick_until = |e: &mut Engine, f: &dyn Fn(&Engine) -> bool| {
        for _ in 0..2000 {
            if f(e) {
                return;
            }
            e.tick();
        }
        panic!("condition not reached");
    };
    tick_until(&mut e, &|e| e.game.rt.choice.is_some());
    assert_eq!(e.game.rt.dialog, 1);
    e.game.answer_choice(0);
    e.tick();
    // the conversation plays: no choice list, but the dialog is still running
    assert!(e.game.rt.choice.is_none());
    assert_eq!(e.game.rt.dialog, 1, "verbs and inventory stay hidden between two choices");
    tick_until(&mut e, &|e| e.game.rt.choice.is_some());
    e.game.answer_choice(1);
    tick_until(&mut e, &|e| e.game.rt.dialog == 0);
    assert!(e.game.rt.choice.is_none());
}

#[test]
fn sounds_stop_by_their_handle_and_music_fades_as_asked() {
    use gaukler::game::SoundEvent;
    let mut e = engine(None);
    let h = e.console_eval("const h = sound('bellBong'); stopSound(h); music('shop', { fade: 3 }); h");
    let h: u64 = h.parse().expect("sound() returns a handle");
    assert!(
        matches!(e.game.sounds[..], [SoundEvent::Play { handle: Some(p), wait: false, .. }, SoundEvent::Stop(s)]
        if p == h && s == h)
    );
    assert_eq!(e.game.rt.music_fade, Some(3.0));
    e.tick();
    assert_eq!(e.audio.current(gaukler::audio::Kind::Music), Some("shop"));
    assert_eq!(e.game.rt.music_fade, None, "the fade is for this change only");
}
