// Gaukler prelude: the JS half of the scripting DSL.
// Loaded into every fresh script context before game.js and scripts/**.
// All game state lives in Rust; this file only keeps definitions, running tasks and pending operations.
"use strict";

(() => {
  const G = globalThis;
  const nativeHost = G.__host;

  /** Calls a native engine function; arguments and result travel as JSON. */
  function host(op, ...args) {
    const r = nativeHost(op, JSON.stringify(args));
    return r === "" || r === undefined ? undefined : JSON.parse(r);
  }

  // ----- registry ------------------------------------------------------------------------------

  const reg = { game: {}, rooms: {}, actors: {}, items: {}, dialogs: {}, tests: {} };
  const regFiles = new Map(); // "kind:id" -> file, to warn about duplicates
  let currentFile = "";

  function define(kind, id, def) {
    if (typeof id !== "string" || !id) throw new Error(`${kind}(): id must be a non-empty string`);
    const key = `${kind}:${id}`;
    if (regFiles.has(key)) host("warn", `${kind} '${id}' defined twice (${regFiles.get(key)} and ${currentFile})`);
    regFiles.set(key, currentFile);
    reg[kind + "s"][id] = Object.assign({ id }, def || {});
  }

  G.game = (def) => { reg.game = Object.assign({}, def || {}); };
  G.room = (id, def) => define("room", id, def);
  G.actor = (id, def) => define("actor", id, def);
  G.item = (id, def) => define("item", id, def);
  G.test = (id, fn) => define("test", id, { fn });
  G.dialog = (id, def) => define("dialog", id, def);
  G.__setFile = (f) => { currentFile = f; };

  /** Reaction chosen by the acting hero: byActor({ bruni: "...", default: "..." }). */
  G.byActor = (map) => ({ __byActor: true, map });

  // ----- export of the data part of all definitions (→ Rust `Defs`) ----------------------------

  const VERB_KEYS = new Set(["walkTo", "lookAt", "pickUp", "use", "open", "close", "push", "pull", "talkTo", "give"]);

  function handlerKeys(def) {
    const out = [];
    const verbs = Object.keys(reg.game.verbs || {});
    for (const k of Object.keys(def)) {
      if (VERB_KEYS.has(k) || verbs.includes(k)) out.push(k);
      if ((k === "useWith" || k === "receive") && def[k] && typeof def[k] === "object") {
        for (const i of Object.keys(def[k])) out.push(`${k}:${i}`);
      }
    }
    return out;
  }

  function stateList(states) {
    if (!states) return [];
    return Object.entries(states).map(([id, s]) => {
      if (typeof s === "string") return { id, image: s };
      if (s === null || s === undefined) return { id };
      const o = { id, image: s.anim || s.image || null };
      if (s.frameSize) o.frameSize = s.frameSize;
      if (s.frames) o.frames = s.frames;
      if (s.fps !== undefined) o.fps = s.fps;
      if (s.loop !== undefined) o.loop = s.loop;
      if (s.size) o.size = s.size;
      return o;
    });
  }

  function itemStateList(states) {
    if (!states) return [];
    return Object.entries(states).map(([id, s]) =>
      typeof s === "string" ? { id, icon: s } : { id, name: s.name || null, icon: s.icon || null });
  }

  const pick = (o, keys) => {
    const r = {};
    for (const k of keys) if (o[k] !== undefined && typeof o[k] !== "function") r[k] = o[k];
    return r;
  };

  G.__export = () => {
    const g = reg.game;
    const verbs = Object.entries(g.verbs || {}).map(([id, v]) => ({
      id,
      label: v.label || id,
      sentence: v.sentence || null,
      targets: v.targets === "1or2" ? 3 : (v.targets || 1),
      hidden: !!v.hidden,
    }));
    const game = pick(g, ["title", "startRoom", "startSpawn", "party", "activeActor", "verbGrid", "defaultVerbs",
      "talkSpeed", "cursor", "cursorHotspot", "hitTest", "font"]);
    game.verbs = verbs;
    game.theme = {};
    for (const [k, v] of Object.entries(g.theme || {})) if (typeof v === "string") game.theme[k] = v;
    const rooms = Object.values(reg.rooms).map((r) => ({
      ...pick(r, ["id", "name", "background", "music", "ambience"]),
      hasEnter: typeof r.enter === "function",
      hasAmbient: typeof r.ambient === "function",
      objects: Object.entries(r.objects || {}).map(([id, o]) => ({
        id,
        ...pick(o, ["name", "state", "defaultVerb", "visible", "touchable", "exit", "z"]),
        name: typeof o.name === "string" ? o.name : id,
        states: stateList(o.states),
        handlers: handlerKeys(o),
      })),
    }));
    const actors = Object.values(reg.actors).map((a) => ({
      ...pick(a, ["id", "costume", "talkColor", "walkSpeed", "portrait", "startItems", "startRoom", "startSpawn",
        "startPos", "footsteps", "defaultVerb", "size", "talkOffset", "touchable", "talkSound", "opacity"]),
      name: typeof a.name === "string" ? a.name : a.id,
    }));
    // "Use X" runs at once when X has a `use` reaction and nothing to be used with
    const usedWith = (d, id) => !!d && !!d.useWith && typeof d.useWith === "object" && id in d.useWith;
    const useAlone = (i) => i.use !== undefined && !i.useWith
      && !Object.values(reg.rooms).some((r) => Object.values(r.objects || {}).some((o) => usedWith(o, i.id)))
      && !Object.values(reg.actors).some((a) => usedWith(a, i.id))
      && !Object.values(reg.items).some((o) => usedWith(o, i.id));
    const items = Object.values(reg.items).map((i) => ({
      ...pick(i, ["id", "icon", "state", "defaultVerb"]),
      name: typeof i.name === "string" ? i.name : i.id,
      states: itemStateList(i.states),
      useAlone: useAlone(i),
    }));
    return JSON.stringify({
      game, rooms, actors, items,
      dialogs: Object.keys(reg.dialogs),
      tests: Object.keys(reg.tests),
    });
  };

  // ----- operations and tasks --------------------------------------------------------------------

  class Cancelled extends Error {
    constructor() { super("cancelled"); this.cancelled = true; }
  }

  const ops = new Map(); // op id -> { resolve, reject, task }
  const tasks = new Map(); // task id -> task
  let currentTask = null;
  let nextTask = 1;

  /** Promise for a Rust operation id. */
  function op(id) {
    if (currentTask && currentTask.cancelled) return Promise.reject(new Cancelled());
    return new Promise((resolve, reject) => ops.set(id, { resolve, reject, task: currentTask }));
  }

  G.__complete = (id, json) => {
    const o = ops.get(id);
    if (!o) return;
    ops.delete(id);
    currentTask = o.task;
    if (o.task && o.task.cancelled) o.reject(new Cancelled());
    else o.resolve(json === undefined || json === "" ? undefined : JSON.parse(json));
  };

  function reportError(e, where) {
    if (e && e.cancelled) return;
    const msg = e && e.message !== undefined ? `${e.name || "Error"}: ${e.message}` : String(e);
    host("error", where ? `${msg} (in ${where})` : msg, (e && e.stack) || "");
  }

  /** Runs `fn(arg)` as a task owned by `owner` ("actor:id", "room:id", "ambient:id", "cutscene", "global"). */
  function startTask(owner, name, fn, arg, onDone) {
    const t = { id: nextTask++, owner, name, cancelled: false };
    tasks.set(t.id, t);
    const prev = currentTask;
    currentTask = t;
    let p;
    try {
      p = Promise.resolve(fn(arg));
    } catch (e) {
      p = Promise.reject(e);
    }
    currentTask = prev;
    t.promise = p.then(
      (v) => { tasks.delete(t.id); if (onDone) onDone(true, v); return v; },
      (e) => { tasks.delete(t.id); reportError(e, name); if (onDone) onDone(false, e); },
    );
    return t;
  }

  function cancelTasks(pred) {
    for (const t of tasks.values()) if (pred(t)) t.cancelled = true;
    for (const [id, o] of ops) {
      if (o.task && o.task.cancelled) {
        ops.delete(id);
        o.reject(new Cancelled());
      }
    }
  }

  G.__taskList = () => JSON.stringify([...tasks.values()].map((t) => ({ id: t.id, owner: t.owner, name: t.name })));

  // ----- general API ---------------------------------------------------------------------------

  G.wait = (ms) => op(host("wait", ms));
  G.all = (...ps) => Promise.all(ps.flat());
  G.start = (fn) => startTask("global", "start", fn).promise;
  G.rnd = (a, b) => host("rnd", a, b);
  G.log = (...args) => host("log", args.map((a) => (typeof a === "string" ? a : JSON.stringify(a))).join(" "));
  G.message = (text) => op(host("message", String(text)));
  G.goTo = async (room, spawn) => { host("goTo", room, spawn ?? null); };
  G.owner = (itemId) => { const o = host("owner", itemId); return o ? actors[o] : null; };
  G.choose = (options) => {
    const texts = options.map((o) => (typeof o === "string" ? o : o.text));
    const id = host("choose", texts);
    pendingChoice = { op: id, options };
    return op(id).finally(() => { pendingChoice = null; });
  };
  let pendingChoice = null;
  /** Choice with ids and already used (dimmed) entries. */
  function chooseWith(options, used) {
    const id = host("choose", options.map((o) => o.text), used);
    pendingChoice = { op: id, options };
    return op(id).finally(() => { pendingChoice = null; });
  }
  /** Scrolling end credits over a black screen; resolves when they are through (or skipped). */
  G.credits = (...lines) => op(host("credits", lines.flat().map((l) => String(l ?? ""))));
  G.showText = (title, text) => op(host("showText", String(title ?? ""), String(text ?? "")));

  G.cutscene = async (fn, opts = {}) => {
    host("cutsceneBegin");
    let skipped = false;
    try {
      await fn();
    } finally {
      skipped = host("cutsceneEnd");
    }
    if (skipped && opts.onSkip) await opts.onSkip();
  };

  G.camera = {
    follow: (a) => host("cameraFollow", a ? (typeof a === "string" ? a : a.id) : null),
    pan: (x) => op(host("cameraPan", x)),
    snap: () => host("cameraSnap"),
  };

  G.music = (id, opts = {}) => host("music", id ?? null, opts.fade ?? null);
  G.ambience = (id, opts = {}) => host("ambience", id ?? null, opts.fade ?? null);
  G.sound = (id, opts = {}) => {
    const at = opts.at ? (opts.at.pos ? opts.at.pos : opts.at) : null;
    const r = host("sound", id, at, opts.volume ?? 1, opts.pitch ?? 1, !!opts.wait);
    return opts.wait ? op(r) : r;
  };
  G.stopSound = (h) => host("stopSound", h);

  // ----- state access (always through Rust) ----------------------------------------------------

  function varsProxy(scope) {
    return new Proxy({}, {
      get: (_, k) => (typeof k === "string" ? host("getVar", scope, k) ?? undefined : undefined),
      set: (_, k, v) => { host("setVar", scope, k, v === undefined ? null : v); return true; },
      deleteProperty: (_, k) => { host("setVar", scope, k, null); return true; },
      has: (_, k) => host("getVar", scope, k) !== null,
      ownKeys: () => host("varKeys", scope),
      getOwnPropertyDescriptor: (_, k) => {
        const v = host("getVar", scope, k);
        return v === null ? undefined : { value: v, enumerable: true, configurable: true, writable: true };
      },
    });
  }

  G.vars = varsProxy("global");

  class ActorRef {
    constructor(id) { this.id = id; this.vars = varsProxy(`actor:${id}`); }
    get def() { return reg.actors[this.id] || {}; }
    get name() { return host("name", "actor", this.id); }
    get room() { return host("actorGet", this.id, "room"); }
    get pos() { return host("actorGet", this.id, "pos"); }
    get facing() { return host("actorGet", this.id, "facing"); }
    get costume() { return host("actorGet", this.id, "costume"); }
    set costume(v) { host("actorSet", this.id, "costume", v); }
    get follows() { return host("actorGet", this.id, "follows"); }
    set follows(v) { host("actorSet", this.id, "follows", !!v); }
    get visible() { return host("actorGet", this.id, "visible"); }
    set visible(v) { host("actorSet", this.id, "visible", !!v); }
    get idle() { return host("actorGet", this.id, "idle"); }
    set idle(v) { host("actorSet", this.id, "idle", v ?? null); }
    get inventory() { return host("actorGet", this.id, "inventory"); }
    say(...lines) { return op(host("say", this.id, lines.flat().map(String))); }
    walkTo(target) {
      const t = target && target.id && target instanceof ObjRef ? target.id : target;
      return op(host("walkTo", this.id, t && t.id && t instanceof ActorRef ? { actor: t.id } : t));
    }
    face(dir) {
      const d = dir instanceof ActorRef ? { actor: dir.id } : dir instanceof ObjRef ? { object: dir.id } : dir;
      host("face", this.id, d);
    }
    play(anim, opts = {}) { return op(host("play", this.id, anim, !!opts.hold)); }
    stopAnim() { host("stopAnim", this.id); }
    untilEvent(name) { return op(host("untilEvent", this.id, name)); }
    place(room, where) { host("place", this.id, room, where ?? null); }
    leave() { host("leave", this.id); }
    stop() { host("stop", this.id); }
    isIn(room) { return this.room === (room && room.id ? room.id : room); }
    give(item) { host("give", this.id, item.id || item); }
    take(item) { host("take", this.id, item.id || item); }
    has(item) { return this.inventory.includes(item.id || item); }
    toString() { return this.name; }
  }

  class ObjRef {
    constructor(room, id) { this.room = room; this.id = id; this.vars = varsProxy(`obj:${room}.${id}`); }
    get def() { return ((reg.rooms[this.room] || {}).objects || {})[this.id] || {}; }
    get pos() { return host("objPos", this.room, this.id); }
    get state() { return host("objGet", this.room, this.id, "state"); }
    set state(v) { host("objSet", this.room, this.id, "state", v); }
    get visible() { return host("objGet", this.room, this.id, "visible"); }
    set visible(v) { host("objSet", this.room, this.id, "visible", !!v); }
    get touchable() { return host("objGet", this.room, this.id, "touchable"); }
    set touchable(v) { host("objSet", this.room, this.id, "touchable", !!v); }
    get name() { return host("objGet", this.room, this.id, "name"); }
    set name(v) { host("objSet", this.room, this.id, "name", v ?? null); }
    toString() { return this.name; }
  }

  class ItemRef {
    constructor(id) { this.id = id; this.vars = varsProxy(`item:${id}`); }
    get def() { return reg.items[this.id] || {}; }
    get name() { return host("itemGet", this.id, "name"); }
    set name(v) { host("itemSet", this.id, "name", v ?? null); }
    get state() { return host("itemGet", this.id, "state"); }
    set state(v) { host("itemSet", this.id, "state", v); }
    get owner() { return G.owner(this.id); }
    toString() { return this.name; }
  }

  class RoomRef {
    constructor(id) {
      this.id = id;
      this.vars = varsProxy(`room:${id}`);
      const cache = {};
      this.objects = new Proxy({}, { get: (_, k) => (typeof k === "string" ? (cache[k] ||= new ObjRef(id, k)) : undefined) });
    }
    get def() { return reg.rooms[this.id] || {}; }
    get name() { return this.def.name || this.id; }
    get visited() { return host("roomVisited", this.id); }
    walkArea(areaId) {
      const room = this.id;
      return {
        get enabled() { return host("walkAreaGet", room, areaId); },
        set enabled(v) { host("walkAreaSet", room, areaId, !!v); },
      };
    }
  }

  function refProxy(Ctor) {
    const cache = {};
    return new Proxy({}, { get: (_, k) => (typeof k === "string" ? (cache[k] ||= new Ctor(k)) : undefined) });
  }
  G.actors = refProxy(ActorRef);
  G.items = refProxy(ItemRef);
  G.rooms = refProxy(RoomRef);
  Object.defineProperty(G, "here", { get: () => G.rooms[host("room")] });
  Object.defineProperty(G, "active", { get: () => G.actors[host("active")] });
  Object.defineProperty(G, "party", { get: () => host("party").map((p) => G.actors[p]) });
  G.ActorRef = ActorRef;
  G.ObjRef = ObjRef;
  G.ItemRef = ItemRef;

  // ----- dialogs -------------------------------------------------------------------------------

  /** Option text: string, function(ctx) or byActor({...}). */
  function textOf(t, ctx) {
    if (typeof t === "function") return String(t(ctx));
    if (t && t.__byActor) return textOf(t.map[ctx.actor.id] !== undefined ? t.map[ctx.actor.id] : t.map.default, ctx);
    return t === undefined || t === null ? "" : String(t);
  }

  /**
   * Runs a dialog: the intro, then the option list until an option with `exit`, `end()` from a `run`,
   * or no option left. `goto: "otherDialog"` switches to a sub-dialog (its `enter` runs, not its intro).
   */
  async function runDialog(id) {
    if (!reg.dialogs[id]) throw new Error(`dialog.run: no dialog '${id}'`);
    const actor = G.active;
    let current = id;
    let ended = false;
    const ctx = {
      actor,
      get dialog() { return current; },
      get vars() { return varsProxy(`dialog:${current}`); },
      end: () => { ended = true; },
      goto: (d) => { if (!reg.dialogs[d]) throw new Error(`dialog goto: no dialog '${d}'`); current = d; },
    };
    // the dialog panel stays in place of verbs and inventory until the dialog is over
    host("dialogActive", true);
    try {
      if (reg.dialogs[id].intro) await react(reg.dialogs[id].intro, ctx, `dialog:${id}.intro`);
      while (!ended) {
        const d = reg.dialogs[current];
        const used = host("dialogUsed", current);
        const visible = (d.options || []).filter((o) => {
          if (o.once && used.includes(o.id)) return false;
          try { return !o.when || o.when(ctx); } catch (e) { host("error", `dialog ${current}.${o.id} when: ${e}`); return false; }
        });
        if (!visible.length) break;
        const opts = visible.map((o) => ({ id: o.id, text: textOf(o.text, ctx) }));
        const usedIdx = visible.map((o, i) => (used.includes(o.id) ? i : -1)).filter((i) => i >= 0);
        const i = await chooseWith(opts, usedIdx);
        const o = visible[i];
        if (!o) break;
        host("dialogMark", current, o.id);
        if (!o.silent) await actor.say(opts[i].text);
        const from = current;
        if (o.run) await react(o.run, ctx, `dialog:${from}.${o.id}`);
        if (o.exit) break;
        if (o.goto && current === from) {
          ctx.goto(o.goto);
        }
        if (current !== from && reg.dialogs[current].enter) await react(reg.dialogs[current].enter, ctx, `dialog:${current}.enter`);
      }
      if (reg.dialogs[id].outro) await react(reg.dialogs[id].outro, ctx, `dialog:${id}.outro`);
    } finally {
      host("dialogActive", false);
    }
  }
  G.dialog.run = runDialog;
  G.dialog.used = (id, opt) => host("dialogUsed", id).includes(opt);

  // ----- reactions and verb dispatch -----------------------------------------------------------

  /** Runs a reaction (string, array, function, byActor). Returns false if there was none. */
  async function react(r, ctx, key) {
    if (r === undefined || r === null) return false;
    if (typeof r === "string") {
      await ctx.actor.say(r);
      return true;
    }
    if (Array.isArray(r)) {
      const n = host("counter", key);
      const line = r[Math.min(n, r.length - 1)];
      return react(line, ctx, key + "#");
    }
    if (typeof r === "function") {
      const v = await r(ctx);
      if (typeof v === "string") await ctx.actor.say(v);
      return true;
    }
    if (r.__byActor) {
      const pickR = r.map[ctx.actor.id] !== undefined ? r.map[ctx.actor.id] : r.map.default;
      return react(pickR, ctx, `${key}.${ctx.actor.id in r.map ? ctx.actor.id : "default"}`);
    }
    return false;
  }
  G.__react = react;

  function targetDef(t, room) {
    if (!t) return null;
    if (t.kind === "object") return ((reg.rooms[room] || {}).objects || {})[t.id] || null;
    if (t.kind === "actor") return reg.actors[t.id] || null;
    if (t.kind === "item") return reg.items[t.id] || null;
    return null;
  }

  function targetRef(t, room) {
    if (!t) return null;
    if (t.kind === "object") return G.rooms[room].objects[t.id];
    if (t.kind === "actor") return G.actors[t.id];
    return G.items[t.id];
  }

  function keyOf(t, room) {
    return t.kind === "object" ? `${room}.${t.id}` : `${t.kind}:${t.id}`;
  }

  /** Candidate handlers in resolution order: [reaction, counterKey]. */
  function chain(ev, room) {
    const { verb, target, item } = ev;
    const tdef = targetDef(target, room) || {};
    const idef = targetDef(item, room) || {};
    const out = [];
    const tk = keyOf(target, room);
    if (item) {
      const ik = keyOf(item, room);
      const slot = verb === "give" ? "receive" : "useWith";
      const ts = tdef[slot] || {};
      const is = idef[slot === "receive" ? "giveTo" : "useWith"] || {};
      out.push([ts[item.id], `${tk}.${slot}.${item.id}`]);
      out.push([is[target.id], `${ik}.${slot}.${target.id}`]);
      out.push([ts.default, `${tk}.${slot}.default`]);
      out.push([is.default, `${ik}.${slot}.default`]);
    } else {
      out.push([tdef[verb], `${tk}.${verb}`]);
    }
    return out;
  }

  function fallbacks(ev) {
    const a = reg.actors[ev.actor] || {};
    const fa = a.fallback || {};
    const fg = reg.game.fallback || {};
    return [
      [fa[ev.verb], `actor:${ev.actor}.fallback.${ev.verb}`],
      [fg[ev.verb], `game.fallback.${ev.verb}`],
      [fa.default, `actor:${ev.actor}.fallback.default`],
      [fg.default, `game.fallback.default`],
    ];
  }

  function engineHandles(ev, room) {
    // exits and hero-to-hero giving are engine defaults that beat generic fallbacks
    if (ev.target.kind === "object") {
      const d = targetDef(ev.target, room);
      if (d && d.exit && !ev.item) return ev.verb === "walkTo" || ev.verb === (reg.game.defaultVerbs || {}).exit;
      if (ev.verb === "walkTo") return true;
    }
    // (giving something to yourself is left to the hero's own "give" fallback)
    if (ev.verb === "give" && ev.item && ev.target.kind === "actor") return ev.target.id !== ev.actor && host("isParty", ev.target.id);
    return ev.verb === "walkTo";
  }

  let actionWaiters = [];

  function runAction(ev) {
    const room = host("room");
    const actor = G.actors[ev.actor];
    const proceed = async () => { host("fallback", ev.actor, ev.verb, ev.target, ev.item); };
    const ctx = {
      actor, verb: ev.verb,
      obj: targetRef(ev.target, room),
      target: targetRef(ev.target, room),
      item: ev.item ? targetRef(ev.item, room) : null,
      room: G.rooms[room],
      proceed,
    };
    host("setBusy", ev.actor, true);
    const fn = async () => {
      for (const [r, k] of chain(ev, room)) if (await react(r, ctx, k)) return;
      if (engineHandles(ev, room)) return proceed();
      for (const [r, k] of fallbacks(ev)) if (await react(r, ctx, k)) return;
      return proceed();
    };
    startTask(`actor:${ev.actor}`, `${ev.verb} ${ev.target.id}${ev.item ? " + " + ev.item.id : ""}`, fn, ctx, () => {
      host("setBusy", ev.actor, false);
      const w = actionWaiters;
      actionWaiters = [];
      for (const r of w) r();
    });
  }

  function startAmbient(room) {
    cancelTasks((t) => t.owner.startsWith("ambient:"));
    const r = reg.rooms[room];
    if (r && typeof r.ambient === "function") {
      startTask(`ambient:${room}`, `${room}.ambient`, (ctx) => r.ambient(ctx), { room: G.rooms[room] });
    }
  }

  function roomEntered(ev) {
    cancelTasks((t) => t.owner.startsWith("ambient:") || (t.owner.startsWith("room:") && t.owner !== `room:${ev.room}`));
    const r = reg.rooms[ev.room];
    if (!r) return;
    if (typeof r.enter === "function") {
      startTask(`room:${ev.room}`, `${ev.room}.enter`, (ctx) => r.enter(ctx), { from: ev.from, room: G.rooms[ev.room] },
        () => { if (host("room") === ev.room) startAmbient(ev.room); });
    } else {
      startAmbient(ev.room);
    }
  }

  G.__dispatch = (json) => {
    const ev = JSON.parse(json);
    switch (ev.type) {
      case "action": return runAction(ev);
      case "roomEntered": return roomEntered(ev);
      case "resume": return startAmbient(ev.room);
      case "test": return runTest(ev.name);
      default: host("warn", `unknown event ${ev.type}`);
    }
  };

  /** Ends every task (before the context is dropped). */
  G.__shutdown = () => cancelTasks(() => true);

  /** Evaluates console input; returns a printable result. */
  G.__eval = (src) => {
    let v;
    try {
      v = (0, eval)(src);
    } catch (e) {
      return `error: ${e && e.message !== undefined ? e.message : e}`;
    }
    if (v && typeof v.then === "function") {
      v.then((x) => { if (x !== undefined) host("log", fmt(x)); }, (e) => reportError(e, "console"));
      return "(promise)";
    }
    return fmt(v);
  };

  function fmt(v) {
    if (v === undefined) return "undefined";
    if (typeof v === "function") return `[function ${v.name || ""}]`;
    if (v instanceof ActorRef || v instanceof ObjRef || v instanceof ItemRef || v instanceof RoomRef) {
      return `${v.constructor.name.replace("Ref", "").toLowerCase()} ${v.id}`;
    }
    try { return JSON.stringify(v); } catch (_) { return String(v); }
  }

  // ----- tests ---------------------------------------------------------------------------------

  function resolveTarget(id, actorId) {
    if (id && typeof id === "object") {
      if (id instanceof ItemRef) return { kind: "item", id: id.id };
      if (id instanceof ActorRef) return { kind: "actor", id: id.id };
      if (id instanceof ObjRef) return { kind: "object", id: id.id };
    }
    const room = host("room");
    const inv = G.actors[actorId].inventory;
    if (inv.includes(id)) return { kind: "item", id };
    if (((reg.rooms[room] || {}).objects || {})[id]) return { kind: "object", id };
    if (reg.actors[id] && host("actorGet", id, "room") === room) return { kind: "actor", id };
    throw new Error(`t.do: '${id}' is neither in ${actorId}'s inventory, nor an object or actor in ${room}`);
  }

  function runTest(name) {
    const def = reg.tests[name];
    if (!def) {
      host("testDone", false, `no test '${name}' (known: ${Object.keys(reg.tests).join(", ")})`);
      return;
    }
    let failures = 0;
    const t = {
      as(id) { host("switchActor", id); host("log", `as ${id}`); },
      async do(verb, target, item) {
        const actorId = host("active");
        const tgt = resolveTarget(target, actorId);
        const it = item !== undefined ? resolveTarget(item, actorId) : null;
        const step = `${verb} ${tgt.id}${it ? " with " + it.id : ""}`;
        host("log", `do ${step}`);
        let finished = false;
        const done = () => { finished = true; };
        actionWaiters.push(done);
        // played like a player: verb button, inventory click, click on the target (Game::player_do);
        // a target that is covered right now (heroes still bunched up) gets two seconds, as a player would
        let res = null;
        for (let attempt = 0; attempt < 60; attempt++) {
          host("playerDo", actorId, verb, tgt, it);
          res = null;
          for (let i = 0; i < 600 && (res = host("playerResult")) === null; i++) await wait(16);
          if (res === "ok" || !String(res).startsWith("no point on the stage")) break;
          await wait(33);
        }
        if (res !== "ok") {
          actionWaiters = actionWaiters.filter((w) => w !== done);
          throw new Error(`t.do ${step}: a player can't do this: ${res ?? "the click never happened"}`);
        }
        // the action ends, or waits for a choice (dialogs are answered with t.choose)
        for (let i = 0; i < 36000 && !finished && !pendingChoice; i++) await wait(16);
        if (!finished && !pendingChoice) throw new Error(`t.do ${verb} ${tgt.id}: did not finish`);
        await t.settle();
      },
      async settle() {
        for (let i = 0; i < 6000 && !host("idle"); i++) await wait(16);
      },
      async goTo(room) {
        const here = host("room");
        if (here === room) return;
        const objs = (reg.rooms[here] || {}).objects || {};
        const exit = Object.entries(objs).find(([, o]) => o.exit && o.exit.to === room);
        if (!exit) throw new Error(`t.goTo: no exit from ${here} to ${room}`);
        await t.do("walkTo", exit[0]);
        await t.settle();
        if (host("room") !== room) throw new Error(`t.goTo: still in ${host("room")} instead of ${room}`);
      },
      async choose(optionId) {
        for (let i = 0; i < 3000 && !pendingChoice; i++) await wait(16);
        if (!pendingChoice) throw new Error(`t.choose(${optionId}): no choice pending`);
        const opts = pendingChoice.options;
        let idx = typeof optionId === "number" ? optionId
          : opts.findIndex((o) => (typeof o === "string" ? o === optionId : o.id === optionId || o.text === optionId));
        if (idx < 0) throw new Error(`t.choose: no option '${optionId}' (have ${opts.map((o) => o.id || o).join(", ")})`);
        host("log", `choose ${optionId}`);
        host("chooseAnswer", pendingChoice.op, idx);
        await wait(16);
        await t.settle();
      },
      /** Ids (or texts) of the options of the pending choice, [] if none. */
      options() {
        return pendingChoice ? pendingChoice.options.map((o) => (typeof o === "string" ? o : o.id || o.text)) : [];
      },
      expect(cond, msg) {
        if (cond) host("log", `ok: ${msg || "expectation"}`);
        else { failures++; host("testFail", msg || "expectation failed"); }
      },
      wait: (ms) => wait(ms),
      async shot(name) { host("shot", name); await wait(16); },
      sounds() { return host("sounds"); },
      log: (...a) => G.log(...a),
    };
    startTask("test", `test ${name}`, async () => { await def.fn(t); await t.settle(); }, null, (ok, e) => {
      if (!ok) host("testDone", false, e && e.message ? e.message : String(e));
      else host("testDone", failures === 0, failures ? `${failures} expectation(s) failed` : "");
    });
  }

  G.__internals = { reg, tasks, ops, cancelTasks, startTask, host };
})();
