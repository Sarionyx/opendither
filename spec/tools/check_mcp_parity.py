"""Run the Python and Rust MCP servers side by side and check they answer the same (spec/MCP.md).

Usage: python spec/tools/check_mcp_parity.py PATH/TO/opendither-mcp
Needs the Python package installed (pip install ./python). Exits 1 on the first difference.
"""
import base64
import io
import json
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
SAMPLE = str(ROOT / "js" / "examples" / "sample.png")


def session(cmd, calls):
    msgs = [{"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}},
            {"jsonrpc": "2.0", "method": "notifications/initialized"},
            {"jsonrpc": "2.0", "id": 1, "method": "tools/list"}]
    msgs += [{"jsonrpc": "2.0", "id": i + 2, "method": "tools/call", "params": {"name": n, "arguments": a}}
             for i, (n, a) in enumerate(calls)]
    msgs += ["not json", {"jsonrpc": "2.0", "id": 99, "method": "nope"}]
    lines = "".join((m if isinstance(m, str) else json.dumps(m)) + "\n" for m in msgs)
    out = subprocess.run(cmd, input=lines.encode(), capture_output=True, timeout=600, check=True).stdout
    return [json.loads(x) for x in out.decode("utf-8").splitlines()]


def pixels(b64):
    with Image.open(io.BytesIO(base64.b64decode(b64))) as im:
        return np.asarray(im.convert("RGBA"))


def comparable(reply, tmp):
    """The reply with what may differ legitimately taken out: temp folders, and PNG bytes (compared as pixels)."""
    for item in reply.get("result", {}).get("content", []):
        if item["type"] == "text":
            try:
                item["text"] = json.loads(item["text"])
            except ValueError:
                pass
        if item["type"] == "image":
            item["data"] = pixels(item["data"]).tobytes().hex()
    return json.loads(json.dumps(reply).replace(json.dumps(str(tmp))[1:-1], "<tmp>"))


def make_clip(folder):
    """A short test video with sound, or None without FFmpeg."""
    import shutil
    ffmpeg = shutil.which("ffmpeg")
    if not ffmpeg:
        return None
    clip = Path(folder) / "clip.mp4"
    subprocess.run([ffmpeg, "-v", "error", "-y", "-f", "lavfi", "-i", "testsrc=s=96x64:d=0.5:r=10", "-f", "lavfi",
                    "-i", "sine=f=440:d=0.5", "-shortest", "-pix_fmt", "yuv420p", str(clip)],
                   check=True, stdin=subprocess.DEVNULL)
    return str(clip)


def main(rust_bin):
    with tempfile.TemporaryDirectory() as a, tempfile.TemporaryDirectory() as b, tempfile.TemporaryDirectory() as c:
        clip = make_clip(c)
        results = []
        for cmd, tmp in (([sys.executable, "-m", "opendither.mcp"], Path(a)), ([rust_bin], Path(b))):
            calls = [
                ("list_styles", {}),
                ("list_styles", {"kind": "looks"}),
                ("check_recipe", {"recipe": {"look": "color-split", "scale": 0, "gamma": 9, "palette": ["#f00", "#00ff00"]}}),
                ("detect_colors", {"input": SAMPLE, "count": 6}),
                ("dither_image", {"input": SAMPLE, "output": str(tmp / "a.png"), "recipe": {"look": "signal-crash"}}),
                ("dither_image", {"input": SAMPLE, "output": str(tmp / "b.png"), "export_scale": 3,
                                  "recipe": {"algorithm": "atkinson", "palette": "riso", "then": [{"scale": 2}]}}),
                ("dither_image", {"input": SAMPLE, "output": str(tmp / "c.txt"), "recipe": {"ascii": True, "chars": " .oO@"}}),
                ("dither_image", {"input": SAMPLE, "output": str(tmp / "a.png")}),
                ("dither_image", {"input": SAMPLE, "output": str(tmp / "x.exe")}),
                ("dither_image", {"input": SAMPLE, "export_scale": 0}),
                ("dither_image", {"input": str(tmp / "missing.png")}),
                ("detect_colors", {"input": SAMPLE, "count": 1.5}),
                ("dither_video", {"input": SAMPLE}),
                ("dither_video", {"input": SAMPLE, "animation": {"source": "mic"}}),
                ("check_recipe", {}),
                ("check_recipe", {"recipe": {"keyframes": [{"time": 2, "ease": "ease-in", "set": {"scale": 9, "algorithm": "bayer-4", "foo": 1}},
                                                           {"time": "1", "set": {"gamma": 99}}], "loop": "yes",
                                             "layers": [{"select": "group", "colors": ["#F00", "x", "#0f0"], "group": 5}]}}),
                ("dither_image", {"input": SAMPLE, "output": str(tmp / "d.svg"), "recipe": {"look": "newspaper", "scale": 3}}),
                ("dither_video", {"input": SAMPLE, "animation": {"steady": 99}}),
                ("nope", {}),
            ]
            if clip:
                calls.append(("dither_video", {"input": clip, "output": str(tmp / "v.mp4"), "recipe": {"look": "pixel-art", "audio": {"echo": 40}},
                                               "overwrite": True, "animation": {"source": "media", "target": "scale", "boil": True}}))
                calls.append(("dither_video", {"input": clip, "output": str(tmp / "w.mp4"), "recipe": {
                    "algorithm": "atkinson", "keyframes": [{"time": 0.5, "set": {"scale": 6}}]}, "animation": {"steady": 4}}))
            replies = session(cmd, calls)
            results.append(([comparable(r, tmp) for r in replies], tmp))
        (py, ta), (rs, tb) = results
        for r in py + rs:
            r.get("result", {}).get("serverInfo", {}).pop("version", None)
        assert len(py) == len(rs), (len(py), len(rs))
        for p, r in zip(py, rs):
            if p != r:
                print("DIFFERENT\n  python:", json.dumps(p)[:600], "\n  rust:  ", json.dumps(r)[:600])
                return 1
        for name in ("a.png", "b.png"):
            if not np.array_equal(pixels_file(ta / name), pixels_file(tb / name)):
                print("different pixels in", name)
                return 1
        for name in ("c.txt", "d.svg"):
            if (ta / name).read_bytes() != (tb / name).read_bytes():
                print("different", name)
                return 1
    print(f"MCP parity ok: {len(py)} replies identical" + ("" if clip else " (no FFmpeg: video not checked)"))
    return 0


def pixels_file(p):
    with Image.open(p) as im:
        return np.asarray(im.convert("RGBA"))


if __name__ == "__main__":
    sys.exit(main(str(Path(sys.argv[1]).resolve())))
