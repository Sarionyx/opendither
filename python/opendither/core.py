"""OpenDither core. Implements spec/ALGORITHMS.md; outputs match spec/test-vectors.json."""
from __future__ import annotations

import base64
import math
import re
import time
from dataclasses import dataclass, field

import numpy as np

from ._bluenoise import BLUE_NOISE_64
from ._diffuse import ENGINE, diffuse, riemersma
from .palettes import PALETTES, find_look, find_palette

__all__ = [
    "ALGORITHMS", "KERNELS", "DEFAULTS", "ENGINE", "DitherResult",
    "dither", "normalize_settings", "resolve_palette", "parse_color", "to_hex",
    "get_matrix", "median_cut", "lowbias32",
]

KERNELS = {
    "floyd-steinberg": (16, [(1, 0, 7), (-1, 1, 3), (0, 1, 5), (1, 1, 1)]),
    "false-floyd-steinberg": (8, [(1, 0, 3), (0, 1, 3), (1, 1, 2)]),
    "jarvis-judice-ninke": (48, [(1, 0, 7), (2, 0, 5), (-2, 1, 3), (-1, 1, 5), (0, 1, 7), (1, 1, 5), (2, 1, 3),
                                 (-2, 2, 1), (-1, 2, 3), (0, 2, 5), (1, 2, 3), (2, 2, 1)]),
    "stucki": (42, [(1, 0, 8), (2, 0, 4), (-2, 1, 2), (-1, 1, 4), (0, 1, 8), (1, 1, 4), (2, 1, 2),
                    (-2, 2, 1), (-1, 2, 2), (0, 2, 4), (1, 2, 2), (2, 2, 1)]),
    "burkes": (32, [(1, 0, 8), (2, 0, 4), (-2, 1, 2), (-1, 1, 4), (0, 1, 8), (1, 1, 4), (2, 1, 2)]),
    "sierra": (32, [(1, 0, 5), (2, 0, 3), (-2, 1, 2), (-1, 1, 4), (0, 1, 5), (1, 1, 4), (2, 1, 2),
                    (-1, 2, 2), (0, 2, 3), (1, 2, 2)]),
    "sierra-two-row": (16, [(1, 0, 4), (2, 0, 3), (-2, 1, 1), (-1, 1, 2), (0, 1, 3), (1, 1, 2), (2, 1, 1)]),
    "sierra-lite": (4, [(1, 0, 2), (-1, 1, 1), (0, 1, 1)]),
    "atkinson": (8, [(1, 0, 1), (2, 0, 1), (-1, 1, 1), (0, 1, 1), (1, 1, 1), (0, 2, 1)]),
    "stevenson-arce": (200, [(2, 0, 32), (-3, 1, 12), (-1, 1, 26), (1, 1, 30), (3, 1, 16), (-2, 2, 12), (0, 2, 26),
                             (2, 2, 12), (-3, 3, 5), (-1, 3, 12), (1, 3, 12), (3, 3, 5)]),
    "fan": (16, [(1, 0, 7), (-2, 1, 1), (-1, 1, 3), (0, 1, 5)]),
    "shiau-fan": (8, [(1, 0, 4), (-3, 1, 1), (-2, 1, 1), (-1, 1, 2)]),
    "shiau-fan-2": (16, [(1, 0, 8), (-4, 1, 1), (-3, 1, 1), (-2, 1, 2), (-1, 1, 4)]),
    "simple-2d": (2, [(1, 0, 1), (0, 1, 1)]),
    "horizontal": (1, [(1, 0, 1)]),
}

ALGORITHMS = [
    {"id": "threshold", "name": "Threshold", "group": "None"},
    {"id": "floyd-steinberg", "name": "Floyd–Steinberg", "group": "Error diffusion"},
    {"id": "false-floyd-steinberg", "name": "False Floyd–Steinberg", "group": "Error diffusion"},
    {"id": "jarvis-judice-ninke", "name": "Jarvis–Judice–Ninke", "group": "Error diffusion"},
    {"id": "stucki", "name": "Stucki", "group": "Error diffusion"},
    {"id": "burkes", "name": "Burkes", "group": "Error diffusion"},
    {"id": "sierra", "name": "Sierra", "group": "Error diffusion"},
    {"id": "sierra-two-row", "name": "Sierra Two-Row", "group": "Error diffusion"},
    {"id": "sierra-lite", "name": "Sierra Lite", "group": "Error diffusion"},
    {"id": "atkinson", "name": "Atkinson", "group": "Error diffusion"},
    {"id": "stevenson-arce", "name": "Stevenson–Arce", "group": "Error diffusion"},
    {"id": "fan", "name": "Fan", "group": "Error diffusion"},
    {"id": "shiau-fan", "name": "Shiau–Fan", "group": "Error diffusion"},
    {"id": "shiau-fan-2", "name": "Shiau–Fan 2", "group": "Error diffusion"},
    {"id": "riemersma", "name": "Riemersma (Hilbert)", "group": "Error diffusion"},
    {"id": "dot-diffusion", "name": "Dot Diffusion (Knuth)", "group": "Error diffusion"},
    {"id": "simple-2d", "name": "Simple 2D", "group": "Error diffusion"},
    {"id": "horizontal", "name": "Horizontal (1D)", "group": "Error diffusion"},
    {"id": "knoll-8", "name": "Knoll Pattern 8×8", "group": "Pattern"},
    {"id": "bayer-2", "name": "Bayer 2×2", "group": "Ordered"},
    {"id": "bayer-4", "name": "Bayer 4×4", "group": "Ordered"},
    {"id": "bayer-8", "name": "Bayer 8×8", "group": "Ordered"},
    {"id": "bayer-16", "name": "Bayer 16×16", "group": "Ordered"},
    {"id": "cluster-4", "name": "Clustered Dot 4×4", "group": "Ordered"},
    {"id": "halftone-8", "name": "Halftone 8×8", "group": "Ordered"},
    {"id": "lines-h", "name": "Lines Horizontal", "group": "Ordered"},
    {"id": "lines-v", "name": "Lines Vertical", "group": "Ordered"},
    {"id": "diagonal", "name": "Diagonal Lines", "group": "Ordered"},
    {"id": "blue-noise", "name": "Blue Noise", "group": "Ordered"},
    {"id": "halftone-16", "name": "Halftone 16×16", "group": "Ordered"},
    {"id": "diamond-8", "name": "Diamonds", "group": "Ordered"},
    {"id": "square-8", "name": "Squares", "group": "Ordered"},
    {"id": "cross-8", "name": "Crosses", "group": "Ordered"},
    {"id": "grid-8", "name": "Grid", "group": "Ordered"},
    {"id": "crosshatch-8", "name": "Crosshatch", "group": "Ordered"},
    {"id": "zigzag-8", "name": "Zigzag", "group": "Ordered"},
    {"id": "spiral-8", "name": "Spiral", "group": "Ordered"},
    {"id": "bricks-8", "name": "Bricks", "group": "Ordered"},
    {"id": "rings", "name": "Rings", "group": "Ordered"},
    {"id": "random", "name": "Random Noise", "group": "Noise"},
    {"id": "ign", "name": "Interleaved Gradient", "group": "Noise"},
    {"id": "triangular", "name": "Triangular Noise", "group": "Noise"},
    {"id": "rgb-noise", "name": "RGB Noise", "group": "Noise"},
]
_ALGO_IDS = {a["id"] for a in ALGORITHMS}

DEFAULTS = {
    "algorithm": "floyd-steinberg",
    "strength": 1.0,
    "serpentine": True,
    "seed": 1,
    "scale": 1,
    "brightness": 0.0,
    "contrast": 0.0,
    "saturation": 0.0,
    "gamma": 1.0,
    "invert": False,
    "colorMode": "luminance",
    "palette": "1-bit",
    "adaptive": 0,
    "sharpen": 0.0,
    "ascii": False,
}

_MASK = 0xFFFFFFFF
# 8x8 glyphs for the ASCII ramp, lightest first (copy of spec/ascii-font.json)
ASCII_CHARS = ' .:-=+*#%@'
ASCII_GLYPHS = [[0, 0, 0, 0, 0, 0, 0, 0], [0, 0, 0, 0, 0, 24, 24, 0], [0, 24, 24, 0, 0, 24, 24, 0], [0, 0, 0, 126, 126, 0, 0, 0], [0, 0, 255, 0, 0, 255, 0, 0], [0, 24, 24, 255, 255, 24, 24, 0], [0, 153, 90, 60, 255, 60, 90, 153], [102, 102, 255, 102, 102, 255, 102, 102], [227, 231, 238, 60, 60, 119, 231, 199], [60, 126, 219, 223, 223, 222, 112, 62]]
MAX_PASSES = 8
MAX_PALETTE = 256


# ----------------------------------------------------------------------------- settings

def _clamp(v, lo, hi):
    return lo if v < lo else hi if v > hi else v


def _num(v, default):
    if v is None:
        return default
    try:
        v = float(v)
    except (TypeError, ValueError):
        return default
    return v if math.isfinite(v) else default


def _bool(v, default):
    if v is None:
        return default
    if isinstance(v, str):
        return v.strip().lower() not in ("false", "0", "off", "", "no")
    return bool(v)


def parse_color(c):
    """'#rgb', '#rrggbb', 'rrggbb' or (r, g, b) -> (r, g, b)."""
    if isinstance(c, (list, tuple)):
        return tuple(int(_clamp(int(v), 0, 255)) for v in c[:3])
    s = str(c).strip().lstrip("#")
    if len(s) == 3:
        s = "".join(ch * 2 for ch in s)
    if not re.fullmatch(r"[0-9a-fA-F]{6}", s):
        raise ValueError(f'OpenDither: invalid color "{c}"')
    n = int(s, 16)
    return ((n >> 16) & 255, (n >> 8) & 255, n & 255)


def to_hex(rgb):
    return "#" + "".join(f"{int(v):02x}" for v in rgb[:3])


def resolve_palette(p):
    """Preset id, list of colors, or a comma/space separated string of hex colors."""
    if isinstance(p, str):
        preset = find_palette(p.strip())
        if preset:
            return [parse_color(c) for c in preset["colors"]]
        p = [x for x in re.split(r"[\s,;]+", p) if x]
    if not isinstance(p, (list, tuple)) or not p:
        return [parse_color(c) for c in find_palette("1-bit")["colors"]]
    if len(p) > MAX_PALETTE:  # recipes can come from anyone: bound the work they can ask for
        raise ValueError(f"OpenDither: palettes are limited to {MAX_PALETTE} colors")
    return [parse_color(c) for c in p]


def normalize_settings(s=None, _nested=False, **kw):
    s = dict(s or {})
    s.update(kw)
    look = find_look(s["look"]) if isinstance(s.get("look"), str) else None
    if look:
        s = {**look["recipe"], **s}  # the look is the base, explicit keys win
    o = {}
    algo = s.get("algorithm") or DEFAULTS["algorithm"]
    o["algorithm"] = algo if algo in _ALGO_IDS else DEFAULTS["algorithm"]
    o["strength"] = _clamp(_num(s.get("strength"), 1.0), 0.0, 2.0)
    o["serpentine"] = _bool(s.get("serpentine"), True)
    o["seed"] = math.trunc(_num(s.get("seed"), 1))
    o["scale"] = int(_clamp(math.trunc(_num(s.get("scale"), 1)), 1, 64))
    o["brightness"] = _clamp(_num(s.get("brightness"), 0.0), -100.0, 100.0)
    o["contrast"] = _clamp(_num(s.get("contrast"), 0.0), -100.0, 100.0)
    o["saturation"] = _clamp(_num(s.get("saturation"), 0.0), -100.0, 100.0)
    o["gamma"] = _clamp(_num(s.get("gamma"), 1.0), 0.1, 5.0)
    o["invert"] = _bool(s.get("invert"), False)
    mode = s.get("colorMode", s.get("color_mode"))
    o["colorMode"] = mode if mode in ("rgb", "original") else "luminance"
    o["palette"] = s["palette"] if s.get("palette") is not None else DEFAULTS["palette"]
    ad = int(_clamp(math.trunc(_num(s.get("adaptive"), 0)), 0, 256))
    o["adaptive"] = 0 if ad < 2 else ad
    o["sharpen"] = _clamp(_num(s.get("sharpen"), 0.0), 0.0, 100.0)
    o["ascii"] = _bool(s.get("ascii"), False)
    # layered recipes: at most MAX_PASSES further passes, never nested (spec §11)
    then = s.get("then")
    o["then"] = [] if _nested or not isinstance(then, list) else [
        normalize_settings(p, _nested=True) for p in then[:MAX_PASSES] if isinstance(p, dict)]
    return o


# ----------------------------------------------------------------------------- matrices & noise

def _bayer(n):
    m = np.zeros((1, 1), dtype=np.int64)
    size = 1
    while size < n:
        nxt = np.zeros((size * 2, size * 2), dtype=np.int64)
        b = m * 4
        nxt[:size, :size] = b
        nxt[:size, size:] = b + 2
        nxt[size:, :size] = b + 3
        nxt[size:, size:] = b + 1
        m = nxt
        size *= 2
    return m


def _f_cluster(x, y, n):
    X, Y = 2 * x + 1, 2 * y + 1
    return (X - n) ** 2 + (Y - n) ** 2


def _f_halftone(x, y, n):
    X, Y = 2 * x + 1, 2 * y + 1
    dc = (X - n) ** 2 + (Y - n) ** 2
    dk = min(X * X, (2 * n - X) ** 2) + min(Y * Y, (2 * n - Y) ** 2)
    return min(dc, dk)


def _f_spiral(x, y, n):
    u, v = 2 * x + 1 - n, 2 * y + 1 - n
    r = max(abs(u), abs(v))
    if v == -r:
        p = u + r
    elif u == r:
        p = 2 * r + v + r
    elif v == r:
        p = 4 * r + r - u
    else:
        p = 6 * r + r - v
    return r * 8 * n + p


_MATRIX_DEFS = {
    "bayer-2": 2, "bayer-4": 4, "bayer-8": 8, "bayer-16": 16,
    "cluster-4": (4, _f_cluster),
    "halftone-8": (8, _f_halftone),
    "lines-h": (4, lambda x, y, n: abs(2 * y + 1 - n)),
    "lines-v": (4, lambda x, y, n: abs(2 * x + 1 - n)),
    "diagonal": (8, lambda x, y, n: abs(2 * ((x + y) % n) + 1 - n)),
    "blue-noise": BLUE_NOISE_64,
    "halftone-16": (16, _f_halftone),
    "diamond-8": (8, lambda x, y, n: abs(2 * x + 1 - n) + abs(2 * y + 1 - n)),
    "square-8": (8, lambda x, y, n: max(abs(2 * x + 1 - n), abs(2 * y + 1 - n))),
    "grid-8": (8, lambda x, y, n: min(abs(2 * x + 1 - n), abs(2 * y + 1 - n))),
    "cross-8": (8, lambda x, y, n: max(abs(2 * x + 1 - n), abs(2 * y + 1 - n)) + 2 * min(abs(2 * x + 1 - n), abs(2 * y + 1 - n))),
    "crosshatch-8": (8, lambda x, y, n: min(abs(2 * ((x + y) % n) + 1 - n), abs(2 * ((x - y + n) % n) + 1 - n))),
    "zigzag-8": (8, lambda x, y, n: abs(2 * ((y + abs(x % n - n // 2)) % n) + 1 - n)),
    "spiral-8": (8, _f_spiral),
    "bricks-8": (8, lambda x, y, n: min(2 * min(y % 4, 3 - y % 4), min((x + 4 * ((y // 4) % 2)) % 8, 7 - (x + 4 * ((y // 4) % 2)) % 8))),
}
_matrix_cache = {}


def get_matrix(algo_id):
    """Returns an (n, n) float64 array of thresholds in [0, 1)."""
    if algo_id in _matrix_cache:
        return _matrix_cache[algo_id]
    d = _MATRIX_DEFS[algo_id]
    if isinstance(d, int):
        n = d
        t = (_bayer(n) + 0.5) / (n * n)
    elif isinstance(d, str):  # precomputed ranks, uint16 little-endian
        ranks = np.frombuffer(base64.b64decode(d), dtype="<u2")
        n = math.isqrt(ranks.size)
        t = ((ranks.astype(np.float64) + 0.5) / (n * n)).reshape(n, n)
    else:
        n, f = d
        b = _bayer(n)
        cells = sorted((f(x, y, n), int(b[y, x]), y * n + x) for y in range(n) for x in range(n))
        t = np.zeros(n * n)
        for rank, cell in enumerate(cells):
            t[cell[2]] = (rank + 0.5) / (n * n)
        t = t.reshape(n, n)
    _matrix_cache[algo_id] = t
    return t


def lowbias32(x):
    """32-bit integer hash (scalar Python int or numpy uint32 array)."""
    if isinstance(x, np.ndarray):
        x = x.astype(np.uint32)
        x ^= x >> np.uint32(16)
        x *= np.uint32(0x7FEB352D)
        x ^= x >> np.uint32(15)
        x *= np.uint32(0x846CA68B)
        x ^= x >> np.uint32(16)
        return x
    x &= _MASK
    x ^= x >> 16
    x = (x * 0x7FEB352D) & _MASK
    x ^= x >> 15
    x = (x * 0x846CA68B) & _MASK
    x ^= x >> 16
    return x


# ----------------------------------------------------------------------------- pipeline stages

def _to_rgba(image):
    """PIL image or numpy array -> contiguous (h, w, 4) uint8."""
    if hasattr(image, "convert") and hasattr(image, "size"):  # PIL
        return np.asarray(image.convert("RGBA"), dtype=np.uint8)
    a = np.asarray(image)
    if a.dtype != np.uint8:
        a = np.clip(a, 0, 255).astype(np.uint8)
    if a.ndim == 2:
        a = np.stack([a, a, a], axis=-1)
    if a.shape[2] == 3:
        a = np.concatenate([a, np.full(a.shape[:2] + (1,), 255, np.uint8)], axis=2)
    return np.ascontiguousarray(a[:, :, :4])


def _downscale(rgba, s):
    h, w = rgba.shape[:2]
    rgb = rgba[:, :, :3].astype(np.float64)
    if s == 1:
        return rgb
    h2, w2 = -(-h // s), -(-w // s)
    pad = np.zeros((h2 * s, w2 * s, 3))
    pad[:h, :w] = rgb
    sums = pad.reshape(h2, s, w2, s, 3).sum(axis=(1, 3))  # integer sums: exact in float64
    ys = np.minimum((np.arange(h2) + 1) * s, h) - np.arange(h2) * s
    xs = np.minimum((np.arange(w2) + 1) * s, w) - np.arange(w2) * s
    cnt = (ys[:, None] * xs[None, :]).astype(np.float64)
    return sums / cnt[:, :, None]


def _adjust(buf, s):
    r, g, b = buf[:, :, 0], buf[:, :, 1], buf[:, :, 2]
    if s["brightness"] != 0:
        off = s["brightness"] * 2.55
        r, g, b = r + off, g + off, b + off
    if s["contrast"] != 0:
        k = (100 + s["contrast"]) / 100
        f = k * k
        r, g, b = (r - 127.5) * f + 127.5, (g - 127.5) * f + 127.5, (b - 127.5) * f + 127.5
    if s["saturation"] != 0:
        L = 0.299 * r + 0.587 * g + 0.114 * b
        k = 1 + s["saturation"] / 100
        r, g, b = L + (r - L) * k, L + (g - L) * k, L + (b - L) * k
    if s["gamma"] != 1:
        ig = 1 / s["gamma"]
        r = 255 * np.power(np.clip(r, 0, 255) / 255, ig)
        g = 255 * np.power(np.clip(g, 0, 255) / 255, ig)
        b = 255 * np.power(np.clip(b, 0, 255) / 255, ig)
    if s["invert"]:
        r, g, b = 255 - r, 255 - g, 255 - b
    out = np.clip(np.stack([r, g, b], axis=-1), 0, 255)
    if s["sharpen"] > 0:  # unsharp mask, 3x3 box blur with clamped edges (spec §4 step 7)
        h, w = out.shape[:2]
        pad = np.pad(out, ((1, 1), (1, 1), (0, 0)), mode="edge")
        total = np.zeros_like(out)
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                total = total + pad[1 + dy:1 + dy + h, 1 + dx:1 + dx + w]
        out = np.clip(out + (out - total / 9) * (s["sharpen"] / 50), 0, 255)
    return out


def median_cut(flat, n_colors):
    """Median-cut palette from an (n, 3) float array. Returns [(r, g, b), ...]."""
    count = flat.shape[0]
    stride = 1 if count <= 65536 else math.ceil(count / 65536)
    boxes = [np.arange(0, count, stride)]
    scores = {}

    def score_of(box):
        key = id(box)
        if key not in scores:
            vals = flat[box]
            rng = vals.max(axis=0) - vals.min(axis=0)
            best, ch = -1.0, 0
            for c in range(3):
                if rng[c] > best:
                    best, ch = float(rng[c]), c
            scores[key] = (best, ch, box)  # keep box alive so id() stays unique
        return scores[key][:2]

    while len(boxes) < n_colors:
        best_i, best_score, best_ch = -1, 0.0, 0
        for i, box in enumerate(boxes):
            if len(box) < 2:
                continue
            sc, ch = score_of(box)
            if sc > best_score:
                best_i, best_score, best_ch = i, sc, ch
        if best_i < 0:
            break
        box = boxes[best_i]
        ordered = box[np.argsort(flat[box, best_ch], kind="stable")]
        m = len(ordered) // 2
        boxes[best_i] = ordered[:m]
        boxes.append(ordered[m:])

    colors = []
    for box in boxes:
        rgb = []
        for c in range(3):
            total = float(np.cumsum(flat[box, c])[-1])  # sequential sum, like the JS reference
            rgb.append(math.floor(total / len(box) + 0.5))
        colors.append(tuple(rgb))
    return colors


def _spread(pv, k, C):
    if k < 2:
        return 0.0
    total = 0.0
    for i in range(k):
        best = math.inf
        for j in range(k):
            if j == i:
                continue
            d = 0.0
            for c in range(C):
                dd = pv[i * C + c] - pv[j * C + c]
                d += dd * dd
            if d < best:
                best = d
        total += math.sqrt(best)
    mean = total / k
    return mean / math.sqrt(3) if C == 3 else mean


def _nearest(v, pal):
    """v: (h, w, C) float, pal: (k, C) float -> (h, w) indices. Chunked to bound memory."""
    h, w, C = v.shape
    k = pal.shape[0]
    out = np.empty((h, w), dtype=np.int64)
    rows = max(1, 4_000_000 // max(1, w * k))
    for y0 in range(0, h, rows):
        blk = v[y0:y0 + rows]
        d = None
        for c in range(C):
            dd = blk[:, :, c, None] - pal[None, None, :, c]
            d = dd * dd if d is None else d + dd * dd
        out[y0:y0 + rows] = np.argmin(d, axis=-1)
    return out


_DOT_CLASS = np.array([
    [34, 48, 40, 32, 29, 15, 23, 31], [42, 58, 56, 53, 21, 5, 7, 10], [50, 62, 61, 45, 13, 1, 2, 18],
    [38, 46, 54, 37, 25, 17, 9, 26], [28, 14, 22, 30, 35, 49, 41, 33], [20, 4, 6, 11, 43, 59, 57, 52],
    [12, 0, 3, 19, 51, 63, 60, 44], [24, 16, 8, 27, 39, 47, 55, 36]])
_DOT_NEIGHBOURS = [(-1, -1, 1), (0, -1, 2), (1, -1, 1), (-1, 0, 2), (1, 0, 2), (-1, 1, 1), (0, 1, 2), (1, 1, 1)]


def _dot_diffuse(work, pal, strength):
    """Knuth's dot diffusion (spec §7.2). Same-class pixels are 8 apart, so each class is one
    vectorized step and every neighbour receives at most one contribution per class."""
    h, w, _ = work.shape
    out = np.zeros((h, w), dtype=np.int64)
    for cls in range(64):
        cy, cx = (int(a[0]) for a in np.nonzero(_DOT_CLASS == cls))
        ys, xs = np.arange(cy, h, 8), np.arange(cx, w, 8)
        if not len(ys) or not len(xs):
            continue
        Y, X = np.meshgrid(ys, xs, indexing="ij")
        v = work[Y, X]
        idx = _nearest(v, pal)
        out[Y, X] = idx
        e = (v - pal[idx]) * strength
        # a neighbour's class only depends on the offset, so only the image border varies per pixel
        eligible = [(dx, dy, wt) for dx, dy, wt in _DOT_NEIGHBOURS if _DOT_CLASS[(cy + dy) % 8, (cx + dx) % 8] > cls]
        inside = [(X + dx >= 0) & (X + dx < w) & (Y + dy >= 0) & (Y + dy < h) for dx, dy, _ in eligible]
        W = np.zeros(Y.shape, dtype=np.int64)
        for (_, _, wt), ok in zip(eligible, inside):
            W += wt * ok
        for (dx, dy, wt), ok in zip(eligible, inside):
            ok = ok & (W > 0)
            coef = wt / W[ok]
            work[Y[ok] + dy, X[ok] + dx] += e[ok] * coef[:, None]
    return out


def _hash_noise(seed, h, w):
    """The `random` threshold map: lowbias32(lowbias32(lowbias32(seed) ^ y) ^ x) / 2^32."""
    rows = lowbias32(np.uint32(lowbias32(seed & _MASK)) ^ np.arange(h, dtype=np.uint32))
    return lowbias32(rows[:, None] ^ np.arange(w, dtype=np.uint32)[None, :]).astype(np.float64) / 4294967296.0


def _knoll(work, pal, strength):
    """Knoll pattern dithering (spec §7.3), vectorized over the whole image."""
    h, w, C = work.shape
    N = 16
    lum_p = pal[:, 0] if C == 1 else 0.299 * pal[:, 0] + 0.587 * pal[:, 1] + 0.114 * pal[:, 2]
    err = np.zeros_like(work)
    cands = np.empty((h, w, N), dtype=np.int64)
    for j in range(N):
        p = _nearest(work + err * strength, pal)
        cands[:, :, j] = p
        err = err + (work - pal[p])
    ordered = np.take_along_axis(cands, np.argsort(lum_p[cands], axis=-1, kind="stable"), axis=-1)
    pick = (_bayer(8)[np.arange(h)[:, None] % 8, np.arange(w)[None, :] % 8] * N) // 64
    return np.take_along_axis(ordered, pick[:, :, None], axis=-1)[:, :, 0]


def _threshold_map(algo, h, w, seed):
    if algo in _MATRIX_DEFS:
        m = get_matrix(algo)
        n = m.shape[0]
        return m[np.arange(h)[:, None] % n, np.arange(w)[None, :] % n]
    if algo == "random":
        return _hash_noise(seed, h, w)
    if algo == "triangular":
        return (_hash_noise(seed, h, w) + _hash_noise(seed ^ 0x9E3779B9, h, w)) * 0.5
    if algo == "rings":
        dx = np.arange(w, dtype=np.float64)[None, :] - (w - 1) / 2
        dy = np.arange(h, dtype=np.float64)[:, None] - (h - 1) / 2
        f = np.sqrt(dx * dx + dy * dy) / 8
        return f - np.floor(f)
    if algo == "ign":
        x = np.arange(w, dtype=np.float64)[None, :]
        y = np.arange(h, dtype=np.float64)[:, None]
        f = 0.06711056 * x + 0.00583715 * y
        f = 52.9829189 * (f - np.floor(f))
        return f - np.floor(f)
    return np.full((h, w), 0.5)


# ----------------------------------------------------------------------------- public API

@dataclass
class DitherResult:
    image: np.ndarray            # (h, w, 4) uint8 RGBA
    palette: list                # hex strings actually used
    settings: dict               # normalized recipe
    ms: float = 0.0
    engine: str = field(default=ENGINE)
    text: str | None = None      # ASCII art text when the last pass used ascii

    @property
    def width(self):
        return self.image.shape[1]

    @property
    def height(self):
        return self.image.shape[0]

    def to_pil(self):
        from PIL import Image
        return Image.fromarray(self.image, "RGBA")

    def save(self, path, scale=1, **kw):
        if str(path).lower().endswith(".txt"):  # ASCII art as text
            if self.text is None:
                raise ValueError("only ASCII recipes (ascii: true) can be saved as .txt")
            from pathlib import Path
            Path(path).write_text(self.text + "\n", encoding="utf-8", newline="\n")  # same bytes on every OS
            return path
        img = self.to_pil()
        if scale and scale > 1:
            from PIL import Image
            img = img.resize((img.width * scale, img.height * scale), Image.NEAREST)
        if str(path).lower().endswith((".jpg", ".jpeg")):
            img = img.convert("RGB")
        img.save(path, **kw)
        return path


def _run_algorithm(work, pv2, s):
    """Dither `work` (h, w, C) against palette values `pv2` (k, C); returns indices (h, w)."""
    h2, w2, C = work.shape
    k = pv2.shape[0]
    algo = s["algorithm"]
    if algo in KERNELS:
        return diffuse(np.ascontiguousarray(work, dtype=np.float64).reshape(-1), w2, h2, C,
                       np.ascontiguousarray(pv2).reshape(-1), KERNELS[algo], s["serpentine"],
                       s["strength"]).reshape(h2, w2)
    if algo == "riemersma":
        return riemersma(np.ascontiguousarray(work, dtype=np.float64).reshape(-1), w2, h2, C,
                         np.ascontiguousarray(pv2).reshape(-1), s["strength"]).reshape(h2, w2)
    if algo == "dot-diffusion":
        return _dot_diffuse(np.array(work, dtype=np.float64), pv2, s["strength"])
    if algo == "knoll-8":
        return _knoll(np.asarray(work, dtype=np.float64), pv2, s["strength"])
    if algo == "threshold":
        return _nearest(work, pv2)
    spread = _spread(pv2.reshape(-1).tolist(), k, C)
    if algo == "rgb-noise":  # one independent threshold map per channel (spec §8)
        t = np.stack([_hash_noise((s["seed"] + c) & _MASK, h2, w2) for c in range(C)], axis=-1)
        off = (t - 0.5) * s["strength"] * spread
    else:
        off = ((_threshold_map(algo, h2, w2, s["seed"]) - 0.5) * s["strength"] * spread)[:, :, None]
    return _nearest(work + off, pv2)


def _lum(a):
    return 0.299 * a[..., 0] + 0.587 * a[..., 1] + 0.114 * a[..., 2]


def _one_pass(rgba, s):
    """One pass of the pipeline over (h, w, 4) uint8 pixels. Returns (rgba, palette, text)."""
    h, w = rgba.shape[:2]
    sc = s["scale"]
    cell = 8 * sc if s["ascii"] else sc
    buf = _adjust(_downscale(rgba, cell), s)
    h2, w2 = buf.shape[:2]
    original = s["colorMode"] == "original"
    if original:
        pal = []
    elif s["adaptive"] >= 2:
        pal = median_cut(buf.reshape(-1, 3), s["adaptive"])
    else:
        pal = resolve_palette(s["palette"])
    pal_f = np.array(pal, dtype=np.float64).reshape(-1, 3)
    text = None
    ys, xs = np.arange(h), np.arange(w)

    if s["ascii"]:  # spec §10: dither cell luminance against 10 glyph levels
        levels = np.array([255 * i / 9 for i in range(10)])[:, None]
        idx = _run_algorithm(_lum(buf)[:, :, None], levels, s)
        lums = [0.299 * r + 0.587 * g + 0.114 * b for r, g, b in pal]
        lo = hi = 0
        for i in range(1, len(pal)):
            if lums[i] < lums[lo]:
                lo = i
            if lums[i] > lums[hi]:
                hi = i
        if original:
            bg = np.zeros(3, dtype=np.uint8)
            fg = np.floor(buf + 0.5).astype(np.uint8)
        else:
            bg = pal_f[lo].astype(np.uint8)
            fg = (pal_f[_nearest(buf, pal_f)] if s["colorMode"] == "rgb"
                  else np.broadcast_to(pal_f[hi], buf.shape)).astype(np.uint8)
        cy, cx = ys // cell, xs // cell
        gy, gx = (ys % cell) // sc, (xs % cell) // sc
        rows = np.array(ASCII_GLYPHS, dtype=np.int64)[idx[cy[:, None], cx[None, :]], gy[:, None]]
        on = ((rows >> (7 - gx[None, :])) & 1).astype(bool)
        colors = np.where(on[:, :, None], fg[cy[:, None], cx[None, :]], bg)
        text = "\n".join("".join(ASCII_CHARS[i] for i in row) for row in idx)
    else:
        if original:  # spec §9: pixelate in the image's own colors
            cells = np.floor(buf + 0.5).astype(np.uint8)
        else:
            if s["colorMode"] == "luminance":
                pv2, work = _lum(pal_f)[:, None], _lum(buf)[:, :, None]
            else:
                pv2, work = pal_f, buf
            cells = np.array(pal, dtype=np.uint8)[_run_algorithm(work, pv2, s)]
        colors = cells[ys[:, None] // sc, xs[None, :] // sc]
    out = np.empty((h, w, 4), dtype=np.uint8)
    out[:, :, :3] = colors
    out[:, :, 3] = rgba[:, :, 3]
    return out, [to_hex(c) for c in pal], text


def dither(image, settings=None, **kw):
    """Dither an image.

    image: PIL.Image, or numpy array (h, w), (h, w, 3) or (h, w, 4).
    settings: recipe dict (see spec/ALGORITHMS.md); keyword arguments override it.
    """
    t0 = time.perf_counter()
    s = normalize_settings(settings, **kw)
    out, pal, text = _one_pass(_to_rgba(image), s)
    for p in s["then"]:  # layered recipes (spec §11)
        out, pal, text = _one_pass(out, p)
    return DitherResult(out, pal, s, (time.perf_counter() - t0) * 1000.0, text=text)
