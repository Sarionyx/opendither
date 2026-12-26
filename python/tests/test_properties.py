"""Property-based tests: invariants that must hold for any image and any recipe.

The fixed vectors check exact outputs for chosen cases. These let Hypothesis search for an input
that breaks a rule, and shrink it to the smallest failing example.
"""
import json

import numpy as np
import pytest

hypothesis = pytest.importorskip("hypothesis")
from hypothesis import given, settings  # noqa: E402
from hypothesis import strategies as st  # noqa: E402

import opendither as od  # noqa: E402
from opendither._spec_data import LOOKS, PALETTES  # noqa: E402

ALGOS = [a["id"] for a in od.ALGORITHMS]
SETTINGS = settings(max_examples=int(__import__("os").environ.get("PROPERTY_EXAMPLES", 60)), deadline=None)


@st.composite
def images(draw, max_side=24):
    h, w = draw(st.integers(1, max_side)), draw(st.integers(1, max_side))
    seed = draw(st.integers(0, 2**32 - 1))
    return np.random.default_rng(seed).integers(0, 256, (h, w, 4), dtype=np.uint8)


def recipes():
    return st.fixed_dictionaries({}, optional={
        "algorithm": st.sampled_from(ALGOS),
        "colorMode": st.sampled_from(["mono", "rgb", "original"]),
        "palette": st.sampled_from([p["id"] for p in PALETTES]),
        "look": st.sampled_from([lk["id"] for lk in LOOKS]),
        "brightness": st.integers(-150, 150),
        "contrast": st.integers(-150, 150),
        "saturation": st.integers(-150, 150),
        "gamma": st.floats(0, 10, allow_nan=False),
        "sharpen": st.integers(-10, 200),
        "scale": st.integers(0, 40),
        "strength": st.floats(-1, 5, allow_nan=False),
        "seed": st.integers(-10, 10**6),
        "adaptive": st.integers(0, 300),
        "invert": st.booleans(),
        "serpentine": st.booleans(),
        "ascii": st.booleans(),
        "lowpoly": st.integers(0, 100),
    })


def hexes(colors):
    return {tuple(int(c[i:i + 2], 16) for i in (1, 3, 5)) for c in colors}


@SETTINGS
@given(images(), recipes())
def test_output_has_the_input_size_and_alpha_and_is_deterministic(img, recipe):
    a, b = od.dither(img, recipe), od.dither(img, recipe)
    assert a.image.shape == img.shape and a.image.dtype == np.uint8
    assert (a.image[:, :, 3] == img[:, :, 3]).all()
    assert (a.image == b.image).all() and a.text == b.text


@SETTINGS
@given(images(), st.sampled_from(ALGOS), st.sampled_from(PALETTES), st.sampled_from(["mono", "rgb"]))
def test_every_output_color_is_in_the_palette(img, algo, palette, mode):
    res = od.dither(img, {"algorithm": algo, "palette": palette["id"], "colorMode": mode})
    assert {tuple(p) for p in res.image[:, :, :3].reshape(-1, 3)} <= hexes(palette["colors"])


@SETTINGS
@given(st.dictionaries(st.sampled_from(["algorithm", "palette", "scale", "contrast", "chars", "gamma", "layers",
                                        "then", "colorMode", "adaptive", "lowpoly", "keyframes", "loop", "audio", "junk"]),
                       st.one_of(st.none(), st.booleans(), st.integers(-10**9, 10**9), st.text(max_size=80),
                                 st.floats(allow_nan=True), st.lists(st.integers(), max_size=3))))
def test_any_json_recipe_normalizes_to_a_fixed_point(recipe):
    """Untrusted recipes (files, the MCP server) never crash, and normalizing twice changes nothing."""
    once = od.normalize_settings(recipe)
    assert od.normalize_settings(once) == once
    json.dumps(once)  # always serializable, so it can be saved as a recipe file


JUNK = st.one_of(st.none(), st.booleans(), st.integers(-10**9, 10**9), st.text(max_size=8), st.floats(allow_nan=True))
KEYFRAMES = st.lists(st.fixed_dictionaries({}, optional={
    "time": st.one_of(st.floats(0, 10), JUNK), "ease": st.one_of(st.sampled_from(["linear", "ease-in", "ease-out", "ease-in-out", "step"]), JUNK),
    "set": st.one_of(recipes(), st.dictionaries(st.sampled_from(["scale", "palette", "invert", "seed", "chars", "junk"]), JUNK)),
}), max_size=4)


@SETTINGS
@given(recipes(), KEYFRAMES, st.booleans(), st.floats(allow_nan=True))
def test_keyframes_give_a_normalized_recipe_at_any_time(recipe, keyframes, loop, t):
    rec = dict(recipe, keyframes=keyframes, loop=loop)
    once = od.normalize_settings(rec)
    assert od.normalize_settings(once) == once
    times = [k["time"] for k in once["keyframes"]]
    assert times == sorted(times)
    now = od.recipe_at(rec, t)
    assert now["keyframes"] == [] and od.normalize_settings(now) == now


@SETTINGS
@given(st.dictionaries(st.sampled_from([e["id"] for e in od.AUDIO_EFFECTS] + ["junk"]), JUNK), st.integers(0, 3000),
       st.integers(1, 2), st.integers(-2**40, 2**40))
def test_sound_effects_keep_the_length(effects, n, channels, seed):
    x = np.random.default_rng(1).integers(-32768, 32768, (n, channels)).astype(np.int16)
    y = od.apply_audio(x, 8000, effects, seed)
    assert y.shape == x.shape and y.dtype == np.int16
    assert (y == od.apply_audio(x, 8000, effects, seed)).all()
