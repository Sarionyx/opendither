# Changelog

## 0.5.0 — sound, motion and stacked algorithms

### New
- **The web app exports whole videos.** *Export* used to save one image even with a video open. It now
  saves an MP4 (H.264 and AAC) with every frame and the sound, using the browser's own encoders:
  nothing is uploaded and FFmpeg is not needed. MOV files open too, even when the system gives them no type.
  Browsers without a video encoder record the video in real time.
- **Sound effects** for videos and audio files: corruption, low bitrate, downsample, bitcrush,
  distortion, robot, tape wobble, hiss and crackle, telephone, muffle, echo and reverb. You hear them live in
  the three apps, and exports include them. In recipes: `"audio": {"echo": 40}`; in the CLIs:
  `--audio echo=40,reverb`, on audio files too; in the MCP servers, through the recipe. The three engines
  give the same samples, bit for bit.
- **Stacked algorithms**: a panel to add, reorder and tune algorithms that run on top of each other,
  each with its own pixel size, strength, color mode and palette. Until now only recipe files could.
- **17 new algorithms** (96 in total): Rain, Streaks, Crisscross, Fish Scales, Bubbles, Stairs, Hearts,
  Ripples, Truchet Maze, Cells, Marble, Brushed Metal, Zebra, Column Shift, Block Shift, Wave Shift and Melt.
- **Keyframes**: settings glide or switch over time, with five eases and a loop, on videos and on
  still images. An animated still exports as a GIF or a video.
- **Steady** keeps the dots still where a video's picture does not change.
- **Layers that follow their colors** through a video: *Detect ▸ Colors* now fixes the found colors in the
  recipe instead of finding new ones on each frame.
- **10 new looks** (46 in total), three of them with sound, and **8 new palettes** (24 in total).
- **Galleries** of algorithms and looks, previewed on your own image, and *Surprise Me* (R).
- **Undo and redo** (Ctrl+Z, Ctrl+Shift+Z) in the three apps.
- **SVG export**, and palette files: open GIMP `.gpl`, Lospec `.hex` and paint.net `.txt`, save `.gpl` and `.hex`.
- **A link that holds your style**, from the web app's Edit menu. The style is in the part of the link that
  browsers never send to a server.
- The desktop apps export MOV videos too.

### Changed
- **The compare divider moves with any tool**: drag it, scroll over it, or use the arrow keys (web).
- **A faster web app**: the JavaScript engine is quicker, live pictures are copied less, and dithering
  stays off the page's main thread, so sliders react while a large image renders.

### Fixes
- Rust app: a video stopped showing new frames while a beat, the microphone or *Boil* animated it.
- Web app: on a phone-sized screen, the Export button was cut off.
- Python app: the small buttons that remove a layer and zoom the navigator were blank.

## 0.4.0 — solid foundations

This release is about trust and upkeep rather than new effects: one source of truth, tests that
compare the three engines on anything, verifiable downloads, a native Linux app and easier setup.

### New
- **Linux gets the native Rust app**, command-line tool and MCP server (x64, glibc 2.35 or newer),
  with a menu entry and icon. The Python build for Linux is now `OpenDither-Linux-Python.tar.gz`.
- **One-command install** for Windows (`install.ps1`), macOS and Linux (`install.sh`): the app, the
  CLI and the MCP server, checked against the release's checksums, with `--with-ffmpeg` to add FFmpeg.
  A winget package (`Sarionyx.OpenDither`) is on its way.
- **Verifiable releases**: every file is listed in `SHA256SUMS.txt`, has a GitHub build attestation,
  and the release includes software bills of materials. See SECURITY.md, *Verifying a download*.
- **A welcome screen** in both desktop apps, and **Help ▸ Check for Updates** and **Report a Bug**,
  which open the project's pages in your browser. The apps still never go online.
- **FFmpeg only when you need it**: the apps find it where package managers install it, even if it
  was installed after the app started, and when a video action needs it they show the command for
  your system, with *Copy Command* and *Download Page* buttons.
- Issue forms for bug reports, ideas, and *Help test OpenDither*; a code of conduct, governance,
  roadmap and architecture guide; supported platforms in the README.

### Changed
- **`spec/` is the single source of truth.** The algorithm list moved to `spec/algorithms.json`;
  the JavaScript and Python engines get generated copies of all shared data, and CI fails if a copy
  is out of date. The Rust engine is now its own small crate, `opendither-core`.
- **Gamma** goes through a table of 256 rounded `pow()` results (spec §4). Math libraries round
  `pow()` differently, and the new cross-engine test caught JavaScript disagreeing with Python and
  Rust on Windows. Outputs are unchanged for the reference vectors.
- **Values of the wrong type** in a recipe (a list for `invert`, `null` for `gamma`, a word for a
  number…) are now read the same way by every engine, as spec §1 describes.

### Fixes
- A recipe whose `algorithm` was not a string (for example a list) crashed the Python engine,
  including through the MCP server; it now falls back to the default, like the other engines.

### Tests
- Random images and recipes, including malformed values and every gamma the sliders allow, run
  through JavaScript, Python and Rust on Windows, macOS and Linux, and must agree bit for bit.
- The Python and Rust CLIs must write identical files; Hypothesis property tests; both desktop apps
  driven offscreen; line coverage of the three engines on each CI run.
- Dependabot, and a weekly audit of the Rust and Python dependencies against known vulnerabilities.

## 0.3.5 — OpenDither for Claude Code

### New
- **An MCP server**, so Claude Code (and other AI assistants that speak the
  [Model Context Protocol](https://modelcontextprotocol.io)) can dither your images and videos when
  you ask in plain words, and see a preview of every result. Five tools: `dither_image`,
  `dither_video`, `detect_colors`, `list_styles` and `check_recipe`.
- Two servers with the same behavior: `opendither-mcp-Windows.exe` and `opendither-mcp-macOS`
  (Rust, nothing to install), and `opendither-mcp` in the Python package (any OS, e.g. through
  `uvx`). `spec/MCP.md` describes them, and CI checks that both answer every request the same way.
- The server never replaces an existing file unless asked, and refuses to write over its input.

### Fixes
- The Rust engine's normalized recipe now always includes `then` and `layers`, like the other engines.
- FFmpeg no longer inherits the Python process's stdin and stdout.

## 0.3.0 — video, layers and sound

Inspired by [pixelcrash.xyz](https://www.pixelcrash.xyz/).

### New
- **Videos and the camera, everywhere.** Open a video or turn on the camera in the web app, the
  Python app or the Rust app and see it dithered live, sound included. Export a video with its
  sound (MP4, WebM or GIF), or press *Record* to save what you see. The CLIs dither videos too.
  The desktop apps and CLIs use [FFmpeg](https://ffmpeg.org) for video.
- **Sound-reactive animation.** The microphone, the video's own sound or a BPM pulse moves the
  pixel size, strength, brightness, contrast, gamma, low-poly or seed, or flashes the image.
  *Boil* redraws the noise every frame. The CLIs have `--react`, `--react-target`, `--amount`,
  `--bpm` and `--boil`.
- **Layers.** Detect the image's color groups or tones in one click, then give each layer its own
  style: any look or algorithm, its own pixel size and characters. Layers can also select edges, a
  hue range or a brightness range. In recipes: `"layers": [ … ]`.
- **A native macOS app.** The Rust app now runs on macOS (Apple silicon and Intel), with a macOS
  command line tool next to it.
- **36 new algorithms** (79 in total), 20 of them designed for OpenDither: new error-diffusion
  kernels and scan orders, edge-enhanced and noisy Floyd–Steinberg, engraving and isolines, new
  screens (offset dots, donuts, stars, triangles, weave, waves, sunburst, vortex, RGB halftone),
  Bayer 32×32, value noise, clouds, Roberts' R2, and glitch effects: pixel sorting and row shift.
- **Low-poly (experimental)**: `"lowpoly": 14` turns the image into flat triangles first.
- **Your own ASCII characters**: `"chars": " .:/H4SX#0"`.
- **12 new Looks** (36 in total): Low Poly, Low Poly Pop, Signal Crash, Edge Ink, Neon Edges,
  Color Split, Color Splash, Pixel Sort, VHS Shift, Engraving, Sunburst Pop and Binary.
- The web component accepts `chars` and `lowpoly`, and the spec describes animation (§14).

### Changed
- The macOS download is now the Rust app. The Python build for macOS is still published as
  `OpenDither-macOS-Python.zip`.

## 0.2.0 — the Rust release

### New
- **A native Windows app written in Rust.** `OpenDither-Windows.exe` is a portable 19 MB app with
  the same features as the Python app, plus `opendither-cli-Windows.exe`, a command line tool with
  the same flags as the Python CLI. The Rust engine reproduces every reference vector bit for bit.
- **15 new algorithms** (43 in total): halftone 16×16, diamonds, squares, crosses, grid,
  crosshatch, zigzag, spiral and bricks screens, rings, triangular and RGB noise, simple 2D and
  horizontal error diffusion, and Knoll pattern dithering for color palettes.
- **ASCII art**: every 8×8 block becomes a character, rendered with a bitmap font from the spec so
  the image is identical everywhere. Export the text as `.txt`.
- **Pixelate in original colors**: the new *Original* color mode keeps the image's own colors.
- **Layered recipes**: `"then": [ … ]` chains up to 8 passes, e.g. pixelate, then halftone.
- **12 new Looks** (24 in total), including ASCII, mosaic and layered ones.
- The web component accepts `ascii` and the demo page shows the new modes.

### Changed
- The Windows download is now the Rust app. The Python build for Windows is still published as
  `OpenDither-Windows-Python.exe`.

### Fixes
- ASCII `.txt` files use LF line endings on every OS, so all engines write identical bytes.

## 0.1.0 — first public release

### New
- **Seven new algorithms**: blue noise (void-and-cluster), Riemersma (Hilbert curve), Knuth's dot
  diffusion, and the Stevenson–Arce, Fan, Shiau–Fan and Shiau–Fan 2 error-diffusion kernels.
  28 algorithms in total, bit-exact between JavaScript and Python.
- **Looks**: 12 ready-made styles, one click away in both apps, `--look` in the CLI and a `look`
  attribute on `<open-dither>`. Recipes can start from a look and override any setting.
- **Sharpen** adjustment (unsharp mask before dithering) everywhere.
- **Live webcam** mode in the web app.
- **Animated GIF, WebP and APNG** in the CLI, keeping frame timing.
- **Downloads**: standalone apps for Windows, macOS and Linux, plus a Python wheel, built by CI.

### Security
- The web app ships a strict Content-Security-Policy that blocks all network requests.
- Recipes are bounded (palettes up to 256 colors); decompression-bomb images are refused;
  desktop dialogs never render file names as rich text; CI tokens are read-only.

### Fixes
- The wheel now includes the desktop app's icons.
- `--save-recipe` no longer depends on the last processed file.
