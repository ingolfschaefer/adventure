dialog("shopkeeper", {
  async intro() {
    await actors.shopkeeper.say("Welcome! Buy something.");
  },
  options: [
    { id: "sell", text: "What do you sell?", async run() { await actors.shopkeeper.say("A tiny key. One gulden."); } },
    {
      id: "weather", once: true,
      text: byActor({ bruni: "Nice weather for a smash.", default: "Nice weather today." }),
      async run() { await actors.shopkeeper.say("Is it? I never leave the shop."); },
    },
    { id: "deal", text: "About that key...", when: () => active.has("gulden"), goto: "shopkeeperDeal" },
    { id: "bye", text: "Bye.", exit: true },
  ],
});

dialog("shopkeeperDeal", {
  async enter() {
    await actors.shopkeeper.say("Yes?");
  },
  options: [
    { id: "haggle", text: "Half a gulden?", once: true, async run() { await actors.shopkeeper.say("No."); } },
    { id: "back", text: "Never mind.", goto: "shopkeeper" },
  ],
});

actor("shopkeeper", {
  name: "shopkeeper", talkColor: "#c0ffc0", startRoom: "shop", startPos: [250, 120],
  talkTo: () => dialog.run("shopkeeper"),
  receive: {
    async gulden({ actor }) {
      actor.take("gulden");
      actor.give("key");
      await actors.shopkeeper.say("Pleasure doing business.");
    },
    default: "No thanks.",
  },
});

room("shop", {
  name: "Sandbox Shop",
  music: "shop",
  ambience: null,
  async ambient() {
    for (;;) {
      await wait(rnd(4000, 8000));
      await actors.shopkeeper.say("Hmm hmm hmm.");
    }
  },
  objects: {
    counter: { name: "counter", lookAt: "Polished by generations of elbows." },
    door: { name: "door", exit: { to: "street", spawn: "shopDoor" } },
  },
});
