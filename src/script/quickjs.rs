//! QuickJS bridge: loads prelude + game scripts into a fresh context, exposes the native `__host`
//! function, dispatches game events to JS and resolves operation promises.

use super::{host_raw, validate, with_host};
use crate::game::{Game, OpId};
use crate::world::Defs;
use anyhow::{Result, anyhow};
use rquickjs::loader::{Loader, Resolver};
use rquickjs::module::Declared;
use rquickjs::{CatchResultExt, CaughtError, Context, Ctx, Function, Module, Object, Runtime};
use serde_json::Value;
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use web_time::{Duration, Instant};

/// Resolves `import "./x.js"` relative to the importing module (names are paths relative to the game dir).
struct GameResolver;

impl Resolver for GameResolver {
    fn resolve<'js>(
        &mut self,
        _ctx: &Ctx<'js>,
        base: &str,
        name: &str,
        _attrs: Option<rquickjs::loader::ImportAttributes<'js>>,
    ) -> rquickjs::Result<String> {
        if !name.starts_with('.') {
            return Ok(name.to_string());
        }
        let mut parts: Vec<&str> = base.split('/').collect();
        parts.pop();
        for p in name.split('/') {
            match p {
                "." | "" => {}
                ".." => {
                    parts.pop();
                }
                p => parts.push(p),
            }
        }
        Ok(parts.join("/"))
    }
}

struct GameLoader {
    dir: PathBuf,
}

impl Loader for GameLoader {
    fn load<'js>(
        &mut self,
        ctx: &Ctx<'js>,
        name: &str,
        _attrs: Option<rquickjs::loader::ImportAttributes<'js>>,
    ) -> rquickjs::Result<Module<'js, Declared>> {
        let src = std::fs::read(self.dir.join(name)).map_err(|_| rquickjs::Error::new_loading(name))?;
        Module::declare(ctx.clone(), name, src)
    }
}

pub struct Script {
    rt: Runtime,
    ctx: Context,
    deadline: Rc<Cell<Option<Instant>>>,
    /// Script files (relative to the game dir) in load order.
    pub files: Vec<String>,
}

fn caught_to_string(e: CaughtError<'_>) -> String {
    match e {
        CaughtError::Exception(ex) => {
            let msg = ex.message().unwrap_or_default();
            let stack = ex.stack().unwrap_or_default();
            let stack: Vec<&str> = stack.lines().take(4).collect();
            if stack.is_empty() { msg } else { format!("{msg}\n{}", stack.join("\n")) }
        }
        CaughtError::Value(v) => format!("thrown: {v:?}"),
        CaughtError::Error(e) => e.to_string(),
    }
}

/// All `.js` files below `dir`, sorted (recursive).
fn js_files(dir: &Path, base: &Path, out: &mut Vec<String>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            js_files(&p, base, out);
        } else if p.extension().is_some_and(|e| e == "js") {
            let rel = p.strip_prefix(base).unwrap_or(&p).to_string_lossy().replace('\\', "/");
            out.push(rel);
        }
    }
}

impl Script {
    /// Builds a fresh context: prelude, `game.js`, then all of `scripts/**.js`. Returns the definitions
    /// and the warnings. On error the caller keeps its old context.
    pub fn load(game_dir: &Path, prelude: &str, g: &mut Game) -> Result<(Script, Defs, Vec<String>)> {
        let rt = Runtime::new()?;
        rt.set_memory_limit(512 << 20);
        rt.set_max_stack_size(1 << 20);
        rt.set_loader(GameResolver, GameLoader { dir: game_dir.to_path_buf() });
        let deadline: Rc<Cell<Option<Instant>>> = Rc::new(Cell::new(None));
        let d2 = deadline.clone();
        rt.set_interrupt_handler(Some(Box::new(move || d2.get().is_some_and(|d| Instant::now() > d))));
        let ctx = Context::full(&rt)?;
        let mut files = Vec::new();
        if game_dir.join("game.js").exists() {
            files.push("game.js".to_string());
        }
        js_files(&game_dir.join("scripts"), game_dir, &mut files);
        let mut warnings = Vec::new();
        deadline.set(Some(Instant::now() + Duration::from_secs(5)));
        let res: Result<String> = with_host(g, || {
            ctx.with(|ctx| -> Result<String> {
                let host = Function::new(ctx.clone(), |name: String, args: String| -> rquickjs::Result<String> {
                    Ok(host_raw(&name, &args))
                })?;
                // errors come back as {"__error": msg}; the wrapper turns them into exceptions
                let raw: Object = ctx.globals();
                raw.set("__hostRaw", host)?;
                ctx.eval::<(), _>(
                    r#"globalThis.__host = (n, a) => { const r = __hostRaw(n, a);
                       if (r.length > 10 && r.startsWith('{"__error":')) throw new Error(JSON.parse(r).__error);
                       return r; };"#,
                )
                .catch(&ctx)
                .map_err(|e| anyhow!("{}", caught_to_string(e)))?;
                let mut opts = rquickjs::context::EvalOptions::default();
                opts.global = true;
                opts.strict = false;
                opts.filename = Some("engine/prelude.js".into());
                ctx.eval_with_options::<(), _>(prelude.as_bytes().to_vec(), opts)
                    .catch(&ctx)
                    .map_err(|e| anyhow!("prelude.js: {}", caught_to_string(e)))?;
                let before: Vec<String> =
                    ctx.eval::<Vec<String>, _>("Object.keys(globalThis)").unwrap_or_default();
                let set_file: Function = ctx.globals().get("__setFile")?;
                for f in &files {
                    set_file.call::<_, ()>((f.clone(),))?;
                    let src = std::fs::read(game_dir.join(f))?;
                    let m = Module::declare(ctx.clone(), f.clone(), src)
                        .catch(&ctx)
                        .map_err(|e| anyhow!("{f}: {}", caught_to_string(e)))?;
                    let (_, promise) = m.eval().catch(&ctx).map_err(|e| anyhow!("{f}: {}", caught_to_string(e)))?;
                    ctx.drain_jobs().map_err(|e| anyhow!("{f}: {e:?}"))?;
                    if let Some(Err(e)) = promise.result::<rquickjs::Value>() {
                        let err = Err::<(), _>(e).catch(&ctx).unwrap_err();
                        return Err(anyhow!("{f}: {}", caught_to_string(err)));
                    }
                }
                let after: Vec<String> = ctx
                    .eval::<Vec<String>, _>(
                        "Object.keys(globalThis).filter(k => typeof globalThis[k] !== 'function')",
                    )
                    .unwrap_or_default();
                for k in after {
                    if !before.contains(&k) {
                        warnings.push(format!(
                            "global variable '{k}' created by a script: game state belongs in vars"
                        ));
                    }
                }
                let export: Function = ctx.globals().get("__export")?;
                let json: String = export.call(()).catch(&ctx).map_err(|e| anyhow!("{}", caught_to_string(e)))?;
                Ok(json)
            })
        });
        deadline.set(None);
        let json = res?;
        let defs = Defs::from_json(&json).map_err(|e| anyhow!("definitions: {e:#}"))?;
        warnings.extend(validate(&defs, game_dir));
        Ok((Script { rt, ctx, deadline, files }, defs, warnings))
    }

    fn arm(&self, ms: u64) {
        self.deadline.set(Some(Instant::now() + Duration::from_millis(ms)));
    }

    /// Calls a global JS function with string arguments, then runs pending jobs.
    fn call(&self, g: &mut Game, func: &str, args: Vec<String>) -> Result<String, String> {
        self.arm(100);
        let r = with_host(g, || {
            self.ctx.with(|ctx| -> Result<String, String> {
                let f: Function = ctx.globals().get(func).map_err(|e| format!("{func}: {e}"))?;
                let r = match args.len() {
                    0 => f.call::<_, rquickjs::Value>(()),
                    1 => f.call::<_, rquickjs::Value>((args[0].clone(),)),
                    _ => f.call::<_, rquickjs::Value>((args[0].clone(), args[1].clone())),
                };
                let v = r.catch(&ctx).map_err(caught_to_string)?;
                let out = v.as_string().and_then(|s| s.to_string().ok()).unwrap_or_default();
                self.drain(&ctx)?;
                Ok(out)
            })
        });
        self.deadline.set(None);
        r
    }

    fn drain(&self, ctx: &Ctx<'_>) -> Result<(), String> {
        ctx.drain_jobs().map_err(|e| {
            let v = e.into_value(ctx).map(|v| format!("{v:?}")).unwrap_or_default();
            format!("job failed: {v}")
        })
    }

    /// Resolves one completed operation and runs everything that continues from it.
    pub fn complete(&self, g: &mut Game, op: OpId, v: &Value) -> Result<(), String> {
        self.arm(100);
        let r = with_host(g, || {
            self.ctx.with(|ctx| -> Result<(), String> {
                let f: Function = ctx.globals().get("__complete").map_err(|e| e.to_string())?;
                f.call::<_, ()>((op as f64, v.to_string())).catch(&ctx).map_err(caught_to_string)?;
                self.drain(&ctx)
            })
        });
        self.deadline.set(None);
        r
    }

    pub fn dispatch(&self, g: &mut Game, ev: &Value) -> Result<(), String> {
        self.call(g, "__dispatch", vec![ev.to_string()]).map(|_| ())
    }

    /// Evaluates console input; the result printed, or the error.
    pub fn eval(&self, g: &mut Game, src: &str) -> Result<String, String> {
        self.call(g, "__eval", vec![src.to_string()])
    }

    /// JSON list of running tasks (inspector).
    pub fn tasks(&self, g: &mut Game) -> String {
        self.call(g, "__taskList", vec![]).unwrap_or_default()
    }

    /// Cancels all tasks; afterwards the context can be dropped.
    pub fn shutdown(&self, g: &mut Game) {
        let _ = self.call(g, "__shutdown", vec![]);
        self.rt.run_gc();
    }
}
