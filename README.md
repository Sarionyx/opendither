# OpenDither

[![tests](https://github.com/Sarionyx/opendither/actions/workflows/test.yml/badge.svg)](https://github.com/Sarionyx/opendither/actions/workflows/test.yml)

**Free, open-source dithering for images, videos and your camera** — desktop apps, a web app, a
drop-in website component, command-line tools, an MCP server for Claude Code, and libraries for
JavaScript, Python and Rust. All of them share one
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
| **Windows** (native Rust app) | [OpenDither-Windows.exe](https://github.com/Sarionyx/opendither/releases/latest/download/OpenDither-Windows.exe) |
| **macOS** (native Rust app, Apple silicon and Intel) | [OpenDither-macOS.zip](https://github.com/Sarionyx/opendither/releases/latest/download/OpenDither-macOS.zip) |
| **Linux** (x64) | [OpenDither-Linux.tar.gz](https://github.com/Sarionyx/opendither/releases/latest/download/OpenDither-Linux.tar.gz) |
| Command line | [Windows](https://github.com/Sarionyx/opendither/releases/latest/download/opendither-cli-Windows.exe), [macOS](https://github.com/Sarionyx/opendither/releases/latest/download/opendither-cli-macOS) |
| **MCP server** for Claude Code | [Windows](https://github.com/Sarionyx/opendither/releases/latest/download/opendither-mcp-Windows.exe), [macOS](https://github.com/Sarionyx/opendither/releases/latest/download/opendither-mcp-macOS), or any OS with Python ([setup](#claude-code-and-other-ai-assistants-mcp)) |
| **Python** | the `.whl` on the [releases page](https://github.com/Sarionyx/opendither/releases/latest): `pip install "./opendither-0.3.5-py3-none-any.whl[gui]"` |

The Windows and macOS apps are written in Rust and are portable: no installer, just run them (drop
an image or a video on the window to open it). The Linux app is the Python version, packaged. The
Python builds for Windows and macOS are also on the releases page.

**Videos** need [FFmpeg](https://ffmpeg.org) in the desktop apps and CLIs (`winget install ffmpeg`,
`brew install ffmpeg` or `sudo apt install ffmpeg`). The web app doesn't need it.

The apps are not code-signed yet, so the first launch shows a warning. On Windows click
*More info ▸ Run anyway*. On macOS, open the app once, then go to *System Settings ▸ Privacy &
Security* and click *Open Anyway*.

![The Rust app on Windows: the Color Split look, with four detected color groups styled as layers](docs/screenshot-rust.png)

## Features

- **Works with Claude Code**: an MCP server lets Claude dither your images and videos, and see the
  result, when you ask in plain words
- **Videos and the camera**: open a video or turn on your camera, see it dithered live, export an
  MP4, WebM or GIF with the original sound, or record what you see
- **Sound-reactive**: the microphone, the video's own sound or a BPM pulse moves the pixel size,
  strength, brightness, contrast, gamma, low-poly, seed or flashes the image. *Boil* redraws the
  noise every frame
- **Layers**: detect the image's color groups or tones, then give each layer its own style: any look
  or algorithm, pixel size and characters. Layers can also select edges, a hue range or a
  brightness range
- **79 algorithms**
  - Error diffusion: Floyd–Steinberg, False Floyd–Steinberg, Jarvis–Judice–Ninke, Stucki, Burkes,
    Sierra (three kinds), Atkinson, Stevenson–Arce, Fan, Shiau–Fan 1 and 2, simple 2D, horizontal,
    vertical, diagonal, wide fan, cross, noisy and blue-noise Floyd, edge-enhanced Floyd,
    **Riemersma** (Hilbert curve), spiral and Z-order scans, and **Knuth's dot diffusion**
  - Pattern: **Knoll pattern dithering** (8 and 4), engraving and isolines
  - Ordered: **blue noise**, Bayer 2×2 to 32×32, clustered dot, halftone 8 and 16, RGB halftone,
    diamonds, squares, crosses, grid, crosshatch, zigzag, spiral, bricks, offset dots, donuts,
    stars, triangles, weave, waves, lines, diagonals, **rings, sunburst and vortex**
  - Noise: seeded random, triangular, per-channel RGB, interleaved gradient, value noise, clouds,
    blocks, lines, columns and Roberts' R2
  - Glitch: **pixel sorting** (horizontal and vertical) and row shift
  - Threshold (no dithering)
- **ASCII art** with your own characters; export the image or the text
- **Low-poly** (experimental): the image becomes flat triangles before dithering
- **Pixelate** in the image's original colors
- **Layered recipes**: chain passes, e.g. pixelate then halftone
- **Looks**: 36 one-click styles (Newspaper, Riso Print, ASCII Terminal, Signal Crash, Color Split,
  Low Poly, Neon Edges, Pixel Sort, VHS Shift…)
- **Palettes**: 16 presets, custom palettes (paste hex codes), or **adaptive** palettes extracted from the image
- **Three color modes**: *Luminance* maps brightness onto the palette (duotones, tritones); *RGB*
  matches full colors; *Original* keeps the image's colors
- **Adjustments**: brightness, contrast, saturation, gamma, sharpen, invert
- **Pixel size** for chunky retro looks, plus nearest-neighbour **export upscaling**
- **Animated GIF / WebP / APNG** and **videos** in the CLIs
- **Recipes**: every setting as a small JSON file, portable between all OpenDither apps
- Pro-app interface: dark theme, tools bar, Properties panel, Navigator, split before/after compare,
  zoom and pan

![Some of the algorithms](docs/algorithms.png)

## Pick your flavour

| | What | Where |
|---|---|---|
| 🖥️ | **Windows and macOS app** in Rust, plus a Rust CLI | [Download](#download), or [`rust/`](rust) |
| 🖥️ | **Desktop app** in Python (Windows, macOS, Linux) | [Download](#download), or [`python/`](python) |
| 🌐 | **Web app** — runs in the browser, nothing is uploaded | [Open it](https://sarionyx.github.io/opendither/), or [`web/`](web) |
| 🧩 | **Website add-on** — `<open-dither>` element and `OpenDither.auto()` | [`js/`](js) |
| ⌨️ | **CLIs** — batch-process folders and animations | [`python/`](python), [`rust/`](rust) |
| 🤖 | **MCP server** — for Claude Code and other AI assistants | [Set it up](#claude-code-and-other-ai-assistants-mcp) |
| 📚 | **Libraries** — JavaScript (zero dependencies), Python (`numpy`), Rust | [`js/`](js), [`python/`](python), [`rust/`](rust) |

### Command line

```bash
opendither photo.jpg --look newspaper                 # Python CLI (or opendither-cli.exe, same flags)
opendither photo.jpg -a atkinson -p newsprint --scale 2 --sharpen 30
opendither photo.jpg --ascii -o art.txt               # ASCII art as text
opendither photo.jpg -m original --scale 12           # pixelate in the original colors
opendither photos/ -o out/ --recipe my-look.json --export-scale 4
opendither clip.gif --look pocket-console             # every frame, timing kept
opendither clip.mp4 --look signal-crash -o out.mp4    # a video, sound kept (needs FFmpeg)
opendither clip.mp4 --react media --react-target scale --amount 0.8   # pixels follow the sound
opendither --list                                     # algorithms, looks and palettes
```

### Claude Code and other AI assistants (MCP)

OpenDither comes with an [MCP](https://modelcontextprotocol.io) server, so Claude Code can use it.
Add it once, then ask things like *"dither ~/Pictures/cat.jpg with the newspaper look"*, *"turn
this video into pixel art that pulses with the music"* or *"find the colors of logo.png and give
each one its own pattern"*. Claude sees a preview of every result.

Pick one of these, depending on what you downloaded:

```bash
# Windows: the Rust server (opendither-mcp-Windows.exe), nothing else to install
claude mcp add --scope user opendither -- "C:\Tools\opendither-mcp-Windows.exe"

# macOS: the Rust server (opendither-mcp-macOS)
chmod +x ~/bin/opendither-mcp-macOS && xattr -d com.apple.quarantine ~/bin/opendither-mcp-macOS
claude mcp add --scope user opendither -- ~/bin/opendither-mcp-macOS

# Any OS with uv: the Python server, installed on the fly
claude mcp add --scope user opendither -- uvx --from "opendither[fast] @ https://github.com/Sarionyx/opendither/releases/download/v0.3.5/opendither-0.3.5-py3-none-any.whl" opendither-mcp
```

`--scope user` makes it available in all your projects. If you `pip install` the Python package
instead, the command is just `opendither-mcp`. Other MCP clients take the same command in their
config, e.g. `{"mcpServers": {"opendither": {"command": "/path/to/opendither-mcp"}}}`.

| Tool | What it does |
|---|---|
| `dither_image` | dithers an image with a recipe or a look, saves it and returns a preview |
| `dither_video` | dithers a video with its sound, optionally animated by the sound or a beat (needs FFmpeg) |
| `detect_colors` | finds the image's color groups, to style each one with a layer |
| `list_styles` | lists the algorithms, looks and palettes |
| `check_recipe` | shows how OpenDither reads a recipe |

The server only reads the files Claude names, writes new files next to them, and never replaces an
existing file unless asked. The Rust and Python servers behave the same: see
[`spec/MCP.md`](spec/MCP.md).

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
cargo run --release --bin OpenDither                  # the app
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
chain further passes with `then`, and restyle parts of the image with `layers`:

```json
{
  "colorMode": "original",
  "scale": 10,
  "layers": [
    { "select": "group", "groups": 4, "group": 0, "recipe": { "look": "ascii-terminal" } },
    { "select": "edge", "min": 16, "recipe": { "algorithm": "threshold", "palette": ["#ffffff"] } }
  ],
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

## Roadmap

v0.3.0 brought video, the camera, layers, sound-reactive animation, low-poly and 36 new algorithms,
inspired by [pixelcrash.xyz](https://www.pixelcrash.xyz/), and v0.3.5 an MCP server for Claude Code.
Ideas for what comes next:

- More animation: keyframes, and several targets at once
- Layers that follow motion in videos
- A smoother low-poly (edge-aware triangles), so it can leave *experimental*
- Code-signed apps, and a Linux build of the Rust app

## Security

Images, recipes and attributes are treated as untrusted input, and the web app is locked down so it
cannot send data anywhere. See [SECURITY.md](SECURITY.md) for details and how to report an issue.

## Repository layout

```
spec/       algorithm spec, palettes, looks, ASCII font, blue-noise table, test vectors, MCP tools
js/         JavaScript library + <open-dither> web component (zero dependencies), tests
web/        browser app (static files, no build step)
python/     Python library, CLI, MCP server and PySide6 desktop app, tests
rust/       Rust engine, CLI, MCP server and desktop app (egui), tests
docs/       README images (regenerate with python docs/make_images.py)
```

## License

[MIT](LICENSE). Use it in anything, commercial or not.
