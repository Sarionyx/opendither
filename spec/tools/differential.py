"""Differential test: random images and random recipes through all three engines.

The fixed vectors in spec/test-vectors.json cover chosen cases. This covers the rest: a seeded
generator makes N random images (random size, noise, alpha) with random recipes (any algorithm,
palette, look, option, layer, pass and keyframe, and some values of the wrong type) rendered at a
random time, and random frame sequences with steady and boil (spec §14). It runs them through the
JavaScript, Python and Rust engines and checks that every output hash, and every normalized frame
recipe, is identical. The same seed always gives the same cases, so a failure can be replayed.

    python spec/tools/differential.py [--seed S] [--count N] [--rust PATH_TO_run_cases]

The Rust runner is built with: cargo build --release --example run_cases (in rust/).
Exits 1 and prints the failing recipes if the engines disagree.
"""
import argparse
import hashlib
import json
import random
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "python"))
import numpy as np  # noqa: E402

import opendither as od  # noqa: E402
from opendither._spec_data import ALGORITHMS, LOOKS, PALETTES  # noqa: E402

COLOR_MODES = ["mono", "rgb", "original"]
# values of the wrong type, which every engine must read the same way (spec §1)
JUNK = [None, True, False, 0, -1, 1e308, "", "x", " 12 ", "1e2", ".5", "5.", "0x10", "Off", "NO", [], [0], {},
        {"a": 1}, "1-bit", "floyd-steinberg", ["#fff"], ["#ff0000", "zz"], "#abc, #def"]


def random_recipe(r, depth=0):
    rec = {"algorithm": r.choice(ALGORITHMS)["id"]}
    pick = lambda p: r.random() < p  # noqa: E731
    if pick(0.6):
        rec["colorMode"] = r.choice(COLOR_MODES)
    if pick(0.6):
        rec["palette"] = r.choice(PALETTES)["id"] if pick(0.8) else [
            "#%06x" % r.randrange(1 << 24) for _ in range(r.randint(1, 6))]
    if pick(0.2):
        rec["look"] = r.choice(LOOKS)["id"]
    for key, lo, hi in (("brightness", -100, 100), ("contrast", -100, 100), ("saturation", -100, 100),
                        ("sharpen", 0, 100), ("scale", 1, 6), ("seed", 0, 99), ("adaptive", 0, 16)):
        if pick(0.25):
            rec[key] = r.randint(lo, hi)
    if pick(0.25):
        rec["strength"] = round(r.uniform(0, 2), 2)
    if pick(0.2):
        rec["gamma"] = round(r.uniform(0.2, 3), 2)
    for key in ("invert", "serpentine"):
        if pick(0.15):
            rec[key] = pick(0.5)
    if pick(0.1):
        rec["ascii"] = True
        if pick(0.5):
            rec["chars"] = "".join(r.choice(" .:-=+*#%@abcXYZ/") for _ in range(r.randint(2, 10)))
    if pick(0.08):
        rec["lowpoly"] = r.randint(2, 12)
    if pick(0.15):
        for key in r.sample(sorted(rec) + ["scale", "invert", "chars", "then", "layers", "palette"], 2):
            rec[key] = r.choice(JUNK)
    if depth == 0 and pick(0.15):
        rec["layers"] = [random_layer(r) for _ in range(r.randint(1, 3))]
    if depth == 0 and pick(0.12):
        rec["then"] = [random_recipe(r, 1) for _ in range(r.randint(1, 2))]
    if pick(0.1):
        rec["audio"] = {r.choice(["echo", "loss", "corrupt", "nope"]): r.choice([r.randint(-5, 120), *JUNK]) for _ in range(3)}
    if pick(0.25 if depth == 0 else 0.05):
        rec["keyframes"] = [random_keyframe(r) for _ in range(r.randint(1, 4))]
        if pick(0.4):
            rec["loop"] = pick(0.8) or r.choice(JUNK)
        if pick(0.05):
            rec["keyframes"] = r.choice(JUNK)
    return rec


EASES = ["linear", "ease-in", "ease-out", "ease-in-out", "step"]
MOVING = {"strength": (0, 2), "seed": (0, 99), "scale": (1, 8), "brightness": (-100, 100), "contrast": (-100, 100),
          "saturation": (-100, 100), "gamma": (0.2, 3), "sharpen": (0, 100), "lowpoly": (0, 12)}


def random_keyframe(r):
    """A keyframe (spec §14.1), sometimes with values of the wrong type or out of range."""
    k = {"time": round(r.uniform(0, 3), 2) if r.random() < 0.9 else r.choice(JUNK + [-2, 9999])}
    if r.random() < 0.7:
        k["ease"] = r.choice(EASES) if r.random() < 0.9 else r.choice(JUNK)
    st = {}
    for key in r.sample(sorted(MOVING), r.randint(0, 3)):
        lo, hi = MOVING[key]
        st[key] = round(r.uniform(lo - 5, hi + 5), 2) if r.random() < 0.9 else r.choice(JUNK)
    if r.random() < 0.3:
        st["algorithm"] = r.choice(ALGORITHMS)["id"]
    if r.random() < 0.2:
        st["palette"] = r.choice(PALETTES)["id"]
    if r.random() < 0.2:
        st["colorMode"] = r.choice(COLOR_MODES)
    if r.random() < 0.15:
        st["invert"] = r.choice([True, False] + JUNK[:6])
    if r.random() < 0.05:
        st["ascii"] = True
    if r.random() < 0.05:
        st["look"] = "newspaper"  # not a keyframe key: dropped
    k["set"] = st if r.random() < 0.95 else r.choice(JUNK)
    return k


def random_layer(r):
    select = r.choice(["luminance", "edge", "hue", "group"])
    layer = {"select": select, "recipe": random_recipe(r, 1)}
    if select == "group":
        layer["groups"] = r.randint(2, 6)
        layer["group"] = r.randint(0, layer["groups"] - 1)
        if r.random() < 0.5:  # fixed group colors (spec §13), sometimes with junk entries
            layer["colors"] = ["#%06x" % r.randrange(1 << 24) if r.random() < 0.85 else r.choice(JUNK + ["#ABC", " #a1b2c3 "])
                               for _ in range(r.randint(0, 6))]
    else:
        top = 360 if select == "hue" else 255
        layer["min"], layer["max"] = r.randint(0, top), r.randint(0, top)
    return layer


def random_image(r):
    w, h = r.randint(1, 40), r.randint(1, 40)
    rng = np.random.default_rng(r.randrange(1 << 32))
    img = rng.integers(0, 256, (h, w, 4), dtype=np.uint8)
    if r.random() < 0.5:  # smooth gradients dither more like photos than pure noise does
        y, x = np.mgrid[0:h, 0:w]
        img[:, :, 0] = (x * 255) // max(w - 1, 1)
        img[:, :, 1] = (y * 255) // max(h - 1, 1)
    if r.random() < 0.5:
        img[:, :, 3] = 255
    return img


def random_sequence(r):
    """A few frames where only some rectangles change, rendered with steady and boil (spec §14)."""
    w, h = r.randint(1, 24), r.randint(1, 24)
    rng = np.random.default_rng(r.randrange(1 << 32))
    frame = rng.integers(0, 256, (h, w, 4), dtype=np.uint8)
    frames = []
    for _ in range(r.randint(2, 6)):
        frame = frame.copy()
        x0, y0 = r.randrange(w), r.randrange(h)
        frame[y0:y0 + r.randint(1, 8), x0:x0 + r.randint(1, 8), :3] += np.uint8(r.randint(0, 40))
        frames.append(frame.tobytes().hex())
    return {"width": w, "height": h, "frames": frames, "fps": r.choice([1, 4, 12.5, 30]),
            "steady": r.choice([0, 0.5, 1, 3, 8, 64, 100, -1]), "boil": r.random() < 0.3, "recipe": random_recipe(r)}


def run_python(cases):
    out = []
    for c in cases:
        try:
            if "frames" in c:
                digest, steady = hashlib.sha256(), od.Steady()
                for k, fr in enumerate(c["frames"]):
                    img = np.frombuffer(bytes.fromhex(fr), np.uint8).reshape(c["height"], c["width"], 4)
                    rec = od.recipe_at(c["recipe"], k / c["fps"])
                    if c["boil"]:
                        rec["seed"] += k
                    res = od.dither(img, rec)
                    steady.apply(img, res.image, rec, c["steady"])
                    digest.update(res.image.tobytes())
                o = {"sha256": digest.hexdigest()}
            else:
                img = np.frombuffer(bytes.fromhex(c["rgba"]), np.uint8).reshape(c["height"], c["width"], 4)
                rec = od.recipe_at(c["recipe"], c.get("time", 0))
                res = od.dither(img, rec)
                o = {"sha256": hashlib.sha256(res.image.tobytes()).hexdigest(), "recipe": rec}
                if res.text is not None:
                    o["text_sha256"] = hashlib.sha256(res.text.encode("utf-8")).hexdigest()
        except Exception as e:  # noqa: BLE001 - an error is a result to compare too
            o = {"error": str(e)}
        out.append(o)
    return out


def canonical(v):
    """JSON with integral numbers written alike (1 and 1.0), so engines' normalized recipes compare."""
    if isinstance(v, dict):
        return {k: canonical(x) for k, x in v.items()}
    if isinstance(v, list):
        return [canonical(x) for x in v]
    if isinstance(v, float) and v.is_integer():
        return int(v)
    return v


def run_external(cmd, path):
    lines = subprocess.run(cmd + [str(path)], capture_output=True, text=True, check=True).stdout.splitlines()
    return [json.loads(line) for line in lines]


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--seed", type=int, default=2026)
    ap.add_argument("--count", type=int, default=200)
    ap.add_argument("--rust", help="path to the run_cases example binary (skip Rust if omitted)")
    a = ap.parse_args()

    r = random.Random(a.seed)
    cases = []
    for _ in range(a.count):
        img = random_image(r)
        case = {"width": img.shape[1], "height": img.shape[0], "rgba": img.tobytes().hex(), "recipe": random_recipe(r)}
        if "keyframes" in case["recipe"] or r.random() < 0.1:
            case["time"] = round(r.uniform(-1, 4), 3)
        cases.append(case)
    sequences = max(1, a.count // 10)
    for _ in range(sequences):
        cases.append(random_sequence(r))

    # every gamma the sliders can set, through error diffusion, which carries the smallest difference
    # in the gamma table (spec §4 step 4) on to the pixels
    ramp = np.zeros((3, 256, 4), np.uint8)
    ramp[..., 0], ramp[..., 1], ramp[..., 2], ramp[..., 3] = np.arange(256), np.arange(256)[::-1], 128, 255
    for g in range(10, 501):
        cases.append({"width": 256, "height": 3, "rgba": ramp.tobytes().hex(),
                      "recipe": {"algorithm": "floyd-steinberg", "colorMode": "rgb", "palette": "ega-16",
                                 "gamma": g / 100, "brightness": 0.3}})

    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "cases.json"
        path.write_text(json.dumps(cases), encoding="utf-8")
        results = {"python": run_python(cases),
                   "js": run_external(["node", str(ROOT / "js" / "test" / "run-cases.cjs")], path)}
        if a.rust:
            results["rust"] = run_external([str(Path(a.rust).resolve())], path)

    bad = 0
    for i, c in enumerate(cases):
        got = {name: res[i] for name, res in results.items()}
        if len({json.dumps(canonical(g), sort_keys=True) for g in got.values() if "error" not in g}) > 1 or \
                len({("error" in g) for g in got.values()}) > 1:
            bad += 1
            print(f"case {i} ({c['width']}x{c['height']}): {json.dumps(c['recipe'])}")
            for name, g in got.items():
                print(f"  {name}: {g}")
    errors = sum("error" in g for g in results["python"])
    print(f"{len(cases)} cases ({a.count} random with seed {a.seed}, {sequences} frame sequences, 491 gamma values) "
          f"through {', '.join(results)}: "
          f"{len(cases) - bad} identical, {bad} different, {errors} rejected by every engine")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
