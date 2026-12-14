"""Built-in palettes and looks, from spec/palettes.json and spec/looks.json."""
from ._spec_data import LOOKS, PALETTES


def find_palette(pid):
    for p in PALETTES:
        if p["id"] == pid:
            return p
    return None


def find_look(lid):
    for look in LOOKS:
        if look["id"] == lid:
            return look
    return None
