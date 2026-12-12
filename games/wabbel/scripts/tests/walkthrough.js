// The complete solution, plus the most important gags along the way.
test("walkthrough", async (t) => {
  t.as("bruni");

  // 1. Market Square: the notice and the quest
  await t.do("lookAt", "noticeBoard");
  await t.do("talkTo", "mayorPomp");
  await t.choose("quest");
  await t.choose("ticket");
  await t.choose("bye");
  t.expect(vars.questGiven, "Pomp gave us the quest");
  await t.shot("market");

  // 2. Tavern: Truhe's hint, arm wrestling (only Bruni wins)
  await t.goTo("tavern");
  await t.do("talkTo", "truhe");
  await t.choose("money");
  await t.choose("bye");
  t.as("florian");
  await t.do("talkTo", "grunzhilde");
  await t.choose("wrestle");
  t.expect(!actors.florian.has("gulden"), "Florian loses (mirror in the tankard)");
  await t.choose("bye");
  t.as("elowen");
  await t.do("talkTo", "grunzhilde");
  await t.choose("wrestle");
  await t.choose("bye");
  t.as("bruni");
  await t.do("talkTo", "grunzhilde");
  await t.choose("wrestle");
  t.expect(actors.bruni.has("gulden"), "Bruni wins a gulden");
  await t.do("give", "truhe", "gulden");
  t.expect(actors.bruni.has("gulden"), "Truhe spits the gulden out again");
  await t.shot("tavern");

  // 3. Bakery: the jelly problem, a cookie for Florian
  await t.goTo("marketSquare");
  await t.goTo("bakery");
  t.as("florian");
  await t.do("talkTo", "mutterKrume");
  await t.choose("jelly");
  await t.choose("mould");
  await t.choose("charm");
  await t.choose("bye");
  t.expect(actors.florian.has("cookie"), "Florian got a cookie");
  await t.shot("bakery");

  // 4. Dungeon Gate: toll and waiver in triplicate
  await t.goTo("marketSquare");
  await t.goTo("dungeonGate");
  t.as("elowen");
  await t.do("talkTo", "gnatz");
  await t.choose("enter");
  await t.choose("bye");
  t.expect(actors.elowen.has("waiver"), "Gnatz handed out form 7-B");
  await t.do("give", "florian", "waiver");
  t.as("florian");
  await t.do("use", "waiver");
  t.expect(items.waiver.state === "autographed", "Florian signs with a giant autograph");
  await t.do("give", "gnatz", "waiver");
  t.expect(items.waiver.state === "blank", "invalid – a fresh form");
  t.as("bruni");
  await t.do("give", "gnatz", "gulden");
  t.expect(vars.tollPaid && !vars.admitted, "toll paid, waiver still missing");
  t.as("florian");
  await t.do("give", "elowen", "waiver");
  t.as("bruni");
  await t.do("use", "waiver").catch(() => {});      // Bruni doesn't have it: nothing happens
  t.as("elowen");
  await t.do("use", "waiver");
  t.expect(items.waiver.state === "signed", "Elowen signs, very small");
  await t.do("give", "gnatz", "waiver");
  t.expect(vars.admitted, "admission granted");
  t.expect(rooms.dungeonGate.objects.tollBooth.state === "closed", "the hatch is closed");
  await t.shot("gate");

  // 5. Guard Room: the bell without a clapper
  await t.goTo("guardRoom");
  t.as("bruni");
  await t.do("talkTo", "klapperich");
  await t.choose("door");
  await t.choose("bell");
  await t.choose("bye");
  await t.do("walkTo", "doorToCorridor");
  t.expect(here.id === "guardRoom", "Klapperich blocks the door");
  await t.do("use", "shiftBell", "liesel");
  t.as("florian");
  await t.do("use", "shiftBell", "mace");
  t.expect(vars.klapperichOffDuty, "quitting time for Klapperich");
  t.expect(actors.klapperich.room === null, "Klapperich left");
  t.as("elowen");
  await t.do("pickUp", "cubeMould");
  t.expect(actors.elowen.has("cubeMould"), "the cube mould");
  await t.shot("guardRoom");

  // 6. Mushroom Grotto: courage for Elowen
  await t.goTo("mushroomGrotto");
  t.as("bruni");
  await t.do("talkTo", "sporian");
  t.as("elowen");
  await t.do("talkTo", "sporian");
  t.expect(vars.elowenBrave, "Elowen is brave now");
  await t.shot("grotto");

  // 7. Wobbly Corridor: Wabbel blocks the way
  await t.goTo("guardRoom");
  await t.goTo("wobblyCorridor");
  t.as("florian");
  await t.do("push", "wabbel");
  t.as("bruni");
  await t.do("use", "wabbel", "liesel");
  await t.do("give", "wabbel", "cheeseSandwich");
  t.expect(!actors.bruni.has("cheeseSandwich"), "the sandwich is gone, Wabbel still lonely");
  await t.do("talkTo", "wabbel");
  await t.choose("lonely");
  await t.choose("bye");
  await t.do("walkTo", "stairsDown");
  t.expect(here.id === "wobblyCorridor", "Wabbel blocks the stairs");
  await t.shot("corridor");

  // 8. Bakery: jelly in the mould, frozen into a wobble cube
  await t.goTo("guardRoom");
  await t.goTo("dungeonGate");
  await t.goTo("marketSquare");
  await t.goTo("bakery");
  t.as("elowen");
  await t.do("give", "mutterKrume", "cubeMould");
  t.expect(actors.elowen.has("liquidJelly"), "liquid jelly in the mould");
  t.expect(rooms.bakery.objects.jellyBowl.state === "empty", "the bowl is empty");
  await t.do("use", "liquidJelly", "spellbook");
  await t.choose("frost");
  await t.settle();
  t.expect(actors.elowen.has("wobbleCube"), "a wobble cube!");

  // 9. Wobbly Corridor: love at first wobble
  await t.goTo("marketSquare");
  await t.goTo("dungeonGate");
  await t.goTo("guardRoom");
  await t.goTo("wobblyCorridor");
  await t.do("give", "wabbel", "wobbleCube");
  t.expect(vars.wabbelGone, "Wabbel wobbled off with the cube");
  t.expect(here.walkArea("beyond").enabled, "the corridor is open");

  // 10. Brew Cellar: Mortimer and the poems
  await t.goTo("brewCellar");
  t.as("bruni");
  await t.do("talkTo", "mortimer");
  await t.choose("key");
  await t.choose("threaten");
  await t.choose("poem");
  t.expect(t.options().indexOf("ownPoem") < 0, "only Elowen can answer with a poem");
  await t.choose("something");
  await t.choose("bye");
  t.as("elowen");
  await t.do("talkTo", "mortimer");
  await t.choose("ownPoem");
  t.expect(actors.elowen.has("breweryKey"), "Mortimer returns the Brewery Key");
  await t.shot("cellar");

  // 11. Market Square: the Beer Festival
  await t.goTo("wobblyCorridor");
  await t.goTo("guardRoom");
  await t.goTo("dungeonGate");
  await t.goTo("marketSquare");
  await t.do("give", "mayorPomp", "breweryKey");
  t.expect(vars.festival && vars.gameWon, "the festival is saved");
  t.expect(actors.klapperich.isIn("marketSquare") && actors.wabbel.isIn("marketSquare"), "everyone celebrates");
  await t.shot("finale");
});
