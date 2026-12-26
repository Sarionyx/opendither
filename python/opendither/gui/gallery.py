"""A dialog of small previews made from the open image: pick an algorithm or a look by eye."""
from __future__ import annotations

import time

import numpy as np
from PIL import Image
from PySide6.QtCore import QSize, Qt, QTimer
from PySide6.QtGui import QIcon, QImage, QPixmap
from PySide6.QtWidgets import QDialog, QLineEdit, QListView, QListWidget, QListWidgetItem, QVBoxLayout

from .. import dither

W, H = 120, 90


class Gallery(QDialog):
    """`items`: [(name, group, recipe, value)]. After exec(), `chosen` is the picked value or None."""

    def __init__(self, title, items, image, parent=None, current=None):
        super().__init__(parent)
        self.setWindowTitle(title)
        self.resize(900, 620)
        self.items, self.chosen, self._next = items, None, 0
        if image is None:
            ramp = np.linspace(0, 255, W).astype(np.uint8)
            self.thumb = np.dstack([np.tile(ramp, (H, 1))] * 3 + [np.full((H, W), 255, np.uint8)])
        else:
            h, w = image.shape[:2]
            k = max(W / w, H / h)
            cw, ch = min(w, W / k), min(h, H / k)
            box = ((w - cw) / 2, (h - ch) / 2, (w + cw) / 2, (h + ch) / 2)
            self.thumb = np.asarray(Image.fromarray(image, "RGBA").resize((W, H), Image.BOX, box))
        lay = QVBoxLayout(self)
        self.search = QLineEdit()
        self.search.setPlaceholderText("Search…")
        self.search.textChanged.connect(self._filter)
        lay.addWidget(self.search)
        self.list = QListWidget()
        self.list.setViewMode(QListView.IconMode)
        self.list.setResizeMode(QListView.Adjust)
        self.list.setMovement(QListView.Static)
        self.list.setUniformItemSizes(True)
        self.list.setIconSize(QSize(W, H))
        self.list.setGridSize(QSize(W + 18, H + 32))
        blank = QPixmap(W, H)
        blank.fill(Qt.black)
        for name, group, _recipe, value in items:
            it = QListWidgetItem(QIcon(blank), name)
            it.setToolTip(f"{name} · {group}" if group else name)
            self.list.addItem(it)
            if value == current:
                self.list.setCurrentItem(it)
        self.list.itemClicked.connect(self._pick)
        self.list.itemActivated.connect(self._pick)
        lay.addWidget(self.list, 1)
        self._timer = QTimer(self)
        self._timer.timeout.connect(self._draw)
        self._timer.start(0)

    def _draw(self):
        """A few previews at a time, so the dialog opens at once."""
        until = time.monotonic() + 0.02
        while self._next < len(self.items) and time.monotonic() < until:
            img = np.ascontiguousarray(dither(self.thumb, self.items[self._next][2]).image)
            pm = QPixmap.fromImage(QImage(img.data, W, H, W * 4, QImage.Format_RGBA8888).copy())
            self.list.item(self._next).setIcon(QIcon(pm))
            self._next += 1
        if self._next >= len(self.items):
            self._timer.stop()

    def _filter(self, text):
        for i, (name, group, _r, _v) in enumerate(self.items):
            self.list.item(i).setHidden(text.lower() not in f"{name} {group or ''}".lower())

    def _pick(self, item):
        self.chosen = self.items[self.list.row(item)][3]
        self.accept()
