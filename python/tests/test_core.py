import hashlib
import json
from pathlib import Path

import numpy as np
import pytest

import opendither as od

SPEC = Path(__file__).resolve().parents[2] / "spec"
VECTORS = json.loads((SPEC / "test-vectors.json").read_text(encoding="utf-8"))


def make_test_image(w, h):
    y, x = np.mgrid[0:h, 0:w]
    img = np.zeros((h, w, 4), dtype=np.uint8)
    img[:, :, 0] = (x * 255) // (w - 1)
    img[:, :, 1] = (y * 255) // (h - 1)
    img[:, :, 2] = (x * x + 3 * x * y) % 256
    img[:, :, 3] = 255 - ((x * y) % 64)
    return img


IMG = make_test_image(VECTORS["width"], VECTORS["height"])


@pytest.mark.parametrize("case", VECTORS["cases"], ids=lambda c: json.dumps(c["settings"]))
def test_matches_reference_vectors(case):
    res = od.dither(IMG, case["settings"])
    assert hashlib.sha256(res.image.tobytes()).hexdigest() == case["sha256"]
    text = None if res.text is None else hashlib.sha256(res.text.encode("utf-8")).hexdigest()
    assert text == case.get("text_sha256")


def test_palettes_match_spec():
    spec = json.loads((SPEC / "palettes.json").read_text(encoding="utf-8"))
    assert spec == od.PALETTES


def test_algorithm_ids_cover_spec():
    ids = {a["id"] for a in od.ALGORITHMS}
    assert set(od.KERNELS) <= ids
    assert len(ids) == len(od.ALGORITHMS)


def test_only_palette_colors_and_mid_gray():
    flat = np.full((256, 256, 3), 128, np.uint8)
    for a in od.ALGORITHMS:
        out = od.dither(flat, algorithm=a["id"]).image
        assert set(np.unique(out[:, :, 0])) <= {0, 255}, a["id"]
        if a["id"] not in ("threshold", "isolines"):  # not tone-preserving by design
            assert abs(out[:, :, 0].mean() - 128) < 20, a["id"]


def test_inputs_and_scale():
    from PIL import Image

    gray = np.linspace(0, 255, 70 * 33).reshape(33, 70).astype(np.uint8)
    res = od.dither(gray, scale=4, algorithm="bayer-4")
    assert res.image.shape == (33, 70, 4)
    res2 = od.dither(Image.fromarray(gray), scale=4, algorithm="bayer-4")
    assert np.array_equal(res.image, res2.image)


def test_recipe_normalization():
    s = od.normalize_settings({"scale": "3.7", "strength": 9, "adaptive": 1, "invert": "false", "algorithm": "nope"})
    assert s["scale"] == 3 and s["strength"] == 2 and s["adaptive"] == 0
    assert s["invert"] is False and s["algorithm"] == "floyd-steinberg"
    assert od.resolve_palette("#000, #fff") == [(0, 0, 0), (255, 255, 255)]
    assert od.parse_color("#fa0") == (255, 170, 0)


def test_matrices_are_permutations():
    for algo in [a for a in od.core._MATRIX_DEFS]:
        m = od.get_matrix(algo)
        n = m.shape[0]
        assert sorted(np.round(m.ravel() * n * n - 0.5).astype(int)) == list(range(n * n)), algo


def test_embedded_blue_noise_matches_spec():
    from opendither._bluenoise import BLUE_NOISE_64

    assert BLUE_NOISE_64 == (SPEC / "blue-noise-64.txt").read_text().strip()


@pytest.mark.parametrize("algo", ["riemersma", "dot-diffusion", "z-order", "spiral-scan"])
def test_curve_and_class_algorithms_visit_every_pixel(algo):
    white = np.full((13, 21, 3), 255, np.uint8)  # odd, non-square size; unvisited pixels would stay black
    assert (od.dither(white, algorithm=algo).image[:, :, :3] == 255).all()


def test_dot_class_matrix_is_permutation():
    from opendither.core import _DOT_CLASS

    assert sorted(_DOT_CLASS.ravel().tolist()) == list(range(64))


def test_looks_match_spec_and_are_valid():
    assert json.loads((SPEC / "looks.json").read_text(encoding="utf-8")) == od.LOOKS
    for look in od.LOOKS:
        s = od.normalize_settings({"look": look["id"]})
        assert s["algorithm"] == look["recipe"].get("algorithm", od.DEFAULTS["algorithm"]), look["id"]
        od.dither(IMG, look=look["id"])  # every look renders
        assert s["adaptive"] or od.find_palette(s["palette"]) or isinstance(s["palette"], list), look["id"]
        for lay in s["layers"]:  # layer recipes use known algorithms and palettes too
            assert lay["recipe"]["algorithm"] == (lay["recipe"] and look["recipe"]["layers"][s["layers"].index(lay)]["recipe"].get("algorithm", od.DEFAULTS["algorithm"])), look["id"]


def test_look_is_a_base_that_explicit_keys_override():
    s = od.normalize_settings({"look": "newspaper", "contrast": -5})
    assert s["algorithm"] == "halftone-8" and s["palette"] == "newsprint" and s["contrast"] == -5
    assert od.normalize_settings({"look": "no-such-look"})["algorithm"] == od.DEFAULTS["algorithm"]


def test_cli_look_and_list(tmp_path, capsys):
    from PIL import Image

    from opendither.cli import main

    src = tmp_path / "in.png"
    Image.fromarray(make_test_image(32, 24)).save(src)
    assert main([str(src), "-o", str(tmp_path / "out.png"), "--look", "pocket-console", "--scale", "1"]) == 0
    out = np.asarray(Image.open(tmp_path / "out.png").convert("RGB"))
    assert {od.to_hex(c) for c in out.reshape(-1, 3)} <= set(od.find_palette("pocket-green")["colors"])
    assert main(["--list"]) == 0 and "pocket-console" in capsys.readouterr().out


def test_cli_keeps_gif_animation(tmp_path):
    from PIL import Image, ImageSequence

    from opendither.cli import main

    frames = [Image.fromarray(np.roll(make_test_image(40, 30), 7 * i, axis=1)).convert("RGB") for i in range(3)]
    src = tmp_path / "clip.gif"
    frames[0].save(src, save_all=True, append_images=frames[1:], duration=[80, 120, 160], loop=0)
    assert main([str(src), "--look", "ega-retro", "--save-recipe", str(tmp_path / "r.json")]) == 0
    with Image.open(tmp_path / "clip-dithered.gif") as out:
        got = [(f.copy().convert("RGB"), f.info["duration"]) for f in ImageSequence.Iterator(out)]
    assert [d for _, d in got] == [80, 120, 160]
    allowed = set(od.find_palette("ega-16")["colors"])
    for img, _ in got:
        assert {od.to_hex(c) for c in np.asarray(img).reshape(-1, 3)} <= allowed
    assert json.loads((tmp_path / "r.json").read_text())["palette"] == "ega-16"


# ---------------------------------------------------------------- untrusted input


def test_hostile_recipes_are_bounded_or_ignored():
    with pytest.raises(ValueError):
        od.resolve_palette(["#000000"] * 257)
    with pytest.raises(ValueError):
        od.resolve_palette(",".join(["#fff"] * 300))
    with pytest.raises(ValueError):
        od.parse_color("red; background: url(x)")
    assert od.resolve_palette({"not": "a list"}) == [(0, 0, 0), (255, 255, 255)]
    s = od.normalize_settings({"algorithm": "<script>", "scale": 1e9, "adaptive": -5, "look": {"x": 1}, "__class__": 1})
    assert s["algorithm"] == "floyd-steinberg" and s["scale"] == 64 and s["adaptive"] == 0


def test_cli_refuses_decompression_bombs(tmp_path, capsys):
    from PIL import Image

    from opendither.cli import main

    bomb = tmp_path / "bomb.png"
    Image.new("1", (10_000, 9_500)).save(bomb)  # ~95 MP of zeros compresses to a tiny file
    good = tmp_path / "ok.png"
    Image.fromarray(make_test_image(16, 16)).save(good)
    assert main([str(bomb), str(good), "-o", str(tmp_path / "out")]) == 1
    assert "skipped" in capsys.readouterr().err
    assert (tmp_path / "out" / "ok-dithered.png").exists() and not (tmp_path / "out" / "bomb-dithered.png").exists()


# ---------------------------------------------------------------- v0.2 features


def test_ascii_font_matches_spec_and_text_shape():
    spec = json.loads((SPEC / "ascii-font.json").read_text(encoding="utf-8"))
    assert od.core.ASCII_CHARS == spec["chars"] and od.core.ASCII_GLYPHS == spec["glyphs"]
    assert od.core.ASCII_RAMP == spec["ramp"] and len(spec["glyphs"]) == 95
    res = od.dither(IMG, ascii=True, scale=1)  # 64x48 image, 8x8 cells
    lines = res.text.split("\n")
    assert len(lines) == 6 and {len(line) for line in lines} == {8}
    assert set(res.text) <= set(spec["chars"] + "\n")


def test_original_colors_pixelate_without_palette():
    res = od.dither(IMG, colorMode="original", scale=4)
    assert res.palette == []
    block = res.image[:4, :4, :3].reshape(-1, 3)
    assert (block == block[0]).all()
    assert abs(int(block[0, 0]) - IMG[:4, :4, 0].mean()) <= 0.5


def test_layered_recipes_are_bounded_and_flat():
    s = od.normalize_settings({"then": [{"look": "newspaper", "then": [{"ascii": True}]}] * 20 + ["junk"]})
    assert len(s["then"]) == 8 and s["then"][0]["algorithm"] == "halftone-8" and s["then"][0]["then"] == []


def test_cli_writes_ascii_text(tmp_path):
    from PIL import Image

    from opendither.cli import main

    src = tmp_path / "in.png"
    Image.fromarray(IMG).save(src)
    assert main([str(src), "-o", str(tmp_path / "art.txt"), "--ascii"]) == 0
    assert (tmp_path / "art.txt").read_text(encoding="utf-8").count("\n") == 6


# ---------------------------------------------------------------- v0.3 features


def test_algorithm_list_matches_the_js_reference():
    import re

    js = (SPEC.parent / "js" / "src" / "opendither.js").read_text(encoding="utf-8")
    ids = re.findall(r"\{ id: '([^']+)', name: '[^']+', group: '[^']+' \}", js)
    assert ids == [a["id"] for a in od.ALGORITHMS] and len(ids) == 79


def test_chars_lowpoly_and_layers_are_normalized_and_bounded():
    assert od.normalize_settings({"chars": "aé"})["chars"] == " .:-=+*#%@"
    assert len(od.normalize_settings({"chars": "x" * 100})["chars"]) == 64
    assert od.normalize_settings({"lowpoly": 1})["lowpoly"] == 0
    assert od.normalize_settings({"lowpoly": 999})["lowpoly"] == 64
    s = od.normalize_settings({"layers": [{"select": "nope", "group": 99, "recipe": {"layers": [{}], "then": [{}]}}] * 20 + ["junk"]})
    assert len(s["layers"]) == 8
    lay = s["layers"][0]
    assert lay["select"] == "luminance" and lay["group"] == 3
    assert lay["recipe"]["layers"] == [] and lay["recipe"]["then"] == []
    assert od.normalize_settings({"layers": [{"select": "hue"}]})["layers"][0]["max"] == 360


def test_detect_groups_finds_the_colors():
    img = np.zeros((8, 8, 3), np.uint8)
    img[:4, :, 0] = 255
    assert sorted(od.detect_groups(img, 2)) == ["#000000", "#ff0000"]


def test_lowpoly_makes_flat_triangles():
    res = od.dither(IMG, colorMode="original", lowpoly=16)
    assert len(np.unique(res.image[:, :, :3].reshape(-1, 3), axis=0)) <= 2 * 4 * 3  # 2 triangles per 16px quad
