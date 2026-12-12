// Mushroom Grotto: Sporian, the philosophical fungus – the game's hint system.

/** The next useful hint, depending on progress. */
function sporianHint() {
  const anyone = (item) => party.some((p) => p.has(item));
  if (!vars.questGiven) return ["The one with the heavy chain carries a heavy worry.", "Ask him. Chains like to talk."];
  if (!vars.klapperichOffDuty) return ["The bony guard waits for a sound.", "Something heavy... and holy... should make it."];
  if (!vars.elowenBrave) return ["The one who hides behind her book should speak with me.", "Fear is only excitement that forgot to breathe."];
  if (!vars.krumeGotMould && !anyone("liquidJelly") && !anyone("wobbleCube"))
    return ["What shook the guard's dice once shaped a baker's sweets.", "Return what was borrowed."];
  if (anyone("liquidJelly")) return ["The jelly is warm and lazy.", "Winter, in a book, could teach it some discipline."];
  if (!vars.wabbelGone) return ["The caretaker cleans because he is alone.", "Bring him someone... just like him."];
  if (!anyone("breweryKey")) return ["Below sits a gloomy one who wants to be heard.", "The shy one has verses of her own."];
  return ["The key wants to go home.", "Home is where the chain is."];
}

actor("sporian", {
  name: "Sporian",
  costume: "sporian",
  talkColor: "#90ffd0",
  size: [40, 56],
  startRoom: "mushroomGrotto",
  startSpawn: "sporian",
  async talkTo({ actor }) {
    const s = actors.sporian;
    if (actor.id === "elowen" && !vars.elowenBrave) {
      await cutscene(async () => {
        await s.say("Ahh... the little elf. You tremble like a spore before the wind.");
        await actor.say("I... my spells go wrong. Whenever someone's watching. Or when I'm nervous. Which is always.");
        await s.say("A mushroom grows in the dark... and nobody watches.", "And still... it grows.");
        await actor.say("So I should... cast spells in the dark?");
        await s.say("No. You should breathe. Fear is only excitement that forgot to breathe.");
        sound("sporePuff", { at: s });
        await actor.say("Breathe. In... out...", "Oh. Oh! My hands stopped shaking.");
        await s.say("Now your magic will listen to you... because you listen to yourself.");
        vars.elowenBrave = true;
        await actor.say("Thank you, Sporian. I feel... brave. A little. Medium brave.");
      });
      return;
    }
    await s.say("Mmmmh. A visitor. Let me... think... for you.");
    await s.say(...sporianHint());
  },
  lookAt: byActor({
    elowen: "A giant mushroom with a gentle face. It thinks slowly. And deeply. Like a library that grew.",
    florian: "A talking fungus. Aurelia's creation is full of surprises. Some of them squishy.",
    bruni: "A mushroom as big as a dwarf. Don't eat it. Probably. Don't eat it.",
  }),
  receive: {
    cheeseSandwich: "'Cheese... a fellow fungus product. I'd feel like a cannibal.'",
    wobbleCube: "'A cube... of patience. Give it to someone lonely.'",
    default: "'I need nothing... but darkness, damp... and time.'",
  },
  pickUp: byActor({ bruni: "I'm not harvesting a philosopher.", default: "He's rooted. Deeply. In every sense." }),
});

room("mushroomGrotto", {
  name: "Mushroom Grotto",
  background: "backgrounds/mushroomGrotto.png",
  music: "grotto",
  ambience: "bubbling",

  // drifting spores; Sporian mumbles thoughts
  async ambient() {
    const spores = rooms.mushroomGrotto.objects.spores;
    while (true) {
      await wait(rnd(3000, 6000));
      spores.state = "puff";
      sound("sporePuff", { at: spores });
      await wait(1500);
      spores.state = "idle";
      if (rnd(0, 2) === 0) await actors.sporian.say(["Hmmm...", "Everything... is connected... by mycelium.", "Mmmh."][rnd(0, 2)]);
    }
  },

  objects: {
    spores: {
      name: "spores",
      state: "idle",
      states: { idle: null, puff: { anim: "objects/mushroomGrotto/sporePuff.png", frameSize: [40, 40], fps: 3, loop: false } },
      lookAt: "Glowing spores drift through the air like slow thoughts.",
      pickUp: "They slip through my fingers. Like inspiration.",
    },
    glowCaps: {
      name: "glowing mushrooms",
      lookAt: byActor({
        elowen: "Little mushrooms that glow green. Like night lights for the dungeon.",
        florian: "They glow almost as brightly as my shield. Almost.",
        bruni: "Glowcaps. Grandma made soup from them. We all glowed for a week.",
      }),
      pickUp: "Sporian is watching. Very slowly, but watching.",
    },
    pool: {
      name: "pool",
      lookAt: "A still, dark pool. Bubbles rise from below now and then.",
      use: byActor({ florian: "My reflection, framed in glowing fungus. Exquisite.", default: "I'm not drinking that." }),
    },
    passage: {
      name: "passage",
      exit: { to: "guardRoom", spawn: "fromGrotto" },
      lookAt: "Back to the guard room.",
    },
  },
});
