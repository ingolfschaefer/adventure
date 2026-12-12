// Dungeon Gate: Gnatz the goblin toll collector, forms in triplicate.

actor("gnatz", {
  name: "Gnatz",
  costume: "gnatz",
  talkColor: "#c0e040",
  size: [16, 26],
  startRoom: "dungeonGate",
  startSpawn: "gnatz",
  talkTo: () => dialog.run("gnatz"),
  lookAt: byActor({
    elowen: "A goblin in a tiny official cap, surrounded by stamps. He looks happier than anyone I've ever met.",
    florian: "A goblin! ...With a ledger. I'm not sure whether to smite him or fill out something.",
    bruni: "Goblin. Toll collector. Two of my least favourite things in one small package.",
  }),
  receive: {
    async gulden({ actor }) {
      if (vars.tollPaid) return actors.gnatz.say("Already paid! I have the receipt. I have three receipts.");
      actor.take("gulden");
      sound("coin", { at: actors.gnatz });
      vars.tollPaid = true;
      await actors.gnatz.say("One gold gulden, received! Now the waiver, properly signed.");
      await checkAdmission();
    },
    async waiver({ actor, item }) {
      const g = actors.gnatz;
      if (item.state === "blank") return g.say("It's not signed! A blank waiver waives nothing!");
      if (item.state === "autographed") {
        sound("paperRip", { at: g });
        await g.say("What is THIS? Autographs all over the declaration field! INVALID!", "Here. A fresh form. Sign it. Small.");
        item.state = "blank";
        return;
      }
      actor.take("waiver");
      sound("stamp", { at: g });
      vars.waiverFiled = true;
      await g.say("Signed, thrice, in the designated fields. Beautiful. I might cry.");
      if (!vars.tollPaid) await g.say("Now the toll: one gold gulden.");
      await checkAdmission();
    },
    cookie: "'Bribery! Form 12-C, attempted bribery, needs a witness and a stamp. ...Is it chocolate?'",
    cheeseSandwich: "'Food is not legal tender. Not even cheese. Especially not cheese.'",
    default: "'That is not a gulden and not a waiver. Next!'",
  },
  pickUp: "He'd file a complaint. In triplicate.",
});

/** Gulden + signed waiver → admission. */
async function checkAdmission() {
  if (!vars.tollPaid || !vars.waiverFiled || vars.admitted) return;
  await cutscene(async () => {
    const g = actors.gnatz;
    await g.say("Toll paid. Waiver filed. All in order! Stamp...");
    for (let i = 0; i < 3; i++) {
      sound("stamp", { at: g });
      await wait(300);
    }
    await g.say("...stamp, stamp! Admission granted! Enjoy the Underbrew Dungeon.", "Please do not feed the caretaker.");
    sound("hatchClose", { at: g });
    rooms.dungeonGate.objects.tollBooth.state = "closed";
    g.leave();
    vars.admitted = true;
  });
}

dialog("gnatz", {
  async intro() {
    await actors.gnatz.say("Halt! Toll station of the Underbrew Dungeon, under the privilege of the Free Imperial City!");
  },
  options: [
    {
      id: "enter", text: "We'd like to enter the dungeon.", when: () => !vars.admitted,
      async run({ actor }) {
        const g = actors.gnatz;
        await g.say("Admission is one gold gulden per party. Plus the toll waiver. In triplicate.");
        const hasForm = party.some((p) => p.has("waiver")) || vars.waiverFiled;
        if (!hasForm) {
          await g.say("Here is form 7-B. Freshly printed! Smell that ink. Mmh.");
          sound("paper", { at: actor });
          actor.give("waiver");
        }
      },
    },
    {
      id: "waiverWhy", text: "Why do we need to waive anything?", once: true,
      async run() {
        await actors.gnatz.say("In case you are dissolved, digested, frightened, or bored to death by poetry.",
          "Standard clauses. Very modern. Printed, not copied by hand!");
      },
    },
    {
      id: "printing", text: "You like printed forms, huh?", once: true, when: () => dialog.used("gnatz", "waiverWhy"),
      async run() {
        await actors.gnatz.say("Like them? The printing press is the greatest invention since the stamp!",
          "Forms for everyone! Identical! Infinite! *sigh* What a time to be alive.");
      },
    },
    {
      id: "monsters", text: "What monsters are down there?", once: true,
      async run() {
        await actors.gnatz.say("A skeleton guard, a fungus that thinks, and Wabbel, the caretaker.",
          "Wabbel is a gelatinous cube. Very tidy. Blocks the whole corridor. Nobody gets past.",
          "Oh, and someone gloomy moved into the brew cellar. Didn't pay the toll. I'm drafting a form.");
      },
    },
    {
      id: "lawful", text: "I am Lawful Good. Surely that counts as a ticket?", when: () => active.id === "florian", once: true,
      async run() { await actors.gnatz.say("Lawful? Then you will love the forms."); },
    },
    {
      id: "stone", text: "Can I sign in stone instead?", when: () => active.id === "bruni", once: true,
      async run() { await actors.gnatz.say("Form 7-B in stone? Do you know how hard it is to file a boulder?"); },
    },
    { id: "bye", text: "Goodbye.", exit: true },
  ],
});

room("dungeonGate", {
  name: "Dungeon Gate",
  background: "backgrounds/dungeonGate.png",
  music: "bureaucrats",
  ambience: "wind",

  objects: {
    tollBooth: {
      name: "toll booth",
      state: "open",
      states: { open: null, closed: "objects/dungeonGate/hatchClosed.png" },
      lookAt: ({ obj }) => obj.state === "open"
        ? "A tiny wooden booth with a hatch. Stamps hang inside like weapons in an armoury."
        : "The hatch is shut. A sign: 'CLOSED FOR STAMPING'.",
      open: ({ obj }) => obj.state === "closed"
        ? "Locked from the inside. I can hear happy stamping."
        : "It's open. Gnatz is in it. Using it.",
      talkTo: ({ obj }) => obj.state === "closed"
        ? "A muffled voice: 'CLOSED! Office hours are over. Come back next century!'"
        : "Better talk to the goblin, not to his booth.",
    },
    tollSchedule: {
      name: "toll schedule",
      lookAt: () => showText("Toll Schedule",
        "UNDERBREW DUNGEON – TOLLS AND FEES\n" +
        "Adventuring party: 1 gulden\nSingle adventurer: 1 gulden (no discounts)\n" +
        "Hirelings: 2 heller, must bring own torch\nWandering monsters: free\n" +
        "Waiver form 7-B mandatory. In triplicate."),
    },
    dungeonEntrance: {
      name: "dungeon entrance",
      exit: { to: "guardRoom", spawn: "fromGate" },
      lookAt: "Stone steps leading into darkness. It smells of damp, old beer and floor polish.",
      async walkTo({ proceed }) {
        if (!vars.admitted) return actors.gnatz.say("HALT! Not without a ticket! And a waiver!");
        return proceed();
      },
    },
    stairsUp: {
      name: "Underbrew Lane",
      exit: { to: "marketSquare", spawn: "fromGate" },
      lookAt: "Back up to the market square.",
    },
  },
});
