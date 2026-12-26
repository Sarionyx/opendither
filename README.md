# OpenDither

[![tests](https://github.com/Sarionyx/opendither/actions/workflows/test.yml/badge.svg)](https://github.com/Sarionyx/opendither/actions/workflows/test.yml)

**Free, open-source dithering for images, videos (picture and sound) and your camera** — desktop apps, a web app, a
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
| **Windows** | [OpenDither-Windows.exe](https://github.com/Sarionyx/opendither/releases/latest/download/OpenDither-Windows.exe) |
| **macOS** (Apple silicon and Intel) | [OpenDither-macOS.zip](https://github.com/Sarionyx/opendither/releases/latest/download/OpenDither-macOS.zip) |
| **Linux** (x64) | [OpenDither-Linux.tar.gz](https://github.com/Sarionyx/opendither/releases/latest/download/OpenDither-Linux.tar.gz) |
| Command line | [Windows](https://github.com/Sarionyx/opendither/releases/latest/download/opendither-cli-Windows.exe), [macOS](https://github.com/Sarionyx/opendither/releases/latest/download/opendither-cli-macOS), [Linux](https://github.com/Sarionyx/opendither/releases/latest/download/opendither-cli-Linux) |
| **MCP server** for Claude Code | [Windows](https://github.com/Sarionyx/opendither/releases/latest/download/opendither-mcp-Windows.exe), [macOS](https://github.com/Sarionyx/opendither/releases/latest/download/opendither-mcp-macOS), [Linux](https://github.com/Sarionyx/opendither/releases/latest/download/opendither-mcp-Linux), or any OS with Python ([setup](#claude-code-and-other-ai-assistants-mcp)) |
| **Python** | the `.whl` on the [releases page](https://github.com/Sarionyx/opendither/releases/latest): `pip install "./opendither-0.5.0-py3-none-any.whl[gui]"` |

Or install the app, the command-line tool and the MCP server in one command. The scripts check every
file against the release's checksums, and add a Start menu or app menu entry:

```powershell
# Windows (PowerShell)
irm https://raw.githubusercontent.com/Sarionyx/opendither/main/packaging/install.ps1 | iex
```

```bash
# macOS and Linux
curl -fsSL https://raw.githubusercontent.com/Sarionyx/opendither/main/packaging/install.sh | sh
```

On Windows, `winget install Sarionyx.OpenDither` will work too once Microsoft approves the package.

The apps are native Rust apps and portable: no installer needed, just run them (drop an image or a
video on the window to open it). Python builds of the desktop app for the three systems are on the
releases page too.

**Videos** need [FFmpeg](https://ffmpeg.org) in the desktop apps and CLIs, and nothing else does.
When a video action needs it, the apps say how to install it on your system (`winget install
--id Gyan.FFmpeg --exact`, `brew install ffmpeg` or `sudo apt install ffmpeg`), and the install
scripts add it with `-WithFFmpeg` / `--with-ffmpeg`. The web app doesn't need it: it exports MP4 with
the browser's own encoder.

The apps are not code-signed, so the first launch shows a warning. On Windows click
*More info ▸ Run anyway*. On macOS, open the app once, then go to *System Settings ▸ Privacy &
Security* and click *Open Anyway*. To check that a download really comes from this repository, every
release has SHA-256 checksums and build attestations: see [Verifying a download](SECURITY.md#verifying-a-download).

## Found a bug?

Open a [bug report](https://github.com/Sarionyx/opendither/issues/new/choose).
Please include your OpenDither version, operating system, and steps to reproduce the problem.
OpenDither is still in development, and reports are very welcome.

### Help test OpenDither

Got ten minutes? Try these on your system, and [tell us what happened](https://github.com/Sarionyx/opendither/issues/new/choose),
even if everything worked:

1. **Import an image**: open a photo of your own (File ▸ Open, or drop it on the window).
2. **Try a recipe**: click a few looks, then save a recipe (File ▸ Save Recipe) and load it in
   another app, such as the [web app](https://sarionyx.github.io/opendither/).
3. **Export**: save the result as PNG, then as ASCII text (`.txt`).
4. **Open a video**: open a short clip, play it, and export it as MP4. Without FFmpeg, check that the
   app tells you clearly how to install it.

The *Help test OpenDither* form in the issue list asks for each of these, with your system.

![The Rust app on Windows, with two algorithms stacked on a halftone](docs/screenshot-rust.png)

## Features

- **Works with Claude Code**: an MCP server lets Claude dither your images and videos, and see the
  result, when you ask in plain words
- **Videos and the camera**: open a video (MP4, MOV, WebM…) or turn on your camera, see it dithered
  live, export the whole video with its sound, or record what you see. The web app exports MP4; the
  desktop apps and CLIs also write MOV, WebM and GIF
- **Sound effects**: change a video's sound with its picture. Corruption, low bitrate, downsample,
  bitcrush, distortion, robot, tape wobble, hiss and crackle, telephone, muffle, echo and reverb, heard
  live and saved in the export. The CLIs take audio files too
- **Stacked algorithms**: run up to eight more algorithms on the result, each with its own pixel size,
  strength and colors
- **Keyframes**: move or switch any setting over time, on a video or on a still image, which then
  exports as a GIF or a video. *Steady* keeps the dots still where the picture does not move
- **Sound-reactive**: the microphone, the video's own sound or a BPM pulse moves the pixel size,
  strength, brightness, contrast, gamma, low-poly, seed or flashes the image. *Boil* redraws the
  noise every frame
- **Layers**: detect the image's color groups or tones, then give each layer its own style: any look
  or algorithm, pixel size and characters. Layers can also select edges, a hue range or a
  brightness range
- **96 algorithms**
  - Error diffusion: Floyd–Steinberg, False Floyd–Steinberg, Jarvis–Judice–Ninke, Stucki, Burkes,
    Sierra (three kinds), Atkinson, Stevenson–Arce, Fan, Shiau–Fan 1 and 2, simple 2D, horizontal,
    vertical, diagonal, wide fan, cross, rain, streaks, crisscross, noisy and blue-noise Floyd, edge-enhanced Floyd,
    **Riemersma** (Hilbert curve), spiral and Z-order scans, and **Knuth's dot diffusion**
  - Pattern: **Knoll pattern dithering** (8 and 4), engraving and isolines
  - Ordered: **blue noise**, Bayer 2×2 to 32×32, clustered dot, halftone 8 and 16, RGB halftone,
    diamonds, squares, crosses, grid, crosshatch, zigzag, spiral, bricks, offset dots, donuts,
    stars, triangles, weave, waves, lines, diagonals, fish scales, bubbles, stairs, hearts, **ripples,
    rings, sunburst and vortex**
  - Noise: seeded random, triangular, per-channel RGB, interleaved gradient, value noise, clouds,
    blocks, lines, columns, Roberts' R2, **Truchet maze, cells, marble, brushed metal and zebra**
  - Glitch: **pixel sorting** (horizontal and vertical), **melt**, and row, column, block and wave
    shifts
  - Threshold (no dithering)
- **ASCII art** with your own characters; export the image or the text
- **Low-poly** (experimental): the image becomes flat triangles before dithering
- **Pixelate** in the image's original colors
- **Looks**: 46 one-click styles (Newspaper, Riso Print, ASCII Terminal, Signal Crash, Stained Glass,
  Love Letter, Meltdown, Corrupted File, Worn Cassette…)
- **Galleries**: browse every look and algorithm as previews of your own image, or press *Surprise Me*
- **Palettes**: 24 presets, custom palettes (paste hex codes, or open GIMP `.gpl`, Lospec `.hex` and
  paint.net `.txt` files), or **adaptive** palettes extracted from the image
- **Three color modes**: *Luminance* maps brightness onto the palette (duotones, tritones); *RGB*
  matches full colors; *Original* keeps the image's colors
- **Adjustments**: brightness, contrast, saturation, gamma, sharpen, invert
- **Pixel size** for chunky retro looks, plus nearest-neighbour **export upscaling** and **SVG** export
- **Animated GIF / WebP / APNG** and **videos** in the CLIs
- **Recipes**: every setting as a small JSON file, portable between all OpenDither apps. The web app
  also copies **a link that holds your style**
- Pro-app interface: dark theme, tools bar, Properties panel, Navigator, zoom and pan, undo and redo,
  and a before/after compare whose divider you drag or scroll with any tool

![Some of the algorithms](docs/algorithms.png)

## Pick your flavour

| | What | Where |
|---|---|---|
| 🖥️ | **Desktop app** in Rust (Windows, macOS, Linux), plus a Rust CLI | [Download](#download), or [`rust/`](rust) |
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
opendither clip.mp4 --look worn-cassette --audio echo=40,reverb=30    # change the sound too
opendither song.wav --audio corrupt=60,bitcrush       # or only a sound
opendither photo.jpg --recipe keyframes.json -o art.gif   # a still image, animated by its keyframes
opendither --list                                     # algorithms, looks, palettes and sound effects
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
claude mcp add --scope user opendither -- uvx --from "opendither[fast] @ https://github.com/Sarionyx/opendither/releases/download/v0.5.0/opendither-0.5.0-py3-none-any.whl" opendither-mcp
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

A recipe is the full set of settings as JSON. It can start from a look, override anything, chain
further passes with `then`, restyle parts of the image with `layers`, change over time with
`keyframes`, and change the sound of a video with `audio`:

```json
{
  "colorMode": "original",
  "scale": 10,
  "layers": [
    { "select": "group", "groups": 4, "group": 0, "recipe": { "look": "ascii-terminal" } },
    { "select": "edge", "min": 16, "recipe": { "algorithm": "threshold", "palette": ["#ffffff"] } }
  ],
  "then": [{ "look": "newspaper", "contrast": 25 }],
  "keyframes": [{ "time": 2, "ease": "ease-in-out", "set": { "scale": 24 } }],
  "audio": { "bitcrush": 60, "echo": 30 }
}
```

Save one from any app (*File ▸ Save Recipe*), then load it in another app, pass it to a CLI with
`--recipe`, or to the web component with `settings='{…}'`. Every key is listed in
[`spec/ALGORITHMS.md`](spec/ALGORITHMS.md#1-recipe-settings).

## One spec, three languages

[`spec/ALGORITHMS.md`](spec/ALGORITHMS.md) defines every step of the pipeline precisely, and
[`spec/test-vectors.json`](spec/test-vectors.json) holds hashes of reference outputs, including the
ASCII text. The JavaScript, Python and Rust engines reproduce every vector bit for bit. On every push,
CI also runs thousands of random images and recipes through the three engines and compares the
results, checks that the Python and Rust CLIs and MCP servers produce the same files and answers, and
publishes line coverage of each engine. Shared data (algorithms, palettes, looks, the ASCII font) lives
only in `spec/`. [ARCHITECTURE.md](ARCHITECTURE.md) shows how the pieces fit.

Want OpenDither in Go, C#, Swift, a Photoshop/GIMP plugin, or a Blender add-on? Port the spec,
make the vectors pass, and open a pull request. See [CONTRIBUTING.md](CONTRIBUTING.md).

## Roadmap

v0.3.0 brought video, the camera, layers, sound-reactive animation, low-poly and 36 new algorithms,
inspired by [pixelcrash.xyz](https://www.pixelcrash.xyz/), v0.3.5 an MCP server for Claude Code, and
v0.4.0 the groundwork: a strict spec, cross-engine tests, Linux builds, verifiable releases and easier
setup, and v0.5.0 sound effects, stacked algorithms, keyframes and whole-video export in the browser. What comes next, in order of priority, is in [ROADMAP.md](ROADMAP.md).

## Supported platforms

| | Minimum | Tested in CI on every push |
|---|---|---|
| Rust apps and CLIs, Windows | Windows 10, 64-bit | latest Windows runner |
| Rust apps and CLIs, macOS | macOS 11 Big Sur (Apple silicon or Intel) | latest macOS runner |
| Rust apps and CLIs, Linux | x86-64 with glibc 2.35 (Ubuntu 22.04, Debian 12, Fedora 36 or newer), ALSA (`libasound2`) and OpenGL | built on Ubuntu 22.04, tested on the latest Ubuntu |
| Python library, CLI and app | Python 3.10 | 3.10 and 3.13 on the three systems |
| JavaScript library | Node 16, or any browser from the last few years | Node 22 |
| Web app | current Chrome, Edge, Firefox or Safari. MP4 export uses the browser's H.264 encoder; without one, the video is recorded in real time | |
| Video (optional) | a recent FFmpeg; developed with FFmpeg 9 | |

Building the Rust apps from source needs the current stable Rust.

## Security

Images, recipes and attributes are treated as untrusted input, and the web app is locked down so it
cannot send data anywhere. See [SECURITY.md](SECURITY.md) for details and how to report an issue.

## Repository layout

```
spec/       the source of truth: algorithm spec and list, sound effects, palettes, looks, ASCII font, blue noise,
            test vectors, MCP tools, and the cross-engine test tools
js/         JavaScript library + <open-dither> web component (zero dependencies), tests
web/        browser app (static files, no build step)
python/     Python library, CLI, MCP server and PySide6 desktop app, tests
rust/       Rust engine (core/), CLI, MCP server and desktop app (egui), tests
packaging/  install scripts, Linux menu entry, winget manifests
docs/       README images (regenerate with python docs/make_images.py)
```

## Contributing

Bug reports, ports and pull requests are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md) to get
started, [ARCHITECTURE.md](ARCHITECTURE.md) for a tour of the code, [GOVERNANCE.md](GOVERNANCE.md) for
how decisions are made, and the [code of conduct](CODE_OF_CONDUCT.md).

## License

[MIT](LICENSE). Use it in anything, commercial or not.
