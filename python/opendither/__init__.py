"""OpenDither — open-source image dithering.

    >>> from opendither import dither
    >>> from PIL import Image
    >>> result = dither(Image.open("photo.jpg"), algorithm="atkinson", palette="newsprint", scale=2)
    >>> result.save("photo-dithered.png")
"""
from .core import (
    ALGORITHMS,
    DEFAULTS,
    ENGINE,
    KERNELS,
    DitherResult,
    Steady,
    detect_groups,
    dither,
    get_matrix,
    lowbias32,
    median_cut,
    normalize_settings,
    palette_file,
    parse_color,
    read_palette_file,
    recipe_at,
    resolve_palette,
    to_hex,
    to_svg,
)
from ._spec_data import AUDIO_EFFECTS
from .palettes import LOOKS, PALETTES, find_look, find_palette
from .sound import apply_audio

__version__ = "0.4.0"


def dither_file(src, dst=None, settings=None, export_scale=1, **kw):
    """Dither an image file and save it. Returns the output path."""
    from pathlib import Path

    from PIL import Image

    src = Path(src)
    dst = Path(dst) if dst else src.with_name(src.stem + "-dithered.png")
    with Image.open(src) as im:
        dither(im, settings, **kw).save(dst, scale=export_scale)
    return dst


__all__ = [
    "ALGORITHMS", "AUDIO_EFFECTS", "DEFAULTS", "ENGINE", "KERNELS", "LOOKS", "PALETTES", "DitherResult", "Steady",
    "apply_audio", "detect_groups", "dither", "dither_file", "find_look", "find_palette", "get_matrix", "lowbias32", "median_cut", "normalize_settings",
    "palette_file", "parse_color", "read_palette_file", "recipe_at", "resolve_palette", "to_hex", "to_svg", "__version__",
]
