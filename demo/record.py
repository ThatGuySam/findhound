"""Record findhound.gif from the real Rune app with sample records.

Every frame is an offscreen render, so no window opens. The index, settings and
home folder are temporary. Build first with `native/build-macos.sh Rune`, then
run `uv run --with pillow demo/record.py`.
"""

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

from PIL import Image

HERE = Path(__file__).resolve().parent
APP = HERE.parent
RUNE = APP / "native/rune/target/debug/recall-rune"


def typing(text, start=0, hold=1400):
    """One frame per letter, then a pause on the result."""
    steps = [(dict(RECALL_QUERY=text[:n]), 90) for n in range(start + 1, len(text))]
    return steps + [(dict(RECALL_QUERY=text), hold)]


def settings(keys, hold):
    # Sample settings, so the real ones are neither shown nor changed.
    return dict(RECALL_DEMO="1", RECALL_VIEW="settings", RECALL_KEYS=keys), hold


STEPS = [
    ({}, 1500),
    *typing("venue"),
    (dict(RECALL_QUERY="venue", RECALL_KEYS="down"), 350),
    (dict(RECALL_QUERY="venue", RECALL_KEYS="down down"), 1500),
    *typing("venue status:settled", start=5, hold=2000),
    *typing("repo:calendar", hold=2000),
    settings("", 1500),
    settings("right", 400),
    settings("right right", 1100),
    *[settings("right right" + " down" * n, 180) for n in range(1, 5)],
    settings("right right" + " down" * 5, 500),
    settings("right right" + " down" * 5 + " space", 2000),
]


def main():
    old = [
        p.name
        for p in (APP / "local").glob("*")
        if p.name == "rows" or p.suffix in (".rows", ".bucket")
    ]
    if old:
        sys.exit("This checkout holds a real index. Record from a fresh clone.")
    with tempfile.TemporaryDirectory() as tmp:
        home = Path(tmp)
        support = home / "Library/Application Support"
        support.mkdir(parents=True)
        (support / "Recall").symlink_to(APP)  # Where search.rs looks for the finder.
        env = {k: v for k, v in os.environ.items() if not k.startswith("RECALL_")}
        env.update(HOME=tmp, RECALL_HOME=str(home / "store"))
        rows = []
        for line in (HERE / "sample.jsonl").read_text().splitlines():
            row = json.loads(line)
            row["updated"] = int(time.time()) - row.pop("days") * 86400
            rows.append(json.dumps(row))
        found = subprocess.run(
            [sys.executable, "sources.py", "--import"],
            cwd=APP,
            env=env,
            input="\n".join(rows),
            text=True,
            stdout=subprocess.PIPE,
            check=True,
        ).stdout
        subprocess.run(
            [sys.executable, "store.py", "ingest", "import"],
            cwd=APP,
            env=env,
            input=found,
            text=True,
            check=True,
        )
        frames = []
        for i, (state, _) in enumerate(STEPS):
            path = home / f"{i}.png"
            subprocess.run([RUNE, "--snap", path], env={**env, **state}, check=True)
            image = Image.open(path).convert("RGB")
            width = min(image.width, 1080)
            frames.append(
                image.resize(
                    (width, round(image.height * width / image.width)), Image.LANCZOS
                )
            )
    # One palette for every frame keeps the colours steady.
    strip = Image.new("RGB", (frames[0].width, frames[0].height * 3))
    for n, i in enumerate((0, len(STEPS) // 2, len(STEPS) - 1)):
        strip.paste(frames[i], (0, n * frames[0].height))
    palette = strip.quantize(256)
    frames = [f.quantize(palette=palette, dither=Image.Dither.NONE) for f in frames]
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE / "findhound.gif"
    frames[0].save(
        out,
        save_all=True,
        append_images=frames[1:],
        duration=[ms for _, ms in STEPS],
        loop=0,
        optimize=True,
    )
    print(out, len(frames), "frames", out.stat().st_size // 1000, "KB")


if __name__ == "__main__":
    main()
