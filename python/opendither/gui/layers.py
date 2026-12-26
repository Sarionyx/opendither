"""Layers panel (spec §13): each layer selects cells and runs its own style there."""
from __future__ import annotations

import json

from PySide6.QtCore import Qt, Signal
from PySide6.QtWidgets import (
    QCheckBox, QComboBox, QFrame, QGridLayout, QHBoxLayout, QLabel, QPushButton, QSpinBox, QVBoxLayout, QWidget,
)

from .. import ALGORITHMS, LOOKS, detect_groups, normalize_settings
from .widgets import FlowLayout, field_label

SELECT_TYPES = [("luminance", "Brightness"), ("edge", "Edges"), ("hue", "Hue"), ("group", "Color group")]
SELECT_RANGES = {"luminance": (0, 127), "edge": (24, 255), "hue": (0, 60)}
# one distinct style per detected layer
DETECT_STYLES = ["bayer-8", "halftone-8", "lines-h", "floyd-steinberg", "crosshatch-8", "blue-noise", "dots-offset-8",
                 "atkinson", "diagonal", "cluster-8", "waves-16", "stucki", "weave-8", "lines-v", "bricks-8", "r2"]
MAX_LAYERS = 8


def style_combo():
    c = QComboBox()
    c.addItem("LOOKS")
    c.model().item(0).setEnabled(False)
    for look in LOOKS:
        c.addItem("   " + look["name"], "look:" + look["id"])
    group = None
    for a in ALGORITHMS:
        if a["group"] != group:
            group = a["group"]
            c.addItem(group.upper())
            c.model().item(c.count() - 1).setEnabled(False)
        c.addItem("   " + a["name"], "algo:" + a["id"])
    c.setMaxVisibleItems(24)
    return c


class LayersPanel(QWidget):
    """Emits `changed(layers)` with the new list; the window owns the recipe."""
    changed = Signal(list)

    def __init__(self, base_style):
        super().__init__()
        self.base_style = base_style  # algorithm id -> recipe using the current palette
        self.layers, self.image, self._shown, self._groups = [], None, None, {}
        lay = QVBoxLayout(self)
        lay.setContentsMargins(0, 0, 0, 0)
        lay.setSpacing(6)
        row = QHBoxLayout()
        row.addWidget(field_label("Detect"))
        self.count = QSpinBox()
        self.count.setRange(2, MAX_LAYERS)
        self.count.setValue(4)
        self.count.setToolTip("How many layers to detect")
        row.addWidget(self.count)
        for text, tip, slot in (("Colors", "One layer per main color of the image", self._detect_colors),
                                ("Tones", "One layer per brightness band", self._detect_tones),
                                ("+ Add", "Add a layer", self._add)):
            b = QPushButton(text)
            b.setProperty("small", True)
            b.setToolTip(tip)
            b.clicked.connect(slot)
            row.addWidget(b)
        row.addStretch(1)
        lay.addLayout(row)
        self.box = QVBoxLayout()
        self.box.setSpacing(6)
        lay.addLayout(self.box)

    # ---------------------------------------------------------------- state
    def set_state(self, layers, image, image_id):
        self.layers, self.image = list(layers or []), image
        key = (json.dumps(self.layers, sort_keys=True), image_id)
        if key == self._shown:
            return
        if image_id != (self._shown or (None, None))[1]:
            self._groups = {}
        self._shown = key
        self._rebuild()

    def _emit(self, layers):
        self.changed.emit(layers[:MAX_LAYERS])

    def _edit(self, i, **patch):
        layers = [dict(x) for x in self.layers]
        layers[i].update(patch)
        self._emit(layers)

    def _edit_recipe(self, i, **patch):
        self._edit(i, recipe=dict(self.layers[i].get("recipe") or {}, **patch))

    def _detect_colors(self):
        # the found colors are kept in the layers, so they follow those colors through a video (spec §13)
        colors = self._group_colors(self.count.value())
        k = len(colors) or self.count.value()
        self._emit([{"select": "group", "groups": k, "group": g, "colors": colors,
                     "recipe": self.base_style(DETECT_STYLES[g])} for g in range(k)])

    def _detect_tones(self):
        k = self.count.value()
        self._emit([{"select": "luminance", "min": round(256 * b / k), "max": round(256 * (b + 1) / k) - 1,
                     "recipe": self.base_style(DETECT_STYLES[b])} for b in range(k)])

    def _add(self):
        if len(self.layers) < MAX_LAYERS:
            self._emit(self.layers + [{"select": "luminance", "min": 0, "max": 127, "recipe": self.base_style("bayer-8")}])

    def _remove(self, i):
        self._emit(self.layers[:i] + self.layers[i + 1:])

    def _group_colors(self, n):
        if self.image is None:
            return []
        if n not in self._groups:
            self._groups[n] = detect_groups(self.image, n)
        return self._groups[n]

    # ---------------------------------------------------------------- widgets
    def _rebuild(self):
        while self.box.count():
            w = self.box.takeAt(0).widget()
            if w:
                w.hide()
                w.setParent(None)
                w.deleteLater()
        if not self.layers:
            hint = QLabel("No layers: the base settings cover the whole image. Detect or add layers to give parts "
                          "of the image their own style.")
            hint.setObjectName("hint")
            hint.setWordWrap(True)
            self.box.addWidget(hint)
        for i, layer in enumerate(self.layers):
            self.box.addWidget(self._card(i, layer))

    def _card(self, i, layer):
        n = normalize_settings({"layers": [layer]})["layers"][0]
        raw = layer.get("recipe") or {}
        card = QFrame()
        card.setObjectName("layerCard")
        card.setStyleSheet("#layerCard { border: 1px solid #404040; border-radius: 4px; }")
        g = QGridLayout(card)
        g.setContentsMargins(8, 6, 8, 8)
        g.setVerticalSpacing(5)
        g.setColumnMinimumWidth(0, 70)
        g.setColumnStretch(1, 1)

        head = QHBoxLayout()
        num = QLabel(str(i + 1))
        num.setObjectName("hint")
        head.addWidget(num)
        kind = QComboBox()
        for v, text in SELECT_TYPES:
            kind.addItem(text, v)
        kind.setCurrentIndex(kind.findData(n["select"]))
        kind.activated.connect(lambda _i, c=kind: self._edit(
            i, select=c.currentData(), min=SELECT_RANGES.get(c.currentData(), (0, 255))[0],
            max=SELECT_RANGES.get(c.currentData(), (0, 255))[1], groups=4, group=0, colors=[]))
        head.addWidget(kind, 1)
        rm = QPushButton("×")
        rm.setProperty("ghost", True)
        rm.setProperty("glyph", True)
        rm.setFixedWidth(24)
        rm.setToolTip("Remove layer")
        rm.clicked.connect(lambda: self._remove(i))
        head.addWidget(rm)
        g.addLayout(head, 0, 0, 1, 2)

        if n["select"] == "group":
            w = QWidget()
            row = QHBoxLayout(w)
            row.setContentsMargins(0, 0, 0, 0)
            cnt = QSpinBox()
            cnt.setRange(2, 16)
            cnt.setValue(n["groups"])
            cnt.setToolTip("Number of color groups")
            cnt.setKeyboardTracking(False)
            fixed = bool(n["colors"])
            cnt.valueChanged.connect(lambda v: self._edit(i, groups=v, group=0,
                                                          colors=self._group_colors(v) if fixed else []))
            row.addWidget(cnt)
            sw = QWidget()
            flow = FlowLayout(sw, 3)
            colors = n["colors"] or self._group_colors(n["groups"])
            for k, c in enumerate(colors):
                b = QPushButton()
                b.setFixedSize(16, 16)
                b.setToolTip(f"Group {k + 1}  {c}")
                b.setStyleSheet(f"background:{c}; border: {'2px solid #2d7ff9' if k == n['group'] else '1px solid #000'};"
                                "border-radius:2px; padding:0; min-width:0;")
                b.clicked.connect(lambda _=False, k=k: self._edit(i, group=k))
                flow.addWidget(b)
            if not colors:
                flow.addWidget(QLabel(f"group {n['group'] + 1}"))
            row.addWidget(sw, 1)
            g.addWidget(field_label("Group"), 1, 0)
            g.addWidget(w, 1, 1)
        else:
            top = 360 if n["select"] == "hue" else 255
            w = QWidget()
            row = QHBoxLayout(w)
            row.setContentsMargins(0, 0, 0, 0)
            lo, hi = QSpinBox(), QSpinBox()
            for s, v in ((lo, n["min"]), (hi, n["max"])):
                s.setRange(0, top)
                s.setValue(int(v))
                s.setKeyboardTracking(False)
                s.valueChanged.connect(lambda _v: self._edit(i, min=lo.value(), max=hi.value()))
            row.addWidget(lo)
            row.addWidget(QLabel("–"))
            row.addWidget(hi)
            row.addStretch(1)
            w.setToolTip("Cells between min and max. If min is above max, the range wraps around.")
            g.addWidget(field_label("Hue (°)" if n["select"] == "hue" else "Range"), 1, 0)
            g.addWidget(w, 1, 1)

        style = style_combo()
        want = "look:" + raw["look"] if isinstance(raw.get("look"), str) else "algo:" + n["recipe"]["algorithm"]
        style.setCurrentIndex(max(0, style.findData(want)))

        def restyle(_i):
            v = style.currentData()
            if not v:
                return
            r = {"look": v[5:]} if v.startswith("look:") else self.base_style(v[5:])
            for k in ("scale", "ascii"):
                if k in raw:
                    r[k] = raw[k]
            self._edit(i, recipe=r)

        style.activated.connect(restyle)
        g.addWidget(field_label("Style"), 2, 0)
        g.addWidget(style, 2, 1)

        w = QWidget()
        row = QHBoxLayout(w)
        row.setContentsMargins(0, 0, 0, 0)
        size = QSpinBox()
        size.setRange(1, 64)
        size.setValue(n["recipe"]["scale"])
        size.setKeyboardTracking(False)
        size.setToolTip("Pixel size of this layer")
        size.valueChanged.connect(lambda v: self._edit_recipe(i, scale=v))
        sym = QCheckBox("Symbols")
        sym.setChecked(n["recipe"]["ascii"])
        sym.toggled.connect(lambda on: self._edit_recipe(i, ascii=on))
        row.addWidget(size)
        row.addWidget(sym)
        row.addStretch(1)
        g.addWidget(field_label("Pixel Size"), 3, 0)
        g.addWidget(w, 3, 1)
        card.setAttribute(Qt.WA_StyledBackground, True)
        return card
