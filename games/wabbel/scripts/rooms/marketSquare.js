// Market Square of Schummerbrück: Mayor Pomp, the notice board, the fountain – and the finale.

actor("mayorPomp", {
  name: "Mayor Pomp",
  costume: "mayorPomp",
  talkColor: "#e0a0ff",
  size: [24, 46],
  startRoom: "marketSquare",
  startSpawn: "pomp",
  talkTo: () => dialog.run("mayorPomp"),
  lookAt: byActor({
    elowen: "Mayor Pankraz Pomp. Fur-trimmed robe, heavy chain of office, heavier opinions.",
    florian: "The mayor. A man of stature. Not as much as mine, but considerable.",
    bruni: "The mayor. His chain alone weighs more than Liesel.",
  }),
  receive: {
    breweryKey: (ctx) => finale(ctx),
    gulden: "'A donation to the city? How civic! But keep it, keep it. You still owe the tavern.'",
    cookie: "'I'm on a diet. Since 1490. Thank you, Ser Fabian.'",
    cheeseSandwich: "'Cheese! At a time like this? ...Is that mountain cheese? No. Duty first.'",
    wobbleCube: "'A jelly? For the festival buffet? Splendid! ...No, keep it. It is looking at me.'",
    default: "'Very kind, very kind. But what Schummerbrück needs is a key.'",
  },
  pickUp: "He is the mayor. He is not portable.",
  push: "You don't push a mayor. Mayors push you. Into committees.",
});

dialog("mayorPomp", {
  async intro({ actor }) {
    const wrong = { elowen: "Elvira", florian: "Ser Flavian", bruni: "Brunhilde" }[actor.id] || "my friend";
    await actors.mayorPomp.say(`Ah! ${wrong}! Heroes of the realm! Or at least of the tavern.`);
  },
  options: [
    {
      id: "quest", text: "Is something wrong, Mayor?", once: true,
      async run() {
        const p = actors.mayorPomp;
        await p.say("Wrong? Catastrophic! The Brewery Key has vanished!",
          "By the Schummerbrück Brewing Ordinance: no key, no barrel. No barrel, no festival.",
          "And the festival is in three days!");
        await p.say("The old brewing cellar lies deep beneath the town, past the Underbrew Dungeon.",
          "Find the key, and the city will forget your little debt at the tavern.");
        vars.questGiven = true;
      },
    },
    {
      id: "ticket", text: "How do we get into the dungeon?", when: () => vars.questGiven,
      async run() {
        await actors.mayorPomp.say("Through the Dungeon Gate, down Underbrew Lane.",
          "Mind you, there is a toll. The goblin at the gate is very... thorough.",
          "Admission only with a ticket. And a form. And probably another form.");
      },
    },
    {
      id: "festival", text: "Tell us about the Beer Festival.", once: true,
      async run() {
        await actors.mayorPomp.say("Seven barrels! A dance! A speech by me! A second speech by me!",
          "It is the highlight of the year. Some say the speech is the highlight.", "I say that.");
      },
    },
    {
      id: "name",
      text: byActor({ elowen: "Um... my name is Elowen, actually.", florian: "It is FLORIAN. Ser Florian.", bruni: "Bruni. B-R-U-N-I." }),
      once: true,
      async run({ actor }) {
        await actors.mayorPomp.say(`Of course, of course. ${{ elowen: "Eleonore", florian: "Ser Florentine", bruni: "Brunnhilda" }[actor.id]}. Never forget a face.`);
      },
    },
    {
      id: "class", text: "We are Lawful Good, you know.", when: () => active.id === "florian", once: true,
      async run() { await actors.mayorPomp.say("Lawful is good. Lawful with a key is better."); },
    },
    { id: "bye", text: "We'll be on our way.", exit: true },
  ],
  async outro() {
    await actors.mayorPomp.say("Godspeed! And remember: the city counts on you. The tavern counts too. Daily.");
  },
});

/** Give breweryKey to Pomp: the Beer Festival (finale). */
async function finale({ actor }) {
  await cutscene(async () => {
    const p = actors.mayorPomp;
    actor.take("breweryKey");
    sound("fanfare");
    await p.say("The key! The Brewery Key! Citizens of Schummerbrück – THE FESTIVAL IS SAVED!");
    music("festival", { fade: 1 });
    vars.festival = true;
    const sq = rooms.marketSquare.objects;
    for (const o of ["bunting", "stalls", "beerBarrel"]) sq[o].visible = true;
    // the whole cast comes to the party
    actors.klapperich.place("marketSquare", "fest1");
    actors.wabbel.place("marketSquare", "fest2");
    actors.wobbleCubeNpc.place("marketSquare", "fest3");
    actors.mortimer.place("marketSquare", "fest4");
    actors.grunzhilde.place("marketSquare", "fest5");
    actors.mutterKrume.place("marketSquare", "fest6");
    sound("crowdCheer");
    await wait(800);
    await actors.klapperich.say("A beer! My first in three hundred and twelve years!");
    sound("beerSplash", { at: actors.klapperich });
    await actors.klapperich.say("...It runs straight through my ribs. Worth it.");
    await actors.wabbel.say("Shall we sway, my dear?");
    await actors.wobbleCubeNpc.say("*wobble*");
    await actors.mortimer.say("An ode! 'O cerevisia, liquor aureus, fluis per costas Klapperichi...'");
    await actors.grunzhilde.say("Good girl, Bruni! Arm wrestling at the barrel, later!");
    await actors.mutterKrume.say("Cookies for everyone! Especially for Ser Florian!");
    await p.say("Citizens! Before the first barrel is tapped, a few words...");
    await p.say("When I was elected, in the year of the great turnip...",
      "...and that is why the Brewing Ordinance, paragraph forty-two...",
      "...not to mention the toll reform of last spring...");
    await actors.bruni.say("Is he still talking?");
    await actors.elowen.say("I think he started a second speech inside the first one.");
    await actors.florian.say("A fine speech. Almost as fine as mine would be.");
    await p.say("...and so, without further ado – O'ZAPFT IS!");
    sound("barrelTap");
    await message("And so the Beer Festival of Schummerbrück was saved.");
    vars.gameWon = true;
    music("credits", { fade: 1 });
    await credits(
      "# Wabbel Must Go!", "", "a Gaukler adventure", "", "",
      "# Starring", "Elowen Tauglanz, Magic-User (technically passed)",
      "Ser Florian Strahlemann, Lawful Good", "Brunhild 'Bruni' Kupferzopf and Liesel", "",
      "# Also starring", "Mayor Pankraz Pomp", "Truhe, the innkeeper", "Granny Grunzhilde",
      "Mother Krume", "Gnatz, toll collector", "Klapperich, off duty", "Sporian", "Wabbel, caretaker",
      "and the Wobble Cube", "Mortimerus Tenebricus, poet", "", "",
      "# Thank you for playing!", "", "No caretakers were harmed.", "One was very happy.",
    );
    music("festival", { fade: 1 });
  });
}

room("marketSquare", {
  name: "Market Square",
  background: "backgrounds/marketSquare.png",
  music: "town",
  ambience: "market",

  objects: {
    noticeBoard: {
      name: "notice board",
      lookAt: () => showText("Notice Board",
        "BY ORDER OF THE COUNCIL\n" +
        "Schummerbrück Brewing Ordinance, §1: The Beer Festival shall be opened with the Brewery Key. " +
        "No key, no barrel. No barrel, no festival.\n\n" +
        "HIRELINGS WANTED. Must bring own torch.\n\n" +
        "LOST: one Brewery Key, large, ornate. Finder will be thanked in a speech.\n\n" +
        "Sunbriefs available at the cathedral. Three days off purgatory, one heller."),
      pickUp: "The council would fine me. In triplicate.",
      push: "It's nailed down. Like most rules in this town.",
    },
    fountain: {
      name: "fountain",
      lookAt: byActor({
        elowen: "The market fountain. A stone fish spits water. It looks as surprised as I usually feel.",
        florian: "A fine fountain. The water reflects me beautifully.",
        bruni: "Decent stonework. The fish's face is wrong, though. Fish don't look that smug.",
      }),
      use: byActor({
        bruni: "I don't drink water. Water's for washing axes.",
        florian: "I check my reflection. Flawless. Thank you, fountain.",
        default: "I take a sip. Tastes of copper coins and wishes.",
      }),
      pickUp: "Even Bruni can't lift a fountain. ...Don't tell her I said that.",
      push: "It doesn't move. It's been here since before the walls.",
    },
    pillory: {
      name: "pillory",
      lookAt: "The town pillory. Currently empty. A sign says 'Reserved for persons who skip the speech'.",
      use: byActor({
        florian: "A paladin in the pillory? Unthinkable. Also bad for the neck.",
        default: "I'd rather not try it on.",
      }),
      open: "It's open. Waiting. Patiently.",
    },
    townHall: {
      name: "town hall",
      lookAt: "The town hall, with stepped gables and the council bell. The council has been in session since 1487.",
      open: "The door is locked. A note: 'In session. Do not disturb. Do not ring.'",
      push: "Locked. And heavy. Like the minutes.",
    },
    bunting: {
      name: "bunting", visible: false, states: { up: "objects/marketSquare/bunting.png" }, state: "up",
      lookAt: "Colourful pennants everywhere. Schummerbrück is celebrating!",
    },
    stalls: {
      name: "festival stalls", visible: false, states: { up: "objects/marketSquare/stalls.png" }, state: "up",
      lookAt: "Pretzels, sausages, candied almonds. And Mother Krume's cookie stand.",
    },
    beerBarrel: {
      name: "festival barrel", visible: false, states: { up: "objects/marketSquare/beerBarrel.png" }, state: "up",
      lookAt: "The first barrel. Freshly tapped with the Brewery Key. It smells like victory.",
      use: byActor({ bruni: "Already had three. Professionally.", default: "Cheers!" }),
    },
    tavernDoor: {
      name: "tavern \"The Greedy Chest\"",
      exit: { to: "tavern", spawn: "fromMarket" },
      lookAt: "The Greedy Chest. Best beer in town, worst landlord. Well. The landlord IS the counter.",
    },
    bakeryDoor: {
      name: "bakery",
      exit: { to: "bakery", spawn: "fromMarket" },
      lookAt: "Mother Krume's bakery. It smells of fresh bread and slightly desperate sugar.",
    },
    underbrewLane: {
      name: "Underbrew Lane",
      exit: { to: "dungeonGate", spawn: "fromMarket" },
      lookAt: "A narrow lane winding down, under the town wall. A sign: 'TO THE DUNGEON. TOLL AHEAD.'",
    },
  },
});
