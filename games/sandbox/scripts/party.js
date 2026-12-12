actor("elowen", {
  name: "Elowen", costume: "elowen", talkColor: "#a0d8ff", size: [16, 40],
  startItems: ["spellbook", "gulden"],
  fallback: { pickUp: ["I'd rather not.", "Really, I'd rather not."] },
});
actor("florian", {
  name: "Ser Florian", talkColor: "#ffe080", size: [20, 46], startItems: ["mace"],
  fallback: { default: "A paladin does not do such things." },
});
actor("bruni", {
  name: "Bruni", costume: "bruni", talkColor: "#ff9070", size: [22, 34], startItems: ["tenFootPole"],
  fallback: { default: "Nope." },
});

item("spellbook", { name: "spellbook", lookAt: "My spellbook. Chapter one: Not Panicking." });
item("gulden", { name: "gulden", lookAt: "A gold gulden. Smells faintly of orc." });
item("mace", { name: "mace", lookAt: "Sturdy, reliable, blessed." });
item("tenFootPole", { name: "ten-foot pole", lookAt: "Exactly ten feet. Bruni measured." });
item("key", { name: "tiny key", lookAt: "A tiny brass key." });
item("cookie", {
  name: "cookie",
  lookAt: byActor({ bruni: "Mine.", default: "A cookie. It is warm, somehow." }),
  use: async ({ actor }) => {
    actor.take("cookie");
    await actor.say("Mmmh.");
  },
});
