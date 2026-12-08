# Contributing to OpenDither

Thanks for helping! Bug reports, new palettes, UI polish and new language ports are all welcome.

## Running the tests

```bash
# JavaScript (Node 16+)
cd js && npm test

# Python
cd python
pip install -e ".[dev]"
pytest
OPENDITHER_NO_NUMBA=1 pytest     # also test the pure-Python engine
```

```bash
# Rust (Windows first)
cd rust && cargo test --release
```

## Changing the algorithms

The spec in [`spec/ALGORITHMS.md`](spec/ALGORITHMS.md) is the source of truth. If you change how
pixels come out (a new algorithm, a different formula):

1. Update the spec.
2. Update the JavaScript reference in `js/src/opendither.js`.
3. Regenerate the vectors: `cd js && npm run vectors`.
4. Update every other implementation until its tests pass again.

Pure refactors and UI changes must not change `spec/test-vectors.json`.

## Adding a palette

Add it to `spec/palettes.json`, `js/src/opendither.js` (`PALETTES`) and
`python/opendither/palettes.py`. The tests check that they match. The Rust engine reads the spec
files directly at compile time, so it needs no copy.

## Changing the MCP tools

The tools are defined once in `spec/mcp-tools.json` and their behavior in `spec/MCP.md`. Copy the
JSON to `python/opendither/mcp_tools.json` (the Rust server reads the spec file at compile time),
update both servers, then check they still answer the same:

```bash
cd rust && cargo build --release --bin opendither-mcp && cd ..
python spec/tools/check_mcp_parity.py rust/target/release/opendither-mcp
```

## Porting to a new language

1. Create a folder named after the language (`rust/`, `go/`, `csharp/`…).
2. Implement the pipeline in `spec/ALGORITHMS.md`. Follow the evaluation order written there; it
   matters for bit-exact results.
3. Build the 64×48 test image described in `spec/test-vectors.json`, run every case, and compare the
   SHA-256 of your RGBA output with the stored hash.
4. Add your test command to `.github/workflows/test.yml`.

Tips: use 64-bit floats everywhere, do 32-bit unsigned wrap-around for the `random` hash, break
nearest-color ties toward the lowest palette index, and use a *stable* sort in median cut.
