//! The browser's own JS engine as the script runtime (wasm). Same contract as the QuickJS bridge:
//! the prelude and the game's scripts run in the page, `__host(name, argsJson)` calls into Rust, and
//! Rust calls `__dispatch`, `__complete`, `__eval`, `__taskList` and `__shutdown`.
//!
//! The difference is when promise continuations run. QuickJS runs them right after each call into
//! JS (`drain_jobs`); the prelude relies on that, since `__complete` sets the current task for the
//! continuation of the operation it resolves. A browser runs continuations only once the whole call
//! stack has returned, so several completions in one frame would interleave their continuations.
//! Hence the queue in `GLUE`: dispatches and completions run in order, each in its own browser task
//! (a `MessageChannel` message), so all continuations of one have run before the next starts.
//!
//! These continuations call `__host` after Rust has returned. The game pointer (`HOST`) therefore
//! stays set after a call: JS only ever runs when no Rust frame is active, or from inside a call
//! that set the pointer itself, so nothing else uses the game meanwhile.

use super::{HOST, host_raw, validate, with_host};
use crate::game::{Game, OpId};
use crate::log::{Level, Msg};
use crate::world::Defs;
use anyhow::{Result, anyhow};
use js_sys::{Function, Object, Reflect};
use serde_json::Value;
use std::path::Path;
use wasm_bindgen::prelude::*;

/// Installed before the prelude: the `__host` wrapper (errors come back as `{"__error": msg}`) and
/// the queue that runs dispatches and completions one browser task apart.
const GLUE: &str = r#"
const G = globalThis;
G.__host = (n, a) => {
  const r = G.__hostRaw(n, a);
  if (r.length > 10 && r.startsWith('{"__error":')) throw new Error(JSON.parse(r).__error);
  return r;
};
const queue = [];
let running = false;
const channel = new MessageChannel();
let wake = null;
channel.port1.onmessage = () => { const w = wake; wake = null; if (w) w(); };
/** Resolves in a later browser task: every continuation scheduled before has run by then. */
const settle = () => new Promise((r) => { wake = r; channel.port2.postMessage(0); });
async function run() {
  running = true;
  while (queue.length) {
    const [f, a, b] = queue.shift();
    try {
      G[f](a, b);
    } catch (e) {
      const msg = e && e.message !== undefined ? `${e.name || "Error"}: ${e.message}` : String(e);
      try { G.__host("error", JSON.stringify([`${msg} (in ${f})`, (e && e.stack) || ""])); } catch (_) {}
    }
    await settle();
  }
  running = false;
}
G.__queue = (f, a, b) => { queue.push([f, a, b]); if (!running) run(); };
G.__queueClear = () => { queue.length = 0; };
"#;

#[wasm_bindgen]
extern "C" {
    /// `Function(body)`: compiles a function body; a syntax error comes back as `Err`.
    #[wasm_bindgen(catch, js_name = Function)]
    fn compile(body: &str) -> Result<Function, JsValue>;
    #[wasm_bindgen(js_namespace = console, js_name = error)]
    fn console_error(s: &str);
    #[wasm_bindgen(js_namespace = console, js_name = warn)]
    fn console_warn(s: &str);
    #[wasm_bindgen(js_namespace = console, js_name = log)]
    fn console_log(s: &str);
}

/// An engine console line in the browser's console (there are no dev tools on the web).
pub fn browser_console(m: &Msg) {
    let s = &m.to_string();
    match m.level {
        Level::Error => console_error(s),
        Level::Warning => console_warn(s),
        Level::Info | Level::Input => console_log(s),
    }
}

pub struct Script {
    queue: Function,
    /// Script files (relative to the game dir) in load order.
    pub files: Vec<String>,
}

fn global() -> Object {
    js_sys::global().unchecked_into()
}

fn global_fn(name: &str) -> Result<Function, String> {
    Reflect::get(&global(), &name.into())
        .map_err(js_error)?
        .dyn_into::<Function>()
        .map_err(|_| format!("{name} is not a function"))
}

/// A thrown value as text: name, message and the first lines of the stack.
fn js_error(e: JsValue) -> String {
    let Some(err) = e.dyn_ref::<js_sys::Error>() else {
        return format!("thrown: {}", e.as_string().unwrap_or_else(|| format!("{e:?}")));
    };
    let msg = format!("{}: {}", String::from(err.name()), String::from(err.message()));
    let stack = Reflect::get(&e, &"stack".into()).ok().and_then(|s| s.as_string()).unwrap_or_default();
    let stack: Vec<&str> = stack.lines().take(4).collect();
    if stack.is_empty() { msg } else { format!("{msg}\n{}", stack.join("\n")) }
}

/// Runs a source file as a function body: its own scope and strict, like a module (the game's
/// scripts neither import nor export), with unchanged line numbers.
fn run_file(src: &str, name: &str) -> Result<(), String> {
    let f = compile(&format!("\"use strict\";{src}\n//# sourceURL={name}")).map_err(js_error)?;
    f.call0(&JsValue::UNDEFINED).map_err(js_error)?;
    Ok(())
}

fn global_keys() -> Vec<String> {
    Object::keys(&global()).iter().filter_map(|k| k.as_string()).collect()
}

/// Points native calls at `g` until the next call sets it again (see the module docs).
fn keep_host(g: &mut Game) {
    HOST.with(|h| h.set(g as *mut Game));
}

impl Script {
    /// Runs the glue, the prelude, `game.js`, then all of `scripts/**.js` from the mounted pack.
    /// Returns the definitions and warnings.
    pub fn load(game_dir: &Path, prelude: &str, g: &mut Game) -> Result<(Script, Defs, Vec<String>)> {
        let mut files = Vec::new();
        if crate::vfs::exists(&game_dir.join("game.js")) {
            files.push("game.js".to_string());
        }
        for f in crate::vfs::packed_below(&game_dir.join("scripts")) {
            if f.ends_with(".js") {
                files.push(format!("scripts/{f}"));
            }
        }
        let mut warnings = Vec::new();
        let json = with_host(g, || -> Result<String, String> {
            let host =
                Closure::<dyn Fn(String, String) -> String>::new(|n: String, a: String| host_raw(&n, &a));
            Reflect::set(&global(), &"__hostRaw".into(), host.as_ref()).map_err(js_error)?;
            host.forget(); // lives as long as the page
            run_file(GLUE, "engine/glue.js")?;
            run_file(prelude, "engine/prelude.js").map_err(|e| format!("prelude.js: {e}"))?;
            let before = global_keys();
            let set_file = global_fn("__setFile")?;
            for f in &files {
                set_file.call1(&JsValue::UNDEFINED, &f.into()).map_err(js_error)?;
                let src = crate::vfs::read_to_string(&game_dir.join(f)).map_err(|e| format!("{f}: {e}"))?;
                run_file(&src, f).map_err(|e| format!("{f}: {e}"))?;
            }
            let g = global();
            for k in global_keys() {
                let is_fn = Reflect::get(&g, &k.as_str().into()).is_ok_and(|v| v.is_function());
                if !is_fn && !before.contains(&k) {
                    warnings.push(format!(
                        "global variable '{k}' created by a script: game state belongs in vars"
                    ));
                }
            }
            let json = global_fn("__export")?.call0(&JsValue::UNDEFINED).map_err(js_error)?;
            json.as_string().ok_or_else(|| "__export did not return a string".to_string())
        })
        .map_err(|e| anyhow!("{e}"))?;
        let defs = Defs::from_json(&json).map_err(|e| anyhow!("definitions: {e:#}"))?;
        warnings.extend(validate(&defs, game_dir));
        let queue = global_fn("__queue").map_err(|e| anyhow!("{e}"))?;
        Ok((Script { queue, files }, defs, warnings))
    }

    fn enqueue(&self, g: &mut Game, func: &str, a: JsValue, b: JsValue) -> Result<(), String> {
        keep_host(g);
        self.queue.call3(&JsValue::UNDEFINED, &func.into(), &a, &b).map_err(js_error)?;
        Ok(())
    }

    /// Calls a global JS function right away (results are needed now).
    fn call_now(&self, g: &mut Game, func: &str, args: &[&str]) -> Result<String, String> {
        keep_host(g);
        let f = global_fn(func)?;
        let r = match args {
            [] => f.call0(&JsValue::UNDEFINED),
            [a] => f.call1(&JsValue::UNDEFINED, &(*a).into()),
            [a, b, ..] => f.call2(&JsValue::UNDEFINED, &(*a).into(), &(*b).into()),
        };
        Ok(r.map_err(js_error)?.as_string().unwrap_or_default())
    }

    /// Resolves one completed operation (queued, see the module docs).
    pub fn complete(&self, g: &mut Game, op: OpId, v: &Value) -> Result<(), String> {
        self.enqueue(g, "__complete", JsValue::from_f64(op as f64), v.to_string().into())
    }

    pub fn dispatch(&self, g: &mut Game, ev: &Value) -> Result<(), String> {
        self.enqueue(g, "__dispatch", ev.to_string().into(), JsValue::UNDEFINED)
    }

    /// Evaluates console input; the result printed, or the error.
    pub fn eval(&self, g: &mut Game, src: &str) -> Result<String, String> {
        self.call_now(g, "__eval", &[src])
    }

    /// JSON list of running tasks (inspector).
    pub fn tasks(&self, g: &mut Game) -> String {
        self.call_now(g, "__taskList", &[]).unwrap_or_default()
    }

    /// Cancels all tasks and drops what is still queued.
    pub fn shutdown(&self, g: &mut Game) {
        let _ = self.call_now(g, "__shutdown", &[]);
        let _ = self.call_now(g, "__queueClear", &[]);
    }
}

impl Drop for Script {
    fn drop(&mut self) {
        // the game may be gone next: queued work must not reach it
        if let Ok(f) = global_fn("__queueClear") {
            let _ = f.call0(&JsValue::UNDEFINED);
        }
        HOST.with(|h| h.set(std::ptr::null_mut()));
    }
}
