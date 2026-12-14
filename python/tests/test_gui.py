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
