"""Regenerates the README images in docs/ with OpenDither itself.

Usage (from the repo root): python docs/make_images.py
"""
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "python"))

import opendither as od  # noqa: E402
from opendither.gui.sample import make_sample  # noqa: E402

OUT = ROOT / "docs"


def font(size):
    for name in ("segoeuib.ttf", "arialbd.ttf", "DejaVuSans-Bold.ttf"):
        try:
            return ImageFont.truetype(name, size)
        except OSError:
            pass
    return ImageFont.load_default()


def label(img, text, size=18):
    d = ImageDraw.Draw(img)
    f = font(size)
    box = d.textbbox((0, 0), text, font=f)
    w, h = box[2] - box[0], box[3] - box[1]
    d.rectangle((8, 8, 8 + w + 16, 8 + h + 14), fill=(17, 17, 17))
    d.text((16, 13 - box[1]), text, font=f, fill=(240, 240, 240))
    return img


def dithered(src, **recipe):
    return od.dither(src, recipe).to_pil().convert("RGB")


def main():
    src = make_sample()

    # 1. before / after split
    after = dithered(src, look="riso-print")
    w, h = src.size
    split = src.copy()
    split.paste(after.crop((w // 2, 0, w, h)), (w // 2, 0))
    d = ImageDraw.Draw(split)
    d.line((w // 2, 0, w // 2, h), fill=(255, 255, 255), width=3)
    label(split, "Original")
    right = Image.new("RGB", (w - w // 2, h))
    right.paste(split.crop((w // 2, 0, w, h)))
    label(right, "Riso Print look")
    split.paste(right, (w // 2, 0))
    split.save(OUT / "before-after.png", optimize=True)

    # 2. algorithm grid: small crops shown at 2x (nearest) so GitHub's downscaling can't blur the patterns
    crop = src.resize((480, 320), Image.LANCZOS).crop((40, 50, 200, 170))
    algos = ["floyd-steinberg", "atkinson", "riemersma", "dot-diffusion", "knoll-8", "blue-noise",
             "bayer-8", "halftone-16", "crosshatch-8", "zigzag-8", "rings", "triangular"]
    names = {a["id"]: a["name"] for a in od.ALGORITHMS}
    cols, tw, th, gap = 4, crop.width * 2, crop.height * 2, 6
    grid = Image.new("RGB", (cols * tw + (cols - 1) * gap, 3 * th + 2 * gap), (24, 24, 24))
    for i, a in enumerate(algos):
        tile = label(dithered(crop, algorithm=a).resize((tw, th), Image.NEAREST), names[a], 16)
        grid.paste(tile, ((i % cols) * (tw + gap), (i // cols) * (th + gap)))
    grid.save(OUT / "algorithms.png", optimize=True)

    # 3. animated tour of the looks (each frame has few colors, so GIF is lossless here)
    small = src.resize((480, 320), Image.LANCZOS)
    frames = []
    for look in od.LOOKS:
        frames.append(label(dithered(small, look=look["id"]), look["name"], 16))
    frames[0].save(OUT / "looks.gif", save_all=True, append_images=frames[1:], duration=1100, loop=0,
                   optimize=True)
    print("wrote before-after.png, algorithms.png, looks.gif to", OUT)


if __name__ == "__main__":
    main()
