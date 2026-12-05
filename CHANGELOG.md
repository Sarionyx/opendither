# Changelog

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
