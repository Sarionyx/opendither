# Architecture

A short tour of how OpenDither is built, for anyone who wants to change it.

## The big picture

```
                                   spec/   the source of truth
   ALGORITHMS.md · algorithms.json · palettes.json · looks.json · ascii-font.json · blue-noise-64.txt
              audio-effects.json · test-vectors.json · mcp-tools.json · MCP.md · tools/
          │                              │                                   │
          │ copied by                    │ copied by                         │ read at compile time
          │ spec/tools/sync_data.py      │ spec/tools/sync_data.py           │ (include_str!, build.rs)
          ▼                              ▼                                   ▼
  js/src/opendither.js          python/opendither/                    rust/core/  (opendither-core)
  the reference engine,         core.py, _diffuse.py (numba or        the engine alone: no I/O,
  one file, no dependencies     pure Python), sound.py, _spec_data.py one dependency (serde_json)
          │                              │                                   │
          ▼                              ▼                                   ▼
  web/  the browser app         cli.py   command line                 rust/src/
  <open-dither> web component   mcp.py   MCP server                     cli.rs   command line
                                video.py FFmpeg, animation (§14)        mcp.rs   MCP server
                                gui/     PySide6 desktop app            media.rs FFmpeg, camera, sound, animation
                                                                        gui.rs, gui/ egui desktop app
                                                                        io.rs    image files
```

Three engines implement the same pipeline so that a recipe gives the same pixels in every app.
Everything around the engines (files, video, UI) is separate, so the engines stay small and easy to
port.

## The pipeline

A **recipe** is a JSON object (spec §1). Every engine runs it the same way:

1. **Normalize** the recipe: unknown keys are ignored, values of the wrong type read the same way
   everywhere, numbers are clamped. A `look` is applied first as a base.
2. **Downscale** by the pixel size, **adjust** (brightness, contrast, saturation, gamma, invert,
   sharpen), optionally **low-poly**.
3. **Palette**: a preset, custom colors, or one built from the image (median cut).
4. **Dither** with one of 96 algorithms (error diffusion, ordered matrices, noise, patterns,
   curves…), or keep the colors (pixelate), or draw **ASCII** glyphs.
5. **Upscale** back to full size.
6. **Layers** restyle regions (by brightness, edges, hue or color group) with their own recipe, and
   **then** passes run further recipes on the result.

Animation (spec §14) is around the pipeline: it changes recipe values over time (from keyframes, sound,
a beat or a seed per frame) and renders each frame with the engine. *Steady* then keeps cells whose
source did not change. Sound effects (spec §16) are part of the engines and work on 16-bit samples, with
the same bit-exact rule.

The web app has no build step and no dependency. `web/app.js` is the interface, with the engine in a
Web Worker; `web/video.js` reads MP4 and MOV files, writes MP4, and drives the browser's WebCodecs.

## Bit-exact by design

- The spec writes every formula with its evaluation order, uses IEEE-754 doubles, and avoids
  functions that math libraries round differently. The only one left, `pow` in gamma, goes through a
  table rounded to 1/65536 (§4).
- Ties break the same way everywhere: nearest color goes to the lowest palette index, sorts are stable.
- Random numbers come from a seeded hash (`lowbias32`), never from the language's own generator.

## Tests

| What | Where | Checks |
|---|---|---|
| Reference vectors | `spec/test-vectors.json` | 183 SHA-256 hashes of outputs, in every engine |
| Differential test | `spec/tools/differential.py` | thousands of random images and recipes (and every gamma) through JavaScript, Python and Rust |
| CLI parity | `spec/tools/check_cli_parity.py` | the Python and Rust CLIs write identical files |
| MCP parity | `spec/tools/check_mcp_parity.py` | the Python and Rust MCP servers give identical answers |
| Spec copies | `spec/tools/sync_data.py --check` | the generated data in JavaScript and Python matches `spec/` |
| Properties | `python/tests/test_properties.py` | Hypothesis looks for any image or recipe that breaks an invariant |
| Video files | `js/test/video.cjs` | the web app's MP4 writer and reader agree, and damaged files are refused |
| Apps | `python/tests/test_gui.py`, `rust/src/gui.rs` | both desktop apps, driven offscreen |
| Coverage | the *coverage* job in CI | line coverage of the three engines, on each run's summary page |

## Releases

Pushing a version tag runs `.github/workflows/release.yml`: it builds and self-tests the Rust apps
for Windows, macOS (universal) and Linux, the Python apps and wheel, then publishes them with
`SHA256SUMS.txt`, build attestations and software bills of materials, and finally runs the install
scripts in `packaging/` against the published files. See [SECURITY.md](SECURITY.md#verifying-a-download).

## Choices worth knowing

- **No network** in the apps: *Check for Updates* opens the releases page in the browser.
- **FFmpeg is optional**, found at runtime, and run as a separate process with an argument list.
- **The MCP servers are hand-written** (newline-delimited JSON-RPC over stdio, spec/MCP.md) instead
  of using an SDK, so they have no dependencies and both languages behave identically.
- **The web app has no build step**: plain HTML, CSS and JavaScript, served as is.
