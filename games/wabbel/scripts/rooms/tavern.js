// The Greedy Chest: Truhe the mimic innkeeper and Granny Grunzhilde, arm wrestling champion.

actor("truhe", {
  name: "Truhe",
  costume: "truhe",
  talkColor: "#d8b070",
  size: [64, 34],
  startRoom: "tavern",
  startSpawn: "truhe",
  talkTo: () => dialog.run("truhe"),
  lookAt: byActor({
    elowen: "The innkeeper. He IS the counter. A mimic. He has... teeth. Under the bar. I'll stand over here.",
    florian: "A mimic turned innkeeper. Even monsters can find an honest trade. Mostly honest.",
    bruni: "Oak, iron fittings, rows of teeth. Good counter. Bad breath.",
  }),
  receive: {
    async gulden({ actor }) {
      await cutscene(async () => {
        sound("chomp", { at: actors.truhe });
        await actors.truhe.say("*CHOMP*");
        await actor.say("Hey! My gulden!");
        await actors.truhe.say("*ptooey*");
        sound("coin", { at: actor });
        await actors.truhe.say("Sorry. Reflex. Gold makes me hungry. Keep it, your tab can wait. A bit.");
      });
    },
    cheeseSandwich: "'Cheese? I'm a chest, not a mousetrap.'",
    wobbleCube: "'Jelly? I tried jelly once. It wobbled all the way down. Never again.'",
    default: "'Thanks, but I only eat gold. And the occasional tankard.'",
  },
  pickUp: "You don't pick up the landlord. The landlord picks YOU up. Usually by the ankles.",
  open: "'Oi! Hands off my lid!'",
  push: "'Mind the varnish!'",
});

actor("grunzhilde", {
  name: "Granny Grunzhilde",
  costume: "grunzhilde",
  talkColor: "#a8e070",
  size: [24, 40],
  startRoom: "tavern",
  startSpawn: "grunzhilde",
  talkTo: () => dialog.run("grunzhilde"),
  lookAt: byActor({
    elowen: "A half-orc grandmother, knitting a sock the size of a sack. She has arms like barrels.",
    florian: "A veteran camp follower of the old mercenary bands. A lady of the old school. And of the old muscles.",
    bruni: "Granny Grunzhilde. Undefeated at arm wrestling for forty years. Respect.",
  }),
  receive: {
    cheeseSandwich: "'No thank you, dear. My teeth are for show now.'",
    cookie: "'Keep it, handsome. Sugar's bad for the grip.'",
    default: "'Keep your things, dear. Granny has everything she needs. Except an opponent.'",
  },
  pickUp: "She'd pick ME up. And probably knit me into the sock.",
});

dialog("grunzhilde", {
  async intro({ actor }) {
    if (actor.id === "bruni") await actors.grunzhilde.say("Bruni! There's my good girl!");
    else await actors.grunzhilde.say("Hello, dearie. Sit down. Mind the knitting needles.");
  },
  options: [
    {
      id: "knitting", text: "What are you knitting?", once: true,
      async run() {
        await actors.grunzhilde.say("A sock for my grandson. He's an ogre. Big feet, small brain, good heart.");
      },
    },
    {
      id: "past", text: "Were you really with the mercenaries?", once: true,
      async run() {
        await actors.grunzhilde.say("Forty years with the Black Pikes. Cooked, mended, sold pickled herring.",
          "And beat every pikeman at arm wrestling. Twice on Sundays.");
      },
    },
    {
      id: "wrestle", text: "Fancy a round of arm wrestling?", when: () => !vars.armWrestleWon,
      run: (ctx) => armWrestle(ctx),
    },
    {
      id: "again", text: "Another round?", when: () => vars.armWrestleWon,
      async run() { await actors.grunzhilde.say("Not today, dear. My arm needs a rest. And a cup of tea."); },
    },
    { id: "bye", text: "Goodbye, Granny.", exit: true },
  ],
});

/** Only Bruni can win; the others provide comedy. */
async function armWrestle({ actor, end }) {
  const g = actors.grunzhilde;
  await g.say("Ha! A challenger! If you win, you get a gold gulden. If I win, you buy the next round.");
  await cutscene(async () => {
    sound("tableThump", { at: g });
    if (actor.id === "florian") {
      await actor.say("For Aurelia!");
      await actor.say("Oh, look, my reflection in the tankard. That jawline...");
      sound("tableSlam", { at: g });
      await g.say("And down he goes. Pretty boy, weak wrist.");
      await actor.say("I... let you win. Out of chivalry.");
    } else if (actor.id === "elowen") {
      await actor.say("I'll try... eep!");
      sound("tableSlam", { at: g });
      await actor.say("EEEEP!");
      await g.say("Bless you, child. That was the loudest squeak I've heard since the war.");
    } else {
      await actor.say("Liesel, hold my beer. Figuratively.");
      sound("strain", { at: g });
      await wait(1200);
      await g.say("Nnnngh... You've got your granddad's arm, girl...");
      await actor.say("Hrrrrgh!");
      sound("tableSlam", { at: g });
      await g.say("Ha! Well done, Bruni! First time in forty years! Here, as promised.");
      sound("coin", { at: actor });
      actor.give("gulden");
      vars.armWrestleWon = true;
      await actor.say("A gulden. Shiny. Smells of orc. No offence, Granny.");
      await g.say("None taken, dear.");
    }
  });
  if (vars.armWrestleWon) end();
}

dialog("truhe", {
  async intro() {
    sound("creak", { at: actors.truhe });
    await actors.truhe.say("*creak* Welcome to the Greedy Chest. What'll it be?");
  },
  options: [
    {
      id: "beer", text: "A beer, please.",
      async run() {
        await actors.truhe.say("Beer costs money. You have a tab. A long tab. I've started chewing on it.");
      },
    },
    {
      id: "mimic", text: "Aren't you... a mimic?", once: true,
      async run() {
        await actors.truhe.say("Used to be. Sat in dungeons for years, pretending to be treasure.",
          "Then I thought: why pretend to be a chest when you can BE a counter? Regular customers. Warm room.");
      },
    },
    {
      id: "key", text: "Have you heard about the Brewery Key?", when: () => vars.questGiven, once: true,
      async run() {
        await actors.truhe.say("No key, no festival, no thirsty crowds. Terrible for business.",
          "Some gloomy fellow in black was asking about 'good acoustics' last week. Went down Underbrew Lane.");
      },
    },
    {
      id: "money", text: "How can we earn some money?",
      async run() {
        await actors.truhe.say("Granny Grunzhilde over there pays a gold gulden to anyone who beats her at arm wrestling.",
          "Nobody has in forty years. Her wrist is harder than my hinges.");
      },
    },
    {
      id: "pole", text: "Can I poke you with my ten-foot pole?", when: () => active.id === "bruni" && active.has("tenFootPole"), once: true,
      async run() { await actors.truhe.say("Only if you want it back in two pieces."); },
    },
    { id: "bye", text: "See you later.", exit: true },
  ],
});

room("tavern", {
  name: "The Greedy Chest",
  background: "backgrounds/tavern.png",
  music: "tavern",
  ambience: "tavern",

  async ambient() {
    while (true) {
      await wait(rnd(6000, 12000));
      if (actors.truhe.isIn("tavern")) {
        sound("creak", { at: actors.truhe });
        await actors.truhe.say(["*creak*", "*burp*", "*gnash*"][rnd(0, 2)]);
      }
    }
  },

  objects: {
    tankards: {
      name: "tankards",
      lookAt: "A row of pewter tankards. One has teeth marks. Truhe gets peckish.",
      pickUp: byActor({
        bruni: "Empty. That's a crime against dwarvenkind.",
        default: "They're empty. And Truhe is watching. With his whole front.",
      }),
    },
    fireplace: {
      name: "fireplace",
      lookAt: "A crackling fire. In this heat. Truhe says it keeps his wood supple.",
      use: "Warm enough already, thank you.",
    },
    hirelingsNotice: {
      name: "notice",
      lookAt: "'Hirelings wanted. Must bring own torch. Pay: one heller per room, two per trap.'",
      pickUp: byActor({ florian: "We are no hirelings! We are HEROES. Unpaid ones, admittedly.", default: "Let's leave it for real hirelings." }),
    },
    armTable: {
      name: "arm wrestling table",
      lookAt: "A thick oak table with two elbow-shaped dents. Granny's dent is deeper.",
      use: "Talk to Granny first. She's the champion.",
    },
    door: {
      name: "door",
      exit: { to: "marketSquare", spawn: "fromTavern" },
      lookAt: "Back to the market square.",
    },
  },
});
