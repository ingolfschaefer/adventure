#!/bin/sh
# Builds the browser prototype of a game into web/dist (default: games/wabbel).
#   web/build.sh [game-dir]      then serve web/dist, e.g.  python3 -m http.server -d web/dist 8080
set -e
cd "$(dirname "$0")/.."
GAME=${1:-games/wabbel}
mkdir -p web/build web/dist
# 1. pack the scripts, rooms and assets
python3 - "$GAME" web/build/game.pak <<'PY'
import os, struct, sys
game, out = sys.argv[1:]
files = [("game.js", os.path.join(game, "game.js"))]
for top in ("scripts", "rooms", "assets"):
    for root, _, names in os.walk(os.path.join(game, top)):
        for n in sorted(names):
            p = os.path.join(root, n)
            rel = os.path.relpath(p, game).replace(os.sep, "/")
            if n.startswith("."):
                continue
            files.append((rel, p))
with open(out, "wb") as f:
    f.write(b"GPAK")
    for rel, p in files:
        data = open(p, "rb").read()
        name = rel.encode()
        f.write(struct.pack("<I", len(name)) + name + struct.pack("<I", len(data)) + data)
print(f"packed {len(files)} files, {os.path.getsize(out) // 1024} KB")
PY
# 2. the wasm module and its JS glue
GAUKLER_GAME=$(basename "$GAME") cargo build --release --target wasm32-unknown-unknown -p gaukler-web
wasm-bindgen --target web --no-typescript --out-dir web/dist target/wasm32-unknown-unknown/release/gaukler_web.wasm
cp web/index.html web/dist/
ls -l web/dist
