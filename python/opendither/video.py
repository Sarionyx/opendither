"""Video through ffmpeg, and the animation drivers shared by the apps (spec §14).

Video needs FFmpeg (ffmpeg and ffprobe), found on PATH or where package managers install it. Nothing else
needs it. They run as subprocesses with an argument list (never a shell),
and file names are passed as ``file:`` URLs so a name can't be read as an option or a protocol.
"""
from __future__ import annotations

import json
import math
import os
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np

from .core import dither, normalize_settings

VIDEO_EXT = {".mp4", ".mov", ".m4v", ".webm", ".mkv", ".avi"}
LIVE_MAX = 960  # long side of live frames in the apps

# ------------------------------------------------------------------ animation (spec §14)


def _round(v):
    return math.floor(v + 0.5)


TARGETS = {
    "scale": ("Pixel size", lambda v, L: v + _round(L * 15)),
    "strength": ("Strength", lambda v, L: v + L),
    "brightness": ("Brightness", lambda v, L: v + L * 80),
    "contrast": ("Contrast", lambda v, L: v + L * 80),
    "gamma": ("Gamma", lambda v, L: v * (1 + L * 2)),
    "lowpoly": ("Low-poly", lambda v, L: 0 if _round(v + L * 40) < 2 else _round(v + L * 40)),
    "seed": ("Seed", lambda v, L: v + _round(L * 1000)),
    "invert": ("Flash (invert)", lambda v, L: (not v) if L > 0.5 else v),
}
SOURCES = {"off": "Off", "mic": "Microphone", "media": "Video sound", "pulse": "Pulse (BPM)"}
DEFAULT_ANIM = {"source": "off", "target": "scale", "amount": 0.6, "bpm": 120, "boil": False}


def pulse(t, bpm):
    """A beat: 1 on each beat, decaying until the next one."""
    return math.exp(-((t * bpm / 60) % 1) * 5)


def smooth(level, raw):
    """Fast attack, slow release, like a VU meter."""
    return raw if raw > level else level * 0.88 + raw * 0.12


def rms_level(samples):
    """Loudness 0-1 of float samples in -1..1."""
    if len(samples) == 0:
        return 0.0
    return min(1.0, float(np.sqrt(np.mean(np.square(samples, dtype=np.float64)))) * 4)


def animate(recipe, anim, level, frame):
    """The recipe for one frame: `level` (0-1) moves the target, boil changes the seed every frame."""
    if not anim or (anim.get("source", "off") == "off" and not anim.get("boil")):
        return recipe
    r = normalize_settings(recipe)
    target = anim.get("target", "scale")
    if anim.get("source", "off") != "off" and target in TARGETS:
        r[target] = TARGETS[target][1](r[target], level * float(anim.get("amount", 0.6)))
    if anim.get("boil"):
        r["seed"] = int(r["seed"]) + frame
    return r

# ------------------------------------------------------------------ ffmpeg


FFMPEG_DOWNLOAD = "https://ffmpeg.org/download.html"


class FFmpegMissing(RuntimeError):
    """Video was asked for and FFmpeg is not installed. The message says how to install it."""

    def __init__(self):
        super().__init__(ffmpeg_help())


def ffmpeg_install_command():
    """The one command that installs FFmpeg on this system (the same text as the Rust app)."""
    if sys.platform == "win32":
        return "winget install --id Gyan.FFmpeg --exact"
    if sys.platform == "darwin":
        return "brew install ffmpeg"
    return "sudo apt install ffmpeg"


def ffmpeg_help():
    where = {"win32": "in a terminal", "darwin": "in Terminal, with Homebrew (https://brew.sh)"}.get(
        sys.platform, "in a terminal, or with your distribution's package manager")
    return (f"Video needs FFmpeg, which was not found. Install it {where}:\n\n    {ffmpeg_install_command()}\n\n"
            f"then try again. Other ways to get it: {FFMPEG_DOWNLOAD}")


def _tool_dirs():
    """Where package managers put FFmpeg, for apps started before it was installed (their PATH is
    older) or from Finder (which does not read the shell's PATH)."""
    if sys.platform == "win32":
        env = os.environ.get
        return [os.path.join(env("LOCALAPPDATA", ""), r"Microsoft\WinGet\Links"),
                os.path.join(env("ProgramFiles", r"C:\Program Files"), r"WinGet\Links"),
                os.path.join(env("ProgramData", r"C:\ProgramData"), r"chocolatey\bin"),
                os.path.join(env("USERPROFILE", ""), r"scoop\shims")]
    if sys.platform == "darwin":
        return ["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin"]
    return ["/usr/local/bin", "/usr/bin", "/snap/bin"]


def ffmpeg_path(tool="ffmpeg"):
    path = shutil.which(tool) or shutil.which(tool, path=os.pathsep.join(_tool_dirs()))
    if not path:
        raise FFmpegMissing()
    return path


def has_ffmpeg():
    try:
        ffmpeg_path()
        ffmpeg_path("ffprobe")
        return True
    except FFmpegMissing:
        return False


def _url(path):
    return "file:" + str(Path(path).resolve())


def probe(path):
    """Width, height, fps, duration (s) and whether there is sound."""
    out = subprocess.run([ffmpeg_path("ffprobe"), "-v", "error", "-print_format", "json", "-show_streams",
                          "-show_format", _url(path)], stdin=subprocess.DEVNULL, capture_output=True, check=True,
                         timeout=60).stdout
    info = json.loads(out)
    v = next((s for s in info.get("streams", []) if s.get("codec_type") == "video"), None)
    if v is None:
        raise ValueError(f"no video stream in {Path(path).name}")
    w, h = int(v["width"]), int(v["height"])
    rotation = 0
    for sd in v.get("side_data_list", []):
        rotation = int(sd.get("rotation", rotation) or 0)
    if abs(rotation) % 180 == 90:  # ffmpeg turns portrait phone videos upright when decoding
        w, h = h, w
    num, _, den = (v.get("avg_frame_rate") or v.get("r_frame_rate") or "30/1").partition("/")
    fps = float(num) / float(den or 1) if float(den or 1) and float(num) else 30.0
    duration = float(info.get("format", {}).get("duration") or v.get("duration") or 0)
    has_audio = any(s.get("codec_type") == "audio" for s in info.get("streams", []))
    return {"width": w, "height": h, "fps": min(max(fps, 1.0), 120.0), "duration": duration, "audio": has_audio}


def fit_size(w, h, max_side):
    if max_side and max(w, h) > max_side:
        k = max_side / max(w, h)
        w, h = max(1, round(w * k)), max(1, round(h * k))
    return w, h


def read_frames(path, w, h, fps):
    """Yield RGBA frames (h, w, 4) at a constant frame rate."""
    cmd = [ffmpeg_path(), "-v", "error", "-nostdin", "-i", _url(path), "-an", "-vf", f"scale={w}:{h}:flags=area",
           "-r", f"{fps:.6g}", "-f", "rawvideo", "-pix_fmt", "rgba", "-"]
    size = w * h * 4
    proc = subprocess.Popen(cmd, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    try:
        while True:
            buf = proc.stdout.read(size)
            if len(buf) < size:
                break
            yield np.frombuffer(buf, np.uint8).reshape(h, w, 4)
    finally:
        proc.stdout.close()
        proc.kill()
        proc.wait()


def audio_levels(path, fps, rate=8000):
    """Smoothed loudness (0-1) for each frame of the video's sound; empty if it has none."""
    cmd = [ffmpeg_path(), "-v", "error", "-nostdin", "-i", _url(path), "-vn", "-ac", "1", "-ar", str(rate),
           "-f", "f32le", "-"]
    raw = subprocess.run(cmd, stdin=subprocess.DEVNULL, capture_output=True, timeout=600).stdout
    samples = np.frombuffer(raw[: len(raw) // 4 * 4], np.float32)
    per = rate / fps
    n = int(len(samples) / per)
    out, level = np.zeros(n), 0.0
    for i in range(n):
        level = smooth(level, rms_level(samples[int(i * per): int((i + 1) * per)]))
        out[i] = level
    return out


def _encoder_args(dst, has_audio):
    ext = Path(dst).suffix.lower()
    if ext == ".gif":
        return ["-an", "-f", "gif"]
    if ext == ".webm":
        v = ["-c:v", "libvpx-vp9", "-crf", "20", "-b:v", "0", "-pix_fmt", "yuv420p"]
        return v + (["-c:a", "libopus"] if has_audio else ["-an"])
    v = ["-c:v", "libx264", "-crf", "16", "-preset", "medium", "-pix_fmt", "yuv420p", "-movflags", "+faststart"]
    return v + (["-c:a", "aac", "-b:a", "192k"] if has_audio else ["-an"])


class Encoder:
    """Pipe RGBA frames into ffmpeg. `audio_from` muxes the sound of that file."""

    def __init__(self, dst, w, h, fps, audio_from=None, scale=1):
        self.size = (w, h)
        vf = [f"scale={w * scale}:{h * scale}:flags=neighbor"] if scale > 1 else []
        if Path(dst).suffix.lower() != ".gif":
            vf.append("pad=ceil(iw/2)*2:ceil(ih/2)*2")  # yuv420p needs even sizes
        cmd = [ffmpeg_path(), "-v", "error", "-nostdin", "-y", "-f", "rawvideo", "-pix_fmt", "rgba",
               "-s", f"{w}x{h}", "-r", f"{fps:.6g}", "-i", "-"]
        if audio_from:
            cmd += ["-i", _url(audio_from), "-map", "0:v:0", "-map", "1:a:0?", "-shortest"]
        if vf:
            cmd += ["-vf", ",".join(vf)]
        cmd += _encoder_args(dst, bool(audio_from)) + [_url(dst)]
        # stdout stays closed: the MCP server speaks on this process's stdout
        self.proc = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)

    def write(self, rgba):
        self.proc.stdin.write(np.ascontiguousarray(rgba[..., :4], np.uint8).tobytes())

    def close(self):
        self.proc.stdin.close()
        err = self.proc.stderr.read().decode("utf-8", "replace")
        if self.proc.wait() != 0:
            raise RuntimeError(f"ffmpeg failed: {err.strip()[-400:]}")

    def abort(self):
        self.proc.kill()
        self.proc.wait()


def render_video(src, dst, recipe, anim=None, max_side=0, export_scale=1, progress=None, cancelled=None):
    """Dither every frame of a video file into `dst` (.mp4, .webm, .mov, .mkv or .gif), keeping its sound.

    `anim` animates the recipe (spec §14): source "media" follows the video's sound, "pulse" a beat.
    `progress(done, total)` is called after each frame; `cancelled()` returning True stops early.
    Returns the number of frames written.
    """
    info = probe(src)
    w, h = fit_size(info["width"], info["height"], max_side)
    fps = info["fps"]
    total = max(1, round(info["duration"] * fps))
    source = (anim or {}).get("source", "off")
    levels = audio_levels(src, fps) if source == "media" and info["audio"] else None
    keep_audio = info["audio"] and Path(dst).suffix.lower() != ".gif"
    enc = Encoder(dst, w, h, fps, audio_from=src if keep_audio else None, scale=export_scale)
    n = 0
    try:
        for frame in read_frames(src, w, h, fps):
            if cancelled and cancelled():
                enc.abort()
                Path(dst).unlink(missing_ok=True)
                return n
            if source == "pulse":
                level = pulse(n / fps, float(anim.get("bpm", 120)))
            elif levels is not None and len(levels):
                level = float(levels[min(n, len(levels) - 1)])
            else:
                level = 0.0
            enc.write(dither(frame, animate(recipe, anim, level, n)).image)
            n += 1
            if progress:
                progress(n, max(total, n))
    except BaseException:
        enc.abort()
        raise
    enc.close()
    return n
