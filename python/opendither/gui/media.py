"""Live sources for the desktop app: video files, the camera, the microphone, animation and recording.

Qt Multimedia plays video and the camera (it ships with PySide6). FFmpeg is optional: only the
video-sound driver, recording and video export need it, and they explain how to install it.
"""
from __future__ import annotations

import json
import os
import tempfile
import time
import wave
from pathlib import Path

import numpy as np
from PySide6.QtCore import QThread, QTimer, QUrl, Qt, Signal
from PySide6.QtGui import QDesktopServices
try:
    from PySide6.QtMultimedia import (
        QAudioFormat, QAudioOutput, QAudioSource, QCamera, QMediaCaptureSession, QMediaDevices, QMediaPlayer, QVideoSink,
    )
except ImportError:  # a system without Qt Multimedia libraries: images still work
    QMediaPlayer = None
from PySide6.QtWidgets import QApplication, QFileDialog, QMessageBox, QProgressDialog

from .. import ENGINE, Steady, apply_audio, normalize_settings
from .. import video as V
from ..core import duration

RECORD_FPS = 30
LEVEL_FPS = 30  # video-sound levels are sampled on this grid


def _unlink(path):
    try:
        os.unlink(path)
    except OSError:  # still open in the player: the system cleans its temporary folder
        pass


class _Job(QThread):
    """Runs a function off the UI thread."""
    done = Signal(object)

    def __init__(self, fn, parent):
        super().__init__(parent)
        self.fn = fn

    def run(self):
        try:
            self.done.emit(self.fn())
        except Exception as ex:  # reported in the UI
            self.done.emit(ex)


class MediaMixin:
    """Mixed into MainWindow. Needs: load_array, request_render, sync, _warn, statusBar, canvas, name."""

    def _init_media(self):
        self.anim = dict(V.DEFAULT_ANIM)
        self.level = 0.0
        self.frame = 0
        self.t0 = time.monotonic()   # the clock of keyframes on still images and the camera
        self.steady = Steady()
        self.live = None          # {"kind": "video"|"camera", ...}
        self.recorder = None
        self._mic = None
        self._jobs = []
        self._sound_timer = QTimer(self)
        self._sound_timer.setSingleShot(True)
        self._sound_timer.setInterval(300)
        self._sound_timer.timeout.connect(self._render_sound)
        self._tick_timer = QTimer(self)
        self._tick_timer.setInterval(33)
        self._tick_timer.timeout.connect(self._tick)

    # ---------------------------------------------------------------- state
    def animating(self):
        return self.anim["source"] != "off" or bool(self.anim["boil"]) or bool(self.settings.get("keyframes"))

    def anim_time(self):
        """Seconds into the animation: the video's position, else the time since it started."""
        if self.live and self.live["kind"] == "video":
            return self.live["player"].position() / 1000
        t = time.monotonic() - self.t0
        d = duration(self.settings)
        if d > 0 and not self.settings.get("loop"):
            t %= d + 1  # ponytail: the preview replays, holding the last keyframe for a second
        return t

    def frame_recipe(self):
        t = self.anim_time()
        rec = V.animate(self.recipe(), self.anim, self.level, self.frame, t)
        self.frame += 1
        if self.settings.get("keyframes"):
            self.kf_time.setText(f"{t:.1f} s")
        return rec

    def _update_timer(self):
        on = bool(self.live or self.animating() or self.recorder)
        if on and not self._tick_timer.isActive():
            self._tick_timer.start()
        elif not on:
            self._tick_timer.stop()

    def set_anim(self, key, value):
        self.anim[key] = value
        if key == "source":
            self._stop_mic()
            if value == "mic":
                self._start_mic()
            elif value == "media" and not (self.live and self.live["kind"] == "video"):
                self.statusBar().showMessage("Open a video file to use its sound", 4000)
            elif value == "media" and self.live["levels"] is None and self._need_ffmpeg():
                self._load_levels()
            if value == "off":
                self.level = 0.0
        self._update_timer()
        self.sync()
        self.request_render()

    def _run(self, fn, then):
        job = _Job(fn, self)
        job.done.connect(then)
        job.finished.connect(lambda: self._jobs.remove(job))
        self._jobs.append(job)
        job.start()

    # ---------------------------------------------------------------- video files and camera
    def _need_ffmpeg(self):
        """True when FFmpeg is installed; otherwise explain how to get it."""
        if V.has_ffmpeg():
            return True
        self._ffmpeg_dialog()
        return False

    def _ffmpeg_dialog(self):
        box = QMessageBox(QMessageBox.Information, "FFmpeg needed", V.ffmpeg_help(), QMessageBox.NoButton, self)
        box.setTextFormat(Qt.PlainText)
        box.setTextInteractionFlags(Qt.TextSelectableByMouse)
        copy = box.addButton("Copy Command", QMessageBox.ActionRole)
        page = box.addButton("Download Page", QMessageBox.ActionRole)
        box.addButton(QMessageBox.Close)
        box.exec()
        if box.clickedButton() is copy:
            QApplication.clipboard().setText(V.ffmpeg_install_command())
            self.statusBar().showMessage("Copied: paste it in a terminal, then try again", 6000)
        elif box.clickedButton() is page:
            QDesktopServices.openUrl(QUrl(V.FFMPEG_DOWNLOAD))

    def _no_multimedia(self):
        if QMediaPlayer is None:
            self._warn("Video", "Video, camera and microphone need Qt Multimedia, which could not be loaded.")
            return True
        return False

    def open_video(self, path):
        if self._no_multimedia():
            return
        self.stop_live()
        player, sink, out = QMediaPlayer(self), QVideoSink(self), QAudioOutput(self)
        player.setVideoSink(sink)
        player.setAudioOutput(out)
        player.setLoops(QMediaPlayer.Infinite)
        player.errorOccurred.connect(lambda _e, msg: self._warn("Video", f"Could not play {Path(path).name}:\n{msg}"))
        player.playbackStateChanged.connect(lambda _s: self._update_live_buttons())
        sink.videoFrameChanged.connect(self._on_frame)
        self.live = {"kind": "video", "player": player, "sink": sink, "out": out, "path": str(path),
                     "levels": None, "first": True, "name": Path(path).name, "sound_key": "", "raw": None, "wet": None}
        player.setSource(QUrl.fromLocalFile(str(path)))
        player.play()
        self._update_live_buttons()
        self._update_timer()
        self.sync()
        if V.has_ffmpeg():  # plays fine without it; only the video-sound driver and export need it
            self._load_levels()

    def _load_levels(self):
        live, path = self.live, self.live["path"]
        self._run(lambda: V.audio_levels(path, LEVEL_FPS),
                  lambda r: live.__setitem__("levels", None if isinstance(r, Exception) else r))

    # ---------------------------------------------------------------- sound effects (spec §16)
    # A processed copy of the sound plays along with the muted video.
    def _refresh_sound(self):
        live = self.live
        if not live or live["kind"] != "video":
            return
        r = normalize_settings(self.recipe())
        key = json.dumps([r["audio"], r["seed"]]) if r["audio"] else ""
        if key != live["sound_key"]:
            live["sound_key"] = key
            self._sound_timer.start()

    def _render_sound(self):
        live = self.live
        if not live or live["kind"] != "video":
            return
        key = live["sound_key"]
        if not key:
            self._use_sound(live, None)
            return
        if not V.has_ffmpeg():
            self.statusBar().showMessage("Sound effects need FFmpeg (see Export)", 6000)
            return
        effects, seed = json.loads(key)

        def work():
            if live["raw"] is None:
                live["raw"] = V.read_sound(live["path"], {})
            samples = apply_audio(live["raw"], 48000, effects, seed)
            fd, path = tempfile.mkstemp(".wav", "opendither-")
            with os.fdopen(fd, "wb") as f, wave.open(f) as w:
                w.setparams((2, 2, 48000, len(samples), "NONE", ""))
                w.writeframes(samples.astype("<i2").tobytes())
            return path

        def finished(r):
            if isinstance(r, Exception):
                self.statusBar().showMessage("This video has no sound to change", 5000)
            elif self.live is live and live["sound_key"] == key:
                self._use_sound(live, r)
            else:
                _unlink(r)

        self._run(work, finished)

    def _use_sound(self, live, path):
        old, live["wet"] = live["wet"], None
        if old:
            old[0].stop()
            old[0].setSource(QUrl())  # lets go of the file
            old[0].deleteLater()
            _unlink(old[1])
        live["out"].setMuted(path is not None)
        if path:
            player = QMediaPlayer(self)
            player.setAudioOutput(QAudioOutput(player))
            player.setLoops(QMediaPlayer.Infinite)
            player.setSource(QUrl.fromLocalFile(path))
            live["wet"] = (player, path)
            self._sync_sound()

    def _sync_sound(self):
        live = self.live
        if not live or not live.get("wet"):
            return
        a, v = live["wet"][0], live["player"]
        if a.playbackState() != v.playbackState():
            a.play() if v.playbackState() == QMediaPlayer.PlayingState else a.pause()
        if abs(a.position() - v.position()) > 200 and v.position() < a.duration():
            a.setPosition(v.position())

    def toggle_camera(self):
        if self.live and self.live["kind"] == "camera":
            self.stop_live()
            return
        if self._no_multimedia():
            return
        if not QMediaDevices.videoInputs():
            self._warn("Camera", "No camera was found.")
            return
        self.stop_live()
        cam, session, sink = QCamera(QMediaDevices.defaultVideoInput(), self), QMediaCaptureSession(self), QVideoSink(self)
        session.setCamera(cam)
        session.setVideoSink(sink)
        sink.videoFrameChanged.connect(self._on_frame)
        cam.errorOccurred.connect(lambda _e, msg: self._warn("Camera", f"Camera unavailable:\n{msg}"))
        self.live = {"kind": "camera", "camera": cam, "session": session, "sink": sink, "first": True, "name": "Camera"}
        cam.start()
        self._update_live_buttons()
        self._update_timer()

    def toggle_play(self):
        if self.live and self.live["kind"] == "video":
            p = self.live["player"]
            p.pause() if p.playbackState() == QMediaPlayer.PlayingState else p.play()

    def stop_live(self):
        """Stops the video or camera; the last frame stays open as a normal document."""
        live, self.live = self.live, None
        if not live:
            return
        if live["kind"] == "video":
            self._use_sound(live, None)
            live["player"].stop()
            live["player"].deleteLater()
        else:
            live["camera"].stop()
            live["camera"].deleteLater()
        live["sink"].videoFrameChanged.disconnect(self._on_frame)
        if self.src is not None:
            self.name = Path(live["name"]).stem + " frame.png"
        self._update_live_buttons()
        self._update_timer()
        self.sync()

    def _on_frame(self, frame):
        live = self.live
        if not live or self._busy or not frame.isValid():
            return
        img = frame.toImage()
        if img.isNull():
            return
        # ponytail: live frames are capped (960 px, or 640 without numba) to keep the frame rate usable
        w, h = V.fit_size(img.width(), img.height(), V.LIVE_MAX if ENGINE == "numba" else 640)
        if (w, h) != (img.width(), img.height()):
            img = img.scaled(w, h, Qt.IgnoreAspectRatio, Qt.SmoothTransformation)
        from .window import np_to_pixmap, qimage_to_np
        arr = qimage_to_np(img)
        if live["first"] or self.src is None or self.src.shape != arr.shape:
            live["first"] = False
            self.load_array(arr, live["name"], keep_live=True)
            return
        self.src = self.preview = arr
        self.canvas.original = np_to_pixmap(arr)
        self.canvas.update()
        self.request_render()

    def _update_live_buttons(self):
        vid = bool(self.live and self.live["kind"] == "video")
        cam = bool(self.live and self.live["kind"] == "camera")
        self.a_play.setVisible(vid)
        if vid:
            playing = self.live["player"].playbackState() == QMediaPlayer.PlayingState
            self.b_play.setText("Pause" if playing else "Play")
        self.b_cam.setText("Stop Camera" if cam else "Camera")
        self.b_rec.setText("Stop Recording" if self.recorder else "Record")

    # ---------------------------------------------------------------- microphone
    def _start_mic(self):
        if self._no_multimedia():
            self.anim["source"] = "off"
            return
        dev = QMediaDevices.defaultAudioInput()
        if dev.isNull():
            self._warn("Microphone", "No microphone was found.")
            self.anim["source"] = "off"
            return
        fmt = QAudioFormat()
        fmt.setSampleRate(16000)
        fmt.setChannelCount(1)
        fmt.setSampleFormat(QAudioFormat.Int16)
        src = QAudioSource(dev, fmt, self)
        self._mic = (src, src.start())

    def _stop_mic(self):
        if self._mic:
            self._mic[0].stop()
            self._mic[0].deleteLater()
            self._mic = None

    # ---------------------------------------------------------------- the loop
    def _tick(self):
        a, raw = self.anim, 0.0
        if a["source"] == "pulse":
            raw = V.pulse(time.monotonic(), float(a["bpm"]))
        elif a["source"] == "mic" and self._mic:
            data = bytes(self._mic[1].readAll())
            raw = V.rms_level(np.frombuffer(data[: len(data) // 2 * 2], np.int16) / 32768.0)
        elif a["source"] == "media" and self.live and self.live.get("levels") is not None and len(self.live["levels"]):
            levels = self.live["levels"]
            raw = float(levels[int(self.live["player"].position() / 1000 * LEVEL_FPS) % len(levels)])
        self.level = V.smooth(self.level, raw)
        if not self.settings.get("keyframes"):
            self.kf_time.setText("")
        self.level_bar.setValue(int(self.level * 100))
        playing = self.live and (self.live["kind"] == "camera" or
                                 self.live["player"].playbackState() == QMediaPlayer.PlayingState)
        if self.animating() and not playing and not self._busy:
            self.request_render()
        self._sync_sound()
        if self.recorder:
            self._record_fill()

    # ---------------------------------------------------------------- recording
    def toggle_record(self):
        if self.recorder:
            self._stop_record()
            return
        if self.result is None:
            self.statusBar().showMessage("Open an image, a video or the camera first", 3000)
            return
        if not self._need_ffmpeg():
            return
        stem = Path(self.name).stem
        path, _ = QFileDialog.getSaveFileName(self, "Record Video", str(Path(self._last_dir()) / f"{stem}-live.mp4"),
                                              "MP4 video (*.mp4);;QuickTime (*.mov);;WebM video (*.webm);;GIF (*.gif)")
        if not path:
            return
        h, w = self.result.image.shape[:2]
        try:
            enc = V.Encoder(path, w, h, RECORD_FPS, scale=self.export_scale)
        except (OSError, RuntimeError) as ex:
            self._warn("Record", str(ex))
            return
        self.recorder = {"enc": enc, "t0": time.monotonic(), "n": 0, "last": self.result.image, "path": path}
        self._update_live_buttons()
        self._update_timer()
        self.statusBar().showMessage("Recording what you see. For a video file with its sound, use Export instead.", 5000)

    def _record_push(self, image):
        if self.recorder and image.shape == self.recorder["last"].shape:
            self.recorder["last"] = image
            self._record_fill()

    def _record_fill(self):
        """Write frames up to now at a constant rate, repeating the latest result."""
        r = self.recorder
        target = int((time.monotonic() - r["t0"]) * RECORD_FPS) + 1
        try:
            while r["n"] < target:
                r["enc"].write(r["last"])
                r["n"] += 1
        except OSError as ex:
            self.recorder = None
            r["enc"].abort()
            self._warn("Record", f"Recording stopped:\n{ex}")
            self._update_live_buttons()

    def _stop_record(self):
        r, self.recorder = self.recorder, None
        self._update_live_buttons()
        self._update_timer()
        try:
            r["enc"].close()
            self.statusBar().showMessage(f"Saved {Path(r['path']).name} ({r['n']} frames)", 5000)
        except (OSError, RuntimeError) as ex:
            self._warn("Record", str(ex))

    # ---------------------------------------------------------------- a still image's keyframes, as a GIF or a video
    def export_still_animation(self, path):
        if not self._need_ffmpeg():
            return
        anim = dict(self.anim)
        if anim["source"] == "mic":
            anim["source"] = "off"
        src, rec, scale = self.src, self.recipe(), self.export_scale
        QApplication.setOverrideCursor(Qt.WaitCursor)
        self.statusBar().showMessage("Rendering the animation…")

        def finished(r):
            QApplication.restoreOverrideCursor()
            if isinstance(r, Exception):
                self._warn("Export Animation", str(r))
            else:
                self.statusBar().showMessage(f"Exported {Path(path).name} ({r} frames)", 5000)

        # ponytail: GIFs go through FFmpeg too, like recordings; no progress bar for these short clips
        self._run(lambda: V.render_still(src, path, rec, anim, V.STILL_FPS, None, scale), finished)

    # ---------------------------------------------------------------- video export (offline, every frame, with sound)
    def export_video(self, path):
        if not self._need_ffmpeg():
            return
        src = self.live["path"]
        anim = dict(self.anim)
        if anim["source"] == "mic":
            anim["source"] = "off"  # the microphone can't follow an offline render
        rec, scale = self.recipe(), self.export_scale
        dlg = QProgressDialog("Rendering every frame…", "Cancel", 0, 100, self)
        dlg.setWindowTitle("Export Video")
        dlg.setWindowModality(Qt.WindowModal)
        dlg.setMinimumDuration(0)
        state = {"done": 0, "total": 1, "cancel": False}
        dlg.canceled.connect(lambda: state.__setitem__("cancel", True))
        timer = QTimer(dlg)
        timer.timeout.connect(lambda: dlg.setValue(int(state["done"] * 100 / max(1, state["total"]))))
        timer.start(100)

        def progress(done, total):
            state["done"], state["total"] = done, total

        def work():
            return V.render_video(src, path, rec, anim=anim, export_scale=scale, progress=progress,
                                  cancelled=lambda: state["cancel"])

        def finished(r):
            timer.stop()
            dlg.close()
            if isinstance(r, Exception):
                self._warn("Export Video", str(r))
            elif not state["cancel"]:
                self.statusBar().showMessage(f"Exported {Path(path).name} ({r} frames)", 5000)

        self._run(work, finished)
