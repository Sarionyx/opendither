"""Keyframes panel (spec §14.1): one row per value, at a time, with an ease."""
from __future__ import annotations

import json

from PySide6.QtCore import Qt, Signal
from PySide6.QtWidgets import (
    QCheckBox, QComboBox, QDoubleSpinBox, QFrame, QGridLayout, QHBoxLayout, QLabel, QLineEdit, QPushButton, QVBoxLayout,
    QWidget,
)

from .. import ALGORITHMS, PALETTES, normalize_settings
from ..core import _EASES, _RANGES, MAX_KEYFRAMES

KEYS = [("scale", "Pixel size"), ("strength", "Diffusion"), ("brightness", "Brightness"), ("contrast", "Contrast"),
        ("saturation", "Saturation"), ("gamma", "Gamma"), ("sharpen", "Sharpen"), ("lowpoly", "Low-poly"),
        ("seed", "Seed"), ("algorithm", "Algorithm"), ("palette", "Palette"), ("colorMode", "Color mode"),
        ("invert", "Invert"), ("ascii", "ASCII"), ("chars", "Characters"), ("serpentine", "Serpentine")]
EASE_NAMES = {"linear": "Linear", "ease-in": "Ease in", "ease-out": "Ease out", "ease-in-out": "Ease in-out",
              "step": "Step (jump)"}
BOOLS = ("invert", "ascii", "serpentine")
CHOICES = {"algorithm": [(a["id"], a["name"]) for a in ALGORITHMS],
           "palette": [(p["id"], p["name"]) for p in PALETTES],
           "colorMode": [("luminance", "Luminance"), ("rgb", "RGB"), ("original", "Original")]}


def narrow(combo):
    """A combo box that fits the panel: it does not grow to its longest item."""
    combo.setSizeAdjustPolicy(QComboBox.AdjustToMinimumContentsLengthWithIcon)
    combo.setMinimumContentsLength(6)
    return combo


def rows_of(keyframes):
    """One (time, ease, key, value) row per value of the normalized keyframes."""
    return [(k["time"], k["ease"], key, v) for k in normalize_settings({"keyframes": keyframes})["keyframes"]
            for key, v in k["set"].items()]


class KeyframesPanel(QWidget):
    """Emits `changed(keyframes)`; the window owns the recipe. `current(key)` gives a new row's value."""
    changed = Signal(list)

    def __init__(self, current):
        super().__init__()
        self.current, self.rows, self._shown = current, [], None
        lay = QVBoxLayout(self)
        lay.setContentsMargins(0, 0, 0, 0)
        lay.setSpacing(4)
        self.box = QVBoxLayout()
        self.box.setSpacing(4)
        lay.addLayout(self.box)
        add = QPushButton("+ Add Keyframe")
        add.setProperty("small", True)
        add.setToolTip("Set a value at a time; values glide or switch between keyframes")
        add.clicked.connect(self._add)
        row = QHBoxLayout()
        row.addWidget(add)
        row.addStretch(1)
        lay.addLayout(row)

    def set_state(self, keyframes):
        rows = rows_of(keyframes)
        key = json.dumps(rows)
        if key == self._shown:
            return
        self.rows, self._shown = rows, key
        self._rebuild()

    def _emit(self, rows):
        rows = sorted(rows[:MAX_KEYFRAMES], key=lambda r: r[0])
        self.changed.emit([{"time": t, "ease": e, "set": {k: v}} for t, e, k, v in rows])

    def _edit(self, i, **patch):
        t, e, k, v = self.rows[i]
        t, e, k, v = patch.get("time", t), patch.get("ease", e), patch.get("key", k), patch.get("value", v)
        if "key" in patch:
            v = self.current(k)
        rows = list(self.rows)
        rows[i] = (t, e, k, v)
        self._emit(rows)

    def _add(self):
        t = self.rows[-1][0] + 1 if self.rows else 1.0
        self._emit(self.rows + [(min(t, 3600.0), "linear", "scale", self.current("scale"))])

    # ---------------------------------------------------------------- widgets
    def _rebuild(self):
        while self.box.count():
            w = self.box.takeAt(0).widget()
            if w:
                w.hide()
                w.setParent(None)
                w.deleteLater()
        if not self.rows:
            hint = QLabel("No keyframes. Add one to move a setting over time: a still image then plays as an "
                          "animation, and Export can save it as a GIF or a video.")
            hint.setObjectName("hint")
            hint.setWordWrap(True)
            self.box.addWidget(hint)
        for i, row in enumerate(self.rows):
            self.box.addWidget(self._row(i, *row))

    def _row(self, i, t, ease, key, value):
        w = QFrame()
        w.setObjectName("keyCard")
        w.setStyleSheet("#keyCard { border: 1px solid #404040; border-radius: 4px; }")
        w.setAttribute(Qt.WA_StyledBackground, True)
        g = QGridLayout(w)
        g.setContentsMargins(6, 5, 6, 6)
        g.setSpacing(4)
        g.setColumnStretch(1, 1)
        tm = QDoubleSpinBox()
        tm.setRange(0, 3600)
        tm.setDecimals(2)
        tm.setSingleStep(0.25)
        tm.setSuffix(" s")
        tm.setValue(t)
        tm.setKeyboardTracking(False)
        tm.setToolTip("Time of this keyframe")
        tm.valueChanged.connect(lambda v: self._edit(i, time=v))
        g.addWidget(tm, 0, 0)
        kc = narrow(QComboBox())
        for k, text in KEYS:
            kc.addItem(text, k)
        kc.setCurrentIndex(kc.findData(key))
        kc.activated.connect(lambda _i: self._edit(i, key=kc.currentData()))
        g.addWidget(kc, 0, 1)
        g.addWidget(self._value(i, key, value), 1, 1, 1, 2)
        ec = narrow(QComboBox())
        for e in _EASES:
            ec.addItem(EASE_NAMES[e], e)
        ec.setCurrentIndex(ec.findData(ease))
        ec.setToolTip("How the value moves towards this keyframe. Switching settings always jump.")
        ec.activated.connect(lambda _i: self._edit(i, ease=ec.currentData()))
        g.addWidget(ec, 1, 0)
        rm = QPushButton("×")
        rm.setProperty("ghost", True)
        rm.setProperty("glyph", True)
        rm.setFixedWidth(24)
        rm.setToolTip("Remove keyframe")
        rm.clicked.connect(lambda: self._emit(self.rows[:i] + self.rows[i + 1:]))
        g.addWidget(rm, 0, 2)
        return w

    def _value(self, i, key, value):
        if key in BOOLS:
            c = QCheckBox("on")
            c.setChecked(bool(value))
            c.toggled.connect(lambda on: self._edit(i, value=on))
            return c
        if key in CHOICES:
            c = narrow(QComboBox())
            for v, text in CHOICES[key]:
                c.addItem(text, v)
            if c.findData(value) < 0:  # a list of colors
                c.addItem("Custom", value)
            c.setCurrentIndex(c.findData(value))
            c.activated.connect(lambda _i: self._edit(i, value=c.currentData()))
            return c
        if key == "chars":
            e = QLineEdit(value)
            e.setMaxLength(64)
            e.editingFinished.connect(lambda: self._edit(i, value=normalize_settings({"chars": e.text()})["chars"]))
            return e
        lo, hi = _RANGES[key]
        s = QDoubleSpinBox()
        # ponytail: the seed field stops at ±2e9; the recipe itself takes up to 2^53
        s.setRange(max(lo, -2e9), min(hi, 2e9))
        s.setDecimals(0 if key in ("seed", "scale", "lowpoly") else 2)
        s.setValue(value)
        s.setKeyboardTracking(False)
        s.valueChanged.connect(lambda v: self._edit(i, value=int(v) if s.decimals() == 0 else v))
        return s
