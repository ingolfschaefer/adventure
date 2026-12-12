// Brew Cellar: Mortimerus Tenebricus, necromancer apprentice and poet, "borrowed" the Brewery Key.

actor("mortimer", {
  name: "Mortimer",
  costume: "mortimer",
  talkColor: "#b0a0ff",
  size: [18, 46],
  startRoom: "brewCellar",
  startSpawn: "mortimer",
  talkTo: () => dialog.run("mortimer"),
  lookAt: byActor({
    elowen: "A young man in a black scholar's gown, ink on his fingers, gloom on his face. He's holding a quill like a dagger.",
    florian: "A necromancer! Well, a necromancer's apprentice. Well, a former one. He looks like he needs a hug.",
    bruni: "Skinny. Gloomy. Bad posture. Writes things. Tell-tale signs of a poet.",
  }),
  receive: {
    cheeseSandwich: "'Food? I live on despair and the occasional turnip.'",
    cookie: "'A heart. How cruel. My heart is a cold stone in a dark well.'",
    gulden: "'Gold cannot buy the key. Only... appreciation.'",
    default: "'Spare me your trinkets. What I need is... an audience.'",
  },
  useWith: {
    mace: "'Violence! The last refuge of the unpoetic!'",
    liesel: "'Put that axe away! I faint at the sight of sharp edges. And blunt ones.'",
  },
  pickUp: "He'd write an elegy about it. Forty stanzas.",
});

dialog("mortimer", {
  async intro() {
    const m = actors.mortimer;
    if (vars.mortimerFriend) return m.say("My friends! My audience! My critics!");
    await m.say("Who dares disturb Mortimerus Tenebricus, Master of the Dark Arts?!", "...Oh. Hello. Sorry. Come in. Mind the barrels.");
  },
  options: [
    {
      id: "key", text: "Give back the Brewery Key!", when: () => !vars.mortimerFriend,
      async run() {
        await actors.mortimer.say("I only BORROWED it! The brew cellar has such wonderful acoustics.",
          "Listen: ECHO... echo... echo... Divine. Perfect for my readings.");
      },
    },
    {
      id: "threaten",
      text: byActor({
        bruni: "Hand it over, or Liesel joins the conversation.",
        florian: "Surrender, necromancer! In the name of Aurelia!",
        elowen: "Um. Please give it back? Or... or else? Sorry.",
      }),
      when: () => !vars.mortimerFriend,
      async run({ actor }) {
        const m = actors.mortimer;
        if (actor.id === "florian") {
          await m.say("I'm only an apprentice! A dropout, even! You can't smite a dropout. It's just sad.");
          await actor.say("...He has a point. Smiting him would be sad.");
        } else if (actor.id === "bruni") {
          await m.say("Rise, my undead servants! Defend your master!");
          sound("bones", { at: m });
          await m.say("...", "Rise? Please?", "They never listen to me. Not even the dead.");
          await actor.say("I'm not chopping someone that pathetic. Liesel has standards.");
        } else {
          await m.say("Or else what?");
          await actor.say("Or else... I'll be very disappointed?");
          await m.say("Oh no. Not that. ...No, actually, I'm used to it.");
        }
      },
    },
    {
      id: "why", text: "What are you doing down here?", once: true,
      async run() {
        await actors.mortimer.say("I was a student of necromancy at the university. Mortimer Finster, failed exam.",
          "So I became Mortimerus Tenebricus. Poet. Latin. Verses.",
          "But nobody listens. Nobody ever listens. So I came down here, where at least the echo does.");
      },
    },
    {
      id: "poem", text: "Would you read us one of your poems?", when: () => !vars.heardPoem,
      async run({ actor }) {
        const m = actors.mortimer;
        await m.say("You... you want to HEAR one? Really? Ahem.");
        music("portative");
        await m.say("'O Cellarium, umbra mea,", "fermentatio est tristitia,", "et ego sum... sum... sum... (echo)",
          "...lacrima in barrello, solus, solus, solus...'");
        await m.say("It's called 'Lament of the Lonely Barrel'. Part one of nineteen.");
        vars.heardPoem = true;
        if (actor.id === "bruni") await actor.say("I understood 'barrel'. Good bit.");
        if (actor.id === "florian") await actor.say("Bravo! Er. Bravissimo. I think?");
        if (actor.id === "elowen") await actor.say("That was... honest. Sad and honest. I liked it.");
        music("cellar");
      },
    },
    {
      id: "something", text: "That was... something.", when: () => vars.heardPoem && active.id !== "elowen", once: true,
      async run() { await actors.mortimer.say("Something! Nobody has ever called my poetry 'something' before!", "...Still. You don't really understand, do you?"); },
    },
    {
      id: "ownPoem", text: "I... I write poems too.", when: () => vars.heardPoem && !vars.mortimerFriend && active.id === "elowen",
      async run({ actor, end }) { await elowenReads(actor); end(); },
    },
    {
      id: "festival", text: "Come to the festival, Mortimer!", when: () => vars.mortimerFriend, once: true,
      async run() { await actors.mortimer.say("A real audience? With beer? I'll bring all nineteen parts!"); },
    },
    { id: "bye", text: "We'll leave you to your echo.", exit: true },
  ],
});

async function elowenReads(actor) {
  await cutscene(async () => {
    const m = actors.mortimer;
    await m.say("You? A fellow poet? Read! Please!");
    await actor.say("I've never read one aloud. Not to anyone. Breathe... in... out...");
    await actor.say("'Moonlit turnip in the field,", "you are round and you don't yield.",
      "Nobody sees you, nobody knows –", "and still, at night, the turnip grows.'");
    await wait(800);
    await m.say("...", "That was... beautiful.", "*sniff* The turnip. It is all of us.");
    await m.say("Nobody has ever shared a poem with me. Here. The key. I only borrowed it, I promise.");
    sound("keyJingle", { at: actor });
    actor.give("breweryKey");
    vars.mortimerFriend = true;
    await actor.say("Thank you, Mortimer. Come to the Beer Festival! You can read there. To a real audience.");
    await m.say("A real audience... with a real echo of laughter! I'll be there!");
  });
}

room("brewCellar", {
  name: "Brew Cellar",
  background: "backgrounds/brewCellar.png",
  music: "cellar",
  ambience: "cellarEcho",

  objects: {
    barrels: {
      name: "barrels",
      lookAt: byActor({
        bruni: "Festival barrels. Seven. Full. Sealed. I could weep.",
        default: "Seven big barrels for the festival. Sealed with the city seal.",
      }),
      open: "Sealed by the Brewing Ordinance. Only the Brewery Key opens the festival.",
      push: byActor({ bruni: "Full ones. Lovely and heavy.", default: "They're full. And heavy. And holy, to some people." }),
    },
    brewKettle: {
      name: "brew kettle",
      lookAt: "A huge copper kettle. Mortimer's poems are stacked inside it. It's warmer than his audience.",
      use: "It's cold. The brewers are on holiday until the festival.",
    },
    poems: {
      name: "pile of poems",
      lookAt: () => showText("Lament of the Lonely Barrel (Part 7)",
        "O barrelle, barrelle, cur tam solus es?\nNemo te bibit, nemo te amat.\n" +
        "Echo respondet: 'at... at... at...'\n\n(The margin notes say: 'needs more echo'.)"),
      pickUp: "He'd notice. He counts them. All four thousand.",
    },
    stairsUp: {
      name: "stairs up",
      exit: { to: "wobblyCorridor", spawn: "fromCellar" },
      lookAt: "Back up to the corridor.",
    },
  },
});
