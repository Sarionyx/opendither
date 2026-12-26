# OpenDither MCP server

OpenDither can run as a [Model Context Protocol](https://modelcontextprotocol.io) server, so an AI
assistant such as Claude Code can dither images and videos on your computer. There are two servers
with the same behavior: `opendither-mcp` from the Python package and `opendither-mcp` from the Rust
crate. This file describes what both must do. The tools themselves (names, descriptions, input
schemas) are in [`mcp-tools.json`](mcp-tools.json), which both servers serve as is.

## Transport

- The server reads JSON-RPC 2.0 messages from stdin, one per line (UTF-8), and writes one response
  per line to stdout. stdout carries nothing else; child processes (FFmpeg) never inherit stdin or
  stdout.
- Blank lines are skipped. A line that is not JSON gets the error `-32700` (id `null`). A message
  that is not an object gets `-32600` (id `null`).
- A message with a `method` and no `id` is a notification: no response. A message without a
  `method` (a response from the client) is ignored.
- Requests are handled one at a time, in order. The server exits when stdin closes.

## Requests

| method | result |
|--------|--------|
| `initialize` | `protocolVersion`: the client's `params.protocolVersion` if it is one of `2025-11-25`, `2025-06-18`, `2025-03-26`, `2024-11-05`, else `2025-11-25`. `capabilities`: `{"tools": {"listChanged": false}}`. `serverInfo`: `{"name": "opendither", "title": "OpenDither", "version": <package version>}`. `instructions`: a short text. |
| `ping` | `{}` |
| `tools/list` | `{"tools": <mcp-tools.json>}` |
| `tools/call` | a tool result (below) |
| anything else | error `-32601` |

`tools/call` with a `name` that is not a tool, or `arguments` that are not an object (missing means
`{}`), is the error `-32602`.

## Tool results

A tool result is `{"content": [...], "isError": false}`. The first content item is
`{"type": "text", "text": <JSON>}`, the JSON described for each tool below. When the tool fails
(missing file, bad value, FFmpeg missing…), the result is
`{"content": [{"type": "text", "text": <message>}], "isError": true}`.

Arguments of the wrong type are failures. Arguments the schema doesn't list are ignored.

### Paths

- Relative paths are relative to the server's working directory. Paths in results are absolute.
- `output` defaults to the input's folder and name plus `-dithered` and the default extension.
- The output must not be the input, its folder must exist, and its extension must be one the tool
  accepts. If it already exists, the tool fails unless `overwrite` is `true`.

### `list_styles`

`kind` (default `all`) picks the keys: `{"algorithms": [{"id", "name", "group"}], "looks": [{"id",
"name", "recipe"}], "palettes": [{"id", "name", "colors"}],
"audio": [{"id", "name", "hint"}]}`, in engine order.

### `dither_image`

1. Load `input` (first frame of an animation). Normalize `recipe` (default `{}`), and dither.
2. Save to `output` (default `.png`; accepted: `.png .jpg .jpeg .webp .gif .bmp .txt`), enlarged
   `export_scale` times (1 – 16, default 1) with nearest neighbour. `.txt` writes the ASCII text
   plus a newline, and fails if the result has none.
3. Text: `{"output", "width", "height", "palette", "recipe"}`, plus `"text"` when the result has ASCII
   art (its last pass used `ascii`). `width` and `height` are the saved image's size; `palette` is the result's
   palette; `recipe` is the normalized recipe.
4. Unless `preview` is `false`, a second content item `{"type": "image", "mimeType": "image/png",
   "data": <base64 PNG>}` shows the result before `export_scale`. With `k = ceil(max(w, h) / 768)`,
   the preview is `ceil(w / k) × ceil(h / k)`, and each pixel is the mean of its `k × k` block
   (clipped at the edges), per RGBA channel: `floor((sum + n / 2) / n)` for `n` pixels, in integers.

### `dither_video`

Needs FFmpeg. `input` must have a video extension (`.mp4 .mov .m4v .webm .mkv .avi`). `output`
defaults to `.mp4`; accepted: `.mp4 .webm .gif .mov .mkv`. The video is rendered as the CLIs do,
with `animation` (spec §14; `source` is `off`, `media` or `pulse`), `max_size` (0 – 4096) and
`export_scale`. Text: `{"output", "frames"}`.

### `detect_colors`

`count` 2 – 16 (default 4). Text: `{"colors": [hex, …]}`, the groups of spec §13 in order, so color
`i` is selected by a layer with `"groups": count, "group": i`.

### `check_recipe`

Text: `{"recipe": <normalized recipe>}`, as spec §1 reads it.
