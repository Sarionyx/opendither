"""Command line interface: `opendither photo.jpg -a atkinson -p newsprint --scale 2`."""
from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

import numpy as np

from . import ALGORITHMS, AUDIO_EFFECTS, ENGINE, LOOKS, PALETTES, __version__, dither, normalize_settings, palette_file, read_palette_file
from .video import AUDIO_EXT, SOURCES, TARGETS, VIDEO_EXT, Animator, animation_times, render_audio

IMAGE_EXT = {".png", ".jpg", ".jpeg", ".webp", ".bmp", ".gif", ".tif", ".tiff"}
ANIMATED_EXT = {".gif", ".webp", ".png"}  # .png is written as APNG


def build_parser():
    p = argparse.ArgumentParser(
        prog="opendither",
        description="Dither images from the command line. Settings mirror the OpenDither recipe format.",
        epilog="Examples:\n"
               "  opendither photo.jpg -a atkinson -p newsprint --scale 2\n"
               "  opendither photos/ -o out/ --recipe my-look.json\n"
               "  opendither photo.jpg -a bayer-8 --color-mode rgb --adaptive 8 --export-scale 4\n"
               "  opendither clip.gif --look pocket-console      (animated GIF/WebP/APNG keep every frame)\n"
               "  opendither clip.mp4 --look signal-crash --react media --react-target scale   (needs ffmpeg)\n"
               "  opendither clip.mp4 --look worn-cassette --audio wobble=60,reverb=30   (sound effects)\n"
               "  opendither photo.jpg --recipe animated.json -o loop.gif   (a recipe with keyframes)\n"
               "  opendither photo.jpg -o photo.svg --palette-file colors.gpl --save-palette used.hex\n"
               "  opendither --list",
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    p.add_argument("inputs", nargs="*", help="image, video or audio files, or folders")
    p.add_argument("-o", "--output", help="output file (single input) or folder")
    p.add_argument("-r", "--recipe", help="JSON recipe file (from the web or desktop app)")
    p.add_argument("-a", "--algorithm", help="dithering algorithm (see --list)")
    p.add_argument("-l", "--look", help="start from a ready-made look (see --list)")
    p.add_argument("-p", "--palette", help="preset id or colors, e.g. '#000,#fff'")
    p.add_argument("--palette-file", help="read the palette from a GIMP .gpl, Lospec .hex or paint.net .txt file")
    p.add_argument("-m", "--color-mode", choices=["luminance", "rgb", "original"],
                   help="original keeps the image's colors (pixelate)")
    p.add_argument("-s", "--scale", type=int, help="pixel size (1-64)")
    p.add_argument("--strength", type=float, help="diffusion / spread amount, 0-2 (1 = 100%%)")
    p.add_argument("--no-serpentine", action="store_true", help="scan every row left to right")
    p.add_argument("--seed", type=int, help="seed for the random algorithm")
    p.add_argument("--brightness", type=float)
    p.add_argument("--contrast", type=float)
    p.add_argument("--saturation", type=float)
    p.add_argument("--gamma", type=float)
    p.add_argument("--sharpen", type=float, help="unsharp mask before dithering, 0-100")
    p.add_argument("--invert", action="store_true")
    p.add_argument("--ascii", action="store_true", help="ASCII art; write a .txt output to get the text")
    p.add_argument("--chars", help="ASCII characters from dark to light, e.g. ' .oO@'")
    p.add_argument("--lowpoly", type=int, help="flat triangles of this size before dithering (experimental)")
    p.add_argument("--adaptive", type=int, help="build an N-color palette from the image")
    p.add_argument("--export-scale", type=int, default=1, help="upscale the output N times (nearest neighbour)")
    p.add_argument("--format", help="output format when writing to a folder (png, webp, gif, jpg...); "
                                    "default: png, or the input's format for animations")
    p.add_argument("--save-recipe", help="write the effective recipe to this JSON file")
    p.add_argument("--save-palette", help="write the palette of the last image to a .gpl or .hex file")
    v = p.add_argument_group("video (needs FFmpeg; run a video command without it to see how to install it)")
    v.add_argument("--max-size", type=int, default=0, help="limit the long side of video frames")
    v.add_argument("--audio", metavar="FX=N,...", help="sound effects and their amounts, 0-100, for videos and audio files, "
                   "e.g. corrupt=40,reverb=30 (see --list)")
    v.add_argument("--react", choices=[k for k in SOURCES if k not in ("off", "mic")],
                   help="animate a setting: media = the video's sound, pulse = a beat")
    v.add_argument("--react-target", choices=list(TARGETS), default="scale", help="setting moved by --react")
    v.add_argument("--amount", type=float, default=0.6, help="how far --react moves it, 0-1")
    v.add_argument("--bpm", type=float, default=120, help="tempo of --react pulse")
    v.add_argument("--boil", action="store_true", help="new seed every frame (noise and glitch styles shimmer)")
    v.add_argument("--steady", type=float, default=0, help="keep the dots still where the picture does not change, "
                   "0-64 (how much change is ignored; 0 = off)")
    v.add_argument("--fps", type=float, default=25, help="frame rate when a still image becomes an animation (default 25)")
    v.add_argument("--duration", type=float, help="seconds of animation from a still image (default: up to the last keyframe)")
    p.add_argument("--list", action="store_true", help="list algorithms and palettes")
    p.add_argument("--version", action="version", version=f"opendither {__version__} (engine: {ENGINE})")
    return p


def parse_audio(text):
    """'corrupt=40,reverb' -> {"corrupt": 40.0, "reverb": 50.0}"""
    out = {}
    for part in filter(None, (x.strip() for x in text.split(","))):
        name, eq, amount = part.partition("=")
        if name not in {e["id"] for e in AUDIO_EFFECTS}:
            raise SystemExit(f"opendither: --audio: unknown effect {name} (see --list)")
        try:
            out[name] = float(amount) if eq else 50.0
        except ValueError:
            raise SystemExit(f"opendither: --audio: not a number: {amount}") from None
    return out


def recipe_from_args(a):
    s = {}  # normalize_settings fills the defaults; an empty base lets --look apply
    if a.recipe:
        s.update(json.loads(Path(a.recipe).read_text(encoding="utf-8")))
    for key, val in (("look", a.look), ("algorithm", a.algorithm), ("palette", a.palette), ("colorMode", a.color_mode),
                     ("scale", a.scale), ("strength", a.strength), ("seed", a.seed),
                     ("brightness", a.brightness), ("contrast", a.contrast), ("saturation", a.saturation),
                     ("gamma", a.gamma), ("adaptive", a.adaptive), ("sharpen", a.sharpen), ("chars", a.chars),
                     ("lowpoly", a.lowpoly)):
        if val is not None:
            s[key] = val
    if a.no_serpentine:
        s["serpentine"] = False
    if a.invert:
        s["invert"] = True
    if a.ascii:
        s["ascii"] = True
    if a.audio is not None:
        s["audio"] = parse_audio(a.audio)
    if a.palette_file:
        s["palette"] = read_palette_file(Path(a.palette_file).read_text(encoding="utf-8", errors="replace"))
    return s


def anim_from_args(a):
    return {"source": a.react or "off", "target": a.react_target, "amount": a.amount, "bpm": a.bpm, "boil": a.boil,
            "steady": a.steady}


def _frame_image(res, dst, scale):
    from PIL import Image

    out = res.to_pil().convert("RGB")
    if scale > 1:
        out = out.resize((out.width * scale, out.height * scale), Image.NEAREST)
    if dst.suffix.lower() == ".gif":
        # map exactly onto the frame's own colors (base palette and layers), no second dither
        colors = np.unique(np.asarray(out).reshape(-1, 3), axis=0)
        if len(colors) <= 256:
            pal = Image.new("P", (1, 1))
            pal.putpalette(colors.ravel().tolist() + [0] * (768 - colors.size))
            out = out.quantize(palette=pal, dither=Image.Dither.NONE)
    return out


def save_animation(im, dst, recipe, scale=1, anim=None):
    """Dither every frame of an animated image and save it keeping frame timing and looping; keyframes,
    boil and steady follow the frames' times (spec §14). Returns (frame count, total milliseconds, palette)."""
    from PIL import ImageSequence

    frames, durations, total, t, res = [], [], 0.0, 0.0, None
    animator = Animator(recipe, anim)
    for frame in ImageSequence.Iterator(im):
        # ponytail: frames are dithered as opaque images; GIF transparency is not carried over
        res = animator.render(frame.convert("RGBA"), t)
        total += res.ms
        frames.append(_frame_image(res, dst, scale))
        durations.append(frame.info.get("duration", im.info.get("duration", 100)))
        t += durations[-1] / 1000
    frames[0].save(dst, save_all=True, append_images=frames[1:], duration=durations,
                   loop=im.info.get("loop", 0))
    return len(frames), total, res.palette


def animate_still(im, dst, recipe, a):
    """A still image with keyframes (or --duration) becomes an animated GIF or a video (spec §14)."""
    if dst.suffix.lower() in VIDEO_EXT:
        from .video import render_still
        return render_still(im, dst, recipe, anim_from_args(a), a.fps, a.duration, a.export_scale), None
    rgba = im.convert("RGBA")
    animator = Animator(recipe, anim_from_args(a))
    frames, res = [], None
    for t in animation_times(recipe, a.fps, a.duration):
        res = animator.render(rgba, t)
        frames.append(_frame_image(res, dst, a.export_scale))
    # GIF delays are in hundredths of a second
    frames[0].save(dst, save_all=True, append_images=frames[1:], duration=round(1000 / a.fps), loop=0)
    return len(frames), res.palette


def render_one_video(f, dst, recipe, a):
    from .video import render_video

    anim = anim_from_args(a)
    last = [-1]

    def progress(done, total):
        pct = done * 100 // total
        if pct != last[0] and sys.stderr.isatty():
            last[0] = pct
            print(f"\r  {f.name}: {pct}%", end="", file=sys.stderr, flush=True)

    n = render_video(f, dst, recipe, anim=anim, max_side=a.max_size, export_scale=a.export_scale, progress=progress)
    if sys.stderr.isatty():
        print(file=sys.stderr)
    return n


def collect(inputs):
    files = []
    for item in inputs:
        path = Path(item)
        if path.is_dir():
            files += sorted(f for f in path.iterdir() if f.suffix.lower() in IMAGE_EXT | VIDEO_EXT)
        elif path.exists():
            files.append(path)
        else:
            raise SystemExit(f"opendither: no such file: {item}")
    return files


def main(argv=None):
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(errors="replace")  # names like "Floyd–Steinberg" on legacy consoles
    a = build_parser().parse_args(argv)
    if a.list:
        print("Algorithms:")
        group = None
        for al in ALGORITHMS:
            if al["group"] != group:
                group = al["group"]
                print(f"  {group}")
            print(f"    {al['id']:<24}{al['name']}")
        print("\nLooks:")
        for lk in LOOKS:
            print(f"    {lk['id']:<24}{lk['name']}")
        print("\nPalettes:")
        for p in PALETTES:
            print(f"    {p['id']:<24}{p['name']} ({len(p['colors'])})")
        print("\nSound effects:")
        for e in AUDIO_EFFECTS:
            print(f"    {e['id']:<24}{e['name']}")
        return 0
    if not a.inputs:
        build_parser().print_help()
        return 1

    import warnings

    from PIL import Image

    warnings.simplefilter("error", Image.DecompressionBombWarning)  # refuse >89 MP bombs, don't just warn
    recipe = recipe_from_args(a)
    files = collect(a.inputs)
    if not files:
        raise SystemExit("opendither: no images found")
    single = len(files) == 1 and not (a.output and Path(a.output).is_dir())
    out_dir = None if single else Path(a.output or ".")
    if out_dir:
        out_dir.mkdir(parents=True, exist_ok=True)

    failed, palette = 0, None
    for f in files:
        audio = f.suffix.lower() in AUDIO_EXT
        if audio or f.suffix.lower() in VIDEO_EXT:
            ext = "." + (a.format or ("wav" if audio else "mp4")).lstrip(".")
            dst = (Path(a.output) if single and a.output else
                   f.with_name(f.stem + "-dithered" + ext) if single else out_dir / f"{f.stem}-dithered{ext}")
            try:
                if audio:
                    seconds = render_audio(f, dst, recipe)
                    print(f"{f} -> {dst}  ({seconds:.1f} s)")
                    continue
                n = render_one_video(f, dst, recipe, a)
                print(f"{f} -> {dst}  ({n} frames)")
            except (OSError, ValueError, RuntimeError, subprocess.SubprocessError) as ex:
                failed += 1
                print(f"opendither: skipped {f}: {ex}", file=sys.stderr)
            continue
        try:
            with Image.open(f) as im:
                animated = getattr(im, "n_frames", 1) > 1
                # animations keep their own format unless one is asked for; stills default to PNG
                ext = "." + (a.format or (f.suffix.lstrip(".").lower() if animated else "png")).lstrip(".")
                if single:
                    dst = Path(a.output) if a.output else f.with_name(f.stem + "-dithered" + ext)
                else:
                    dst = out_dir / f"{f.stem}-dithered{ext}"
                if animated and dst.suffix.lower() in ANIMATED_EXT:
                    n, ms, palette = save_animation(im, dst, recipe, a.export_scale, anim_from_args(a))
                    print(f"{f} -> {dst}  ({n} frames, {ms:.0f} ms)")
                    continue
                if not animated and dst.suffix.lower() in VIDEO_EXT | {".gif"} and (
                        a.duration is not None or normalize_settings(recipe)["keyframes"]):
                    n, palette = animate_still(im, dst, recipe, a)
                    print(f"{f} -> {dst}  ({n} frames)")
                    continue
                res = dither(im, recipe)
            res.save(dst, scale=a.export_scale)
            palette = res.palette
            print(f"{f} -> {dst}  ({res.width}x{res.height}, {len(res.palette)} colors, {res.ms:.0f} ms)")
        except (OSError, ValueError, Image.DecompressionBombError, Image.DecompressionBombWarning) as ex:
            failed += 1  # report and keep going with the other files
            print(f"opendither: skipped {f}: {ex}", file=sys.stderr)

    if a.save_recipe:
        Path(a.save_recipe).write_text(json.dumps(normalize_settings(recipe), indent=2), encoding="utf-8")
    if a.save_palette:
        if not palette:
            print("opendither: no palette to save (original colors have none)", file=sys.stderr)
            return 1
        fmt = "hex" if Path(a.save_palette).suffix.lower() == ".hex" else "gpl"
        Path(a.save_palette).write_text(palette_file(palette, fmt), encoding="ascii", newline="\n")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
