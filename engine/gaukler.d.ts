// Gaukler script API: type declarations for the globals that engine/prelude.js defines.
//
// The games stay plain JavaScript; this file only tells the editor what exists, so it can complete,
// show documentation on hover and (with `checkJs`) point out typos. It must be kept in step with
// prelude.js and engine/API.md. Nothing here is loaded by the engine.
//
// Ids are plain strings. A game that has its own verbs can add them for every definition by
// augmenting `VerbHandlers` in a .d.ts of its own, e.g. `interface VerbHandlers<C> { smell?: Reaction<C> }`.
// Variables can be typed the same way through `Vars`.

// ===== basic values ==============================================================================

/** A stage position in room pixels, `[x, y]`. */
type Point = [x: number, y: number];

/** A facing direction; `"down"` and `"up"` are accepted as `"front"` and `"back"`. */
type Direction = "left" | "right" | "front" | "back" | "down" | "up";

/** The verbs the engine knows; a game may define more in `game({ verbs })`. */
type BuiltinVerb = "walkTo" | "lookAt" | "pickUp" | "use" | "open" | "close" | "push" | "pull" | "talkTo" | "give";

/**
 * Variables (JSON values) that live in Rust and so survive hot reloads and save games:
 * `vars`, `actor.vars`, `obj.vars`, `item.vars`, `room.vars`, and a dialog's `ctx.vars`.
 * Assigning `undefined` or `null`, or `delete`, removes a variable.
 */
interface Vars {
  [name: string]: any;
}

// ===== handles (state is read live from Rust) ====================================================

interface Actor {
  readonly id: string;
  /** Display name. */
  readonly name: string;
  /** Room id the actor is in, `null` if in none. */
  readonly room: string | null;
  readonly pos: Point;
  readonly facing: "left" | "right" | "front" | "back";
  /** Ids of the items carried. */
  readonly inventory: string[];
  /** Costume id; setting it changes the costume. */
  costume: string | null;
  /** Whether the hero walks after the active one. */
  follows: boolean;
  visible: boolean;
  /** Animation that replaces the standing one; `null` for the default. */
  idle: string | null;
  readonly vars: Vars;
  /** The definition passed to `actor()`. */
  readonly def: ActorDef;

  /** Says the lines one after the other; resolves when the last is through. */
  say(...lines: (string | string[])[]): Promise<void>;
  /** Walks to an object, a spawn point, a position or another actor in the same room. */
  walkTo(target: string | Point | GameObject | Actor): Promise<void>;
  /** Turns to a direction, or to the side where an actor or object is. */
  face(dir: Direction | Actor | GameObject): void;
  /**
   * Plays a costume animation once and resolves after it (half a second if the costume lacks it).
   * With `hold` it stays afterwards, on its last frame or looping, until `stopAnim()`.
   */
  play(anim: string, opts?: { hold?: boolean }): Promise<void>;
  stopAnim(): void;
  /** Resolves at the next costume event of that name (e.g. `"step"`). */
  untilEvent(name: string): Promise<void>;
  /** Puts the actor into a room: at a spawn point, an object, a position, or at the `start` spawn. */
  place(room: string, where?: string | Point): void;
  /** Takes the actor off the stage. */
  leave(): void;
  /** Stops walking. */
  stop(): void;
  isIn(room: string | Room): boolean;
  give(item: string | Item): void;
  take(item: string | Item): void;
  has(item: string | Item): boolean;
}

/** An object in a room (`rooms.<room>.objects.<id>`). */
interface GameObject {
  readonly id: string;
  /** Id of the room the object belongs to. */
  readonly room: string;
  name: string;
  /** Centre of the object, `null` if it has no geometry. */
  readonly pos: Point | null;
  /** Current state id (one of its `states`). */
  state: string | null;
  visible: boolean;
  touchable: boolean;
  readonly vars: Vars;
  /** The definition inside `room(...).objects`. */
  readonly def: ObjectDef;
}

interface Item {
  readonly id: string;
  name: string;
  /** Current state id (one of its `states`). */
  state: string | null;
  /** The actor carrying it, `null` if nobody. */
  readonly owner: Actor | null;
  readonly vars: Vars;
  /** The definition passed to `item()`. */
  readonly def: ItemDef;
}

interface Room {
  readonly id: string;
  readonly name: string;
  readonly visited: boolean;
  /** Objects by id. */
  readonly objects: { readonly [id: string]: GameObject };
  readonly vars: Vars;
  /** The definition passed to `room()`. */
  readonly def: RoomDef;
  /** A walk area of the room file; disabled areas cannot be walked on. */
  walkArea(id: string): { enabled: boolean };
}

/** What a verb can be used on. */
type Target = GameObject | Actor | Item;

// ===== reactions =================================================================================

/**
 * The context of a verb handler.
 * - `obj` / `target`: what the verb is used on (for `useWith`/`giveTo` of an item: the other thing).
 * - `item`: with two targets, the item that is used or given; otherwise `null`.
 */
interface ActionContext<T extends Target = Target, I extends Item | null = Item | null> {
  /** The hero acting. */
  actor: Actor;
  verb: string;
  obj: T;
  target: T;
  item: I;
  room: Room;
  /** Runs what the engine would have done (e.g. leave through an exit, hand an item to a hero). */
  proceed(): Promise<void>;
}

/**
 * Wherever a handler is expected:
 * - a string: the acting hero says it;
 * - an array: one entry per call, in order, the last one repeats;
 * - a function: runs; if it returns a string, the hero says it;
 * - `byActor({...})`: chosen by the acting hero.
 */
type Reaction<C = ActionContext> = string | Reaction<C>[] | ((ctx: C) => unknown) | ByActor<Reaction<C>>;

/** Made by `byActor()`. */
interface ByActor<T> {
  readonly __byActor: true;
  readonly map: { readonly [actorId: string]: T };
}

/** Handlers for the verbs, with the context they are called with. Augment it for a game's own verbs. */
interface VerbHandlers<C> {
  walkTo?: Reaction<C>;
  lookAt?: Reaction<C>;
  pickUp?: Reaction<C>;
  use?: Reaction<C>;
  open?: Reaction<C>;
  close?: Reaction<C>;
  push?: Reaction<C>;
  pull?: Reaction<C>;
  talkTo?: Reaction<C>;
  give?: Reaction<C>;
}

/** Last-resort handlers per verb, and `default` for any verb. */
type Fallbacks = VerbHandlers<ActionContext> & { default?: Reaction<ActionContext> };

/** Handlers keyed by the id of the other thing, and `default` for anything else. */
type ReactionMap<C> = { [id: string]: Reaction<C> };

// ===== definitions ===============================================================================

interface VerbDef {
  label?: string;
  /** Sentence line for two targets, e.g. `"Give {0} to {1}"`. */
  sentence?: string;
  /** Number of targets; `"1or2"` for verbs like Use that work with one or two. */
  targets?: 1 | 2 | "1or2";
  /** Not shown in the verb grid (e.g. `walkTo`). */
  hidden?: boolean;
}

/** UI colours as `"#rrggbb"`. */
interface ThemeColors {
  background?: string;
  panel?: string;
  border?: string;
  text?: string;
  textDim?: string;
  textHover?: string;
  highlight?: string;
  verb?: string;
  verbHover?: string;
  verbHighlight?: string;
  buttonBg?: string;
  buttonBgHover?: string;
  sentence?: string;
  inventoryBg?: string;
  slotBg?: string;
  selection?: string;
  dialog?: string;
  dialogHover?: string;
  dialogUsed?: string;
  outline?: string;
}

interface GameDef {
  title?: string;
  startRoom: string;
  startSpawn?: string;
  /** Hero ids. */
  party?: string[];
  /** The hero the player starts with. */
  activeActor?: string;
  verbs?: { [verb: string]: VerbDef };
  /** Rows of verb ids, as shown in the verb panel. */
  verbGrid?: string[][];
  /** Verb of a left click without a selected verb, per kind of target. */
  defaultVerbs?: { object?: string; actor?: string; exit?: string; item?: string };
  theme?: ThemeColors;
  /** Seconds per character of a spoken line. */
  talkSpeed?: number;
  /** Cursor image (assets path) and its hotspot. */
  cursor?: string;
  cursorHotspot?: Point;
  /** Hit test for objects without a hotspot polygon. */
  hitTest?: "rect" | "pixel";
  font?: string;
  /** Handlers when neither the target nor the acting hero has one. */
  fallback?: Fallbacks;
}

interface RoomDef {
  name?: string;
  /** Assets path of the background image. */
  background?: string;
  /** Music id; rooms without keep the current track. */
  music?: string;
  /** Ambience id; none means silence. */
  ambience?: string;
  /** Runs when the room is entered (not when a save game is loaded). The `ambient` task starts after it. */
  enter?(ctx: { from: string | null; room: Room }): unknown;
  /** Background task while the room is shown; cancelled when it is left. */
  ambient?(ctx: { room: Room }): unknown;
  objects?: { [id: string]: ObjectDef };
}

/** A still image, or an animation from a sprite strip. */
interface StateImage {
  /** Sprite sheet of an animation. */
  anim?: string;
  /** Still image. */
  image?: string;
  frameSize?: [w: number, h: number];
  /** Frame indices to play, default all. */
  frames?: number[];
  fps?: number;
  /** Default `true`. */
  loop?: boolean;
  /** Placeholder size if the image is missing. */
  size?: [w: number, h: number];
}

/** Object inside `room(...).objects`. Geometry lives in `rooms/<id>.room.json`. */
interface ObjectDef extends VerbHandlers<ActionContext<GameObject, null>> {
  name?: string;
  /** Initial state id. */
  state?: string;
  /** State id → image path, `StateImage`, or `null` for nothing drawn. */
  states?: { [id: string]: string | StateImage | null };
  /** Verb of a left click without a selected verb. */
  defaultVerb?: string;
  visible?: boolean;
  touchable?: boolean;
  /** Makes the object an exit. */
  exit?: { to: string; spawn?: string };
  /** Draw order if the room file gives no baseline. */
  z?: number;
  /** "Use <item> with this", keyed by item id. */
  useWith?: ReactionMap<ActionContext<GameObject, Item>>;
}

interface ActorDef extends VerbHandlers<ActionContext<Actor, null>> {
  name?: string;
  costume?: string;
  /** Colour of spoken text, `"#rrggbb"`. */
  talkColor?: string;
  /** Pixels per second. */
  walkSpeed?: number;
  /** Assets path of the portrait. */
  portrait?: string;
  startItems?: string[];
  startRoom?: string;
  startSpawn?: string;
  startPos?: Point;
  /** Placeholder size when the costume is missing. */
  size?: [w: number, h: number];
  /** Talk text offset above the head (px). */
  talkOffset?: number;
  /** `"none"` silences the steps; any other value replaces the sound id. */
  footsteps?: string;
  /** Babble sound per syllable. */
  talkSound?: string;
  defaultVerb?: string;
  touchable?: boolean;
  /** 0–1, for see-through actors. */
  opacity?: number;
  /** This hero's answers when the target has none. */
  fallback?: Fallbacks;
  /** "Use <item> with this actor", keyed by item id. */
  useWith?: ReactionMap<ActionContext<Actor, Item>>;
  /** "Give <item> to this actor", keyed by item id. */
  receive?: ReactionMap<ActionContext<Actor, Item>>;
}

interface ItemDef extends VerbHandlers<ActionContext<Item, null>> {
  name?: string;
  /** Assets path of the inventory icon. */
  icon?: string;
  /** Initial state id. */
  state?: string;
  /** State id → icon path, or a name and icon of its own. */
  states?: { [id: string]: string | { name?: string; icon?: string } };
  defaultVerb?: string;
  /** "Use this with <target>", keyed by the id of the target. `obj` is the target, `item` this item. */
  useWith?: ReactionMap<ActionContext<Target, Item>>;
  /** "Give this to <actor>", keyed by actor id. `obj` is the actor, `item` this item. */
  giveTo?: ReactionMap<ActionContext<Actor, Item>>;
}

// ===== dialogs ===================================================================================

interface DialogContext {
  /** The hero talking. */
  actor: Actor;
  /** Id of the dialog shown now. */
  readonly dialog: string;
  /** The variables of the current dialog. */
  readonly vars: Vars;
  /** Ends the dialog after this option. */
  end(): void;
  /** Switches to another dialog. */
  goto(id: string): void;
}

interface DialogOption {
  /** Stored when chosen; tests answer with it. */
  id: string;
  text: string | ((ctx: DialogContext) => string) | ByActor<string>;
  /** Shown only while this holds. */
  when?: (ctx: DialogContext) => unknown;
  /** Gone after it was chosen. */
  once?: boolean;
  /** The hero does not say the text. */
  silent?: boolean;
  /** Ends the dialog (after `run`). */
  exit?: boolean;
  /** Switches to a sub-dialog (its `enter` runs). */
  goto?: string;
  run?: Reaction<DialogContext>;
}

interface DialogDef {
  /** When `dialog.run` starts it. */
  intro?: Reaction<DialogContext>;
  /** When another dialog switches to it. */
  enter?: Reaction<DialogContext>;
  /** When the dialog is over. */
  outro?: Reaction<DialogContext>;
  options?: DialogOption[];
}

// ===== tests =====================================================================================

/** The test driver: plays the game like a player, through the real handlers. */
interface TestDriver {
  /** Switches to a hero. */
  as(actorId: string): void;
  /** Selects the verb, clicks the item (if any) and the target, and waits until the action is over. */
  do(verb: string, target: string | Target, item?: string | Item): Promise<void>;
  /** Waits until nothing is going on. */
  settle(): Promise<void>;
  /** Walks through the exit that leads to the room. */
  goTo(room: string): Promise<void>;
  /** Answers the pending choice by option id, text or index. */
  choose(option: string | number): Promise<void>;
  /** Ids (or texts) of the options of the pending choice, `[]` if none. */
  options(): string[];
  /** Counts a failure unless `cond` holds. */
  expect(cond: unknown, msg?: string): void;
  wait(ms: number): Promise<void>;
  /** Saves `saves/shots/test-<name>.png`. */
  shot(name: string): Promise<void>;
  /** Ids of the sounds played since the last call. */
  sounds(): string[];
  log(...args: unknown[]): void;
}

// ===== registration ==============================================================================

/** Defines the game. */
declare function game(def: GameDef): void;
declare function room(id: string, def: RoomDef): void;
declare function actor(id: string, def: ActorDef): void;
declare function item(id: string, def: ItemDef): void;
/** A headless walkthrough test: `gaukler games/<game> --headless --test <id>`. */
declare function test(id: string, fn: (t: TestDriver) => Promise<void>): void;

declare function dialog(id: string, def: DialogDef): void;
declare namespace dialog {
  /** Runs a dialog: intro, then options until an `exit`, `end()`, or no option is left; then outro. */
  function run(id: string): Promise<void>;
  /** Whether the option of that dialog was chosen before. */
  function used(id: string, optionId: string): boolean;
}

/** A reaction chosen by the acting hero; `default` for everybody else. */
declare function byActor<T>(map: { [actorId: string]: T }): ByActor<T>;

// ===== access ====================================================================================

declare const actors: { readonly [id: string]: Actor };
declare const items: { readonly [id: string]: Item };
declare const rooms: { readonly [id: string]: Room };
/** The current room. */
declare const here: Room;
/** The active hero. */
declare const active: Actor;
/** The heroes. */
declare const party: Actor[];
/** Global game variables. */
declare const vars: Vars;

/** The actor carrying the item, `null` if nobody. */
declare function owner(itemId: string): Actor | null;

declare var ActorRef: { new (id: string): Actor; prototype: Actor };
declare var ObjRef: { new (room: string, id: string): GameObject; prototype: GameObject };
declare var ItemRef: { new (id: string): Item; prototype: Item };

// ===== flow ======================================================================================

declare function wait(ms: number): Promise<void>;
/** Runs `fn` as a background task. */
declare function start<T>(fn: () => T | Promise<T>): Promise<T>;
declare function all(...promises: (Promise<unknown> | Promise<unknown>[])[]): Promise<unknown[]>;
/** Locks input while `fn` runs; Esc runs it to the end in fast mode, then `onSkip` runs. */
declare function cutscene(fn: () => Promise<unknown>, opts?: { onSkip?: () => unknown }): Promise<void>;
/** Scrolling end credits on black; lines starting with `#` are headings. */
declare function credits(...lines: (string | string[])[]): Promise<void>;
/** Changes the room (spawn id, or the `start` spawn). */
declare function goTo(room: string, spawn?: string): Promise<void>;
/** A deterministic random integer from `a` to `b` (both included). */
declare function rnd(a: number, b: number): number;
declare function log(...args: unknown[]): void;
/** Runs a reaction as the engine does; `key` keeps the counter of an array reaction. Resolves `false` if there was none. */
declare function __react<C extends { actor: Actor }>(r: Reaction<C> | null | undefined, ctx: C, key: string): Promise<boolean>;

// ===== UI ========================================================================================

/** Lets the player choose; resolves the index of the chosen option. */
declare function choose(options: (string | { id: string; text: string })[]): Promise<number>;
/** Shows a text (a notice, a letter) until it is clicked away. */
declare function showText(title: string, text: string): Promise<void>;
declare function message(text: string): Promise<void>;

// ===== rooms and camera ==========================================================================

declare const camera: {
  /** Keeps an actor in view; `null` stops following. */
  follow(actor: Actor | string | null): void;
  /** Scrolls to x. */
  pan(x: number): Promise<void>;
  /** Centres on the followed actor at once, without gliding. */
  snap(): void;
};

// ===== audio =====================================================================================

interface SoundOptions {
  /** Stereo panning by stage position, quieter further back. */
  at?: Actor | GameObject | Point;
  volume?: number;
  pitch?: number;
}

/** Changes the music (`assets/music/<id>`); `null` stops it. `fade` in seconds. */
declare function music(id: string | null, opts?: { fade?: number }): void;
/** Changes the ambience (`assets/ambience/<id>`); `null` stops it. `fade` in seconds. */
declare function ambience(id: string | null, opts?: { fade?: number }): void;
/** Plays `assets/sfx/<id>` and resolves when it is over. */
declare function sound(id: string, opts: SoundOptions & { wait: true }): Promise<void>;
/** Plays `assets/sfx/<id>`; returns a handle for `stopSound`. */
declare function sound(id: string, opts?: SoundOptions & { wait?: false }): number;
declare function stopSound(handle: number): void;
