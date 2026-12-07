# Changelog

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
