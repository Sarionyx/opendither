"""Built-in palettes. Must stay identical to spec/palettes.json (checked by the tests)."""

PALETTES = [
    {"id": "1-bit", "name": "1-bit", "colors": ["#000000", "#ffffff"]},
    {"id": "gray-4", "name": "Gray 4", "colors": ["#000000", "#555555", "#aaaaaa", "#ffffff"]},
    {"id": "gray-8", "name": "Gray 8", "colors": ["#000000", "#242424", "#494949", "#6d6d6d", "#929292", "#b6b6b6", "#dbdbdb", "#ffffff"]},
    {"id": "pocket-green", "name": "Pocket Green", "colors": ["#0f380f", "#306230", "#8bac0f", "#9bbc0f"]},
    {"id": "amber", "name": "Amber Terminal", "colors": ["#1a0f00", "#ffb000"]},
    {"id": "phosphor", "name": "Green Phosphor", "colors": ["#001a00", "#33ff33"]},
    {"id": "newsprint", "name": "Newsprint", "colors": ["#1b1b1b", "#f2ecd9"]},
    {"id": "blueprint", "name": "Blueprint", "colors": ["#0b3d91", "#e6f0ff"]},
    {"id": "riso", "name": "Riso Pink", "colors": ["#1d1d1b", "#ff48b0", "#f6f1e7"]},
    {"id": "cyanotype", "name": "Cyanotype", "colors": ["#0d1f3c", "#1f4e8c", "#5b8fc7", "#dfeaf5"]},
    {"id": "sepia", "name": "Sepia", "colors": ["#2b1d0e", "#7a5230", "#c49a6c", "#f3e3c3"]},
    {"id": "sunset", "name": "Sunset", "colors": ["#2b0f3a", "#a4245f", "#f2643a", "#fdd56b"]},
    {"id": "vapor", "name": "Vapor", "colors": ["#1a1033", "#ff71ce", "#01cdfe", "#05ffa1", "#fffb96"]},
    {"id": "cga", "name": "CGA Mode 1", "colors": ["#000000", "#55ffff", "#ff55ff", "#ffffff"]},
    {"id": "rgb-8", "name": "RGB 8", "colors": ["#000000", "#ff0000", "#00ff00", "#0000ff", "#00ffff", "#ff00ff", "#ffff00", "#ffffff"]},
    {"id": "ega-16", "name": "EGA 16", "colors": ["#000000", "#0000aa", "#00aa00", "#00aaaa", "#aa0000", "#aa00aa", "#aa5500", "#aaaaaa", "#555555", "#5555ff", "#55ff55", "#55ffff", "#ff5555", "#ff55ff", "#ffff55", "#ffffff"]},
]


def find_palette(pid):
    for p in PALETTES:
        if p["id"] == pid:
            return p
    return None


# Ready-made partial recipes. Must stay identical to spec/looks.json (checked by the tests).
LOOKS = [
    {'id': 'classic-1bit', 'name': 'Classic 1-bit', 'recipe': {'algorithm': 'atkinson', 'palette': '1-bit', 'contrast': 10, 'sharpen': 40}},
    {'id': 'newspaper', 'name': 'Newspaper', 'recipe': {'algorithm': 'halftone-8', 'palette': 'newsprint', 'contrast': 15, 'sharpen': 20}},
    {'id': 'pocket-console', 'name': 'Pocket Console', 'recipe': {'algorithm': 'bayer-4', 'palette': 'pocket-green', 'scale': 3, 'contrast': 10}},
    {'id': 'riso-print', 'name': 'Riso Print', 'recipe': {'algorithm': 'blue-noise', 'palette': 'riso', 'scale': 2, 'contrast': 10}},
    {'id': 'blueprint', 'name': 'Blueprint', 'recipe': {'algorithm': 'stucki', 'palette': 'blueprint', 'contrast': 20, 'sharpen': 30}},
    {'id': 'amber-crt', 'name': 'Amber CRT', 'recipe': {'algorithm': 'lines-h', 'palette': 'amber', 'scale': 2, 'contrast': 20}},
    {'id': 'vaporwave', 'name': 'Vaporwave', 'recipe': {'algorithm': 'bayer-8', 'palette': 'vapor', 'colorMode': 'rgb', 'scale': 3, 'saturation': 30}},
    {'id': 'cyanotype', 'name': 'Cyanotype', 'recipe': {'algorithm': 'riemersma', 'palette': 'cyanotype', 'contrast': 10}},
    {'id': 'pixel-art', 'name': 'Pixel Art', 'recipe': {'algorithm': 'bayer-4', 'colorMode': 'rgb', 'adaptive': 12, 'scale': 4, 'saturation': 15}},
    {'id': 'sunset-poster', 'name': 'Sunset Poster', 'recipe': {'algorithm': 'dot-diffusion', 'palette': 'sunset', 'scale': 2, 'contrast': 15}},
    {'id': 'ega-retro', 'name': 'EGA Retro', 'recipe': {'algorithm': 'floyd-steinberg', 'palette': 'ega-16', 'colorMode': 'rgb', 'scale': 2}},
    {'id': 'old-photo', 'name': 'Old Photo', 'recipe': {'algorithm': 'jarvis-judice-ninke', 'palette': 'sepia', 'contrast': 10, 'sharpen': 20}},
    {'id': 'ascii-terminal', 'name': 'ASCII Terminal', 'recipe': {'ascii': True, 'algorithm': 'floyd-steinberg', 'palette': 'phosphor', 'contrast': 10}},
    {'id': 'ascii-color', 'name': 'ASCII Color', 'recipe': {'ascii': True, 'algorithm': 'threshold', 'colorMode': 'original', 'saturation': 20}},
    {'id': 'ascii-amber', 'name': 'ASCII Amber', 'recipe': {'ascii': True, 'algorithm': 'bayer-4', 'palette': 'amber', 'contrast': 15}},
    {'id': 'mosaic', 'name': 'Mosaic', 'recipe': {'colorMode': 'original', 'scale': 12, 'saturation': 10}},
    {'id': 'halftone-mosaic', 'name': 'Halftone Mosaic', 'recipe': {'colorMode': 'original', 'scale': 10, 'then': [{'algorithm': 'halftone-8', 'palette': 'newsprint'}]}},
    {'id': 'pop-mosaic', 'name': 'Pop Mosaic', 'recipe': {'colorMode': 'original', 'scale': 8, 'saturation': 30, 'then': [{'algorithm': 'bayer-4', 'colorMode': 'rgb', 'palette': 'vapor', 'scale': 2}]}},
    {'id': 'knoll-poster', 'name': 'Knoll Poster', 'recipe': {'algorithm': 'knoll-8', 'colorMode': 'rgb', 'palette': 'ega-16', 'scale': 2}},
    {'id': 'crosshatch-ink', 'name': 'Crosshatch Ink', 'recipe': {'algorithm': 'crosshatch-8', 'palette': 'newsprint', 'contrast': 15, 'sharpen': 30}},
    {'id': 'op-art', 'name': 'Op Art', 'recipe': {'algorithm': 'rings', 'palette': '1-bit', 'contrast': 20}},
    {'id': 'film-grain', 'name': 'Film Grain', 'recipe': {'algorithm': 'triangular', 'palette': 'sepia', 'strength': 0.8}},
    {'id': 'rgb-glitch', 'name': 'RGB Glitch', 'recipe': {'algorithm': 'rgb-noise', 'colorMode': 'rgb', 'palette': 'rgb-8', 'saturation': 40}},
    {'id': 'blueprint-grid', 'name': 'Blueprint Grid', 'recipe': {'algorithm': 'grid-8', 'palette': 'blueprint', 'contrast': 20}},
]


def find_look(lid):
    for look in LOOKS:
        if look["id"] == lid:
            return look
    return None
