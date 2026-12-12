// Inventory items.

// ----- Elowen's spells ------------------------------------------------------------------------

// What a spell does to a target; missing entries get the generic results below.
const SPELL_EFFECTS = {
  liquidJelly: {
    async frost({ actor }) {
      if (!vars.elowenBrave) return nervousFrost(actor);
      await cutscene(async () => {
        sound("spellFrost", { at: actor });
        await actor.play("cast");
        actor.take("liquidJelly");
        actor.give("wobbleCube");
        sound("jellyWobble", { at: actor });
        await actor.say("Frost! ...It worked. It actually worked!", "A perfect wobble cube. Green. Shiny. Jiggly.");
        if (party.some((p) => p.id === "bruni")) await actors.bruni.say("Huh. Nice one, Elowen.");
      });
    },
    light: "It glows a little. It's still runny. Glowing runny.",
    spark: "It fizzles. Jelly isn't flammable. Good to know.",
  },
  wabbel: {
    frost: "Freezing a living creature? No! He's... he's somebody.",
    light: "Wabbel sparkles in the light like a gemstone. Oh. He's beautiful, actually.",
    spark: "No sparks near the caretaker. He just cleaned.",
  },
  mortimer: {
    light: "Mortimer flinches. 'Not the light! It washes out my complexion!'",
    frost: "I'm not freezing a poet. That's what audiences are for.",
    spark: "He'd probably write an ode about it. A long one.",
  },
  shiftBell: {
    spark: "A tiny spark. A tiny 'ting'. Not nearly loud enough for quitting time.",
  },
  fountain: {
    frost: "The fountain freezes for a second. A child somewhere cheers. Then it melts.",
  },
};

async function nervousFrost(actor) {
  await cutscene(async () => {
    sound("spellFrost", { at: actor });
    await actor.say("F-f-frost!");
    if (party.some((p) => p.id === "florian")) {
      await actors.florian.say("Is it... snowing? On my head? Only on my head?");
      await actor.say("Sorry! Sorry. I get nervous. My spells go wrong when I'm nervous.");
    } else {
      await actor.say("...Nothing. Just a little snow on my own nose. I'm too nervous.");
    }
  });
}

/** "Use spellbook with X": choose a spell, then see what it does to X. */
async function castSpell(ctx) {
  const { actor, target } = ctx;
  if (actor.id !== "elowen") return "It's all elven shorthand and doodles. Mostly doodles.";
  const i = await choose([
    { id: "light", text: "Light" },
    { id: "frost", text: "Frost" },
    { id: "spark", text: "Spark" },
    { id: "none", text: "Never mind." },
  ]);
  const spell = ["light", "frost", "spark", null][i];
  if (!spell) return;
  const r = (SPELL_EFFECTS[target.id] || {})[spell];
  if (r) return __react(r, ctx, `spell.${target.id}.${spell}`);
  if (spell === "frost" && !vars.elowenBrave) return nervousFrost(actor);
  sound(spell === "light" ? "spellLight" : spell === "frost" ? "spellFrost" : "spellSpark", { at: actor });
  if (spell === "light") return `A soft light. ${target.name} looks exactly the same, just brighter.`;
  if (spell === "frost") return `A little frost on the ${target.name}. Nothing useful happens.`;
  return "Pfft. A spark, a smell of burnt hair, nothing else.";
}

item("spellbook", {
  name: "spellbook",
  icon: "items/spellbook.png",
  lookAt: byActor({
    elowen: "My spellbook. Light, Frost, Spark – and poems in the margins. Nobody must see the margins.",
    florian: "Elowen's spellbook. She guards it like a relic.",
    bruni: "Paper. Lots of paper. Can't read it. Runes go in stone.",
  }),
  use: byActor({
    elowen: ["I leaf through it. Light, Frost, Spark... and a poem about moonlit turnips. Hmm.",
      "I should use it ON something."],
    default: "That's Elowen's.",
  }),
  useWith: { default: castSpell },
  giveTo: { default: "My spellbook stays with me. Always." },
});

item("mace", {
  name: "mace",
  icon: "items/mace.png",
  lookAt: byActor({
    florian: "My trusty mace, blessed by Aurelia. Mostly used for knocking on doors. Loudly.",
    default: "Florian's mace. Shiny.",
  }),
  use: "I swing it heroically through the air. Nobody notices.",
  useWith: { default: "I won't smash that. A paladin hits only the deserving. And bells." },
  giveTo: { default: "A paladin never parts with his mace." },
});

item("pocketMirror", {
  name: "pocket mirror",
  icon: "items/pocketMirror.png",
  lookAt: "A small mirror with a golden frame. For emergencies. Every few minutes.",
  use: ["I check my hair. Perfect, as always.", "Still perfect.", "Yes. Still."],
  useWith: {
    wabbel: "Wabbel looks into the mirror. He sighs. 'Just me. As always.'",
    default: "It reflects. That's its job.",
  },
});

item("liesel", {
  name: "Liesel",
  icon: "items/liesel.png",
  lookAt: byActor({
    bruni: "Liesel. My two-handed axe. Best friend, worst listener.",
    elowen: "Bruni's axe. She talks to it. It's... sweet. And terrifying.",
    florian: "A fine axe. Not as fine as a blessed mace, but fine.",
  }),
  use: "Liesel wants to chop something. Liesel always wants to chop something.",
  useWith: {
    default: "I'm not chopping that. Liesel deserves better.",
  },
  giveTo: { default: "Nobody touches Liesel. Except the whetstone." },
});

item("cheeseSandwich", {
  name: "cheese sandwich",
  icon: "items/cheeseSandwich.png",
  lookAt: byActor({
    bruni: "Mountain cheese on rye. Emergency rations. Every hour is an emergency.",
    default: "Bruni's cheese sandwich. It has a smell you can lean on.",
  }),
  use: "Not hungry yet. Give me ten minutes.",
});

item("tenFootPole", {
  name: "ten-foot pole",
  icon: "items/tenFootPole.png",
  lookAt: "A ten-foot pole. Exactly ten feet. Somehow it fits in the backpack. Don't ask.",
  use: "I poke the air. The air is fine.",
  useWith: {
    // careful poking, the oldest dungeoneering technique
    default: async ({ actor, target }) => {
      sound("pole", { at: actor });
      await actor.say(`I poke the ${target.name} carefully with the pole.`, "Nothing happens. Good. That's what the pole is for.");
    },
  },
});

item("gulden", {
  name: "gold gulden",
  icon: "items/gulden.png",
  lookAt: "A genuine gold gulden. Smells faintly of orc.",
  use: byActor({
    bruni: "I bite it. Real gold. And a bit of orc.",
    default: "I flip the gulden. Heads. It's always heads. Suspicious.",
  }),
});

item("waiver", {
  name: "toll waiver",
  icon: "items/waiver.png",
  state: "blank",
  states: {
    blank: { name: "toll waiver", icon: "items/waiver.png" },
    autographed: { name: "autographed waiver", icon: "items/waiverAutograph.png" },
    signed: { name: "signed waiver", icon: "items/waiverSigned.png" },
  },
  lookAt: ({ obj }) =>
    ({
      blank: "Form 7-B: 'Waiver of all claims against the Underbrew Dungeon, its monsters and its caretaker.' Needs a signature. In triplicate.",
      autographed: "Florian's autograph covers the entire page, three times. Including the bit that says 'do not write here'.",
      signed: "Signed, in tiny, tiny letters. Three times. Perfectly valid.",
    })[obj.state],
  use: async ({ actor, obj: item }) => {
    if (item.state === "signed") return "It's signed already. Three times.";
    if (actor.id === "bruni") return "I write runes. Only runes. And only in stone.";
    if (actor.id === "florian") {
      sound("quill", { at: actor });
      item.state = "autographed";
      return "There. My autograph. Big, bold, generous. Thrice.";
    }
    if (item.state === "autographed") return "Florian's autograph is everywhere. There's no room left to sign.";
    sound("quill", { at: actor });
    item.state = "signed";
    await actor.say("I'll sign it. Small. Very small. So nobody notices.");
    return "Elowen Tauglanz. Elowen Tauglanz. Elowen Tauglanz. Done!";
  },
});

item("cubeMould", {
  name: "cube mould",
  icon: "items/cubeMould.png",
  lookAt: "A cake mould, shaped like a perfect cube. Some card cheat used it as a dice cup.",
  use: "It's empty. A mould without jelly is just a box with ambitions.",
});

item("liquidJelly", {
  name: "liquid jelly",
  icon: "items/liquidJelly.png",
  lookAt: "Green jelly in the cube mould. Runny. It just won't set in this heat.",
  use: "If only it were colder... much colder.",
  giveTo: {
    wabbel: "'Kind of you, but it's not quite... firm enough.' He sounds disappointed.",
  },
});

item("wobbleCube", {
  name: "Wobble Cube",
  icon: "items/wobbleCube.png",
  lookAt: "Green jelly in the shape of a perfect cube. It jiggles seductively.",
  use: "It wobbles. I wobble back. This is nice.",
});

item("breweryKey", {
  name: "Brewery Key",
  icon: "items/breweryKey.png",
  lookAt: "The Brewery Key of Schummerbrück. Huge, ornate, smells of malt. No key, no festival.",
  use: "It belongs in the mayor's hands. And then in a very big barrel.",
});

item("cookie", {
  name: "cookie",
  icon: "items/cookie.png",
  lookAt: byActor({
    florian: "A cookie from Mother Krume. Heart-shaped. She winked at me. Twice.",
    default: "A heart-shaped cookie. Florian guards it like a relic.",
  }),
  use: byActor({
    florian: "I couldn't. It's too beautiful. I'll keep it forever. Or until lunch.",
    default: "It's Florian's.",
  }),
});
