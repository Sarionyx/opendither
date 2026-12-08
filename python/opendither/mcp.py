"""OpenDither as an MCP server (spec/MCP.md), for Claude Code and other AI assistants.

Run ``opendither-mcp``: it speaks JSON-RPC on stdin and stdout, one message per line.
The tools are defined in ``mcp_tools.json``, a copy of spec/mcp-tools.json (checked by the tests).
"""
from __future__ import annotations

import base64
import io
import json
import math
import os
import sys
from importlib import resources
from pathlib import Path

import numpy as np

from . import __version__
from .core import ALGORITHMS, detect_groups, dither, normalize_settings
from .palettes import LOOKS, PALETTES

TOOLS = json.loads(resources.files(__package__).joinpath("mcp_tools.json").read_text(encoding="utf-8"))
VERSIONS = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"]
INSTRUCTIONS = ("OpenDither dithers images and videos on this computer. Call list_styles to see the algorithms, "
                "looks and palettes, then dither_image with a recipe. dither_image returns a preview of the result.")
IMAGE_OUT = {".png", ".jpg", ".jpeg", ".webp", ".gif", ".bmp", ".txt"}
VIDEO_OUT = {".mp4", ".webm", ".gif", ".mov", ".mkv"}
PREVIEW_MAX = 768


class ToolError(Exception):
    pass


# ------------------------------------------------------------------ arguments


def _arg(args, key, kind, default=None, lo=None, hi=None):
    v = args.get(key, default)
    if v is None:
        return None
    ok = {"string": isinstance(v, str), "object": isinstance(v, dict), "boolean": isinstance(v, bool),
          "integer": isinstance(v, int) and not isinstance(v, bool),
          "number": isinstance(v, (int, float)) and not isinstance(v, bool)}[kind]
    if not ok or (lo is not None and not lo <= v <= hi):
        rng = f" from {lo} to {hi}" if lo is not None else ""
        raise ToolError(f"{key} must be a{'n' if kind[0] in 'aeiou' else ''} {kind}{rng}")
    return v


def _input(args):
    p = Path(_arg(args, "input", "string") or "")
    if not str(p) or not p.is_file():
        raise ToolError(f"input not found: {p}")
    return p


def _output(args, src, ext, allowed):
    out = Path(_arg(args, "output", "string") or src.with_name(src.stem + "-dithered" + ext))
    if out.suffix.lower() not in allowed:
        raise ToolError(f"output must end with one of: {' '.join(sorted(allowed))}")
    if os.path.abspath(out) == os.path.abspath(src):
        raise ToolError("output can't be the input file")
    if not out.parent.is_dir():
        raise ToolError(f"output folder not found: {out.parent}")
    if out.exists() and not _arg(args, "overwrite", "boolean", False):
        raise ToolError(f"{out} already exists; pass overwrite: true to replace it")
    return out


def _text(obj):
    return {"type": "text", "text": json.dumps(obj, ensure_ascii=False)}


# ------------------------------------------------------------------ tools


def preview(rgba):
    """spec/MCP.md: the k×k box mean of the result, at most PREVIEW_MAX pixels on its long side."""
    h, w = rgba.shape[:2]
    k = math.ceil(max(w, h) / PREVIEW_MAX)
    if k > 1:
        ph, pw = -(-h // k), -(-w // k)
        pad = np.zeros((ph * k, pw * k, 4), np.int64)
        cnt = np.zeros((ph * k, pw * k, 1), np.int64)
        pad[:h, :w], cnt[:h, :w] = rgba, 1
        s = pad.reshape(ph, k, pw, k, 4).sum(axis=(1, 3))
        n = cnt.reshape(ph, k, pw, k, 1).sum(axis=(1, 3))
        rgba = ((s + n // 2) // n).astype(np.uint8)
    from PIL import Image
    buf = io.BytesIO()
    Image.fromarray(np.ascontiguousarray(rgba), "RGBA").save(buf, "PNG")
    return {"type": "image", "mimeType": "image/png", "data": base64.b64encode(buf.getvalue()).decode("ascii")}


def list_styles(args):
    kind = _arg(args, "kind", "string", "all")
    lists = {
        "algorithms": [{"id": a["id"], "name": a["name"], "group": a["group"]} for a in ALGORITHMS],
        "looks": [{"id": lk["id"], "name": lk["name"], "recipe": lk["recipe"]} for lk in LOOKS],
        "palettes": [{"id": p["id"], "name": p["name"], "colors": p["colors"]} for p in PALETTES],
    }
    if kind != "all" and kind not in lists:
        raise ToolError("kind must be all, algorithms, looks or palettes")
    return [_text(lists if kind == "all" else {kind: lists[kind]})]


def _load(path):
    from PIL import Image
    try:
        with Image.open(path) as im:
            return np.asarray(im.convert("RGBA"))
    except Exception as e:  # noqa: BLE001 - any decoder error is the caller's bad file
        raise ToolError(f"can't read {path}: {e}") from None


def dither_image(args):
    src = _input(args)
    recipe = _arg(args, "recipe", "object", {})
    scale = _arg(args, "export_scale", "integer", 1, 1, 16)
    want_preview = _arg(args, "preview", "boolean", True)
    _arg(args, "overwrite", "boolean", False)
    out = _output(args, src, ".png", IMAGE_OUT)
    norm = normalize_settings(recipe)
    try:
        res = dither(_load(src), recipe)
        res.save(out, scale=scale)
    except ToolError:
        raise
    except Exception as e:  # noqa: BLE001 - report engine and file errors to the assistant
        raise ToolError(str(e)) from None
    h, w = res.image.shape[:2]
    info = {"output": os.path.abspath(out), "width": w * scale, "height": h * scale,
            "palette": res.palette, "recipe": norm}
    if res.text is not None:
        info["text"] = res.text
    content = [_text(info)]
    if want_preview:
        content.append(preview(res.image))
    return content


def dither_video(args):
    from .video import DEFAULT_ANIM, TARGETS, VIDEO_EXT, render_video
    src = _input(args)
    if src.suffix.lower() not in VIDEO_EXT:
        raise ToolError(f"input must be a video: {' '.join(sorted(VIDEO_EXT))}")
    recipe = _arg(args, "recipe", "object", {})
    anim_in = _arg(args, "animation", "object", {})
    max_size = _arg(args, "max_size", "integer", 0, 0, 4096)
    scale = _arg(args, "export_scale", "integer", 1, 1, 16)
    _arg(args, "overwrite", "boolean", False)
    anim = dict(DEFAULT_ANIM)
    anim["source"] = _arg(anim_in, "source", "string", "off")
    anim["target"] = _arg(anim_in, "target", "string", "scale")
    anim["amount"] = _arg(anim_in, "amount", "number", 0.6, 0, 1)
    anim["bpm"] = _arg(anim_in, "bpm", "number", 120, 20, 300)
    anim["boil"] = _arg(anim_in, "boil", "boolean", False)
    if anim["source"] not in ("off", "media", "pulse"):
        raise ToolError("animation.source must be off, media or pulse")
    if anim["target"] not in TARGETS:
        raise ToolError(f"animation.target must be one of: {', '.join(TARGETS)}")
    out = _output(args, src, ".mp4", VIDEO_OUT)
    try:
        frames = render_video(src, out, recipe, anim, max_side=max_size, export_scale=scale)
    except Exception as e:  # noqa: BLE001
        raise ToolError(str(e)) from None
    return [_text({"output": os.path.abspath(out), "frames": frames})]


def detect_colors(args):
    src = _input(args)
    count = _arg(args, "count", "integer", 4, 2, 16)
    return [_text({"colors": detect_groups(_load(src), count)})]


def check_recipe(args):
    recipe = _arg(args, "recipe", "object")
    if recipe is None:
        raise ToolError("recipe must be an object")
    return [_text({"recipe": normalize_settings(recipe)})]


HANDLERS = {"list_styles": list_styles, "dither_image": dither_image, "dither_video": dither_video,
            "detect_colors": detect_colors, "check_recipe": check_recipe}

# ------------------------------------------------------------------ JSON-RPC


def _error(mid, code, message):
    return {"jsonrpc": "2.0", "id": mid, "error": {"code": code, "message": message}}


def handle(msg):
    """One JSON-RPC message in, the response out (None for notifications and client responses)."""
    if not isinstance(msg, dict):
        return _error(None, -32600, "Invalid Request")
    method, mid = msg.get("method"), msg.get("id")
    if not isinstance(method, str) or "id" not in msg:
        return None
    params = msg.get("params") if isinstance(msg.get("params"), dict) else {}
    if method == "initialize":
        asked = params.get("protocolVersion")
        result = {"protocolVersion": asked if asked in VERSIONS else VERSIONS[0],
                  "capabilities": {"tools": {"listChanged": False}},
                  "serverInfo": {"name": "opendither", "title": "OpenDither", "version": __version__},
                  "instructions": INSTRUCTIONS}
    elif method == "ping":
        result = {}
    elif method == "tools/list":
        result = {"tools": TOOLS}
    elif method == "tools/call":
        name, args = params.get("name"), params.get("arguments", {})
        if name not in HANDLERS:
            return _error(mid, -32602, f"Unknown tool: {name}")
        if not isinstance(args, dict):
            return _error(mid, -32602, "arguments must be an object")
        try:
            result = {"content": HANDLERS[name](args), "isError": False}
        except ToolError as e:
            result = {"content": [{"type": "text", "text": str(e)}], "isError": True}
    else:
        return _error(mid, -32601, f"Method not found: {method}")
    return {"jsonrpc": "2.0", "id": mid, "result": result}


def serve(stdin=None, stdout=None):
    stdin = stdin or io.TextIOWrapper(sys.stdin.buffer, encoding="utf-8")
    stdout = stdout or io.TextIOWrapper(sys.stdout.buffer, encoding="utf-8", newline="\n")
    for line in stdin:
        if not line.strip():
            continue
        try:
            msg = json.loads(line)
        except ValueError:
            reply = _error(None, -32700, "Parse error")
        else:
            reply = handle(msg)
        if reply is not None:
            stdout.write(json.dumps(reply, ensure_ascii=False) + "\n")
            stdout.flush()


def main():
    if len(sys.argv) > 1 and sys.argv[1] in ("-h", "--help", "--version"):
        print(f"opendither-mcp {__version__}: the OpenDither MCP server. Add it to Claude Code with\n"
              "  claude mcp add opendither -- opendither-mcp")
        return
    serve()


if __name__ == "__main__":
    main()
