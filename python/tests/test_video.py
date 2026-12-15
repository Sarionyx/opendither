"""Animation drivers (spec §14) and the ffmpeg round trip."""
import shutil
import subprocess

import numpy as np
import pytest

from opendither import video as V


def test_animate_moves_the_target_and_boils_the_seed():
    base = {"algorithm": "bayer-4", "scale": 2, "seed": 5}
    assert V.animate(base, None, 1.0, 3) == V.normalize_settings(base)
    r = V.animate(base, {"source": "pulse", "target": "scale", "amount": 1.0, "boil": True}, 1.0, 3)
    assert r["scale"] == 2 + 15 and r["seed"] == 8
    r = V.animate(base, {"source": "mic", "target": "lowpoly", "amount": 0.5}, 0.02, 0)
    assert r["lowpoly"] == 0  # below 2 means off
    r = V.animate(base, {"source": "mic", "target": "invert", "amount": 1.0}, 0.9, 0)
    assert r["invert"] is True


def test_keyframes_come_first_and_still_animations_have_their_frames():
    k = {"scale": 2, "keyframes": [{"time": 2, "set": {"scale": 10}}]}
    assert V.animate(k, None, 0.0, 0, 1.0)["scale"] == 6
    assert V.animate(k, {"source": "pulse", "target": "scale", "amount": 1.0}, 1.0, 0, 1.0)["scale"] == 6 + 15
    assert V.animation_times(k, 2) == [0, 0.5, 1, 1.5, 2]
    assert V.animation_times({"loop": True, "keyframes": [{"time": 1}]}, 2) == [0, 0.5]
    assert V.animation_times({}, 25) == [0] and len(V.animation_times({}, 10, duration=1.5)) == 16
    assert V.moves(k) and not V.moves({}) and V.moves({}, {"boil": True})


def test_animator_keeps_still_parts_steady():
    img = np.zeros((8, 8, 4), np.uint8)
    img[..., 3] = 255
    img[..., :3] = 128
    an = V.Animator({"algorithm": "random"}, {"boil": True, "steady": 2})
    first = an.render(img, 0).image.copy()
    moved = img.copy()
    moved[:2, :2, :3] = 0
    second = an.render(moved, 0.1).image
    assert (second[4:, 4:] == first[4:, 4:]).all()   # nothing changed there: held despite boil
    assert (second[:2, :2, :3] == 0).all()           # the dark corner is the new frame's


def test_pulse_and_smoothing():
    assert V.pulse(0, 120) == pytest.approx(1.0)
    assert V.pulse(0.25, 120) == pytest.approx(np.exp(-2.5))
    assert V.smooth(0.2, 0.9) == 0.9          # attack is instant
    assert V.smooth(0.9, 0.0) == pytest.approx(0.792)  # release is slow
    assert V.rms_level(np.zeros(10)) == 0 and V.rms_level(np.ones(10)) == 1


@pytest.mark.skipif(not (shutil.which("ffmpeg") and shutil.which("ffprobe")), reason="needs ffmpeg")
def test_video_round_trip_keeps_frames_and_sound(tmp_path):
    src, dst = tmp_path / "in.mp4", tmp_path / "out.mp4"
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", "testsrc2=size=96x64:rate=10:duration=1",
                    "-f", "lavfi", "-i", "sine=frequency=300:duration=1", "-c:v", "libx264", "-pix_fmt", "yuv420p",
                    "-c:a", "aac", "-shortest", str(src)], check=True)
    n = V.render_video(src, dst, {"algorithm": "bayer-4"}, anim={"source": "media", "target": "scale", "amount": 1})
    assert n == 10
    info = V.probe(dst)
    assert (info["width"], info["height"], info["audio"]) == (96, 64, True)
    assert len(V.audio_levels(src, 10)) >= 9
