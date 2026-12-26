"""End-to-end test: the Python and Rust command-line tools must write the same files.

Runs both CLIs on the same input files with the same arguments (looks, recipe files, ASCII text,
palettes, export scale, animated GIF, keyframes, steady, SVG, palette files, folders, --save-recipe)
and compares what they write: the pixels of every image, every frame of a GIF and its delay, text,
SVG and palette files byte for byte and recipe files as JSON.

    python spec/tools/check_cli_parity.py PATH_TO_RUST_opendither-cli

Needs the opendither Python package installed. Exits 1 on any difference.
"""
import json
import shutil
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
    # v0.5.0: keyframes on a still and on a GIF, steady and boil, SVG, palette files
    ["-r", "{inp}/keyframes.json", "--fps", "10", "-o", "{out}/kf.gif", "{inp}/photo.png"],
    ["-r", "{inp}/keyframes.json", "--steady", "6", "--boil", "-a", "random", "-o", "{out}/steady.gif", "{inp}/anim.gif"],
    ["-a", "bayer-4", "--palette-file", "{inp}/colors.gpl", "--save-palette", "{out}/used.hex", "-o", "{out}/v.svg",
     "{inp}/photo.png"],
    ["-m", "rgb", "--palette-file", "{inp}/colors.hex", "--save-palette", "{out}/used.gpl", "-o", "{out}/h.png",
     "{inp}/photo.png"],
    ["-l", "newspaper", "--export-scale", "2", "-o", "{out}/w.svg"],
]
# sound effects, on an audio file and on a video (only with FFmpeg)
SOUND_RUNS = [
    ["--audio", "corrupt=60,loss=70,wobble,reverb=30", "--seed", "5", "-o", "{out}/s.wav", "{inp}/clip.mp4.wav"],
    ["-l", "worn-cassette", "-o", "{out}/v.mkv", "{inp}/clip.mp4"],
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
    if shutil.which("ffmpeg"):
        for name in ("clip.mp4", "clip.mp4.wav"):
            subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", "testsrc=s=96x64:d=1:r=10", "-f", "lavfi",
                            "-i", "aevalsrc=0.5*sin(440*t*6.28*(1+t)):d=1", "-pix_fmt", "yuv420p", str(d / name)],
                           check=True, stdin=subprocess.DEVNULL)
        RUNS.extend(SOUND_RUNS)
    (d / "keyframes.json").write_text(json.dumps({
        "algorithm": "atkinson", "palette": "sunset", "colorMode": "rgb", "loop": True,
        "layers": [{"select": "group", "colors": ["#ff0000", "#00ff00", "#0000ff"], "group": 2, "recipe": {"look": "newspaper"}}],
        "keyframes": [{"time": 0.4, "ease": "ease-in-out", "set": {"scale": 5, "contrast": 60}},
                      {"time": 0.8, "ease": "step", "set": {"algorithm": "bayer-4", "invert": True}}]}))
    (d / "colors.gpl").write_text("GIMP Palette\nName: test\n#\n 20  20  40\tnight\n240 200 120\tsand\n200 60 60\tred\n")
    (d / "colors.hex").write_text("1a1c2c\n5d275d\nb13e53\nef7d57\nffcd75\na7f070\n")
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
        return [(np.asarray(f.convert("RGBA")), f.info.get("duration")) for f in ImageSequence.Iterator(im)]


def decoded(path):
    return subprocess.run(["ffmpeg", "-v", "error", "-i", str(path), "-f", "framemd5", "-"], capture_output=True, check=True,
                          stdin=subprocess.DEVNULL).stdout


def same(a, b):
    if a.suffix == ".json":
        return json.loads(a.read_text()) == json.loads(b.read_text())
    if a.suffix in (".txt", ".svg", ".gpl", ".hex"):
        return a.read_bytes() == b.read_bytes()
    if a.suffix in (".wav", ".mkv"):  # the same ffmpeg writes both: compare what it decodes
        return decoded(a) == decoded(b)
    fa, fb = frames(a), frames(b)
    return len(fa) == len(fb) and all(x.shape == y.shape and (x == y).all() and da == db for (x, da), (y, db) in zip(fa, fb))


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
