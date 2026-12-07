# OpenDither

[![tests](https://github.com/Sarionyx/opendither/actions/workflows/test.yml/badge.svg)](https://github.com/Sarionyx/opendither/actions/workflows/test.yml)

**Free, open-source image dithering for everyone** — a desktop app, a web app, a drop-in website
component, command-line tools and libraries for JavaScript, Python and Rust. All of them share one
engine spec, so a look you design in one works identically in the others.

### ▶ [Try it in your browser](https://sarionyx.github.io/opendither/) — no install, nothing is uploaded

![A tour of OpenDither's looks](docs/looks.gif)

> **A note from me:** I don't deserve all the credit for this tool. OpenDither was vibe-coded with
> the help of Claude, Anthropic's AI. I still wanted to share it, so you can have fun with it too.
> Bug reports and pull requests are very welcome.

![Before and after](docs/before-after.png)

## Download

| | |
|---|---|
| **Windows** (native Rust app, 19 MB) | [OpenDither-Windows.exe](https://github.com/Sarionyx/opendither/releases/latest/download/OpenDither-Windows.exe) |
| Windows command line | [opendither-cli-Windows.exe](https://github.com/Sarionyx/opendither/releases/latest/download/opendither-cli-Windows.exe) |
| **macOS** (Apple silicon) | [OpenDither-macOS.zip](https://github.com/Sarionyx/opendither/releases/latest/download/OpenDither-macOS.zip) |
| **Linux** (x64) | [OpenDither-Linux.tar.gz](https://github.com/Sarionyx/opendither/releases/latest/download/OpenDither-Linux.tar.gz) |
| **Python** | the `.whl` on the [releases page](https://github.com/Sarionyx/opendither/releases/latest): `pip install "./opendither-0.2.0-py3-none-any.whl[gui]"` |

The Windows app is portable: no installer, just run it (drop an image on it to open that image).
The macOS and Linux apps are the Python version, packaged. The Python build for Windows is also on
the releases page as `OpenDither-Windows-Python.exe`.

The apps are not code-signed yet, so the first launch shows a warning: on Windows click
*More info ▸ Run anyway*; on macOS right-click the app and choose *Open*.

![OpenDither for Windows, written in Rust](docs/screenshot-rust.png)

## Features

- **43 algorithms**
  - Error diffusion: Floyd–Steinberg, False Floyd–Steinberg, Jarvis–Judice–Ninke, Stucki, Burkes,
    Sierra, Sierra Two-Row, Sierra Lite, Atkinson, Stevenson–Arce, Fan, Shiau–Fan, Shiau–Fan 2,
    simple 2D, horizontal, **Riemersma** (Hilbert curve) and **Knuth's dot diffusion**
  - Pattern: **Knoll pattern dithering**, great with color palettes
  - Ordered: **blue noise**, Bayer 2×2 to 16×16, clustered dot, halftone 8 and 16, diamonds,
    squares, crosses, grid, crosshatch, zigzag, spiral, bricks, lines, diagonals and **rings**
  - Noise: seeded random, triangular, per-channel RGB, interleaved gradient
  - Threshold (no dithering)
- **ASCII art**: every block becomes a character; export the image or the text
- **Pixelate** in the image's original colors
- **Layered recipes**: chain passes, e.g. pixelate then halftone
- **Looks**: 24 one-click styles (Newspaper, Riso Print, ASCII Terminal, Pop Mosaic, Vaporwave…)
- **Palettes**: 16 presets, custom palettes (paste hex codes), or **adaptive** palettes extracted from the image
- **Three color modes**: *Luminance* maps brightness onto the palette (duotones, tritones); *RGB*
  matches full colors; *Original* keeps the image's colors
- **Adjustments**: brightness, contrast, saturation, gamma, sharpen, invert
- **Pixel size** for chunky retro looks, plus nearest-neighbour **export upscaling**
- **Live webcam** mode in the web app
- **Animated GIF / WebP / APNG** in the CLIs
- **Recipes**: every setting as a small JSON file, portable between all OpenDither apps
- Pro-app interface: dark theme, tools bar, Properties panel, Navigator, split before/after compare,
  zoom and pan

![Some of the algorithms](docs/algorithms.png)

## Pick your flavour

| | What | Where |
|---|---|---|
| 🖥️ | **Windows app** in Rust, plus a Rust CLI | [Download](#download), or [`rust/`](rust) |
| 🖥️ | **Desktop app** in Python (Windows, macOS, Linux) | [Download](#download), or [`python/`](python) |
| 🌐 | **Web app** — runs in the browser, nothing is uploaded | [Open it](https://sarionyx.github.io/opendither/), or [`web/`](web) |
| 🧩 | **Website add-on** — `<open-dither>` element and `OpenDither.auto()` | [`js/`](js) |
| ⌨️ | **CLIs** — batch-process folders and animations | [`python/`](python), [`rust/`](rust) |
| 📚 | **Libraries** — JavaScript (zero dependencies), Python (`numpy`), Rust | [`js/`](js), [`python/`](python), [`rust/`](rust) |

### Command line

```bash
opendither photo.jpg --look newspaper                 # Python CLI (or opendither-cli.exe, same flags)
opendither photo.jpg -a atkinson -p newsprint --scale 2 --sharpen 30
opendither photo.jpg --ascii -o art.txt               # ASCII art as text
opendither photo.jpg -m original --scale 12           # pixelate in the original colors
opendither photos/ -o out/ --recipe my-look.json --export-scale 4
opendither clip.gif --look pocket-console             # every frame, timing kept
opendither --list                                     # algorithms, looks and palettes
```

### Python

```bash
cd python
pip install ".[gui]"          # PySide6 + numba for fast previews
opendither-gui                # or: python -m opendither
```

```python
from PIL import Image
from opendither import dither

result = dither(Image.open("photo.jpg"), look="vaporwave", contrast=10)
result.save("photo-dithered.png")
```

### Rust

```bash
cd rust
cargo run --release --bin OpenDither                  # the Windows app
cargo run --release --bin opendither-cli -- --list    # the CLI
cargo test --release                                  # vectors, CLI and UI tests
```

The engine is a library (`opendither::engine::dither(&image, &recipe)`), so other Rust programs
can use it too.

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
<open-dither src="photo.jpg" look="ascii-terminal"></open-dither>

<!-- or upgrade ordinary images -->
<img src="hero.jpg" data-dither="bayer-4" data-palette="sepia" data-scale="2">
<script>OpenDither.auto()</script>
```

The web app's **Embed** tab writes this code for your current settings. See [`js/README.md`](js/README.md)
for every attribute and the JavaScript API.

## Recipes

A recipe is the full set of settings as JSON. It can start from a look, override anything, and
chain further passes with `then`:

```json
{
  "colorMode": "original",
  "scale": 10,
  "then": [{ "look": "newspaper", "contrast": 25 }]
}
```

Save one from any app (*File ▸ Save Recipe*), then load it in another app, pass it to a CLI with
`--recipe`, or to the web component with `settings='{…}'`. Every key is listed in
[`spec/ALGORITHMS.md`](spec/ALGORITHMS.md#1-recipe-settings).

## One spec, three languages

[`spec/ALGORITHMS.md`](spec/ALGORITHMS.md) defines every step of the pipeline precisely, and
[`spec/test-vectors.json`](spec/test-vectors.json) holds hashes of reference outputs, including the
ASCII text. The JavaScript, Python and Rust engines reproduce every vector bit for bit, and CI checks
it on every push.

Want OpenDither in Go, C#, Swift, a Photoshop/GIMP plugin, or a Blender add-on? Port the spec,
make the vectors pass, and open a pull request. See [CONTRIBUTING.md](CONTRIBUTING.md).

## Roadmap: v0.3.0

- **36+ new algorithms**
- **Video support**
- **Layer detection** for videos and images
- **Animated effects** in the spirit of [pixelcrash.xyz](https://www.pixelcrash.xyz/)
- **Sound-reactive** effects
- **Low-poly add-on** (may be unstable at first)

## Security

Images, recipes and attributes are treated as untrusted input, and the web app is locked down so it
cannot send data anywhere. See [SECURITY.md](SECURITY.md) for details and how to report an issue.

## Repository layout

```
spec/       algorithm spec, palettes, looks, ASCII font, blue-noise table, test vectors
js/         JavaScript library + <open-dither> web component (zero dependencies), tests
web/        browser app (static files, no build step)
python/     Python library, CLI and PySide6 desktop app, tests
rust/       Rust engine, CLI and Windows app (egui), tests
docs/       README images (regenerate with python docs/make_images.py)
```

## License

[MIT](LICENSE). Use it in anything, commercial or not.
