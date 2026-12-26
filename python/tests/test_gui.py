"""The desktop app, driven offscreen: open, render, apply a recipe, export, close."""
import json
import os
import time

import numpy as np
import pytest
from PIL import Image

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
pytest.importorskip("PySide6.QtWidgets", exc_type=ImportError)
from PySide6.QtCore import QCoreApplication  # noqa: E402
from PySide6.QtWidgets import QApplication  # noqa: E402

import opendither as od  # noqa: E402


@pytest.fixture(scope="module")
def app():
    QCoreApplication.setOrganizationName("OpenDither-tests")  # never touch the user's own settings
    QCoreApplication.setApplicationName("OpenDither-tests")
    a = QApplication.instance() or QApplication([])
    from PySide6.QtCore import QSettings
    QSettings().clear()
    yield a
    QSettings().clear()


@pytest.fixture
def win(app, monkeypatch):
    from opendither.gui.window import MainWindow

    w = MainWindow()
    w.warnings = []
    monkeypatch.setattr(w, "_warn", lambda title, text: w.warnings.append((title, text)))  # no modal dialogs
    yield w
    w.close()


def rendered(win, timeout=30):
    end = time.monotonic() + timeout
    while (win._busy or win._pending or win.result is None) and time.monotonic() < end:
        QApplication.processEvents()
        time.sleep(0.01)
    assert win.result is not None, "render did not finish"
    return win.result


@pytest.fixture
def photo(tmp_path):
    y, x = np.mgrid[0:48, 0:64]
    img = np.stack([(x * 255) // 63, (y * 255) // 47, (x * x + 3 * x * y) % 256], -1).astype(np.uint8)
    path = tmp_path / "photo.png"
    Image.fromarray(img).save(path)
    return path


def test_open_render_and_export_match_the_engine(win, photo, tmp_path):
    win.open_path(photo)
    res = rendered(win)
    expected = od.dither(np.asarray(Image.open(photo).convert("RGBA")), win.recipe())
    assert (res.image == expected.image).all()

    full = win.full_result()
    out = tmp_path / "out.png"
    full.save(out, scale=2)
    assert Image.open(out).size == (128, 96)
    assert not win.warnings


def test_recipe_files_restyle_the_open_image(win, photo, tmp_path):
    recipe = {"look": "newspaper", "layers": [{"select": "edge", "min": 30, "recipe": {"ascii": True}}]}
    (tmp_path / "r.json").write_text(json.dumps(recipe))
    win.open_path(photo)
    rendered(win)
    win.result = None
    win.open_path(tmp_path / "r.json")
    res = rendered(win)
    assert win.recipe()["algorithm"] == "halftone-8" and win.recipe()["layers"]
    assert (res.image == od.dither(np.asarray(Image.open(photo).convert("RGBA")), win.recipe()).image).all()


def test_bad_files_warn_instead_of_crashing(win, tmp_path):
    (tmp_path / "broken.png").write_bytes(b"not an image")
    (tmp_path / "broken.json").write_text("{not json")
    win.open_path(tmp_path / "broken.png")
    win.open_path(tmp_path / "broken.json")
    assert [t for t, _ in win.warnings] == ["Open Image", "Recipe"]
    assert win.src is None


def test_sample_reset_and_close(win):
    win.open_sample()
    rendered(win)
    win.set("contrast", 40)
    win.reset_all()
    assert win.recipe()["contrast"] == 0
    win.close_doc()
    assert win.src is None and win.result is None


def test_welcome_shows_until_an_image_is_open(win):
    assert not win.canvas.welcome.isHidden()
    win.open_sample()
    assert win.canvas.welcome.isHidden()
    win.close_doc()
    assert not win.canvas.welcome.isHidden()


def test_video_export_without_ffmpeg_explains_how_to_install_it(win, monkeypatch):
    from opendither import video as V
    from opendither.gui import media

    monkeypatch.setattr(media.V, "has_ffmpeg", lambda: False)
    shown = []
    monkeypatch.setattr(win, "_ffmpeg_dialog", lambda: shown.append(True))
    win.open_sample()
    rendered(win)
    win.toggle_record()
    assert shown and win.recorder is None
    assert V.ffmpeg_install_command() in V.ffmpeg_help()


def test_help_menu_opens_releases_and_issues_in_the_browser(win, monkeypatch):
    from opendither.gui import window

    opened = []
    monkeypatch.setattr(window.QDesktopServices, "openUrl", lambda url: opened.append(url.toString()))
    win.a_updates.trigger()
    win.a_bug.trigger()
    assert opened == [window.RELEASES, window.NEW_ISSUE]


def test_keyframes_layers_palette_files_and_svg(win, photo, tmp_path, monkeypatch):
    from PySide6.QtWidgets import QFileDialog
    win.open_path(photo)
    rendered(win)
    # a keyframe row from the panel becomes a keyframe in the recipe, and the image animates
    win.keyframes_panel._add()
    assert win.recipe()["keyframes"] == [{"time": 1.0, "ease": "linear", "set": {"scale": 1}}]
    win.keyframes_panel._edit(0, value=9)
    win.keyframes_panel._edit(0, ease="step")
    assert win.recipe()["keyframes"] == [{"time": 1.0, "ease": "step", "set": {"scale": 9}}]
    assert win.animating() and win._tick_timer.isActive()
    win.t0 -= 1.5  # 1.5 s in: past the step
    assert win.frame_recipe()["scale"] == 9
    win.set("loop", True)
    assert win.frame_recipe()["scale"] == 1  # 1.5 s wraps to 0.5 s with loop
    win.keyframes_panel._edit(0, key="algorithm")
    assert win.recipe()["keyframes"][0]["set"] == {"algorithm": "floyd-steinberg"}
    # detected colors are kept in the layers
    win.layers_panel.count.setValue(3)
    win.layers_panel._detect_colors()
    layers = win.recipe()["layers"]
    assert len(layers) == 3 and all(len(L["colors"]) == 3 for L in layers)
    # palette files round-trip
    (tmp_path / "p.hex").write_text("1a1c2c\n5d275d\nb13e53\n")
    monkeypatch.setattr(QFileDialog, "getOpenFileName", lambda *a, **k: (str(tmp_path / "p.hex"), ""))
    win.import_palette()
    assert win.recipe()["palette"] == ["#1a1c2c", "#5d275d", "#b13e53"]
    monkeypatch.setattr(QFileDialog, "getSaveFileName", lambda *a, **k: (str(tmp_path / "out.gpl"), ""))
    win.save_palette()
    assert od.read_palette_file((tmp_path / "out.gpl").read_text()) == ["#1a1c2c", "#5d275d", "#b13e53"]
    # still image with keyframes: the export dialog offers the animation; SVG export of a frame
    monkeypatch.setattr(QFileDialog, "getSaveFileName", lambda *a, **k: (str(tmp_path / "out.svg"), ""))
    win.export_dialog()
    assert (tmp_path / "out.svg").read_text().startswith("<svg ")
    assert not win.warnings


def test_steady_keeps_still_parts_of_live_frames(win, photo):
    win.open_path(photo)
    win.set("algorithm", "random")
    rendered(win)
    win.set_anim("steady", 4)
    win.set_anim("boil", True)
    win.result = None
    win.request_render()
    first = rendered(win).image.copy()
    win.result = None
    win.request_render()  # boil: a new seed, but the picture did not change
    assert (rendered(win).image == first).all()


@pytest.mark.skipif(not __import__("opendither.video").video.has_ffmpeg(), reason="needs FFmpeg")
def test_still_image_keyframes_export_as_an_animation(win, photo, tmp_path):
    win.open_path(photo)
    rendered(win)
    win.set("keyframes", [{"time": 0.4, "set": {"scale": 4}}])
    win.export_still_animation(str(tmp_path / "a.gif"))
    end = time.monotonic() + 60
    while win._jobs and time.monotonic() < end:
        QApplication.processEvents()
        time.sleep(0.01)
    with Image.open(tmp_path / "a.gif") as im:
        assert 2 <= im.n_frames <= 11  # 0.4 s at 25 fps plus the last keyframe; FFmpeg merges identical frames
    assert not win.warnings


def test_stacked_algorithms_undo_surprise_and_divider(win, photo):
    win.open_path(photo)
    rendered(win)
    win.passes_panel._add()
    win.passes_panel._add()
    win._remember()
    passes = win.settings["then"]
    assert len(passes) == 2 and passes[0]["scale"] == 2 and passes[0]["algorithm"] != passes[1]["algorithm"]
    win.passes_panel._move(0, 1)
    assert win.settings["then"][1] == passes[0]
    win.undo(-1)
    assert [p["algorithm"] for p in win.settings["then"]] == [p["algorithm"] for p in passes]
    win.undo(1)
    assert win.settings["then"][1]["algorithm"] == passes[0]["algorithm"]
    win.undo(-1)
    win.undo(-1)
    assert win.settings["then"] == []
    win.set("audio", {"echo": 40})
    win.surprise()
    assert win.settings["audio"] == {"echo": 40}
    rendered(win)
    # the divider can be grabbed with the hand tool
    win.set_compare(True)
    r = win.canvas.image_rect()
    assert win.canvas._near_split(r.x() + r.width() / 2) and not win.canvas._near_split(r.x())


def test_gallery_previews_every_algorithm(win, photo):
    from opendither.gui.gallery import Gallery

    win.open_path(photo)
    rendered(win)
    g = Gallery("Algorithms", [(a["name"], a["group"], {"algorithm": a["id"]}, a["id"]) for a in od.ALGORITHMS], win.src, win)
    while g._next < len(od.ALGORITHMS):
        g._draw()
    g.search.setText("atkinson")
    shown = [i for i in range(g.list.count()) if not g.list.item(i).isHidden()]
    assert len(shown) == 1
    g._pick(g.list.item(shown[0]))
    assert g.chosen == "atkinson"


def test_sound_effects_play_next_to_the_muted_video(win, tmp_path):
    from opendither import video as V
    from opendither.gui import media

    if not V.has_ffmpeg() or media.QMediaPlayer is None:
        pytest.skip("needs ffmpeg and Qt Multimedia")
    import subprocess
    src = tmp_path / "clip.mp4"
    subprocess.run([V.ffmpeg_path(), "-v", "error", "-f", "lavfi", "-i", "testsrc2=s=64x48:d=1:r=10", "-f", "lavfi", "-i",
                    "sine=d=1", "-pix_fmt", "yuv420p", str(src)], check=True)
    win.open_path(src)
    win.set("audio", {"bitcrush": 80})
    end = time.monotonic() + 20
    while not (win.live and win.live["wet"]) and time.monotonic() < end:
        QApplication.processEvents()
        time.sleep(0.01)
    wet = win.live["wet"]
    assert wet and win.live["out"].isMuted() and os.path.getsize(wet[1]) > 100_000
    live = win.live
    win.stop_live()
    assert live["wet"] is None
