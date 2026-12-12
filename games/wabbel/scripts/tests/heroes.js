// The heroes look at and talk to each other (and to themselves): every chat opens, offers its hint and ends.
test("heroChats", async (t) => {
  t.as("bruni");
  await t.do("lookAt", "elowen");
  await t.do("lookAt", "florian");
  await t.do("talkTo", "florian");
  t.expect(t.options().includes("hair") && !t.options().includes("aurelia"), "Bruni's own questions for Florian");
  await t.choose("hint");
  await t.choose("hair");
  t.expect(!t.options().includes("hair"), "asked once only");
  await t.choose("bye");
  await t.do("talkTo", "elowen");
  t.expect(t.options().includes("scribbles") && !t.options().includes("poem"), "no poem before the cellar");
  await t.choose("hint");
  await t.choose("bye");

  t.as("elowen");
  await t.do("lookAt", "bruni");
  await t.do("talkTo", "bruni");
  t.expect(t.options().includes("liesel") && !t.options().includes("pole"), "Elowen's own questions for Bruni");
  await t.choose("hint");
  await t.choose("bye");
  await t.do("talkTo", "florian");
  await t.choose("aurelia");
  await t.choose("bye");

  t.as("florian");
  await t.do("lookAt", "elowen");
  await t.do("talkTo", "elowen");
  t.expect(t.options().includes("braver") && !t.options().includes("frost"), "Elowen is not brave yet");
  await t.choose("hint");
  await t.choose("bye");
  await t.do("talkTo", "bruni");
  t.expect(t.options().includes("sandwich"), "Bruni still has her sandwich");
  await t.choose("bye");

  // the active hero on himself (only with a verb selected, see Game::hit_test)
  await t.do("lookAt", "florian");
  await t.do("talkTo", "florian");
  t.expect(t.options().length === 0, "talking to yourself is no dialog");
  await t.do("give", "florian", "pocketMirror");
  t.expect(actors.florian.has("pocketMirror"), "a gift to yourself stays with you");
  await t.do("give", "bruni", "pocketMirror");
  t.expect(actors.bruni.has("pocketMirror"), "a gift to another hero is still handed over");
});
