// Guard Room: Klapperich, a skeleton guard waiting 312 years for the end-of-shift bell.

actor("klapperich", {
  name: "Klapperich",
  costume: "klapperich",
  talkColor: "#e8e8d0",
  size: [20, 46],
  startRoom: "guardRoom",
  startSpawn: "atTable",
  talkTo: () => dialog.run("klapperich"),
  lookAt: byActor({
    elowen: "A skeleton in a slashed doublet, puffed breeches and a feathered beret. Very... fashionable. For a skeleton.",
    florian: "An undead guard! I should smite him. But he looks so tired.",
    bruni: "Skeleton. Old city watch, by the sword. Three centuries on one shift. Respect.",
  }),
  receive: {
    cheeseSandwich: "'I have no stomach for it. Literally.'",
    gulden: "'A bribe? I have been on duty for three hundred and twelve years. I am unbribable. And bored.'",
    cookie: "'It would fall straight through. Thank you, though.'",
    default: "'Not on duty, lad. Rules.'",
  },
  pickUp: "He'd come apart. And then complain about it. For centuries.",
  push: "'Hands off the city watch!'",
});

dialog("klapperich", {
  async intro() {
    await actors.klapperich.say("Halt! City Watch of Schummerbrück. State your business.");
  },
  options: [
    {
      id: "door", text: "Let us through that door.", when: () => !vars.klapperichOffDuty,
      async run() {
        await actors.klapperich.say("Passage only with permit Q-17. Or at the end of my shift.",
          "And my shift ends when the bell rings.");
      },
    },
    {
      id: "shift", text: "How long have you been on duty?", once: true,
      async run() {
        await actors.klapperich.say("Three hundred and twelve years, four months and a Tuesday.",
          "I have saved against boredom every single day. Mostly successfully.");
      },
    },
    {
      id: "bell", text: "Why hasn't the bell rung?",
      async run() {
        await actors.klapperich.say("Someone took the clapper. For a 'better sound', they said. Three centuries ago.",
          "Without the bell, no end of shift. Rules are rules.");
      },
    },
    {
      id: "cards", text: "Who are you playing cards with?", once: true,
      async run() {
        await actors.klapperich.say("Myself. I cheat, but I always catch myself.",
          "Used a little cake mould as a dice cup. Borrowed it from the baker. Must return it. Someday.");
      },
    },
    {
      id: "schedule", text: "What's that schedule on the wall?", once: true,
      async run() { await actors.klapperich.say("The Wandering Monster Schedule. Today's monster is on sick leave."); },
    },
    { id: "bye", text: "Carry on, soldier.", exit: true },
  ],
});

room("guardRoom", {
  name: "Guard Room",
  background: "backgrounds/guardRoom.png",
  music: "dungeon",
  ambience: "dripping",

  async ambient() {
    while (true) {
      await wait(rnd(4000, 8000));
      if (actors.klapperich.isIn("guardRoom")) {
        sound("cardShuffle", { at: actors.klapperich });
        await actors.klapperich.play("shuffleCards");
      }
    }
  },

  objects: {
    shiftBell: {
      name: "shift bell",
      state: "silent",
      states: { silent: null, ringing: { anim: "objects/guardRoom/bellRinging.png", frameSize: [48, 46], fps: 12 } },
      lookAt: "A big brass bell engraved “END OF SHIFT”. The clapper is missing.",
      push: byActor({
        bruni: "Can't reach it. And I'm not standing on tiptoe. On principle.",
        default: "It swings without a sound. Without a clapper it's more of a brass hat.",
      }),
      pull: "There's no rope. The rope was 'borrowed' too. This dungeon is a lending library.",
      useWith: {
        async mace({ actor, obj }) {
          await cutscene(async () => {
            await actor.say("Stand back! In the name of Aurelia...");
            await actor.play("swing");
            obj.state = "ringing";
            await sound("bellBong", { at: obj, wait: true });
            music("quittingTime");
            const k = actors.klapperich;
            k.face(actor);
            await k.say("The bell! After three hundred and twelve years!", "QUITTING TIME!");
            await k.say("Off to the festival! First beer in three centuries! Out of my way, lads!");
            await k.walkTo("doorToCorridor");
            sound("doorCreak", { at: k });
            k.leave();
            vars.klapperichOffDuty = true;
            rooms.guardRoom.objects.cubeMould.visible = true;
            obj.state = "silent";
            await actor.say("Another soul set free. All in a day's work.");
            music("dungeon");
          });
        },
        liesel: "Liesel is for chopping. Not for ding-donging.",
        tenFootPole: "I tap it with the pole. 'Tonk'. Not loud enough. Needs something heavy and holy.",
        spellbook: "A spell won't do. It needs a good, solid, righteous whack.",
        default: "That's not heavy enough to make a proper 'BONG'.",
      },
    },
    cardTable: {
      name: "card table",
      lookAt: () => vars.klapperichOffDuty
        ? "An abandoned card table. Under the cards sits a cube-shaped cake mould."
        : "Klapperich is playing cards against himself. And losing.",
      pickUp: "The table stays. The cards are marked anyway.",
    },
    cubeMould: {
      name: "cube mould",
      visible: false,
      states: { onTable: "objects/guardRoom/cubeMould.png" }, state: "onTable",
      lookAt: "A cube-shaped cake mould. Klapperich's dice cup.",
      async pickUp({ actor, obj }) {
        obj.visible = false;
        sound("pickUp", { at: actor });
        actor.give("cubeMould");
        await actor.say("A cube mould. Mother Krume will be pleased.");
      },
    },
    monsterSchedule: {
      name: "Wandering Monster Schedule",
      lookAt: () => showText("Wandering Monster Schedule",
        "MON  Giant rat (reserve: two giant rats)\nTUE  Orc patrol (if not on strike)\n" +
        "WED  Gelatinous cube (cleaning day)\nTHU  Ghost (night shift only)\n" +
        "FRI  Mimic (moved to the tavern, position vacant)\nSAT/SUN  Wandering monsters' day off\n\n" +
        "Please sign in and out. Do not eat the adventurers before 10 o'clock."),
      pickUp: "It's bureaucracy. It's nailed to the wall with bureaucracy.",
    },
    doorToCorridor: {
      name: "heavy door",
      exit: { to: "wobblyCorridor", spawn: "fromGuardRoom" },
      lookAt: "A heavy oak door, banded with iron.",
      async walkTo({ proceed }) {
        if (!vars.klapperichOffDuty) return actors.klapperich.say("Halt! Passage only with permit Q-17!");
        sound("doorCreak");
        return proceed();
      },
      open: async ({ proceed }) => {
        if (!vars.klapperichOffDuty) return actors.klapperich.say("Hands off that door! Permit Q-17!");
        return proceed();
      },
    },
    grottoPassage: {
      name: "glowing passage",
      exit: { to: "mushroomGrotto", spawn: "fromGuardRoom" },
      lookAt: "A low passage. A soft green glow, and a smell of mushrooms and deep thoughts.",
    },
    stairsUp: {
      name: "stairs up",
      exit: { to: "dungeonGate", spawn: "fromGuardRoom" },
      lookAt: "Back up to the gate. Gnatz is probably still stamping.",
    },
  },
});
