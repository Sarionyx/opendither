"""End-to-end test: the Python and Rust command-line tools must write the same files.

Runs both CLIs on the same input files with the same arguments (looks, recipe files, ASCII text,
palettes, export scale, animated GIF, folders, --save-recipe) and compares what they write: the
pixels of every image, every frame of a GIF, text files byte for byte and recipe files as JSON.

    python spec/tools/check_cli_parity.py PATH_TO_RUST_opendither-cli

Needs the opendither Python package installed. Exits 1 on any difference.
"""
import json
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image, ImageSequence

RUNS = [
    ["-o", "{out}/a.png"],
    ["-l", "newspaper", "-o", "{out}/b.png"],
    ["-a", "atkinson", "-p", "#102030,#f0e0d0,#ff0055", "-m", "rgb", "--export-scale", "3", "-o", "{out}/c.png"],
    ["--ascii", "--chars", " .oO@", "-o", "{out}/d.txt"],
    ["--ascii", "-m", "original", "-o", "{out}/e.png"],
    ["-r", "{inp}/recipe.json", "-o", "{out}/f.png", "--save-recipe", "{out}/f.json"],
    ["-a", "bayer-4", "--scale", "2", "--adaptive", "6", "-m", "rgb", "-o", "{out}/g.bmp"],
    ["-l", "pocket-console", "-o", "{out}/anim.gif", "{inp}/anim.gif"],
    ["-a", "blue-noise", "--format", "png", "-o", "{out}/folder", "{inp}/batch"],
]


def make_inputs(d):
    y, x = np.mgrid[0:48, 0:64]
    img = np.stack([(x * 255) // 63, (y * 255) // 47, (x * x + 3 * x * y) % 256], -1).astype(np.uint8)
    Image.fromarray(img).save(d / "photo.png")
    frames = [Image.fromarray(np.roll(img, 8 * i, axis=1)) for i in range(3)]
    frames[0].save(d / "anim.gif", save_all=True, append_images=frames[1:], duration=100, loop=0)
    (d / "batch").mkdir()
    for i in range(2):
        Image.fromarray(np.rot90(img, i * 2).copy()).save(d / "batch" / f"p{i}.png")
    (d / "recipe.json").write_text(json.dumps({"algorithm": "riemersma", "palette": "sunset", "colorMode": "rgb",
                                               "layers": [{"select": "edge", "min": 30, "recipe": {"ascii": True}}],
                                               "then": [{"algorithm": "bayer-2", "palette": "cga"}]}))


def run(cmd, inp, out):
    out.mkdir()
    for args in RUNS:
        args = [a.format(inp=inp, out=out) for a in args]
        if not any(a.startswith(str(inp)) and not a.endswith(".json") for a in args):
            args.append(str(inp / "photo.png"))
        p = subprocess.run(cmd + args, capture_output=True, text=True, stdin=subprocess.DEVNULL)
        if p.returncode:
            sys.exit(f"{' '.join(cmd + args)} failed:\n{p.stderr}")


def frames(path):
    with Image.open(path) as im:
        return [np.asarray(f.convert("RGBA")) for f in ImageSequence.Iterator(im)]


def same(a, b):
    if a.suffix == ".json":
        return json.loads(a.read_text()) == json.loads(b.read_text())
    if a.suffix == ".txt":
        return a.read_bytes() == b.read_bytes()
    fa, fb = frames(a), frames(b)
    return len(fa) == len(fb) and all(x.shape == y.shape and (x == y).all() for x, y in zip(fa, fb))


def main():
    rust = str(Path(sys.argv[1]).resolve())
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        (tmp / "in").mkdir()
        make_inputs(tmp / "in")
        run([sys.executable, "-m", "opendither"], tmp / "in", tmp / "py")
        run([rust], tmp / "in", tmp / "rs")
        py = sorted(p.relative_to(tmp / "py") for p in (tmp / "py").rglob("*") if p.is_file())
        rs = sorted(p.relative_to(tmp / "rs") for p in (tmp / "rs").rglob("*") if p.is_file())
        if py != rs:
            sys.exit(f"different files: python {[str(p) for p in py]}, rust {[str(p) for p in rs]}")
        bad = [str(p) for p in py if not same(tmp / "py" / p, tmp / "rs" / p)]
        print(f"{len(py)} files from {len(RUNS)} CLI runs: {len(py) - len(bad)} identical, {len(bad)} different")
        for p in bad:
            print("  differs:", p)
        return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
