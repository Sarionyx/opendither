# OpenDither for Python

Image and video dithering library, command-line tool and desktop app.

```bash
pip install .            # library + CLI (numpy, Pillow)
pip install ".[fast]"    # + numba: ~100x faster error diffusion
pip install ".[gui]"     # + PySide6 desktop app (includes numba)
```

## Desktop app

```bash
opendither-gui           # or: python -m opendither
```

Open, paste (Ctrl+V) or drop an image. Tools: Hand (H), Zoom (Z), Compare (C). Hold `\` to see the
original. Drag any slider label to scrub its value, double-click it to reset. Without numba the
preview uses a smaller proxy for big images; exports are always full resolution.

Open a video or turn on the camera to dither it live, and press *Record* to save what you see.
*Layers* detects the image's color groups or tones so you can style each one. *Animate* moves a
setting with the microphone, the video's sound or a BPM pulse, and *Keyframes* over time. *Stacked
Algorithms* runs more algorithms on the result, and *Sound* changes the video's sound. Ctrl+B and Ctrl+L
browse the algorithms and looks as previews, R picks a random style, Ctrl+Z undoes. Recording, video export and the
video-sound driver need [FFmpeg](https://ffmpeg.org); the app says how to install it when you first
need it. Help ▸ Check for Updates opens the releases page (the app itself never goes online).

## CLI

```bash
opendither photo.jpg --look newspaper
opendither photo.jpg -a atkinson -p newsprint --scale 2 --sharpen 30
opendither clip.gif --look pocket-console        # animated GIF/WebP/APNG: every frame, timing kept
opendither photo.jpg -a bayer-8 -m rgb --adaptive 8 --export-scale 4 -o big.png
opendither photos/ -o out/ --recipe my-look.json --format webp
opendither photo.jpg --ascii -o art.txt              # ASCII art as text (or .png for the image)
opendither photo.jpg -m original --scale 12          # pixelate in the original colors
opendither clip.mp4 --look signal-crash -o out.mp4   # video, sound kept (needs FFmpeg)
opendither clip.mp4 --react media --amount 0.8       # the pixel size follows the sound
opendither clip.mp4 --react pulse --bpm 128 --react-target contrast --boil
opendither clip.mp4 --audio echo=40,reverb           # change the sound too
opendither song.wav --audio corrupt=60 -o out.mp3    # or only a sound
opendither photo.jpg -r keyframes.json -o art.gif    # a still image animated by its keyframes
opendither --list                                  # algorithms, looks, palettes, sound effects
```

## MCP server (Claude Code)

```bash
claude mcp add --scope user opendither -- opendither-mcp
```

`opendither-mcp` speaks the [Model Context Protocol](https://modelcontextprotocol.io) on stdin and
stdout, so Claude Code and other AI assistants can dither images and videos and see the result.
It needs no extra dependency. The tools are described in [`spec/MCP.md`](../spec/MCP.md).

## Library

```python
from PIL import Image
import opendither as od

res = od.dither(Image.open("photo.jpg"), {"algorithm": "stucki", "palette": "#000,#fff"}, contrast=20)
res.image          # numpy (h, w, 4) uint8
res.palette        # ['#000000', '#ffffff']
res.text           # the ASCII art when the recipe has ascii: True
res.save("out.png", scale=2)

od.dither_file("photo.jpg", "out.png", algorithm="halftone-8", palette="riso")
od.dither(img, look="vaporwave", contrast=10)   # start from a look, override anything

from opendither.video import render_video
render_video("clip.mp4", "out.mp4", {"look": "low-poly"}, {"source": "media", "target": "scale"})
```

Accepts PIL images or numpy arrays (grayscale, RGB or RGBA). Settings follow the recipe format in
[`spec/ALGORITHMS.md`](../spec/ALGORITHMS.md). `od.ENGINE` tells you whether numba is active.
