# Image prompts for “Wabbel Must Go!”

Every generated image of the game is listed here, so that single images can be regenerated on purpose:

```bash
python3 tools/gen_images.py games/wabbel/raw/prompts.md 'backgrounds/tavern*'      # missing ones only
python3 tools/gen_images.py games/wabbel/raw/prompts.md --force 'costumes/elowen/*'  # regenerate
```

Format: `### <path below raw/>` starts an entry; `preamble:` names one of the preambles below, `ref:` lines
(paths below `raw/`) are given to codex as input images (character consistency), the remaining lines are the
subject. Raw images go to `raw/`, `tools/process_wabbel.py` turns them into game assets with `assettool`.

## Preambles

### style
Hand-painted looking pixel art from a classic early-1990s VGA point-and-click adventure game, in the spirit of
Monkey Island 2 and Indiana Jones and the Fate of Atlantis: warm colours, soft gradients, clear readable shapes,
chunky visible pixels, dark (not black) outlines on characters. Setting: a small German Free Imperial City around
1500 (late Gothic and early Renaissance, half-timbering, stepped gables, bull's-eye window panes, tiled stoves,
cross vaults, Landsknecht fashion with slashed colourful doublets and feathered berets), good-natured fantasy
humour. Absolutely no text, letters, numbers, signatures or watermarks anywhere in the image.

### bg
{style} This is a background of an adventure game room, seen from the front at standing height, like a theatre
stage. No people, no characters, no animals. The lowest third of the image is open, empty, walkable floor without
any objects on it, so characters can walk there.

### figure
{style} A single full-body character on a perfectly flat pure magenta background (#FF00FF): no shadow, no floor,
no gradient, no other objects, nothing else magenta-coloured. The whole figure is visible including the feet,
with generous magenta margin around it. Character reference sheet: the same character three times side by side
with equal spacing and the same size, standing relaxed: front view, side view facing right, back view.

### walk
{style} The attached image shows the character design; keep it exactly (colours, clothes, proportions, props).
On a perfectly flat pure magenta background (#FF00FF), no shadow, no floor: a walk cycle of this character in
6 frames side by side in one row, equal spacing, side view facing right, same size and same height in every
frame, whole figure visible including the feet, clear gaps of magenta between the frames.

### sprites
{style} Several separate game sprites side by side in one row on a perfectly flat pure magenta background
(#FF00FF), no shadows, no floor, clear gaps of magenta between them, each fully visible.

## Backgrounds

### backgrounds/marketSquare.png
preamble: bg
Very wide panoramic image, aspect ratio exactly 3:1. The market square of the small Free Imperial City of
Schummerbrück on a sunny summer afternoon. From left to right: at the far left edge the cosy half-timbered tavern
“The Greedy Chest” with an open wooden door and a hanging wrought-iron sign shaped like a treasure chest; the stone
town hall with an arcade and a small bell tower; a wooden notice board on two posts with a few pinned printed
sheets; in the middle a round stone market fountain with a fish statue spouting water; to the right a wooden
pillory on a little platform; then a dark arched gateway in the old town wall with steps leading down (the lane
to the dungeon); then an empty strip of cobbles in front of a house; at the far right edge the bakery, a
half-timbered house with a golden pretzel guild sign and an open door. Stepped gables and half-timbered houses
in the background, blue sky with clouds. Cobblestones cover the lower 40 percent of the image.

### backgrounds/marketSquare_festival.png
preamble: bg
ref: backgrounds/marketSquare.png
Keep the attached image exactly as it is (same composition, same buildings, same positions, same colours), but
decorate it for a beer festival: strings of colourful triangular bunting across the top of the image from
house to house, two wooden festival stalls with striped awnings between the gateway and the bakery, and a big
beer barrel on a trestle in front of the town hall on the left. Still no people.

### backgrounds/tavern.png
preamble: bg
Aspect ratio exactly 2:1. Interior of the cosy, smoky tavern “The Greedy Chest”: dark timber beams, warm candle
and fire light. From left to right: a big stone fireplace with a crackling fire at the left; a sturdy small
wooden table with two stools in front of it (for arm wrestling); a wooden post with a single handwritten paper
notice pinned to it; on the back wall on the right a long wooden shelf full of pewter and clay tankards; in
front of that shelf an empty space where the bar counter would stand; at the far right edge the open entrance
door with daylight. Wooden floor planks in the lower third.

### backgrounds/bakery.png
preamble: bg
Aspect ratio exactly 2:1. Interior of a warm, flour-dusted bakery around 1500. From left to right: at the far
left edge the open wooden door to the street with daylight; on the back wall a big wooden shelf full of loaves,
pretzels and buns; a low wooden sales counter at the back right of centre with a big earthenware bowl of
wobbly bright red liquid jelly standing on it; at the right a big domed brick baking oven with a glowing
fire mouth; in the right foreground a few stacked flour sacks. Terracotta floor tiles in the lower third.

### backgrounds/bakery_bowlEmpty.png
preamble: bg
ref: backgrounds/bakery.png
Keep the attached image exactly as it is (same composition, same positions, same colours); the only change: the
big earthenware bowl on the counter is now empty (no jelly inside).

### backgrounds/dungeonGate.png
preamble: bg
Aspect ratio exactly 2:1. An underground entrance hall below the old town wall with strong perspective: a
gravel path narrowing towards a big dark arched dungeon doorway with an iron portcullis pulled up, in the centre
of the back wall. At the left bottom edge stone stairs leading up and out of the picture. On the left wall a
printed toll schedule poster with a red seal pinned to the stone (no readable text). On the right a small
wooden toll booth like a little customs house with a red-and-white striped barrier pole and an open service
window with a small counter. Torches on the walls, cool bluish shadows. Gravel floor in the lower third.

### backgrounds/dungeonGate_closed.png
preamble: bg
ref: backgrounds/dungeonGate.png
Keep the attached image exactly as it is (same composition, same positions, same colours); the only change: the
service window of the toll booth is closed with a wooden hatch.

### backgrounds/guardRoom.png
preamble: bg
Aspect ratio exactly 2:1. A vaulted dungeon guard room with cross vaults, lit by torches. From left to right:
at the far left edge stone stairs leading up; on the left wall a wooden bracket beam with a big brass bell
hanging from it; a parchment duty roster pinned to the wall (no readable text); in the centre a wooden card
table with scattered playing cards, a stool and an old helmet on it; a heavy iron-bound wooden door in the
back wall right of centre; at the far right edge a rough natural rock passage with a faint green glow coming
out of it. Stone flag floor in the lower third.

### backgrounds/guardRoom_noBell.png
preamble: bg
ref: backgrounds/guardRoom.png
Keep the attached image exactly as it is (same composition, same positions, same colours); the only change: the
brass bell is gone, only the empty wooden bracket beam remains on the wall.

### backgrounds/mushroomGrotto.png
preamble: bg
Aspect ratio exactly 2:1. A magical natural cave full of giant glowing mushrooms in turquoise, violet and
soft green light, dreamy atmosphere. At the far left edge a dark passage back to the dungeon; in the left
foreground a small still pool reflecting the glow; in the centre a cluster of small glowing mushroom caps on the
ground; tiny glowing spores floating in the air in the upper half; on the right a free, open spot of mossy
ground. Soft mossy floor in the lower third.

### backgrounds/wobblyCorridor.png
preamble: bg
Wide image, aspect ratio exactly 5:2. A long dungeon corridor that is suspiciously clean: polished, wet,
glistening stone floor with a slimy sheen, spotless walls. At the far left edge an arched wooden door; a burning
torch in an iron wall holder left of centre; at the far right end an arched opening with stone stairs leading
down into darkness. Stone floor in the lower third.

### backgrounds/brewCellar.png
preamble: bg
Aspect ratio exactly 2:1. A barrel-vaulted brick brewing cellar, lit by a few candles, melancholic and quiet.
At the far left edge stone stairs leading up; left of centre a huge copper brewing kettle; on the right a rack
with seven big wooden festival barrels, sealed with red wax seals; on the floor in the middle a messy pile of
handwritten papers. Stone floor in the lower third.

## Heroes

### ref/elowen.png
preamble: figure
Elowen Tauglanz, a slender shy young elf woman, a wizard journeyman: long straight blond hair, pointed ears,
a light blue hooded robe with a rope belt, soft boots, clutching a thick leather spellbook to her chest.

### ref/florian.png
preamble: figure
Ser Florian Strahlemann, a muscular handsome paladin with stubble and a vain smile: bright yellow slashed
Landsknecht doublet and puffed sleeves over chain mail, a round shield with a golden sun symbol on his back,
a flanged mace at his belt, a yellow beret with a white feather.

### ref/bruni.png
preamble: figure
Brunhild “Bruni” Kupferzopf, a broad, short dwarf woman with a round friendly face, no hat at all, full and
voluminous wavy copper-red hair worn loose over her shoulders and down her back, and a braided red beard, red
clothes, studded leather armour, heavy boots, a big two-handed axe over her shoulder. She is much shorter and
wider than a human.

### costumes/elowen/walk_right.png
preamble: walk
ref: ref/elowen.png
Elowen walks shyly, holding the spellbook to her chest.

### costumes/florian/walk_right.png
preamble: walk
ref: ref/florian.png
Florian strides proudly.

### costumes/bruni/walk_right.png
preamble: walk
ref: ref/bruni.png
Bruni stomps along with the axe over her shoulder.

### portraits/heroes.png
preamble: sprites
ref: ref/elowen.png
ref: ref/florian.png
ref: ref/bruni.png
Three small square head-and-shoulders portraits of the three attached characters, looking at the viewer, each
in its own square frame with a plain dark background: Elowen (left), Florian (middle), Bruni (right).

## NPCs

### ref/mayorPomp.png
preamble: figure
Mayor Pankraz Pomp, a portly, pompous elderly burgher with a big moustache: a long fur-trimmed dark red
Schaube coat, a heavy golden chain of office, a flat black velvet cap, holding a rolled document.

### ref/truhe.png
preamble: figure
Truhe, a mimic who is a tavern bar counter: a long wooden bar counter made of dark oak planks with iron bands,
like a giant treasure chest lying on its side; in its front a wide toothy grinning mouth and two small eyes in
the wood grain, a long pink tongue. Three views: front, side view facing right, back. Wider than tall.

### ref/grunzhilde.png
preamble: figure
Granny Grunzhilde, an old half-orc woman with green-grey skin, small tusks, white hair in a bun, round
spectacles, muscular arms, a patched sutler's dress and apron, knitting needles with red wool in her hands.

### ref/mutterKrume.png
preamble: figure
Mutter Krume, a plump, rosy-cheeked middle-aged baker woman with a white bonnet, a flour-dusted white apron
over a brown dress, rolled-up sleeves, holding a wooden spoon.

### ref/gnatz.png
preamble: figure
Gnatz, a small goblin toll collector with green skin, big ears and a long nose, tiny round spectacles, a
too-large official's coat with brass buttons, a little official cap, a big wooden stamp in his hand. Very small.

### ref/klapperich.png
preamble: figure
Klapperich, a friendly skeleton of an old town guard Landsknecht: faded slashed doublet in red and yellow,
puffed breeches, a beret with a ragged feather, a short Landsknecht sword (Katzbalger) at his hip, standing at
attention holding a halberd.

### ref/sporian.png
preamble: figure
Sporian, a philosophical giant mushroom person: a tall pale stem body with small arms, a big wide warm orange-brown cap
with glowing turquoise spots, sleepy wise eyes and a long white moustache made of fungal threads.

### ref/wabbel.png
preamble: figure
Wabbel, a gelatinous cube: a big perfect cube of glossy translucent pale green jelly, with a friendly shy face
inside (two eyes, small smile), a broom and a bucket floating inside the jelly. Three views: front, side, back.

### ref/wobbleCube.png
preamble: figure
A small wobbly cube of glossy bright red jelly with big sweet eyes and long eyelashes and a shy smile.
Three views: front, side, back.

### ref/mortimer.png
preamble: figure
Mortimer, a skinny gloomy young necromancer apprentice and poet with a pale face, black messy hair, dark
rings under his eyes, a long black scholar's gown, ink-stained fingers, holding a quill and a sheet of paper.

## Items, objects, effects

### items/items.png
preamble: sprites
Inventory icons in a grid of 4 columns and 4 rows (equal cells, magenta between them), drawn big and bold:
row 1: a thick leather spellbook with a blue gem; a flanged iron mace; a small round hand mirror with a golden
frame; a big two-handed dwarven axe.
row 2: a cheese sandwich; a long wooden pole lying diagonally; a shiny gold coin; a printed form sheet with a
small red seal.
row 3: the same form sheet with a huge scrawled signature across the whole sheet; the same form sheet with a
tiny signature in a corner; an empty copper baking mould shaped like a cube; the same copper mould filled with
red liquid.
row 4: a glossy wobbly red jelly cube; a big ornate iron key whose bow is shaped like a beer mug; a heart-shaped
cookie with pink icing; (the last cell stays empty magenta).

### objects/props.png
preamble: sprites
From left to right: a brass bell hanging still (no clapper), the same brass bell swinging to the left, the same
bell hanging still, the same bell swinging to the right; then four frames of a growing cloud of glowing
turquoise spores (small, medium, big, fading).
(Only the spores are used; the swinging bell is made from the background with `assettool swing`.)
