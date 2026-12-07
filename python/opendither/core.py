"""OpenDither core. Implements spec/ALGORITHMS.md; outputs match spec/test-vectors.json."""
from __future__ import annotations

import base64
import math
import re
import time
from dataclasses import dataclass, field

import numpy as np

from ._bluenoise import BLUE_NOISE_64
from ._diffuse import ENGINE, PATHS, diffuse, queue_diffuse
from .palettes import PALETTES, find_look, find_palette

__all__ = [
    "ALGORITHMS", "KERNELS", "DEFAULTS", "ENGINE", "DitherResult",
    "dither", "normalize_settings", "resolve_palette", "parse_color", "to_hex",
    "get_matrix", "median_cut", "lowbias32", "detect_groups",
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
    "vertical": (1, [(0, 1, 1)]),
    "diagonal-1d": (1, [(1, 1, 1)]),
    "wide-fan": (32, [(1, 0, 10), (2, 0, 4), (-3, 1, 2), (-2, 1, 3), (-1, 1, 5), (0, 1, 6), (1, 1, 2)]),
    "cross-diffusion": (4, [(1, 0, 1), (2, 0, 1), (0, 1, 1), (0, 2, 1)]),
}
# run Floyd–Steinberg after their own step (spec §7.4, §7.5)
_FS_OFFSETS = {"floyd-noise", "floyd-blue", "edge-floyd"}
_FS_GLITCH = {"pixel-sort-h", "pixel-sort-v", "row-shift"}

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
    {"id": "wide-fan", "name": "Wide Fan", "group": "Error diffusion"},
    {"id": "cross-diffusion", "name": "Cross Diffusion", "group": "Error diffusion"},
    {"id": "floyd-noise", "name": "Floyd–Steinberg + Noise", "group": "Error diffusion"},
    {"id": "floyd-blue", "name": "Floyd–Steinberg + Blue Noise", "group": "Error diffusion"},
    {"id": "edge-floyd", "name": "Edge-Enhanced Floyd–Steinberg", "group": "Error diffusion"},
    {"id": "riemersma", "name": "Riemersma (Hilbert)", "group": "Error diffusion"},
    {"id": "z-order", "name": "Z-Order Scan", "group": "Error diffusion"},
    {"id": "spiral-scan", "name": "Spiral Scan", "group": "Error diffusion"},
    {"id": "dot-diffusion", "name": "Dot Diffusion (Knuth)", "group": "Error diffusion"},
    {"id": "simple-2d", "name": "Simple 2D", "group": "Error diffusion"},
    {"id": "horizontal", "name": "Horizontal (1D)", "group": "Error diffusion"},
    {"id": "vertical", "name": "Vertical (1D)", "group": "Error diffusion"},
    {"id": "diagonal-1d", "name": "Diagonal (1D)", "group": "Error diffusion"},
    {"id": "knoll-8", "name": "Knoll Pattern 8×8", "group": "Pattern"},
    {"id": "knoll-4", "name": "Knoll Pattern 4×4", "group": "Pattern"},
    {"id": "engrave", "name": "Engraving", "group": "Pattern"},
    {"id": "isolines", "name": "Isolines", "group": "Pattern"},
    {"id": "bayer-2", "name": "Bayer 2×2", "group": "Ordered"},
    {"id": "bayer-4", "name": "Bayer 4×4", "group": "Ordered"},
    {"id": "bayer-8", "name": "Bayer 8×8", "group": "Ordered"},
    {"id": "bayer-16", "name": "Bayer 16×16", "group": "Ordered"},
    {"id": "bayer-32", "name": "Bayer 32×32", "group": "Ordered"},
    {"id": "ordered-3", "name": "Ordered 3×3", "group": "Ordered"},
    {"id": "cluster-4", "name": "Clustered Dot 4×4", "group": "Ordered"},
    {"id": "cluster-8", "name": "Clustered Dot 8×8", "group": "Ordered"},
    {"id": "halftone-8", "name": "Halftone 8×8", "group": "Ordered"},
    {"id": "lines-h", "name": "Lines Horizontal", "group": "Ordered"},
    {"id": "lines-v", "name": "Lines Vertical", "group": "Ordered"},
    {"id": "lines-h-8", "name": "Thick Lines Horizontal", "group": "Ordered"},
    {"id": "lines-v-8", "name": "Thick Lines Vertical", "group": "Ordered"},
    {"id": "diagonal", "name": "Diagonal Lines", "group": "Ordered"},
    {"id": "anti-diagonal", "name": "Anti-Diagonal Lines", "group": "Ordered"},
    {"id": "blue-noise", "name": "Blue Noise", "group": "Ordered"},
    {"id": "halftone-16", "name": "Halftone 16×16", "group": "Ordered"},
    {"id": "rgb-halftone", "name": "RGB Screens", "group": "Ordered"},
    {"id": "diamond-8", "name": "Diamonds", "group": "Ordered"},
    {"id": "square-8", "name": "Squares", "group": "Ordered"},
    {"id": "cross-8", "name": "Crosses", "group": "Ordered"},
    {"id": "grid-8", "name": "Grid", "group": "Ordered"},
    {"id": "crosshatch-8", "name": "Crosshatch", "group": "Ordered"},
    {"id": "zigzag-8", "name": "Zigzag", "group": "Ordered"},
    {"id": "spiral-8", "name": "Spiral", "group": "Ordered"},
    {"id": "bricks-8", "name": "Bricks", "group": "Ordered"},
    {"id": "dots-offset-8", "name": "Offset Dots", "group": "Ordered"},
    {"id": "donut-8", "name": "Donuts", "group": "Ordered"},
    {"id": "star-8", "name": "Stars", "group": "Ordered"},
    {"id": "triangle-8", "name": "Triangles", "group": "Ordered"},
    {"id": "weave-8", "name": "Weave", "group": "Ordered"},
    {"id": "waves-16", "name": "Waves", "group": "Ordered"},
    {"id": "rings", "name": "Rings", "group": "Ordered"},
    {"id": "sunburst", "name": "Sunburst", "group": "Ordered"},
    {"id": "vortex", "name": "Vortex", "group": "Ordered"},
    {"id": "random", "name": "Random Noise", "group": "Noise"},
    {"id": "ign", "name": "Interleaved Gradient", "group": "Noise"},
    {"id": "triangular", "name": "Triangular Noise", "group": "Noise"},
    {"id": "rgb-noise", "name": "RGB Noise", "group": "Noise"},
    {"id": "value-noise", "name": "Value Noise", "group": "Noise"},
    {"id": "clouds", "name": "Clouds", "group": "Noise"},
    {"id": "block-noise", "name": "Block Noise", "group": "Noise"},
    {"id": "line-noise", "name": "Line Noise", "group": "Noise"},
    {"id": "column-noise", "name": "Column Noise", "group": "Noise"},
    {"id": "r2", "name": "R2 Sequence", "group": "Noise"},
    {"id": "pixel-sort-h", "name": "Pixel Sort Rows", "group": "Glitch"},
    {"id": "pixel-sort-v", "name": "Pixel Sort Columns", "group": "Glitch"},
    {"id": "row-shift", "name": "Row Shift", "group": "Glitch"},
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
    "chars": " .:-=+*#%@",
    "lowpoly": 0,
}

_MASK = 0xFFFFFFFF
# 8x8 glyphs for printable ASCII 32-126 (copy of spec/ascii-font.json)
ASCII_RAMP = " .:-=+*#%@"
ASCII_CHARS = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~"
ASCII_GLYPHS = [[0,0,0,0,0,0,0,0],[16,16,16,16,16,0,16,0],[40,40,0,0,0,0,0,0],[102,102,255,102,102,255,102,102],[16,60,80,56,20,120,16,0],[227,231,238,60,60,119,231,199],[48,72,80,32,84,72,52,0],[16,16,0,0,0,0,0,0],[8,16,32,32,32,16,8,0],[32,16,8,8,8,16,32,0],[0,153,90,60,255,60,90,153],[0,24,24,255,255,24,24,0],[0,0,0,0,0,48,16,32],[0,0,0,126,126,0,0,0],[0,0,0,0,0,24,24,0],[4,8,8,16,32,32,64,0],[56,68,76,84,100,68,56,0],[16,48,16,16,16,16,56,0],[56,68,4,24,32,64,124,0],[124,8,16,8,4,68,56,0],[8,24,40,72,124,8,8,0],[124,64,120,4,4,68,56,0],[24,32,64,120,68,68,56,0],[124,4,8,16,32,32,32,0],[56,68,68,56,68,68,56,0],[56,68,68,60,4,8,48,0],[0,24,24,0,0,24,24,0],[0,48,48,0,48,16,32,0],[8,16,32,64,32,16,8,0],[0,0,255,0,0,255,0,0],[32,16,8,4,8,16,32,0],[56,68,4,8,16,0,16,0],[60,126,219,223,223,222,112,62],[56,68,68,124,68,68,68,0],[120,68,68,120,68,68,120,0],[56,68,64,64,64,68,56,0],[112,72,68,68,68,72,112,0],[124,64,64,120,64,64,124,0],[124,64,64,120,64,64,64,0],[56,68,64,92,68,68,60,0],[68,68,68,124,68,68,68,0],[56,16,16,16,16,16,56,0],[28,8,8,8,8,72,48,0],[68,72,80,96,80,72,68,0],[64,64,64,64,64,64,124,0],[68,108,84,84,68,68,68,0],[68,68,100,84,76,68,68,0],[56,68,68,68,68,68,56,0],[120,68,68,120,64,64,64,0],[56,68,68,68,84,72,52,0],[120,68,68,120,80,72,68,0],[60,64,64,56,4,4,120,0],[124,16,16,16,16,16,16,0],[68,68,68,68,68,68,56,0],[68,68,68,68,68,40,16,0],[68,68,68,84,84,84,40,0],[68,68,40,16,40,68,68,0],[68,68,40,16,16,16,16,0],[124,4,8,16,32,64,124,0],[56,32,32,32,32,32,56,0],[64,32,32,16,8,8,4,0],[56,8,8,8,8,8,56,0],[16,40,68,0,0,0,0,0],[0,0,0,0,0,0,0,124],[32,16,0,0,0,0,0,0],[0,0,56,4,60,68,60,0],[64,64,88,100,68,68,120,0],[0,0,56,64,64,68,56,0],[4,4,52,76,68,68,60,0],[0,0,56,68,124,64,56,0],[24,36,32,112,32,32,32,0],[0,0,60,68,68,60,4,56],[64,64,88,100,68,68,68,0],[16,0,48,16,16,16,56,0],[8,0,24,8,8,8,72,48],[64,64,72,80,96,80,72,0],[48,16,16,16,16,16,56,0],[0,0,104,84,84,68,68,0],[0,0,88,100,68,68,68,0],[0,0,56,68,68,68,56,0],[0,0,120,68,68,120,64,64],[0,0,60,68,68,60,4,4],[0,0,88,100,64,64,64,0],[0,0,56,64,56,4,120,0],[32,32,112,32,32,36,24,0],[0,0,68,68,68,76,52,0],[0,0,68,68,68,40,16,0],[0,0,68,68,84,84,40,0],[0,0,68,40,16,40,68,0],[0,0,68,68,68,60,4,56],[0,0,124,8,16,32,124,0],[8,16,16,32,16,16,8,0],[16,16,16,16,16,16,16,0],[32,16,16,8,16,16,32,0],[0,0,32,84,8,0,0,0]]
MAX_LAYERS = 8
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
    chars = "".join(ch for ch in s["chars"] if 32 <= ord(ch) <= 126)[:64] if isinstance(s.get("chars"), str) else ""
    o["chars"] = chars if len(chars) >= 2 else DEFAULTS["chars"]
    lp = int(_clamp(math.trunc(_num(s.get("lowpoly"), 0)), 0, 64))
    o["lowpoly"] = 0 if lp < 2 else lp
    # layered recipes: at most 8 further passes / layers, never nested (spec §11, §13)
    then, layers = s.get("then"), s.get("layers")
    o["then"] = [] if _nested or not isinstance(then, list) else [
        normalize_settings(p, _nested=True) for p in then[:MAX_PASSES] if isinstance(p, dict)]
    o["layers"] = [] if _nested or not isinstance(layers, list) else [
        _normalize_layer(lay) for lay in layers[:MAX_LAYERS] if isinstance(lay, dict)]
    return o


_SELECTS = ("luminance", "edge", "hue", "group")


def _normalize_layer(lay):
    sel = lay.get("select") if lay.get("select") in _SELECTS else "luminance"
    top = 360.0 if sel == "hue" else 255.0
    groups = int(_clamp(math.trunc(_num(lay.get("groups"), 4)), 2, 16))
    recipe = lay.get("recipe")
    return {
        "select": sel,
        "min": _clamp(_num(lay.get("min"), 0.0), 0.0, top),
        "max": _clamp(_num(lay.get("max"), top), 0.0, top),
        "groups": groups,
        "group": int(_clamp(math.trunc(_num(lay.get("group"), 0)), 0, groups - 1)),
        "recipe": normalize_settings(recipe if isinstance(recipe, dict) else {}, _nested=True),
    }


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


_DOT_CENTRES = ((8, 4), (0, 12), (16, 12), (8, 20), (0, -4), (16, -4))


def _f_star(x, y, n):
    a, b = abs(2 * x + 1 - n), abs(2 * y + 1 - n)
    return 4 * min(min(a, b), abs(a - b)) + max(a, b)


def _f_weave(x, y, n):
    return abs(2 * (y % 4) + 1 - 4) if (x // 4 + y // 4) % 2 == 0 else abs(2 * (x % 4) + 1 - 4)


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
    "bayer-32": 32,
    "ordered-3": [[0, 7, 3], [6, 5, 2], [4, 1, 8]],
    "cluster-8": (8, _f_cluster),
    "lines-h-8": (8, lambda x, y, n: abs(2 * y + 1 - n)),
    "lines-v-8": (8, lambda x, y, n: abs(2 * x + 1 - n)),
    "anti-diagonal": (8, lambda x, y, n: abs(2 * ((x - y + n) % n) + 1 - n)),
    "dots-offset-8": (8, lambda x, y, n: min((2 * x + 1 - cx) ** 2 + (2 * y + 1 - cy) ** 2 for cx, cy in _DOT_CENTRES)),
    "donut-8": (8, lambda x, y, n: abs((2 * x + 1 - n) ** 2 + (2 * y + 1 - n) ** 2 - 32)),
    "star-8": (8, _f_star),
    "triangle-8": (8, lambda x, y, n: max(2 * abs(2 * x + 1 - n) + (2 * y + 1 - n), -2 * (2 * y + 1 - n))),
    "weave-8": (8, _f_weave),
    "waves-16": (16, lambda x, y, n: abs(2 * ((y + ((x % 16) - 8) ** 2 // 8) % 16) + 1 - n)),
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
    elif isinstance(d, list):  # explicit matrix
        n = len(d)
        t = (np.array(d, dtype=np.float64) + 0.5) / (n * n)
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
    if isinstance(x, (np.ndarray, np.generic)):
        x = np.asarray(x).astype(np.uint32)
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


def _knoll(work, pal, strength, bn=8):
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
    pick = (_bayer(bn)[np.arange(h)[:, None] % bn, np.arange(w)[None, :] % bn] * N) // (bn * bn)
    return np.take_along_axis(ordered, pick[:, :, None], axis=-1)[:, :, 0]


def _rnd(seed_hash, xs, ys):
    """The `random` value at integer points (xs, ys) (broadcast) for an already hashed seed."""
    xs = np.asarray(xs, dtype=np.int64).astype(np.uint32)
    ys = np.asarray(ys, dtype=np.int64).astype(np.uint32)
    return lowbias32(lowbias32(np.uint32(seed_hash) ^ ys) ^ xs).astype(np.float64) / 4294967296.0


def _value_noise(seed_hash, h, w, S):
    """spec §8 value noise with lattice spacing S."""
    x = np.arange(w, dtype=np.int64)[None, :]
    y = np.arange(h, dtype=np.int64)[:, None]
    i, j = x // S, y // S
    fx, fy = (x - S * i) / S, (y - S * j) / S
    sx, sy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
    r00, r10 = _rnd(seed_hash, i, j), _rnd(seed_hash, i + 1, j)
    r01, r11 = _rnd(seed_hash, i, j + 1), _rnd(seed_hash, i + 1, j + 1)
    a = r00 + (r10 - r00) * sx
    b = r01 + (r11 - r01) * sx
    return a + (b - a) * sy


def _centre_offsets(h, w):
    dx = np.broadcast_to(np.arange(w, dtype=np.float64)[None, :] - (w - 1) / 2, (h, w))
    dy = np.broadcast_to(np.arange(h, dtype=np.float64)[:, None] - (h - 1) / 2, (h, w))
    return dx, dy


def _pseudo_angle(dx, dy):
    """spec §8 pseudo-angle in [0, 4)."""
    with np.errstate(divide="ignore", invalid="ignore"):
        q = np.where(dy >= 0,
                     np.where(dx >= 0, dy / (dx + dy), 1 - dx / (-dx + dy)),
                     np.where(dx < 0, 2 - dy / (-dx - dy), 3 + dx / (dx - dy)))
    return np.where((dx == 0) & (dy == 0), 0.0, q)


def _fract(v):
    return v - np.floor(v)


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
    sh = lowbias32(seed & _MASK)
    if algo in ("sunburst", "vortex"):
        dx, dy = _centre_offsets(h, w)
        q = _pseudo_angle(dx, dy)
        return _fract(q * 8) if algo == "sunburst" else _fract(np.sqrt(dx * dx + dy * dy) / 8 + q / 4)
    if algo == "value-noise":
        return _value_noise(sh, h, w, 8)
    if algo == "clouds":
        n = [_value_noise(lowbias32((seed + c) & _MASK), h, w, S) for c, S in ((0, 32), (1, 16), (2, 8))]
        return (4 * n[0] + 2 * n[1] + n[2]) / 7
    x = np.arange(w, dtype=np.int64)[None, :]
    y = np.arange(h, dtype=np.int64)[:, None]
    if algo == "block-noise":
        return _rnd(sh, x // 4, y // 4)
    if algo == "line-noise":
        return np.broadcast_to(_rnd(sh, 0, y), (h, w))
    if algo == "column-noise":
        return np.broadcast_to(_rnd(sh, x, 0), (h, w))
    if algo == "r2":
        return _fract(0.5 + x.astype(np.float64) * 0.7548776662466927 + y.astype(np.float64) * 0.5698402909980532)
    return np.full((h, w), 0.5)


def _key(work):
    """spec §7.5 key: the value in luminance mode, the luminance of the channels in rgb mode."""
    return work[:, :, 0] if work.shape[2] == 1 else _lum(work)


def _pick_offsets(work, pv2, s):
    """spec §7.4 per-value pick offsets for the Floyd–Steinberg variants."""
    h, w, C = work.shape
    algo = s["algorithm"]
    if algo == "edge-floyd":
        pad = np.pad(work, ((1, 1), (1, 1), (0, 0)), mode="edge")
        total = np.zeros_like(work)
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                total = total + pad[1 + dy:1 + dy + h, 1 + dx:1 + dx + w]
        return (work - total / 9) * 2
    spread = _spread(pv2.reshape(-1).tolist(), pv2.shape[0], C)
    if algo == "floyd-blue":
        t = _threshold_map("blue-noise", h, w, s["seed"])
    else:
        t = _hash_noise(s["seed"], h, w)
    return np.repeat(((t - 0.5) * spread * 0.5)[:, :, None], C, axis=2)


def _glitch(work, s):
    """spec §7.5 rearrangements of the working buffer (returns a new array)."""
    h, w, C = work.shape
    algo = s["algorithm"]
    if algo == "row-shift":
        sh = lowbias32(s["seed"] & _MASK)
        u = _rnd(sh, 1, np.arange(h) // 4)
        d = np.where(u >= 0.5, np.floor(u * w / 4), 0).astype(np.int64)
        cols = (np.arange(w)[None, :] - d[:, None]) % w
        return work[np.arange(h)[:, None], cols]
    out = work.copy()
    src = work if algo == "pixel-sort-h" else work.transpose(1, 0, 2)
    dst = out if algo == "pixel-sort-h" else out.transpose(1, 0, 2)
    key = _key(src)
    for li in range(src.shape[0]):
        k = key[li]
        bright = k >= 64
        i, n = 0, len(k)
        while i < n:
            if not bright[i]:
                i += 1
                continue
            j = i
            while j < n and bright[j]:
                j += 1
            order = np.argsort(k[i:j], kind="stable")
            dst[li, i:j] = src[li, i:j][order]
            i = j
    return out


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
    flat_pv = np.ascontiguousarray(pv2).reshape(-1)
    if algo in KERNELS or algo in _FS_OFFSETS or algo in _FS_GLITCH:
        offs = None
        if algo in _FS_OFFSETS:
            offs = _pick_offsets(np.asarray(work, dtype=np.float64), pv2, s)
        elif algo in _FS_GLITCH:
            work = _glitch(np.asarray(work, dtype=np.float64), s)
        kernel = KERNELS.get(algo, KERNELS["floyd-steinberg"])
        return diffuse(np.ascontiguousarray(work, dtype=np.float64).reshape(-1), w2, h2, C, flat_pv, kernel,
                       s["serpentine"], s["strength"], offs).reshape(h2, w2)
    if algo in PATHS:
        return queue_diffuse(np.ascontiguousarray(work, dtype=np.float64).reshape(-1), w2, h2, C, flat_pv,
                             s["strength"], PATHS[algo]).reshape(h2, w2)
    if algo == "dot-diffusion":
        return _dot_diffuse(np.array(work, dtype=np.float64), pv2, s["strength"])
    if algo in ("knoll-8", "knoll-4"):
        return _knoll(np.asarray(work, dtype=np.float64), pv2, s["strength"], 8 if algo == "knoll-8" else 4)
    if algo == "threshold":
        return _nearest(work, pv2)
    spread = _spread(pv2.reshape(-1).tolist(), k, C)
    st = s["strength"]
    if algo == "rgb-noise":  # one independent threshold map per channel (spec §8)
        t = np.stack([_hash_noise((s["seed"] + c) & _MASK, h2, w2) for c in range(C)], axis=-1)
    elif algo == "rgb-halftone":  # channel c reads halftone-8 shifted by (3c, 5c)
        m = get_matrix("halftone-8")
        ys, xs = np.arange(h2)[:, None], np.arange(w2)[None, :]
        t = np.stack([m[(ys + 5 * c) % 8, (xs + 3 * c) % 8] for c in range(C)], axis=-1)
    elif algo == "engrave":
        K = _key(work)
        maps = [_threshold_map(a, h2, w2, s["seed"]) for a in ("crosshatch-8", "diagonal", "lines-h")]
        t = np.where(K < 85, maps[0], np.where(K < 170, maps[1], maps[2]))[:, :, None]
    elif algo == "isolines":
        t = _fract(_key(work) / 32)[:, :, None]
    else:
        t = _threshold_map(algo, h2, w2, s["seed"])[:, :, None]
    return _nearest(work + (t - 0.5) * st * spread, pv2)


def _lum(a):
    return 0.299 * a[..., 0] + 0.587 * a[..., 1] + 0.114 * a[..., 2]


_QUAD_ORDER = ((0, 0), (-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1))


def _low_poly(buf, c, seed):
    """spec §12: flat triangles over a jittered grid (experimental). Returns a new buffer."""
    h, w = buf.shape[:2]
    gw, gh = -(-w // c), -(-h // c)
    J = c // 3
    sh = lowbias32(seed & _MASK)
    ii = np.arange(gw + 1, dtype=np.int64)[None, :]
    jj = np.arange(gh + 1, dtype=np.int64)[:, None]
    hv = lowbias32(lowbias32(np.uint32(sh) ^ jj.astype(np.uint32)) ^ ii.astype(np.uint32)).astype(np.int64)
    jx = np.where((ii > 0) & (ii < gw), (hv & 0xFFFF) % (2 * J + 1) - J, 0)
    jy = np.where((jj > 0) & (jj < gh), (hv >> 16) % (2 * J + 1) - J, 0)
    VX = 2 * (ii * c + jx)
    VY = 2 * (jj * c + jy)
    diag = lowbias32(hv.astype(np.uint32)).astype(np.int64) & 1
    px = (2 * np.arange(w, dtype=np.int64) + 1)[None, :]
    py = (2 * np.arange(h, dtype=np.int64) + 1)[:, None]
    qi = (np.arange(w) // c)[None, :]
    qj = (np.arange(h) // c)[:, None]
    tri = np.full((h, w), -1, dtype=np.int64)

    def inside(a, b, d):
        (ax, ay), (bx, by), (dx, dy) = a, b, d
        e0 = (bx - ax) * (py - ay) - (by - ay) * (px - ax)
        e1 = (dx - bx) * (py - by) - (dy - by) * (px - bx)
        e2 = (ax - dx) * (py - dy) - (ay - dy) * (px - dx)
        return ((e0 >= 0) & (e1 >= 0) & (e2 >= 0)) | ((e0 <= 0) & (e1 <= 0) & (e2 <= 0))

    for di, dj in _QUAD_ORDER:
        i = qi + di + 0 * qj
        j = qj + dj + 0 * qi
        valid = (i >= 0) & (j >= 0) & (i < gw) & (j < gh) & (tri < 0)
        if not valid.any():
            continue
        ic, jc = np.clip(i, 0, gw - 1), np.clip(j, 0, gh - 1)
        A = (VX[jc, ic], VY[jc, ic])
        B = (VX[jc, ic + 1], VY[jc, ic + 1])
        C = (VX[jc + 1, ic], VY[jc + 1, ic])
        D = (VX[jc + 1, ic + 1], VY[jc + 1, ic + 1])
        base = 2 * (jc * gw + ic)
        d0 = diag[jc, ic] == 0
        first = np.where(d0, inside(A, B, D), inside(A, B, C))
        second = np.where(d0, inside(A, D, C), inside(B, D, C))
        tri = np.where(valid & first, base, np.where(valid & ~first & second, base + 1, tri))
    out = buf.copy()
    flat_tri = tri.reshape(-1)
    ok = flat_tri >= 0
    nt = 2 * gw * gh
    cnt = np.bincount(flat_tri[ok], minlength=nt).astype(np.float64)
    flat = buf.reshape(-1, 3)
    for ch in range(3):
        sums = np.zeros(nt)
        np.add.at(sums, flat_tri[ok], flat[ok, ch])  # unbuffered: sequential sums in raster order
        out.reshape(-1, 3)[ok, ch] = (sums / np.where(cnt > 0, cnt, 1))[flat_tri[ok]]
    return out


def _one_pass(rgba, s):
    """One pass of the pipeline over (h, w, 4) uint8 pixels. Returns (rgba, palette, text)."""
    h, w = rgba.shape[:2]
    sc = s["scale"]
    cell = 8 * sc if s["ascii"] else sc
    buf = _adjust(_downscale(rgba, cell), s)
    if s["lowpoly"] >= 2:
        buf = _low_poly(buf, s["lowpoly"], s["seed"])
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

    if s["ascii"]:  # spec §10: dither cell luminance against one level per ramp character
        ramp = s["chars"]
        N = len(ramp)
        levels = np.array([255 * i / (N - 1) for i in range(N)])[:, None]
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
        glyphs = np.array([ASCII_GLYPHS[ord(ch) - 32] for ch in ramp], dtype=np.int64)
        rows = glyphs[idx[cy[:, None], cx[None, :]], gy[:, None]]
        on = ((rows >> (7 - gx[None, :])) & 1).astype(bool)
        colors = np.where(on[:, :, None], fg[cy[:, None], cx[None, :]], bg)
        text = "\n".join("".join(ramp[i] for i in row) for row in idx)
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


def _group_colors(rgba, n):
    """spec §13 color groups: median cut of the source at scale 1."""
    return median_cut(_downscale(rgba, 1).reshape(-1, 3), n)


def detect_groups(image, n=4):
    """Detect `n` (2-16) color groups in an image, for layer UIs. Returns hex colors."""
    n = int(_clamp(math.trunc(_num(n, 4)), 2, 16))
    return [to_hex(c) for c in _group_colors(_to_rgba(image), n)]


def _in_range(v, lo, hi):
    return (v >= lo) & (v <= hi) if lo <= hi else (v >= lo) | (v <= hi)


def _layer_cells(M, lay, group_cache, src):
    """spec §13 step 3: which cells of M (h, w, 3) the layer selects."""
    sel = lay["select"]
    if sel == "luminance":
        return _in_range(_lum(M), lay["min"], lay["max"])
    if sel == "edge":
        L = _lum(M)
        p = np.pad(L, 1, mode="edge")
        h, w = L.shape

        def at(dx, dy):
            return p[1 + dy:1 + dy + h, 1 + dx:1 + dx + w]
        gx = (at(1, -1) + 2 * at(1, 0) + at(1, 1)) - (at(-1, -1) + 2 * at(-1, 0) + at(-1, 1))
        gy = (at(-1, 1) + 2 * at(0, 1) + at(1, 1)) - (at(-1, -1) + 2 * at(0, -1) + at(1, -1))
        return _in_range((np.abs(gx) + np.abs(gy)) / 8, lay["min"], lay["max"])
    if sel == "hue":
        r, g, b = M[:, :, 0], M[:, :, 1], M[:, :, 2]
        mx, mn = np.maximum(np.maximum(r, g), b), np.minimum(np.minimum(r, g), b)
        d = mx - mn
        with np.errstate(divide="ignore", invalid="ignore"):
            hr = (g - b) / d
            hr = np.where(hr < 0, hr + 6, hr)
            v = np.where(mx == r, hr, np.where(mx == g, (b - r) / d + 2, (r - g) / d + 4))
        return (d >= 8) & _in_range(60 * v, lay["min"], lay["max"])
    G = group_cache.get(lay["groups"])
    if G is None:
        G = group_cache[lay["groups"]] = np.array(_group_colors(src, lay["groups"]), dtype=np.float64).reshape(-1, 3)
    if lay["group"] >= len(G):
        return np.zeros(M.shape[:2], dtype=bool)
    return _nearest(M, G) == lay["group"]


def _apply_layers(out, src, layers):
    """spec §13: composite each layer's own pass (on the source) where its cells are selected."""
    h, w = src.shape[:2]
    group_cache = {}
    ys, xs = np.arange(h), np.arange(w)
    for lay in layers:
        r = lay["recipe"]
        S = 8 * r["scale"] if r["ascii"] else r["scale"]
        O = _one_pass(src, r)[0]
        cells = _layer_cells(_downscale(src, S), lay, group_cache, src)
        mask = cells[ys[:, None] // S, xs[None, :] // S]
        out[mask, :3] = O[mask, :3]


def dither(image, settings=None, **kw):
    """Dither an image.

    image: PIL.Image, or numpy array (h, w), (h, w, 3) or (h, w, 4).
    settings: recipe dict (see spec/ALGORITHMS.md); keyword arguments override it.
    """
    t0 = time.perf_counter()
    s = normalize_settings(settings, **kw)
    src = _to_rgba(image)
    out, pal, text = _one_pass(src, s)
    if s["layers"]:
        _apply_layers(out, src, s["layers"])
    for p in s["then"]:  # layered recipes (spec §11)
        out, pal, text = _one_pass(out, p)
    return DitherResult(out, pal, s, (time.perf_counter() - t0) * 1000.0, text=text)
