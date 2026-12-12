// The party: Elowen, Ser Florian and Bruni. Every hero answers every verb in her
// or his own voice, at least two variants each. Looking at another hero tells what the one looking
// thinks of the other; talking to one opens a short chat with a hint for the next step. With a verb
// selected, the active hero can also look at, talk to or give things to herself or himself.

/** Giving something to yourself gets a line; giving it to another hero is the engine's handover. */
function selfGive(id, line) {
  return { default: (ctx) => (ctx.actor.id === id ? line : ctx.proceed()) };
}

/** Lines about Elowen: one once Sporian has given her courage, others (in turn) before. */
function braveOr(brave, before) {
  return before.map((line) => () => (vars.elowenBrave ? brave : line));
}

actor("elowen", {
  name: "Elowen",
  costume: "elowen",
  talkColor: "#a8dcff",
  walkSpeed: 52,
  size: [16, 42],
  portrait: "portraits/elowen.png",
  footsteps: "steps/soft",
  startItems: ["spellbook"],
  talkTo: byActor({
    elowen: ["Come on, Elowen. You can do this. ...Can you? Sorry.",
      "I'm talking to myself again. At least I'm a good listener."],
    default: () => dialog.run("withElowen"),
  }),
  receive: selfGive("elowen", "Here you go, Elowen. Oh, thank you! ...I really need to stop doing that."),
  lookAt: byActor({
    elowen: ["That's me. Journeywoman of magic. Examination technically passed.",
      "My robe has an ink stain. And a tea stain. And a stain I can't explain."],
    florian: braveOr("Look at her! Chin up, spellbook open. I may have inspired that. Mostly through my posture.", [
      "Mistress Elowen, scholar of the arcane. She apologised to a chair this morning. The chair seemed moved.",
      "One day she'll believe in herself the way I believe in myself. Half as much would do.",
    ]),
    bruni: braveOr("Still a twig. But a twig with a backbone now.", [
      "Elowen. Twig with a spellbook. Says sorry when you step on her foot.",
      "Writes poems in the margins of her spellbook. Thinks nobody knows. Everybody knows.",
    ]),
  }),
  fallback: {
    lookAt: ["I don't know what to make of it. Sorry.", "It looks... very much like itself."],
    pickUp: ["I'd better not. It might belong to someone.", "My hands are full. With nerves, mostly."],
    use: ["I don't know how. There's no chapter on that.", "Maybe if I read the manual. Is there a manual?"],
    open: ["It doesn't open. Or I'm doing it wrong. Probably that.", "Nope. Sorry. Sorry."],
    close: ["It's as closed as it gets, I think.", "I'd rather not close anything I didn't open."],
    push: ["I pushed. Gently. Nothing happened. Sorry.", "I'm more of a pull person. Theoretically."],
    pull: ["It won't budge. I'm not very strong. Physically.", "I pulled. It didn't notice."],
    talkTo: ["Um. Hello? ...It doesn't talk back. That's almost a relief.", "Hello again. Still not talking? Fair."],
    give: ["I don't think they want that.", "That would be awkward for both of us."],
    default: "I'm sorry, I don't think that works.",
  },
});

actor("florian", {
  name: "Ser Florian",
  costume: "florian",
  talkColor: "#ffd84a",
  walkSpeed: 56,
  size: [20, 48],
  portrait: "portraits/florian.png",
  footsteps: "steps/chain",
  startItems: ["mace", "pocketMirror"],
  talkTo: byActor({
    florian: ["Florian, old friend, you look marvellous. Thank you, Florian. No, thank YOU.",
      "I would give myself a rousing speech, but I've heard it. Wonderful speech."],
    default: () => dialog.run("withFlorian"),
  }),
  receive: selfGive("florian", "A gift for the most deserving person I know. For me? You shouldn't have!"),
  lookAt: byActor({
    florian: ["Ah. The finest sight in Schummerbrück. Aurelia was in a generous mood that day.",
      "Chain mail polished, smile polished, conscience polished. Lawful Good from head to toe."],
    elowen: ["Ser Florian. He's kind to everyone, even to doors. He also checks his hair in every puddle. Every single one.",
      "He's humming a hymn to Aurelia. Off-key. Very sincerely off-key."],
    bruni: ["Florian. Heart of gold. Head of... also gold. Mostly hair.",
      "If he ever loses that mirror, we'll have to carry him home."],
  }),
  fallback: {
    lookAt: ["Hmm. Not as impressive as my reflection.", "I have seen it. It has been seen. By me."],
    pickUp: ["A paladin does not loot. He... borrows heroically. Not this, though.", "Aurelia frowns upon that."],
    use: ["I shall use my judgement instead. Lawful Good, you know.", "I cannot see how. And I see everything."],
    open: ["It resists my noble efforts.", "Even a paladin's charm cannot open that."],
    close: ["It's already closed. As is my case.", "Closed. Like a sermon. Firmly."],
    push: ["I push only for justice.", "I gave it a righteous shove. Nothing."],
    pull: ["Pulling is beneath my station.", "I pulled. It didn't come. Unlike my admirers."],
    talkTo: ["It does not answer. Perhaps it is intimidated.", "Silence. The sign of a good listener."],
    give: ["They are not worthy. Or I'm not. One of us.", "A generous offer. Declined, apparently."],
    default: "That would not be Lawful Good.",
  },
});

actor("bruni", {
  name: "Bruni",
  costume: "bruni",
  talkColor: "#ff8a5c",
  walkSpeed: 50,
  size: [22, 34],
  portrait: "portraits/bruni.png",
  footsteps: "steps/boots",
  startItems: ["liesel", "cheeseSandwich", "tenFootPole"],
  talkTo: byActor({
    bruni: ["Talking to myself. Only one in this party who talks sense.",
      "Me: Beer? Also me: Beer."],
    default: () => dialog.run("withBruni"),
  }),
  receive: selfGive("bruni", "Moved it from my left pocket to my right. Feels richer already."),
  lookAt: byActor({
    bruni: ["Brunhild Copperbraid. Dwarf by profession. Hat's gone, hair's free, beard's braided. All in order.",
      "Liesel's sharp, boots are muddy, backpack's full. Ready for anything. Except paperwork."],
    elowen: ["Bruni. She once carried me across a river without asking. I apologised the whole way. She didn't mind.",
      "Her hair is wonderful. Like a sunset that decided to curl. I should write that down. No. Yes."],
    florian: ["Bruni Copperbraid! Strong arm, stout heart, and lately a truly magnificent head of hair. Second only to mine.",
      "She calls Liesel her better half. I have never seen her hold hands with anyone else."],
  }),
  fallback: {
    lookAt: ["Yep. That's a thing.", "Seen better. Seen worse. Mostly better."],
    pickUp: ["That stays where it is.", "Won't fit in my backpack. And I've got a big backpack."],
    use: ["Nothing comes to mind. Except axe.", "Can't use that. Liesel could, but she won't."],
    open: ["Doesn't open. I could make it open. With Liesel.", "Nope. Locked, stuck or stubborn."],
    close: ["Closed enough.", "I'll close it when I'm done not using it."],
    push: ["I could. But why would I?", "Pushed it. It's still there. Typical."],
    pull: ["Pulling is for oxen. And for elves with stage fright.", "Pulled. Nothing. My beard's more impressive."],
    talkTo: ["I'm not talking to that.", "Talking to things. Next I'll start writing on paper."],
    give: ["Nope. That's mine.", "Dwarves don't give. Dwarves lend. With interest."],
    default: "Nope.",
  },
});

// ----- chats between the heroes ------------------------------------------------------------------

/** Where the party stands in the story, for the heroes' hints. */
function nextStep() {
  const anyone = (item) => party.some((p) => p.has(item));
  if (!vars.questGiven) return "mayor";
  if (!vars.admitted) return !vars.tollPaid && !anyone("gulden") ? "gulden" : "waiver";
  if (!vars.klapperichOffDuty) return "bell";
  if (!vars.wabbelGone) {
    if (!vars.krumeGotMould) return "jelly";
    return vars.elowenBrave ? "wabbel" : "brave";
  }
  if (!vars.mortimerFriend) return "mortimer";
  return vars.gameWon ? "done" : "key";
}

const HINTS = {
  elowen: {
    mayor: "The mayor wanted to see us, I think. About a job. And our tab. Mostly the tab.",
    gulden: "We need a gold gulden for the toll. We have... no gulden. Bruni is good at winning things. With her arms.",
    waiver: "The goblin wants his form signed. Properly. I could sign it. I have very small handwriting.",
    bell: "The skeleton is waiting for his quitting bell. It has no clapper. Something heavy might do instead. Something with a head on a stick.",
    jelly: "Mutter Krume's jelly won't set without her cube mould. She lent it to someone rattly. For card games.",
    brave: "I could freeze the jelly. If I weren't so nervous. Maybe the mushroom in the grotto knows a cure for nerves.",
    wabbel: "The caretaker is lonely. Maybe he needs someone... like him. Wobbly. Cube-shaped. A bit cold.",
    mortimer: "The poor man in the cellar only wants someone to listen to his poems. I know how that feels. Sort of. A lot.",
    key: "We have the key! We should bring it to the mayor before something else happens. Something always happens.",
    done: "We did it. I still can't quite believe it. Sorry. I mean: hooray!",
  },
  florian: {
    mayor: "The mayor awaits! A man of office, of chain, of fur. He has a quest for us, I can feel it in my jawline.",
    gulden: "The goblin demands gold. We have none. But Granny Grunzhilde wagers a gulden on arm wrestling. A task for a strong arm. Bruni's, ideally.",
    waiver: "That form needs a signature. I signed it. Apparently an autograph across the whole page is 'invalid'. Philistine.",
    bell: "The good skeleton longs for his quitting bell! A bell without a clapper is but a hat for a tower. It needs a firm, righteous touch.",
    jelly: "Mutter Krume, dear woman, cannot set her jelly without her mould. Some rattling fellow borrowed it. For cards! Tsk.",
    brave: "Our Elowen needs courage. I offered her mine, but she says it's too loud. The wise mushroom may help.",
    wabbel: "The caretaker is lonely. A heart, even a gelatinous one, longs for a kindred soul. Something small, wobbly and cube-shaped.",
    mortimer: "The necromancer craves an audience. I have preached to stones. I shall survive a poem. Probably.",
    key: "The key! To the mayor, my friends, and to glory! And to beer.",
    done: "Victory! Aurelia smiles upon us. So do I. Look.",
  },
  bruni: {
    mayor: "Mayor's got a job. We've got a tab. Go talk to him.",
    gulden: "Need a gulden. Granny Grunzhilde bets one on arm wrestling. Leave her to me.",
    waiver: "Form needs a signature. Don't look at me. I only write in stone.",
    bell: "Skeleton wants his bell rung. Bell's got no clapper. Shiny's got a mace. Just saying.",
    jelly: "Baker's jelly's runny. Needs her cube mould. Bet the skeleton plays cards with it.",
    brave: "Elowen could freeze that jelly if she'd stop shaking. The talky mushroom might help. Mushrooms are calming. Some of them.",
    wabbel: "Big wobbly cube's lonely. Make him a little wobbly cube. Easy. If you're a wizard.",
    mortimer: "Poet in the cellar's got our key. Wants someone to listen. I'd rather fight. Can't, though. Too sad.",
    key: "Got the key. Bring it to the mayor. Then beer.",
    done: "Done. Beer now.",
  },
};

/** The option every chat has: ask the other hero what to do next. */
function hintOption(id, text) {
  return {
    id: "hint", text,
    async run() { await actors[id].say(HINTS[id][nextStep()]); },
  };
}

/** Only when this hero is the one asking. */
const asks = (id) => ({ actor }) => actor.id === id;

dialog("withElowen", {
  async intro({ actor }) {
    const e = actors.elowen;
    e.face(actor);
    if (actor.id === "florian") await e.say("Oh! Ser Florian. Did I do something? Sorry. Whatever it was.");
    else await e.say("Bruni! Hello. I wasn't writing anything. Hello.");
  },
  options: [
    hintOption("elowen", byActor({ florian: "What does the scholarly mind advise, my lady?", bruni: "Got a plan, Elowen?" })),
    {
      id: "braver", text: "You're braver than you think, you know.", once: true,
      when: (ctx) => asks("florian")(ctx) && !vars.elowenBrave,
      async run({ actor }) {
        await actors.elowen.say("That's kind. But my spells go wrong when people watch. Which is always.");
        await actor.say("Then I shall look away. Heroically.");
      },
    },
    {
      id: "frost", text: "That frost spell! Magnificent!", once: true,
      when: (ctx) => asks("florian")(ctx) && vars.elowenBrave,
      async run({ actor }) {
        await actors.elowen.say("Sporian said fear is only excitement that forgot to breathe. So now I breathe. A lot.");
        await actor.say("Breathing. I do it constantly. I never knew it was a spell.");
      },
    },
    {
      id: "scribbles", text: "What do you keep scribbling in that book?", once: true, when: asks("bruni"),
      async run({ actor }) {
        const e = actors.elowen;
        await e.say("Spell notes! Footnotes. Formulae. ...Rhyming formulae.");
        await actor.say("Read me one.");
        await e.say("Absolutely not. Maybe later. Never. Maybe.");
      },
    },
    {
      id: "poem", text: "That poem in the cellar. Not bad.", once: true,
      when: (ctx) => asks("bruni")(ctx) && vars.mortimerFriend,
      async run({ actor }) {
        await actors.elowen.say("You heard it? You all heard it. Oh no.");
        await actor.say("Made a necromancer cry. Liesel's never managed that.");
      },
    },
    {
      id: "magicUser", text: "So you're a Magic-User.", once: true, when: asks("bruni"),
      async run({ actor }) {
        const e = actors.elowen;
        await e.say("Please don't call it that. It sounds as if I use magic like a spoon.");
        await actor.say("I'm a Dwarf. It's a job. Says so on my papers.");
        await e.say("Your papers are carved in stone, Bruni.");
        await actor.say("Proper papers.");
      },
    },
    { id: "bye", text: byActor({ florian: "Carry on, my lady.", bruni: "Right. Carry on." }), exit: true },
  ],
});

dialog("withFlorian", {
  async intro({ actor }) {
    const f = actors.florian;
    f.face(actor);
    if (actor.id === "elowen") await f.say("Elowen! Fear not, whatever it is, I shall protect you. What is it?");
    else await f.say("Bruni! Comrade-in-arms! Comrade-in-axe!");
  },
  options: [
    hintOption("florian", byActor({ elowen: "Ser Florian, do you know what we should do next?", bruni: "So. What now, shiny?" })),
    {
      id: "aurelia", text: "Do you really believe in Aurelia? All of it?", once: true, when: asks("elowen"),
      async run({ actor }) {
        const f = actors.florian;
        await f.say("With all my heart. She gives her light to everyone, even to those who can't afford a Sunbrief.",
          "Especially to those. The Sunbrief merchants don't care for that part.");
        await actor.say("That's... actually beautiful.");
        await f.say("As am I. But thank you.");
      },
    },
    {
      id: "mirror", text: "Why do you look into that mirror so often?", once: true, when: asks("elowen"),
      async run({ actor }) {
        await actors.florian.say("A paladin must be presentable. Evil may strike at any moment.",
          "Would you want to be smitten by a man with spinach in his teeth?");
        await actor.say("I... never thought of it like that.");
        await actors.florian.say("Few do.");
      },
    },
    {
      id: "hair", text: "Notice anything different about me?", once: true, when: asks("bruni"),
      async run({ actor }) {
        const f = actors.florian;
        await f.say("You... polished Liesel?");
        await actor.say("The hat's gone, shiny. That's hair.");
        await f.say("Of course! Magnificent! The light of Aurelia positively dances on it.", "...Do you think mine needs a trim?");
        await actor.say("Yours is fine.");
        await f.say("Fine?! FINE?!");
      },
    },
    {
      id: "wrestling", text: "About that arm wrestling with Granny...", once: true,
      when: (ctx) => asks("bruni")(ctx) && vars.armWrestleWon,
      async run({ actor }) {
        await actors.florian.say("I let her win. Chivalry.");
        await actor.say("You were looking at yourself in the tankard.");
        await actors.florian.say("Chivalry towards myself, then.");
      },
    },
    { id: "bye", text: byActor({ elowen: "Thank you, Ser Florian.", bruni: "Right. Back to work." }), exit: true },
  ],
});

dialog("withBruni", {
  async intro({ actor }) {
    const b = actors.bruni;
    b.face(actor);
    if (actor.id === "elowen") await b.say("Elowen. What's up? Need something carried?");
    else await b.say("Shiny. Speak.");
  },
  options: [
    hintOption("bruni", byActor({ elowen: "Bruni, what do you think we should do?", florian: "Wise daughter of the mountain, your counsel!" })),
    {
      id: "liesel", text: "Why is your axe called Liesel?", once: true, when: asks("elowen"),
      async run({ actor }) {
        const b = actors.bruni;
        await b.say("After my gran. Same temper. Same edge.");
        await actor.say("Your grandmother had an edge?");
        await b.say("Sharpest tongue in the Iron Hills. Liesel's nicer.");
      },
    },
    {
      id: "dwarf", text: "Is 'Dwarf' really a profession?", once: true, when: asks("elowen"),
      async run() {
        await actors.bruni.say("Course. It's in the book. Fighter, Magic-User, Dwarf.",
          "Twelve years of training. Being short was the easy part.");
      },
    },
    {
      id: "pole", text: "Why do you carry a ten-foot pole?", once: true, when: asks("florian"),
      async run({ actor }) {
        const b = actors.bruni;
        await b.say("For touching things I'd rather not touch.");
        await actor.say("Such as?");
        await b.say("Chests. Doors. Paladins who ask too many questions.");
      },
    },
    {
      id: "sandwich", text: "Is that still the cheese sandwich in your pack?", once: true,
      when: (ctx) => asks("florian")(ctx) && actors.bruni.has("cheeseSandwich"),
      async run({ actor }) {
        const b = actors.bruni;
        await b.say("Emergency rations.");
        await actor.say("It has been in there since spring.");
        await b.say("It's been an emergency since spring.");
      },
    },
    { id: "bye", text: byActor({ elowen: "Thanks, Bruni.", florian: "Onward, then!" }), exit: true },
  ],
});
