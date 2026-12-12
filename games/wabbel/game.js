// Wabbel Must Go! – a short comedy adventure for the Gaukler engine.
game({
  title: "Wabbel Must Go!",
  startRoom: "marketSquare",
  startSpawn: "start",
  party: ["elowen", "florian", "bruni"],
  activeActor: "bruni",
  verbs: {
    give:   { label: "Give",    sentence: "Give {0} to {1}", targets: 2 },
    pickUp: { label: "Pick up" },
    use:    { label: "Use",     sentence: "Use {0} with {1}", targets: "1or2" },
    open:   { label: "Open" },    lookAt: { label: "Look at" },  push: { label: "Push" },
    close:  { label: "Close" },   talkTo: { label: "Talk to" },  pull: { label: "Pull" },
    walkTo: { label: "Walk to", hidden: true },
  },
  verbGrid: [["give", "pickUp", "use"], ["open", "lookAt", "push"], ["close", "talkTo", "pull"]],
  defaultVerbs: { object: "lookAt", actor: "talkTo", exit: "walkTo", item: "lookAt" },
  theme: { verb: "#5c8a3c", verbHover: "#b5e35a", sentence: "#ffffff", inventoryBg: "#1a1020" },
  talkSpeed: 0.06,
  // last resort when neither the object nor the hero has an answer
  fallback: {
    lookAt: "Nothing special.",
    talkTo: ["It doesn't answer.", "Still nothing. Rude."],
    default: "That doesn't work.",
  },
});
