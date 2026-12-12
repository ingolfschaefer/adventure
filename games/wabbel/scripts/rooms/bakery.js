// Mother Krume's bakery: jelly that won't set and a missing cube mould.

actor("mutterKrume", {
  name: "Mother Krume",
  costume: "mutterKrume",
  talkColor: "#ffc0c0",
  size: [26, 42],
  startRoom: "bakery",
  startSpawn: "krume",
  talkTo: () => dialog.run("mutterKrume"),
  lookAt: byActor({
    elowen: "Mother Krume, the baker. Flour up to her elbows, kindness up to her ears.",
    florian: "A woman of fine taste. She keeps looking at me. I understand completely.",
    bruni: "The baker. Feeds everyone. Best person in town, probably.",
  }),
  receive: {
    async cubeMould({ actor }) {
      await cutscene(async () => {
        const k = actors.mutterKrume;
        await k.say("My cube mould! You found it! That rattly fellow never brought it back.");
        actor.take("cubeMould");
        vars.krumeGotMould = true;
        await k.say("Let me fill it with my jelly. It still won't set in this heat, mind you.");
        sound("pour", { at: k });
        rooms.bakery.objects.jellyBowl.state = "empty";
        await wait(600);
        actor.give("liquidJelly");
        await k.say("There. A cube of jelly. Well, a cube-shaped puddle. If only something were cold enough...");
      });
    },
    cheeseSandwich: "'Cheese on rye! A classic. Keep it, dear, I've got a whole bakery.'",
    gulden: "'Put that away! In my bakery, heroes eat for free.'",
    cookie: "'Oh no, Ser Florian, that one's for you. I baked it... specially.'",
    liquidJelly: "'Keep it, keep it. It's for your... whatever it's for.'",
    wobbleCube: "'You got it to set! How? ...Magic? Oh, that's cheating. Brilliant cheating.'",
    default: "'Oh, that's sweet of you, but I don't need that.'",
  },
  pickUp: "She'd feed me until I couldn't move. Then pick ME up.",
});

dialog("mutterKrume", {
  async intro({ actor }) {
    if (actor.id === "florian") await actors.mutterKrume.say("Ser Florian! *blush* What can I do for you?");
    else await actors.mutterKrume.say("Hello, dears! You look hungry. Everybody looks hungry to me.");
  },
  options: [
    {
      id: "jelly", text: "What's in that bowl?", once: true,
      async run() {
        await actors.mutterKrume.say("My famous jelly for the festival. But it won't set in this summer heat!",
          "And my cube mould has vanished. The jelly cubes were the talk of the town.");
      },
    },
    {
      id: "mould", text: "Where's your cube mould?", when: () => dialog.used("mutterKrume", "jelly") && !vars.krumeGotMould,
      async run() {
        await actors.mutterKrume.say("I lent it to some rattly fellow for his card games. Bony chap, very polite.",
          "He used it to shake the dice. Never brought it back.");
      },
    },
    {
      id: "charm", text: "My lady, your buns are legendary.", when: () => active.id === "florian" && !vars.cookieGiven,
      async run({ actor }) {
        const k = actors.mutterKrume;
        await k.say("Oh, Ser Florian! You flatterer! Here – a cookie. Heart-shaped. Don't tell anyone.");
        sound("paperBag", { at: actor });
        actor.give("cookie");
        vars.cookieGiven = true;
      },
    },
    {
      id: "charmOther", text: "Do you have anything to eat?", when: () => active.id !== "florian",
      async run() {
        await actors.mutterKrume.say("For you? Hmm. I'm saving the cookies for... special customers.",
          "Ask your handsome paladin to come by.");
      },
    },
    {
      id: "key", text: "Do you know anything about the Brewery Key?", when: () => vars.questGiven, once: true,
      async run() {
        await actors.mutterKrume.say("Only that without a festival, I'll be stuck with four hundred pretzels.");
      },
    },
    { id: "bye", text: "Goodbye!", exit: true },
  ],
});

room("bakery", {
  name: "Bakery",
  background: "backgrounds/bakery.png",
  music: "town",
  ambience: "oven",

  objects: {
    jellyBowl: {
      name: "jelly bowl",
      state: "full",
      states: { full: "objects/bakery/bowlFull.png", empty: "objects/bakery/bowlEmpty.png" },
      lookAt: ({ obj }) => obj.state === "full"
        ? "A big bowl of green jelly. It sloshes. It's supposed to wobble."
        : "Empty. Mother Krume poured everything into the mould.",
      pickUp: "Mother Krume would never forgive me.",
      use: byActor({ bruni: "I'm not eating unset jelly. I have standards. Low ones, but still.", default: "It's still liquid." }),
    },
    oven: {
      name: "oven",
      lookAt: "A huge brick oven. It's hotter than the sun in here.",
      open: "Whoosh. Hot. Closing it again. Eyebrows still there? Yes.",
      use: "It's baking. Don't disturb the oven, it's concentrating.",
    },
    breadShelf: {
      name: "bread shelf",
      lookAt: "Rye, spelt, pretzels for the festival. Four hundred of them.",
      pickUp: byActor({ bruni: "...Tempting. But I'm a dwarf of honour.", default: "Stealing bread from Mother Krume? Never." }),
    },
    flourSacks: {
      name: "flour sacks",
      lookAt: "Sacks of flour. One has a little Elowen-shaped dent. She fell over earlier.",
      push: byActor({ bruni: "Heavy. I like heavy.", default: "Puff. Now I'm floury." }),
    },
    door: {
      name: "door",
      exit: { to: "marketSquare", spawn: "fromBakery" },
      lookAt: "Back to the market.",
    },
  },
});
