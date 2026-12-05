# OpenDither

[![tests](https://github.com/Sarionyx/opendither/actions/workflows/test.yml/badge.svg)](https://github.com/Sarionyx/opendither/actions/workflows/test.yml)

**Free, open-source image dithering for everyone** — a desktop app, a web app, a drop-in website
component, a command-line tool and libraries for Python and JavaScript. All of them share one engine
spec, so a look you design in one works identically in the others.

### ▶ [Try it in your browser](https://sarionyx.github.io/opendither/) — no install, nothing is uploaded

![A tour of OpenDither's looks](docs/looks.gif)

![Before and after](docs/before-after.png)

## Download

| | |
|---|---|
| **Windows** | [OpenDither-Windows.exe](https://github.com/Sarionyx/opendither/releases/latest/download/OpenDither-Windows.exe) |
| **macOS** (Apple silicon) | [OpenDither-macOS.zip](https://github.com/Sarionyx/opendither/releases/latest/download/OpenDither-macOS.zip) |
| **Linux** (x64) | [OpenDither-Linux.tar.gz](https://github.com/Sarionyx/opendither/releases/latest/download/OpenDither-Linux.tar.gz) |
| **Python** | the `.whl` on the [releases page](https://github.com/Sarionyx/opendither/releases/latest): `pip install "opendither-0.1.0-py3-none-any.whl[gui]"` |

The apps are not code-signed yet, so the first launch shows a warning: on Windows click
*More info ▸ Run anyway*; on macOS right-click the app and choose *Open*.

![OpenDither desktop app](docs/screenshot-desktop.png)

## Features

- **28 algorithms**
  - Error diffusion: Floyd–Steinberg, False Floyd–Steinberg, Jarvis–Judice–Ninke, Stucki, Burkes,
    Sierra, Sierra Two-Row, Sierra Lite, Atkinson, Stevenson–Arce, Fan, Shiau–Fan, Shiau–Fan 2,
    **Riemersma** (Hilbert curve) and **Knuth's dot diffusion**
  - Ordered: **blue noise**, Bayer 2×2 to 16×16, clustered dot, halftone, horizontal, vertical and diagonal lines
  - Noise: seeded random, interleaved gradient noise
  - Threshold (no dithering)
- **Looks**: 12 one-click styles (Newspaper, Pocket Console, Riso Print, Blueprint, Vaporwave…)
- **Palettes**: 16 presets, custom palettes (paste hex codes), or **adaptive** palettes extracted from the image
- **Two color modes**: *Luminance* maps brightness onto the palette (duotones, tritones); *RGB* matches full colors
- **Adjustments**: brightness, contrast, saturation, gamma, sharpen, invert
- **Pixel size** for chunky retro looks, plus nearest-neighbour **export upscaling**
- **Live webcam** mode in the web app
- **Animated GIF / WebP / APNG** support in the CLI
- **Recipes**: every setting as a small JSON file, portable between all OpenDither apps
- Pro-app interface: dark theme, tools bar, Properties panel, Navigator, split before/after compare,
  zoom and pan, scrubby sliders

![All the algorithms](docs/algorithms.png)

## Pick your flavour

| | What | Where |
|---|---|---|
| 🖥️ | **Desktop app** (Windows, macOS, Linux) | [Download](#download), or [`python/`](python) |
| 🌐 | **Web app** — runs in the browser, nothing is uploaded | [Open it](https://sarionyx.github.io/opendither/), or [`web/`](web) |
| 🧩 | **Website add-on** — `<open-dither>` element and `OpenDither.auto()` | [`js/`](js) |
| ⌨️ | **CLI** — batch-process folders and animations | [`python/`](python) |
| 📚 | **Libraries** — Python (`numpy`) and JavaScript (zero dependencies) | [`python/`](python), [`js/`](js) |

### Desktop app and CLI from source (Python 3.10+)

```bash
cd python
pip install ".[gui]"          # PySide6 + numba for fast previews
opendither-gui                # or: python -m opendither
```

```bash
opendither photo.jpg --look newspaper
opendither photo.jpg -a atkinson -p newsprint --scale 2 --sharpen 30
opendither photos/ -o out/ --recipe my-look.json --export-scale 4
opendither clip.gif --look pocket-console     # every frame, timing kept
opendither --list                             # algorithms, looks and palettes
```

```python
from PIL import Image
from opendither import dither

result = dither(Image.open("photo.jpg"), look="vaporwave", contrast=10)
result.save("photo-dithered.png")
```

### Web app

[sarionyx.github.io/opendither](https://sarionyx.github.io/opendither/). It's plain static files with
no build step, so you can also serve the repo yourself and visit `/web/`:

```bash
python -m http.server 8000      # then open http://localhost:8000/web/
```

### On your website

Copy `js/src/opendither.js` and `js/src/opendither-element.js` next to your page:

```html
<script src="opendither.js"></script>
<script src="opendither-element.js"></script>

<!-- a custom element -->
<open-dither src="photo.jpg" look="riso-print" reveal="hover"></open-dither>
<open-dither src="photo.jpg" algorithm="atkinson" palette="#1b1b1b,#f2ecd9" scale="2"></open-dither>

<!-- or upgrade ordinary images -->
<img src="hero.jpg" data-dither="bayer-4" data-palette="sepia" data-scale="2">
<script>OpenDither.auto()</script>
```

The web app's **Embed** tab writes this code for your current settings. See [`js/README.md`](js/README.md)
for every attribute and the JavaScript API.

## Recipes

A recipe is the full set of settings as JSON. It can start from a look and override anything:

```json
{
  "look": "newspaper",
  "contrast": 25,
  "scale": 2
}
```

Save one from any app (*File ▸ Save Recipe*), then load it in another app, pass it to the CLI with
`--recipe`, or to the web component with `settings='{…}'`. Every key is listed in
[`spec/ALGORITHMS.md`](spec/ALGORITHMS.md#1-recipe-settings).

## One spec, many languages

[`spec/ALGORITHMS.md`](spec/ALGORITHMS.md) defines every step of the pipeline precisely, and
[`spec/test-vectors.json`](spec/test-vectors.json) holds hashes of reference outputs. The Python and
JavaScript implementations both reproduce every vector bit for bit, and CI checks it on every push,
on Windows, macOS and Linux.

Want OpenDither in Rust, Go, C#, Swift, a Photoshop/GIMP plugin, or a Blender add-on? Port the spec,
make the vectors pass, and open a pull request. See [CONTRIBUTING.md](CONTRIBUTING.md).

## Security

Images, recipes and attributes are treated as untrusted input, and the web app is locked down so it
cannot send data anywhere. See [SECURITY.md](SECURITY.md) for details and how to report an issue.

## Repository layout

```
spec/       algorithm spec, palettes, looks, blue-noise table, cross-language test vectors
js/         JavaScript library + <open-dither> web component (zero dependencies), tests
web/        browser app (static files, no build step)
python/     Python library, CLI and PySide6 desktop app, tests
docs/       README images (regenerate with python docs/make_images.py)
```

## License

[MIT](LICENSE). Use it in anything, commercial or not.
