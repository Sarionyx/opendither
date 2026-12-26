"""Stacked algorithms: the recipe's `then` (spec §11), each pass run on the result of the one before."""
from __future__ import annotations

import json

from PySide6.QtCore import Signal
from PySide6.QtWidgets import (
    QComboBox, QFrame, QGridLayout, QHBoxLayout, QLabel, QPushButton, QSpinBox, QVBoxLayout, QWidget,
)

from .. import PALETTES, normalize_settings
from .keyframes import CHOICES, narrow
from .layers import DETECT_STYLES, style_combo
from .widgets import field_label

MAX_PASSES = 8


class PassesPanel(QWidget):
    """Emits `changed(passes)` with the new list; the window owns the recipe."""
    changed = Signal(list)

    def __init__(self, base_style, base_scale):
        super().__init__()
        self.base_style, self.base_scale = base_style, base_scale
        self.passes, self._shown = [], None
        lay = QVBoxLayout(self)
        lay.setContentsMargins(0, 0, 0, 0)
        lay.setSpacing(6)
        self.box = QVBoxLayout()
        self.box.setSpacing(6)
        lay.addLayout(self.box)
        add = QPushButton("+ Add Algorithm")
        add.setProperty("small", True)
        add.setToolTip("Run another algorithm on top of the result")
        add.clicked.connect(self._add)
        row = QHBoxLayout()
        row.addWidget(add)
        row.addStretch(1)
        lay.addLayout(row)

    def set_state(self, passes):
        key = json.dumps(passes, sort_keys=True)
        if key == self._shown:
            return
        self.passes, self._shown = list(passes), key
        while self.box.count():
            w = self.box.takeAt(0).widget()
            w.hide()
            w.setParent(None)
            w.deleteLater()
        if not passes:
            hint = QLabel("Add algorithms that run one after the other, each on the result of the one before.")
            hint.setObjectName("hint")
            hint.setWordWrap(True)
            self.box.addWidget(hint)
        for i, p in enumerate(self.passes):
            self.box.addWidget(self._card(i, p))

    def _add(self):
        if len(self.passes) < MAX_PASSES:
            # the same dots on top of dots would change nothing: start with a larger pixel size
            style = dict(self.base_style(DETECT_STYLES[len(self.passes) + 2]), scale=min(64, max(2, self.base_scale() * 2)))
            self.changed.emit(self.passes + [style])

    def _replace(self, i, *new):
        self.changed.emit(self.passes[:i] + list(new) + self.passes[i + 1:])

    def _move(self, i, d):
        passes = list(self.passes)
        passes.insert(i + d, passes.pop(i))
        self.changed.emit(passes)

    def _card(self, i, p):
        n = normalize_settings({"then": [p]})["then"][0]

        def edit(**patch):
            self._replace(i, dict(n, **patch))

        card = QFrame()
        card.setObjectName("layerCard")
        card.setStyleSheet("#layerCard { border: 1px solid #404040; border-radius: 4px; }")
        g = QGridLayout(card)
        g.setContentsMargins(8, 6, 8, 8)
        g.setVerticalSpacing(5)
        g.setColumnMinimumWidth(0, 70)
        g.setColumnStretch(1, 1)
        head = QHBoxLayout()
        num = QLabel(str(i + 2))
        num.setObjectName("hint")
        head.addWidget(num)
        style = narrow(style_combo())
        style.setCurrentIndex(style.findData("look:" + p["look"] if isinstance(p.get("look"), str) else "algo:" + n["algorithm"]))

        def chosen(_i):
            kind, _, name = (style.currentData() or "").partition(":")
            if kind == "look":
                self._replace(i, {"look": name})
            elif kind:
                edit(algorithm=name)
        style.activated.connect(chosen)
        head.addWidget(style, 1)
        for text, tip, slot, on in (("↑", "Run earlier", lambda: self._move(i, -1), i > 0),
                                    ("↓", "Run later", lambda: self._move(i, 1), i < len(self.passes) - 1),
                                    ("×", "Remove", lambda: self._replace(i), True)):
            b = QPushButton(text)
            b.setProperty("ghost", True)
            b.setProperty("glyph", True)
            b.setFixedWidth(24)
            b.setToolTip(tip)
            b.setEnabled(on)
            b.clicked.connect(slot)
            head.addWidget(b)
        g.addLayout(head, 0, 0, 1, 2)

        row = QHBoxLayout()
        size, strength = QSpinBox(), QSpinBox()
        size.setRange(1, 64)
        size.setValue(n["scale"])
        strength.setRange(0, 200)
        strength.setSuffix(" %")
        strength.setValue(round(n["strength"] * 100))
        strength.setToolTip("Strength of this algorithm")
        for s in (size, strength):
            s.setKeyboardTracking(False)
        size.valueChanged.connect(lambda v: edit(scale=v))
        strength.valueChanged.connect(lambda v: edit(strength=v / 100))
        strength.setPrefix("Strength ")
        row.addWidget(size)
        row.addWidget(strength, 1)
        g.addWidget(field_label("Pixel Size"), 1, 0)
        g.addLayout(row, 1, 1)

        row = QHBoxLayout()
        mode, pal = narrow(QComboBox()), narrow(QComboBox())
        for v, text in CHOICES["colorMode"]:
            mode.addItem(text, v)
        mode.setCurrentIndex(mode.findData(n["colorMode"]))
        mode.activated.connect(lambda _i: edit(colorMode=mode.currentData()))
        for q in PALETTES:
            pal.addItem(q["name"], q["id"])
        pal.addItem("Same as the Color section", "__base")
        at = pal.findData(n["palette"]) if isinstance(n["palette"], str) else -1
        if at < 0:
            pal.insertItem(0, "Custom", None)
            at = 0
        pal.setCurrentIndex(at)
        pal.setEnabled(n["colorMode"] != "original")

        def palette(_i):
            v = pal.currentData()
            if v:
                edit(palette=self.base_style("")["palette"] if v == "__base" else v, adaptive=0)
        pal.activated.connect(palette)
        row.addWidget(mode, 1)
        row.addWidget(pal, 1)
        g.addWidget(field_label("Colors"), 2, 0)
        g.addLayout(row, 2, 1)
        return card
