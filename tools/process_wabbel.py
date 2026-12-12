#!/usr/bin/env python3
"""Turns the raw codex images of “Wabbel Must Go!” into game assets (see tools/README.md).

usage: python3 tools/process_wabbel.py [--only bg|costumes|items|objects|portraits]

All assettool calls for the game live here, so every asset can be rebuilt from games/wabbel/raw/.
Rectangles are room coordinates measured on the processed backgrounds (same as rooms/*.room.json).
"""

import json
import os
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RAW = os.path.join(ROOT, "games/wabbel/raw")
ASSETS = os.path.join(ROOT, "games/wabbel/assets")
TOOL = os.path.join(ROOT, "target/release/assettool")
TMP = tempfile.mkdtemp(prefix="wabbel-assets-")

BACKGROUNDS = {
    "marketSquare": "480x160", "tavern": "320x160", "bakery": "320x160", "dungeonGate": "320x160",
    "guardRoom": "320x160", "mushroomGrotto": "320x160", "wobblyCorridor": "400x160", "brewCellar": "320x160",
}

# id: height of the figure at scale 1.0
HEROES = {"florian": 48, "elowen": 44, "bruni": 36}
NPCS = {
    "mayorPomp": 46, "truhe": 34, "grunzhilde": 40, "mutterKrume": 42, "gnatz": 26, "klapperich": 46,
    "sporian": 58, "wabbel": 56, "wobbleCube": 22, "mortimer": 46,
}

ITEMS = [  # cells of raw/items/items.png (4x4 grid, row-major)
    "spellbook", "mace", "pocketMirror", "liesel",
    "cheeseSandwich", "tenFootPole", "gulden", "waiver",
    "waiverAutograph", "waiverSigned", "cubeMould", "liquidJelly",
    "wobbleCube", "breweryKey", "cookie",
]


def at(*args):
    r = subprocess.run([TOOL, *map(str, args)], capture_output=True, text=True)
    if r.returncode != 0:
        sys.exit(f"assettool {' '.join(map(str, args))}\n{r.stdout}{r.stderr}")
    return r.stdout


def raw(p):
    return os.path.join(RAW, p)


def asset(p):
    out = os.path.join(ASSETS, p)
    os.makedirs(os.path.dirname(out), exist_ok=True)
    return out


def bg_of(name, variant=None):
    """Processed background (or a state variant of it) at room size."""
    src = f"backgrounds/{name}_{variant}.png" if variant else f"backgrounds/{name}.png"
    out = asset(f"backgrounds/{name}.png") if not variant else os.path.join(TMP, f"{name}_{variant}.png")
    if not variant or not os.path.exists(out):
        at("bg", raw(src), out, "--size", BACKGROUNDS[name], "--sharpen", "0.4")
    return out


def rect(x, y, w, h):
    return f"{x},{y},{w},{h}"


def backgrounds():
    for name in BACKGROUNDS:
        bg_of(name)
    # the fountain basin in front of actors (walk-behind layer, baseline 124)
    at("cutout", bg_of("marketSquare"), asset("objects/marketSquare/fountainFront.png"),
       "--rect", rect(188, 96, 74, 30),
       "--poly", "188,99,206,97,246,97,262,100,262,114,256,121,226,125,194,121,188,114")


# figures shrink content-adaptively (Kopf et al.): faces, outlines and patterns keep their pixels
SCALE = ["--scale", "kopf"]


def costume(cid, height, walk):
    out = asset(f"costumes/{cid}")
    at("sheet", raw(f"ref/{cid}.png"), out, "--frames", 3, "--height", height, "--name", "poses", *SCALE)
    poses = json.load(open(os.path.join(out, "poses.json")))
    p = poses["animations"]["poses"]
    anims = {}
    for i, d in enumerate(["front", "right", "back"]):
        anims[f"stand_{d}"] = {"sheet": "poses.png", "frameSize": p["frameSize"], "frames": [i]}
    if walk and os.path.exists(raw(f"costumes/{cid}/walk_right.png")):
        at("sheet", raw(f"costumes/{cid}/walk_right.png"), out, "--frames", 6, "--height", height,
           "--name", "walk_right", "--events", "1:step,4:step", *SCALE)
        w = json.load(open(os.path.join(out, "walk_right.json")))
        anim = w["animations"]["walk_right"]
        anim["anchor"] = w["anchor"]
        anims["walk_right"] = anim
    for f in ["poses.json", "walk_right.json"]:
        if os.path.exists(os.path.join(out, f)):
            os.remove(os.path.join(out, f))
    doc = {"anchor": poses["anchor"], "fps": 8, "animations": anims}
    with open(os.path.join(out, "costume.json"), "w") as fh:
        json.dump(doc, fh, indent=2)
        fh.write("\n")


def costumes():
    for cid, h in HEROES.items():
        costume(cid, h, walk=True)
    for cid, h in NPCS.items():
        costume(cid, h, walk=False)


def items():
    for i, name in enumerate(ITEMS):
        at("icon", raw("items/items.png"), asset(f"items/{name}.png"), "--grid", "4x4", "--cell", i, "--size", 30)


def portraits():
    for i, name in enumerate(["elowen", "florian", "bruni"]):
        at("bg", raw("portraits/heroes.png"), asset(f"portraits/{name}.png"), "--grid", "3x1", "--cell", i,
           "--size", "24x20", "--trim", "--inset", 0.06, "--anchor-y", 0.25, "--sharpen", 0.3)


def objects():
    # Market Square, festival decorations (cut from the festival variant)
    fest = bg_of("marketSquare", "festival")
    plain = ["--diff", bg_of("marketSquare")]
    at("cutout", fest, asset("objects/marketSquare/bunting.png"), "--rect", rect(0, 0, 480, 34), *plain)
    at("cutout", fest, asset("objects/marketSquare/stalls.png"), "--rect", rect(352, 74, 82, 48), *plain)
    at("cutout", fest, asset("objects/marketSquare/beerBarrel.png"), "--rect", rect(78, 82, 54, 46), *plain)
    # Bakery: the jelly bowl, full (background) and empty (variant)
    at("cutout", bg_of("bakery"), asset("objects/bakery/bowlFull.png"), "--rect", rect(184, 60, 44, 24))
    at("cutout", bg_of("bakery", "bowlEmpty"), asset("objects/bakery/bowlEmpty.png"), "--rect", rect(184, 60, 44, 24))
    # Dungeon Gate: the closed hatch of the toll booth
    at("cutout", bg_of("dungeonGate", "closed"), asset("objects/dungeonGate/hatchClosed.png"),
       "--rect", rect(232, 56, 50, 44))
    # Guard Room: the shift bell, still and swinging
    nobell = bg_of("guardRoom", "noBell")
    room = bg_of("guardRoom")
    bell = ["--rect", rect(50, 14, 48, 46),
            "--poly", "72,18,77,18,77,32,80,34,82,40,83,48,86,52,86,57,62,57,62,52,65,48,66,40,68,34,72,32",
            "--pivot", "74,19"]
    at("swing", room, nobell, asset("objects/guardRoom/bellRinging.png"), *bell,
       "--angles", "-14,-8,0,8,14,8,0,-8,-12,-6,0,6,10,6,0,-4,-8,-4,0,3,0")
    # the cube mould on the card table (the icon, smaller)
    at("sprite", raw("items/items.png"), asset("objects/guardRoom/cubeMould.png"), "--grid", "4x4", "--cell", 10,
       "--height", 10)
    # Mushroom Grotto: a puff of spores
    at("sheet", raw("objects/props.png"), asset("objects/mushroomGrotto"), "--grid", "2x1", "--cell", 1,
       "--frames", 4, "--height", 40,
       "--name", "sporePuff", "--align", "bottom")
    os.remove(asset("objects/mushroomGrotto/sporePuff.json"))


def main():
    subprocess.run(["cargo", "build", "--release", "--quiet", "--bin", "assettool"], cwd=ROOT, check=True)
    steps = {"bg": backgrounds, "costumes": costumes, "items": items, "portraits": portraits, "objects": objects}
    only = sys.argv[sys.argv.index("--only") + 1].split(",") if "--only" in sys.argv else list(steps)
    for k in only:
        print(f"== {k}", flush=True)
        steps[k]()
    print(at("check", ASSETS))


if __name__ == "__main__":
    main()
