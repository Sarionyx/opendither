# Contributing to OpenDither

Thanks for helping! Bug reports, new palettes, UI polish and new language ports are all welcome.

## Running the tests

```bash
# JavaScript (Node 16+)
cd js && npm test

# Python
cd python
pip install -e ".[dev]"
pytest                            # engine, CLI, MCP, video, properties, and the app offscreen
OPENDITHER_NO_NUMBA=1 pytest      # also test the pure-Python engine

# Rust
cd rust && cargo test --release --workspace
```

The three engines must agree on everything, not only on the fixed vectors. From the repository root,
with the Rust tools built (`cd rust && cargo build --release --bins --example run_cases`):

```bash
python spec/tools/differential.py --rust rust/target/release/examples/run_cases   # random images and recipes
python spec/tools/check_cli_parity.py rust/target/release/opendither-cli         # same files from both CLIs
python spec/tools/check_mcp_parity.py rust/target/release/opendither-mcp         # same MCP answers
```

`differential.py` takes `--seed` and `--count`; when it reports a difference, it prints the recipe
and image size, and the same seed replays it. CI runs all of these on Windows, macOS and Linux, and
publishes line coverage for the three engines on each run's summary page.

## Changing shared data

Everything the engines share lives in `spec/`, and only there:

| file | what |
|------|------|
| `spec/algorithms.json` | algorithm ids, names and groups, in menu order |
| `spec/audio-effects.json` | sound effect ids and names, in the order they are applied |
| `spec/palettes.json` | built-in palettes |
| `spec/looks.json` | ready-made looks |
| `spec/ascii-font.json` | the 8×8 font of ASCII art (made by `spec/tools/make_font.py`) |
| `spec/blue-noise-64.txt` | the blue-noise texture |
| `spec/mcp-tools.json` | the MCP tools (their behavior is in `spec/MCP.md`) |

Edit the spec file, then run `python spec/tools/sync_data.py`. It rewrites the generated copies in
`js/src/opendither.js` (between the `@generated` lines) and `python/opendither/_spec_data.py`; never
edit those by hand. The Rust engine reads `spec/` at compile time and needs nothing. CI fails when a
copy is out of date.

## Changing the algorithms

The spec in [`spec/ALGORITHMS.md`](spec/ALGORITHMS.md) is the source of truth. If you change how
pixels come out (a new algorithm, a different formula):

1. Update the spec (and `spec/algorithms.json` for a new algorithm, then run `sync_data.py`).
2. Update the JavaScript reference in `js/src/opendither.js`.
3. Regenerate the vectors: `cd js && npm run vectors`.
4. Update every other implementation until its tests pass again.

Pure refactors and UI changes must not change `spec/test-vectors.json`.

## Changing the MCP tools

Edit `spec/mcp-tools.json` and `spec/MCP.md`, run `python spec/tools/sync_data.py`, update both
servers, then check they still answer the same with `check_mcp_parity.py` (above).

## Porting to a new language

1. Create a folder named after the language (`rust/`, `go/`, `csharp/`…).
2. Implement the pipeline in `spec/ALGORITHMS.md`. Follow the evaluation order written there; it
   matters for bit-exact results.
3. Build the 64×48 test image described in `spec/test-vectors.json`, run every case, and compare the
   SHA-256 of your RGBA output with the stored hash.
4. Add your test command to `.github/workflows/test.yml`.

Tips: use 64-bit floats everywhere, do 32-bit unsigned wrap-around for the `random` hash, break
nearest-color ties toward the lowest palette index, and use a *stable* sort in median cut.
