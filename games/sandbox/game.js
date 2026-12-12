// Sandbox: a two-room mini game that exercises the engine (M4).
game({
  title: "Sandbox",
  startRoom: "street",
  startSpawn: "start",
  party: ["elowen", "florian", "bruni"],
  verbs: {
    give:   { label: "Give", sentence: "Give {0} to {1}", targets: 2 },
    pickUp: { label: "Pick up" },
    use:    { label: "Use", sentence: "Use {0} with {1}", targets: "1or2" },
    open:   { label: "Open" },  lookAt: { label: "Look at" }, push: { label: "Push" },
    close:  { label: "Close" }, talkTo: { label: "Talk to" }, pull: { label: "Pull" },
    walkTo: { label: "Walk to", hidden: true },
  },
  verbGrid: [["give", "pickUp", "use"], ["open", "lookAt", "push"], ["close", "talkTo", "pull"]],
  defaultVerbs: { object: "lookAt", actor: "talkTo", exit: "walkTo", item: "lookAt" },
  talkSpeed: 0.06,
  fallback: {
    talkTo: "It doesn't answer.",
    default: "I don't think that works.",
  },
});
