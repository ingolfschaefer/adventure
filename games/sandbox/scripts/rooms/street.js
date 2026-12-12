room("street", {
  name: "Sandbox Street",
  music: "street",
  ambience: "street",
  async enter({ from }) {
    if (!from) await active.say("What a lovely test street.");
  },
  objects: {
    sign: {
      name: "sign",
      lookAt: ["It says: SHOP.", "Still says SHOP.", "It keeps saying SHOP."],
    },
    barrel: {
      name: "barrel",
      state: "full",
      states: { full: "objects/barrel.png", empty: "objects/barrelEmpty.png" },
      lookAt: ({ obj }) => (obj.state === "full" ? "A barrel with a tiny lock." : "An empty barrel."),
      open: "It's locked. With a tiny lock.",
      useWith: {
        async key({ actor, obj }) {
          await cutscene(async () => {
            actor.take("key");
            obj.state = "empty";
            await sound("click", { at: obj, wait: true });
            await actor.say("Click!");
            actor.give("cookie");
            vars.won = true;
            await message("You found the cookie!");
          });
        },
        mace: "Florian would never smash a barrel. Probably.",
      },
    },
    shopDoor: { name: "shop door", exit: { to: "shop", spawn: "door" } },
    eastExit: {
      name: "to the east",
      exit: { to: "shop", spawn: "door" },
      walkTo: "The east is closed for renovation.",
    },
  },
});
