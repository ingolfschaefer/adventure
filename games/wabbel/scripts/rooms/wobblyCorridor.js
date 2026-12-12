// Wobbly Corridor: Wabbel, the gelatinous cube and caretaker, blocks the way to the Brew Cellar.

actor("wabbel", {
  name: "Wabbel",
  costume: "wabbel",
  talkColor: "#80ff90",
  size: [56, 50],
  opacity: 0.82, // a gelatinous cube: you can see the corridor through him
  walkSpeed: 25,
  startRoom: "wobblyCorridor",
  startSpawn: "wabbel",
  footsteps: "jellySquelch",
  talkTo: () => dialog.run("wabbel"),
  lookAt: byActor({
    elowen: "A gelatinous cube. A perfect cube. Translucent, green, and... is he sighing?",
    florian: "A gelatinous cube! Perfectly cubic. My reflection is a little wobbly in him. I don't like that.",
    bruni: "A gelatinous cube. Swallows everything. Like my uncle Grimbart.",
  }),
  push: byActor({
    async florian({ actor }) {
      await actor.say("Make way, foul jelly! In the name of—");
      sound("slurp", { at: actors.wabbel });
      await actors.wabbel.say("Oh, your shield is dusty. Allow me.");
      sound("polish", { at: actor });
      await actor.say("He... polished my shield. It's never been so shiny.", "...I am strangely moved.");
    },
    bruni: "I push. He wobbles. I wobble. Nobody moves. Stalemate.",
    elowen: "I poke him with one finger. It goes 'boing'. He says 'pardon'. I say 'sorry'. We both mean it.",
  }),
  pull: "There's nothing to grab. That's sort of the point of a cube.",
  pickUp: "He weighs as much as a small house. A small, wobbly house.",
  useWith: {
    async liesel({ actor }) {
      if (actor.id !== "bruni") return "That's Bruni's axe.";
      await cutscene(async () => {
        await actor.say("Liesel, go!");
        sound("slurp", { at: actors.wabbel });
        await actors.wabbel.say("Oh, a little rust here. And a nick there.");
        await wait(800);
        sound("spit", { at: actors.wabbel });
        await actors.wabbel.say("*ptooey* There. Good as new.");
        await actor.say("He... sucked her in and spat her out. Polished.", "Liesel has never looked so good. I'm jealous.");
      });
    },
    async tenFootPole({ actor }) {
      sound("slurp", { at: actors.wabbel });
      await actors.wabbel.say("A pole! How thoughtful. Let me clean that.");
      sound("spit", { at: actors.wabbel });
      await actor.say("He swallowed it and gave it back. Polished. All ten feet.");
    },
    mace: "A paladin doesn't smash someone who just cleaned his shield.",
    liquidJelly: "It's too runny. He'd just absorb it. It needs to be... firmer.",
    default: "He absorbs it, cleans it, and gives it back. Very polite.",
  },
  receive: {
    async cheeseSandwich({ actor }) {
      actor.take("cheeseSandwich");
      sound("slurp", { at: actors.wabbel });
      await actors.wabbel.say("Mmh! Delicious.", "...But I'm still lonely.");
      if (actor.id === "bruni") await actor.say("My emergency rations. Gone. This IS an emergency.");
    },
    wobbleCube: (ctx) => loveAtFirstWobble(ctx),
    cookie: "'A heart-shaped cookie? Oh. Hearts. Don't. It reminds me of what I don't have.'",
    gulden: "'I find coins all the time. In me. Keep it.'",
    default: "'Thank you, but I'd just clean it and give it back.'",
  },
});

actor("wobbleCubeNpc", {
  name: "Wobble Cube",
  costume: "wobbleCube",
  talkColor: "#a0ffa0",
  size: [26, 24],
  opacity: 0.88,
  walkSpeed: 25,
  footsteps: "jellySquelch",
  lookAt: "The wobble cube. She glistens. Wabbel can't take his eyes off her. He doesn't have eyes, but still.",
  talkTo: "'*wobble*' She seems happy.",
});

dialog("wabbel", {
  async intro() {
    await actors.wabbel.say("Oh! Visitors! Please wipe your feet. I just did the floors.");
  },
  options: [
    {
      id: "move", text: "Could you let us pass?",
      async run() {
        await actors.wabbel.say("Pass? But then you'd be gone. And I'd be alone again.",
          "I'm the caretaker. I keep the corridor tidy. Nobody gets dirty. Nobody gets through.");
      },
    },
    {
      id: "lonely", text: "Are you... lonely?",
      async run() {
        await actors.wabbel.say("Terribly. Everyone runs away, or gets dissolved. Which is also a kind of running away.",
          "I've never met anyone quite like me. Not one single cube.");
      },
    },
    {
      id: "clean", text: "Why is everything so clean?", once: true,
      async run() { await actors.wabbel.say("Cleaning is how I deal with my feelings. The corridor is very, very clean."); },
    },
    {
      id: "lawful", text: "I am Lawful Good, foul jelly!", when: () => active.id === "florian", once: true,
      async run() { await actors.wabbel.say("And I am Lawful Tidy. We'd get along."); },
    },
    { id: "bye", text: "Goodbye, Wabbel.", exit: true },
  ],
});

/** Give wobbleCube to Wabbel: love at first wobble, the corridor opens. */
async function loveAtFirstWobble({ actor }) {
  await cutscene(async () => {
    const w = actors.wabbel;
    const c = actors.wobbleCubeNpc;
    actor.take("wobbleCube");
    await actor.say("Wabbel, we brought someone for you.");
    c.place("wobblyCorridor", "cubeDrop");
    sound("jellyWobble", { at: c });
    await wait(600);
    music("love", { fade: 0.5 });
    await w.say("Oh.", "Oh my.");
    await c.say("*wobble*");
    await w.say("She's... she's a perfect cube.", "Just like me. But prettier. And smaller. And greener.");
    await c.say("*wobble wobble*");
    await w.say("Would you... would you like to see the brew cellar corridor? I cleaned it myself.");
    sound("jellyWobble", { at: w });
    here.walkArea("beyond").enabled = true;
    await all(w.walkTo("exitEast"), c.walkTo("exitEast"));
    w.leave();
    c.leave();
    vars.wabbelGone = true;
    await actor.say("Love at first wobble.");
    if (party.some((p) => p.id === "florian")) await actors.florian.say("*sniff* Beautiful. Somebody hold my mirror.");
    music("dungeon", { fade: 2 });
  });
}

room("wobblyCorridor", {
  name: "Wobbly Corridor",
  background: "backgrounds/wobblyCorridor.png",
  music: "dungeon",
  ambience: "jelly",

  objects: {
    floor: {
      name: "spotless floor",
      lookAt: "The cleanest floor in the entire dungeon. You could eat off it. Wabbel does.",
      pickUp: "There's nothing on it. Not a speck. Not a crumb. It's eerie.",
    },
    torch: {
      name: "torch",
      lookAt: "A wall torch. Polished. Who polishes a torch?",
      pickUp: byActor({ bruni: "'Must bring own torch.' I've brought my own. It's called Liesel.", default: "It's bolted to the wall. And polished." }),
    },
    doorToGuardRoom: {
      name: "heavy door",
      exit: { to: "guardRoom", spawn: "fromCorridor" },
      lookAt: "Back to the guard room.",
    },
    stairsDown: {
      name: "stairs down",
      exit: { to: "brewCellar", spawn: "fromCorridor" },
      lookAt: () => vars.wabbelGone
        ? "Stairs down to the brew cellar. Free at last."
        : "Stairs down to the brew cellar. Behind Wabbel. Wabbel is very, very in the way.",
      async walkTo({ proceed }) {
        if (!vars.wabbelGone) return actors.wabbel.say("Sorry! Corridor closed. Freshly mopped.");
        return proceed();
      },
    },
  },
});
