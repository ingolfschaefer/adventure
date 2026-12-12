# Asset tools

Graphics for a game are made in two steps: **generate** raw images with `codex`, then
**process** them with `assettool` into real pixel art (exact size, at most 256 colours, indexed PNG).

```
games/<game>/raw/prompts.md      every image prompt (style preambles + one entry per raw image)
games/<game>/raw/…               raw codex output (large, “pseudo pixel art”), versioned for reproducibility
games/<game>/assets/…            processed assets loaded by the engine
tools/gen_images.py              runs codex for the entries of a prompts.md
tools/process_wabbel.py          raw → assets for “Wabbel Must Go!” (all assettool calls in one place)
```

## 1. Generating images with codex

Image generation is a built-in tool of `codex` (verified with codex-cli 0.169). The call pattern that works:

```bash
codex exec --skip-git-repo-check -s workspace-write -C <empty temp dir> --ephemeral \
    -i games/wabbel/raw/ref/elowen.png -i <more refs> - <<'EOF'
Use your image generation tool to create exactly one image and save it as out.png in the current
directory (do not modify any other file, do not write code to draw it). <style preamble> Subject: <subject>
EOF
```

- Run codex in an **empty temporary directory** (`-C`), never in the repository: it only needs to write
  `out.png` there, and nothing else in the project can be touched. `--skip-git-repo-check` is needed because
  that directory is no git repository; `-s workspace-write` lets it copy the image into its working directory.
- The prompt goes in on **stdin** (`-` as the prompt), because `-i/--image` takes any number of values and
  would swallow a trailing prompt argument.
- `-i <png>` attaches reference images. Use them for **every** picture of a character after its reference
  sheet (`raw/ref/<id>.png`: front, side and back view), and for state variants of a background
  (“keep the attached image exactly as it is, but …”).
- One image takes about 1–3 minutes. codex honours aspect ratios in the prompt (“aspect ratio exactly 3:1”)
  and returns large images (e.g. 2172×724); that is fine, `assettool` scales them down.
- The generated file also stays in `~/.codex/generated_images/`.

`tools/gen_images.py` does all of this for the entries of a `prompts.md`:

```bash
python3 tools/gen_images.py games/wabbel/raw/prompts.md --dry-run            # show what would run
python3 tools/gen_images.py games/wabbel/raw/prompts.md --jobs 6             # all missing images
python3 tools/gen_images.py games/wabbel/raw/prompts.md --force 'ref/gnatz*' # regenerate one
```

Entries wait for their `ref:` images, so reference sheets are always made first. If a result looks bad,
change the prompt in `prompts.md` and regenerate it; do not fix AI images by hand.

## 2. Processing with assettool

```bash
cargo run --release --bin assettool -- <command> …
```

| Command | Use |
|---|---|
| `bg <in> <out> --size 320x160 [--sharpen 0.4] [--anchor-y 0.5]` | background: crop to the aspect ratio, area-downscale, quantize |
| `sprite <in> <out> --height 44` | single figure/object on magenta: chroma key, despill, crop, scale, binary alpha |
| `sheet <in> <outdir> --frames 6 --height 44 --name walk_right [--events 1:step,4:step]` | strip → frames aligned on the foot point; writes `<name>.png` + `<name>.json` (costume fragment) |
| `icon <in> <out> --size 30` | inventory icon (also `--size 24x20` for portraits) |
| `cutout <in> <out> --rect x,y,w,h [--poly …]` | region of a processed background: object state images, walk-behind layers |
| `palette <in> <out>` | reduce any existing image to ≤ 256 colours |
| `contact <dir> <out.png>` | contact sheet of all PNGs with size and colour count |
| `check <dir>` | sizes, colour limit, indexed PNG, binary alpha; exit code 1 on violations |
| `zoom <in> <out> [N]` | nearest-neighbour enlargement for looking at results |

Options for all image-writing commands: `--colors N` (default 256), `--dither none|ordered|fs` (default
none), `--grid CxR --cell I` (use one cell of a grid image, e.g. one icon of an icon sheet), `--flip`,
`--no-key` (input has real alpha instead of a magenta background), `--tol N` (chroma-key tolerance),
`--outline` (darken the silhouette's edge pixels to a darker palette colour of the same hue).

`sprite`, `sheet` and `icon` shrink with `--scale area` (area average, the default) or `--scale kopf`
(content-adaptive downscaling after Kopf, Shamir, Peers 2013: every output pixel is a kernel fitted to the
image, so faces, thin outlines and patterns keep their own pixels instead of turning to mush; about a
second per figure). `process_wabbel.py` uses `kopf` for all costumes.

Quantization is k-means in OKLab, started from a weighted median cut; output is an 8-bit indexed PNG with a
`tRNS` chunk for transparency, so the colour limit is visible in any pixel editor.

All frames of one costume animation share one palette because they are quantized as one sheet. Stand poses
(`stand_front`, `stand_right`, `stand_back`) come straight from the three views of the reference sheet.
