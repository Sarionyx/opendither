"""The MCP server (spec/MCP.md), driven through its stdio loop like a real client."""
import base64
import io
import json
import shutil
from pathlib import Path

import numpy as np
import pytest
from PIL import Image

from opendither import mcp

ROOT = Path(__file__).resolve().parents[2]
SAMPLE = ROOT / "js" / "examples" / "sample.png"


def run(*messages):
    lines = "".join((m if isinstance(m, str) else json.dumps(m)) + "\n" for m in messages)
    out = io.StringIO()
    mcp.serve(io.StringIO(lines), out)
    return [json.loads(x) for x in out.getvalue().splitlines()]


def call(name, **args):
    (r,) = run({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}})
    return r["result"]


def data(result):
    assert result["isError"] is False, result
    return json.loads(result["content"][0]["text"])


def test_tools_file_matches_spec():
    assert mcp.TOOLS == json.loads((ROOT / "spec" / "mcp-tools.json").read_text(encoding="utf-8"))
    assert sorted(t["name"] for t in mcp.TOOLS) == sorted(mcp.HANDLERS)


def test_protocol():
    init, lst, ping, unknown, bad_tool = run(
        {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2024-11-05"}},
        {"jsonrpc": "2.0", "method": "notifications/initialized"},
        "",
        {"jsonrpc": "2.0", "id": 2, "method": "tools/list"},
        {"jsonrpc": "2.0", "id": 3, "method": "ping"},
        {"jsonrpc": "2.0", "id": 4, "method": "resources/list"},
        {"jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": {"name": "nope"}},
        {"jsonrpc": "2.0", "id": 9, "result": {}},
    )
    assert init["result"]["protocolVersion"] == "2024-11-05"
    assert init["result"]["serverInfo"]["name"] == "opendither"
    assert lst["result"]["tools"] == mcp.TOOLS
    assert ping == {"jsonrpc": "2.0", "id": 3, "result": {}}
    assert unknown["error"]["code"] == -32601
    assert bad_tool["error"]["code"] == -32602
    newer, parse, batch = run({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2099-01-01"}},
                              "{oops", "[1, 2]")
    assert newer["result"]["protocolVersion"] == mcp.VERSIONS[0]
    assert parse["error"]["code"] == -32700 and batch["error"]["code"] == -32600


def test_dither_image_with_preview(tmp_path):
    src = tmp_path / "in.png"
    shutil.copy(SAMPLE, src)
    res = call("dither_image", input=str(src), recipe={"look": "newspaper"}, export_scale=2)
    info = data(res)
    out = Path(info["output"])
    assert out == (tmp_path / "in-dithered.png").resolve() and out.is_file()
    with Image.open(SAMPLE) as im:
        w, h = im.size
    assert (info["width"], info["height"]) == (w * 2, h * 2)
    assert info["palette"] == ["#1b1b1b", "#f2ecd9"] and info["recipe"]["algorithm"] == "halftone-8"
    img = res["content"][1]
    assert img["type"] == "image" and img["mimeType"] == "image/png"
    with Image.open(io.BytesIO(base64.b64decode(img["data"]))) as p:
        assert p.size == (w // 2, h // 2)  # 960 px wide: k = 2
    # the output now exists: refuse to replace it unless asked
    again = call("dither_image", input=str(src))
    assert again["isError"] and "already exists" in again["content"][0]["text"]
    assert data(call("dither_image", input=str(src), overwrite=True, preview=False))
    assert len(call("dither_image", input=str(src), overwrite=True, preview=False)["content"]) == 1


def test_dither_image_ascii_text(tmp_path):
    out = tmp_path / "art.txt"
    info = data(call("dither_image", input=str(SAMPLE), output=str(out), recipe={"ascii": True}))
    assert out.read_text(encoding="utf-8") == info["text"] + "\n"
    bad = call("dither_image", input=str(SAMPLE), output=str(tmp_path / "x.txt"))
    assert bad["isError"]


@pytest.mark.parametrize("args, message", [
    ({"input": "missing.png"}, "input not found"),
    ({"input": str(SAMPLE), "output": str(SAMPLE)}, "can't be the input"),
    ({"input": str(SAMPLE), "output": "out.exe"}, "output must end with"),
    ({"input": str(SAMPLE), "output": "no/such/folder/out.png"}, "folder not found"),
    ({"input": str(SAMPLE), "export_scale": 40}, "export_scale must be an integer from 1 to 16"),
    ({"input": str(SAMPLE), "recipe": "newspaper"}, "recipe must be an object"),
    ({"input": 3}, "input must be a string"),
])
def test_dither_image_errors(args, message):
    res = call("dither_image", **args)
    assert res["isError"] and message in res["content"][0]["text"]


def test_preview_box_mean():
    a = np.zeros((1000, 1537, 4), np.uint8)
    a[:, :, 3] = 255
    a[0, 0, 0] = 255  # one bright pixel in the first 3x3 block: floor((255 + 4) / 9) = 28
    img = mcp.preview(a)
    with Image.open(io.BytesIO(base64.b64decode(img["data"]))) as p:
        assert p.size == (513, 334)  # k = ceil(1537 / 768) = 3
        px = np.asarray(p)
    assert tuple(px[0, 0]) == (28, 0, 0, 255) and tuple(px[-1, -1]) == (0, 0, 0, 255)


def test_list_detect_check():
    assert set(data(call("list_styles"))) == {"algorithms", "looks", "palettes", "audio"}
    algos = data(call("list_styles", kind="algorithms"))["algorithms"]
    assert len(algos) == 96 and algos[0] == {"id": "threshold", "name": "Threshold", "group": "None"}
    assert call("list_styles", kind="fonts")["isError"]
    colors = data(call("detect_colors", input=str(SAMPLE), count=3))["colors"]
    assert len(colors) == 3 and all(c.startswith("#") for c in colors)
    recipe = data(call("check_recipe", recipe={"look": "newspaper", "scale": 999, "junk": 1}))["recipe"]
    assert recipe["scale"] == 64 and "junk" not in recipe and recipe["palette"] == "newsprint"


def test_dither_video(tmp_path):
    from opendither.video import ffmpeg_path
    try:
        ffmpeg = ffmpeg_path()
    except RuntimeError:
        pytest.skip("ffmpeg not installed")
    import subprocess
    clip = tmp_path / "clip.mp4"
    subprocess.run([ffmpeg, "-v", "error", "-y", "-f", "lavfi", "-i", "testsrc=s=64x48:d=0.4:r=10",
                    "-pix_fmt", "yuv420p", str(clip)], check=True, stdin=subprocess.DEVNULL)
    info = data(call("dither_video", input=str(clip), recipe={"look": "pixel-art"},
                     animation={"source": "pulse", "target": "contrast"}))
    assert info["frames"] == 4 and Path(info["output"]).name == "clip-dithered.mp4"
    assert call("dither_video", input=str(SAMPLE))["isError"]
    assert call("dither_video", input=str(clip), animation={"source": "mic"}, overwrite=True)["isError"]
