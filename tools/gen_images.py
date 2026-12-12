#!/usr/bin/env python3
"""Generates the raw images listed in a prompts.md with codex (see tools/README.md).

usage: gen_images.py <prompts.md> [--force] [--jobs N] [--dry-run] [pattern ...]

Patterns are shell globs on the entry paths (below raw/). Without --force existing images are skipped.
Entries whose `ref:` images do not exist yet wait until an earlier entry produced them.
Every codex run happens in its own temporary directory; only the finished PNG is copied into raw/.
"""

import fnmatch
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor, as_completed


def parse(path):
    text = open(path, encoding="utf-8").read()
    preambles, entries = {}, []
    section = None
    for block in re.split(r"^### ", text, flags=re.M)[1:]:
        head, _, body = block.partition("\n")
        head = head.strip()
        # a "## ..." heading inside the body ends the block
        body = re.split(r"^## ", body, flags=re.M)[0]
        lines = [l.rstrip() for l in body.strip().splitlines()]
        if "/" not in head and not head.endswith(".png"):
            preambles[head] = " ".join(l for l in lines if l)
            continue
        pre, refs, prompt = None, [], []
        for l in lines:
            if l.startswith("preamble:"):
                pre = l.split(":", 1)[1].strip()
            elif l.startswith("ref:"):
                refs.append(l.split(":", 1)[1].strip())
            elif l:
                prompt.append(l)
        entries.append({"path": head, "preamble": pre, "refs": refs, "prompt": " ".join(prompt)})
    # expand {name} references inside preambles
    for _ in range(3):
        for k, v in preambles.items():
            preambles[k] = re.sub(r"\{(\w+)\}", lambda m: preambles.get(m.group(1), m.group(0)), v)
    return preambles, entries


def run_codex(raw, entry, preambles, log):
    out = os.path.join(raw, entry["path"])
    work = tempfile.mkdtemp(prefix="gaukler-gen-")
    pre = preambles.get(entry["preamble"], "") if entry["preamble"] else ""
    instr = (
        "Use your image generation tool to create exactly one image and save it as out.png in the current "
        "directory (do not modify any other file, do not write code to draw it). " + pre + " Subject: " + entry["prompt"]
    )
    cmd = ["codex", "exec", "--skip-git-repo-check", "-s", "workspace-write", "-C", work, "--ephemeral"]
    for r in entry["refs"]:
        cmd += ["-i", os.path.abspath(os.path.join(raw, r))]
    cmd.append("-")
    t = time.time()
    p = subprocess.run(cmd, input=instr, text=True, capture_output=True)
    src = os.path.join(work, "out.png")
    if not os.path.exists(src):
        pngs = [f for f in os.listdir(work) if f.endswith(".png")]
        src = os.path.join(work, pngs[0]) if pngs else None
    if p.returncode != 0 or not src:
        log(f"FAILED {entry['path']} ({time.time() - t:.0f} s)\n{p.stdout[-1500:]}\n{p.stderr[-1500:]}")
        return False
    os.makedirs(os.path.dirname(out), exist_ok=True)
    shutil.copyfile(src, out)
    shutil.rmtree(work, ignore_errors=True)
    log(f"ok {entry['path']} ({time.time() - t:.0f} s)")
    return True


def main():
    args = sys.argv[1:]
    if not args:
        sys.exit(__doc__)
    prompts = args.pop(0)
    force = "--force" in args
    dry = "--dry-run" in args
    jobs = 4
    if "--jobs" in args:
        jobs = int(args[args.index("--jobs") + 1])
        del args[args.index("--jobs") : args.index("--jobs") + 2]
    patterns = [a for a in args if not a.startswith("--")] or ["*"]
    raw = os.path.dirname(os.path.abspath(prompts))
    preambles, entries = parse(prompts)
    todo = [
        e for e in entries
        if any(fnmatch.fnmatch(e["path"], p) for p in patterns)
        and (force or not os.path.exists(os.path.join(raw, e["path"])))
    ]
    if dry:
        for e in todo:
            print(e["path"], e["refs"], "\n   ", preambles.get(e["preamble"], "")[:60], "...", e["prompt"][:200])
        return
    pending_paths = {e["path"] for e in todo}

    def log(msg):
        print(msg, flush=True)

    failed = []
    while todo:
        ready = [e for e in todo if all(r not in pending_paths and os.path.exists(os.path.join(raw, r)) for r in e["refs"])]
        if not ready:
            failed += [e["path"] for e in todo]
            log("unresolvable refs: " + ", ".join(e["path"] for e in todo))
            break
        with ThreadPoolExecutor(jobs) as pool:
            futs = {pool.submit(run_codex, raw, e, preambles, log): e for e in ready}
            for f in as_completed(futs):
                e = futs[f]
                pending_paths.discard(e["path"])
                if not f.result():
                    failed.append(e["path"])
        todo = [e for e in todo if e not in ready]
    if failed:
        sys.exit("failed: " + ", ".join(failed))


if __name__ == "__main__":
    main()
