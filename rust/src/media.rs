//! Video, camera and sound (spec §14), shared by the desktop app and the CLI.
//!
//! Video and the camera go through `ffmpeg` and `ffprobe`, which must be on PATH. They run as child
//! processes with an argument list (never a shell), and file names are passed as `file:` URLs so a
//! name can't be read as an option or a protocol. The microphone and the video's sound use `cpal`.
use crate::engine::{self, Image};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};

pub const VIDEO_EXT: &[&str] = &["mp4", "mov", "m4v", "webm", "mkv", "avi"];
pub const AUDIO_EXT: &[&str] = &["wav", "mp3", "flac", "ogg", "opus", "m4a", "aac"];
/// Sound going through the effects.
const PCM: [&str; 6] = ["-f", "s16le", "-ar", "48000", "-ac", "2"];
/// Long side of live frames.
pub const LIVE_MAX: usize = 960;
const CAMERA_SIZE: (usize, usize) = (640, 480);

fn has_ext(path: &Path, list: &[&str]) -> bool {
    path.extension().and_then(|e| e.to_str()).map_or(false, |e| list.contains(&e.to_ascii_lowercase().as_str()))
}

pub fn is_video(path: &Path) -> bool {
    has_ext(path, VIDEO_EXT)
}

pub fn is_audio(path: &Path) -> bool {
    has_ext(path, AUDIO_EXT)
}

// ------------------------------------------------------------------ animation

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Driver {
    Off,
    Mic,
    Media,
    Pulse,
}

pub const DRIVERS: [(Driver, &str); 4] =
    [(Driver::Off, "Off"), (Driver::Mic, "Microphone"), (Driver::Media, "Video sound"), (Driver::Pulse, "Pulse (BPM)")];
pub const TARGETS: [(&str, &str); 8] = [
    ("scale", "Pixel size"), ("strength", "Strength"), ("brightness", "Brightness"), ("contrast", "Contrast"),
    ("gamma", "Gamma"), ("lowpoly", "Low-poly"), ("seed", "Seed"), ("invert", "Flash (invert)"),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Anim {
    pub driver: Driver,
    pub target: String,
    pub amount: f64,
    pub bpm: f64,
    pub boil: bool,
    /// steady frames, 0-64 (spec §14.3)
    pub steady: f64,
}

impl Default for Anim {
    fn default() -> Self {
        Anim { driver: Driver::Off, target: "scale".into(), amount: 0.6, bpm: 120.0, boil: false, steady: 0.0 }
    }
}

impl Anim {
    pub fn active(&self) -> bool {
        self.driver != Driver::Off || self.boil
    }
}

/// Whether the recipe or the animation settings change over time.
pub fn moves(recipe: &Value, anim: &Anim) -> bool {
    !engine::normalize(recipe).keyframes.is_empty() || anim.active()
}

/// Frame times of an animation made from a still image: `duration` seconds (default: up to the last
/// keyframe) at `fps`. Without loop the last keyframe gets its own frame.
pub fn animation_times(recipe: &Value, fps: f64, duration: Option<f64>) -> Vec<f64> {
    let r = engine::normalize(recipe);
    let d = duration.unwrap_or_else(|| r.keyframes.last().map_or(0.0, |k| k.time)).max(0.0);
    let n = (round(d * fps) as i64 + if r.looped { 0 } else { 1 }).max(1) as usize;
    (0..n).map(|i| i as f64 / fps).collect()
}

/// Renders the frames of an animation in order: keyframes, sound or beat, boil, then steady (spec §14).
pub struct Animator<'a> {
    recipe: &'a Value,
    anim: &'a Anim,
    levels: Vec<f64>,
    steady: engine::Steady,
    n: u64,
}

impl<'a> Animator<'a> {
    pub fn new(recipe: &'a Value, anim: &'a Anim, levels: Vec<f64>) -> Self {
        Animator { recipe, anim, levels, steady: engine::Steady::new(), n: 0 }
    }

    pub fn render(&mut self, image: &Image, t: f64) -> Result<engine::DitherResult, String> {
        let level = match self.anim.driver {
            Driver::Pulse => pulse(t, self.anim.bpm),
            Driver::Media if !self.levels.is_empty() => self.levels[(self.n as usize).min(self.levels.len() - 1)],
            _ => 0.0,
        };
        let rec = animate(self.recipe, self.anim, level, self.n, t);
        let mut res = engine::dither(image, &rec)?;
        self.steady.apply(image, &mut res.image, &rec, self.anim.steady);
        self.n += 1;
        Ok(res)
    }
}

fn round(v: f64) -> f64 {
    (v + 0.5).floor()
}

/// The recipe for frame `frame` at `t` seconds (spec §14): the keyframes at `t`, then `level` (0-1)
/// moves the target, then boil changes the seed.
pub fn animate(recipe: &Value, anim: &Anim, level: f64, frame: u64, t: f64) -> Value {
    let mut v = engine::recipe_at(recipe, t).to_json();
    let l = level * anim.amount;
    let f = |v: &Value, k: &str| v[k].as_f64().unwrap_or(0.0);
    if anim.driver != Driver::Off {
        let t = anim.target.as_str();
        v[t] = match t {
            "scale" => json!(f(&v, t) + round(l * 15.0)),
            "strength" => json!(f(&v, t) + l),
            "brightness" | "contrast" => json!(f(&v, t) + l * 80.0),
            "gamma" => json!(f(&v, t) * (1.0 + l * 2.0)),
            "lowpoly" => {
                let p = round(f(&v, t) + l * 40.0);
                json!(if p < 2.0 { 0.0 } else { p })
            }
            "seed" => json!(f(&v, t) + round(l * 1000.0)),
            "invert" => json!(if l > 0.5 { !v[t].as_bool().unwrap_or(false) } else { v[t].as_bool().unwrap_or(false) }),
            _ => v[t].clone(),
        };
    }
    if anim.boil {
        v["seed"] = json!(v["seed"].as_i64().unwrap_or(1).wrapping_add(frame as i64));
    }
    v
}

/// A beat: 1 on each beat, decaying until the next one.
pub fn pulse(t: f64, bpm: f64) -> f64 {
    (-((t * bpm / 60.0) % 1.0) * 5.0).exp()
}

/// Fast attack, slow release, like a VU meter.
pub fn smooth(level: f64, raw: f64) -> f64 {
    if raw > level { raw } else { level * 0.88 + raw * 0.12 }
}

/// Loudness 0-1 of float samples in -1..1.
pub fn rms_level(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples.iter().map(|s| (*s as f64) * (*s as f64)).sum();
    ((sum / samples.len() as f64).sqrt() * 4.0).min(1.0)
}

// ------------------------------------------------------------------ ffmpeg

pub const FFMPEG_DOWNLOAD: &str = "https://ffmpeg.org/download.html";

/// The one command that installs FFmpeg on this system (the same text as the Python app).
pub fn ffmpeg_install_command() -> &'static str {
    if cfg!(windows) {
        "winget install --id Gyan.FFmpeg --exact"
    } else if cfg!(target_os = "macos") {
        "brew install ffmpeg"
    } else {
        "sudo apt install ffmpeg"
    }
}

/// What to say when video is asked for and FFmpeg is missing.
pub fn ffmpeg_help() -> String {
    let place = if cfg!(windows) {
        "in a terminal"
    } else if cfg!(target_os = "macos") {
        "in Terminal, with Homebrew (https://brew.sh)"
    } else {
        "in a terminal, or with your distribution's package manager"
    };
    format!(
        "Video needs FFmpeg, which was not found. Install it {place}:\n\n    {}\n\nthen try again. Other ways to get it: {FFMPEG_DOWNLOAD}",
        ffmpeg_install_command()
    )
}

/// Where package managers put FFmpeg, for apps started before it was installed (their PATH is
/// older) or from Finder (which does not read the shell's PATH).
fn tool_dirs() -> Vec<PathBuf> {
    let env = |k: &str, d: &str| std::env::var_os(k).map_or_else(|| PathBuf::from(d), PathBuf::from);
    if cfg!(windows) {
        vec![
            env("LOCALAPPDATA", "").join(r"Microsoft\WinGet\Links"),
            env("ProgramFiles", r"C:\Program Files").join(r"WinGet\Links"),
            env("ProgramData", r"C:\ProgramData").join(r"chocolatey\bin"),
            env("USERPROFILE", "").join(r"scoop\shims"),
        ]
    } else if cfg!(target_os = "macos") {
        ["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin"].iter().map(PathBuf::from).collect()
    } else {
        ["/usr/local/bin", "/usr/bin", "/snap/bin"].iter().map(PathBuf::from).collect()
    }
}

fn find_tool(name: &str) -> Option<PathBuf> {
    let file = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).chain(tool_dirs()).map(|d| d.join(&file)).find(|p| p.is_file())
}

/// True when ffmpeg and ffprobe can be found. Nothing but video needs them.
pub fn has_ffmpeg() -> bool {
    find_tool("ffmpeg").is_some() && find_tool("ffprobe").is_some()
}

fn tool(name: &str) -> Command {
    let mut c = Command::new(find_tool(name).unwrap_or_else(|| PathBuf::from(name)));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flashes from the windowed app
    }
    c
}

fn missing(e: std::io::Error, name: &str) -> String {
    if e.kind() == std::io::ErrorKind::NotFound {
        ffmpeg_help()
    } else {
        format!("{name}: {e}")
    }
}

fn url(path: &Path) -> String {
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let s = abs.to_string_lossy().to_string();
    format!("file:{}", s.strip_prefix(r"\\?\").unwrap_or(&s))
}

#[derive(Clone, Debug)]
pub struct Info {
    pub width: usize,
    pub height: usize,
    pub fps: f64,
    pub duration: f64,
    pub audio: bool,
}

pub fn probe(path: &Path) -> Result<Info, String> {
    let out = tool("ffprobe")
        .args(["-v", "error", "-print_format", "json", "-show_streams", "-show_format"])
        .arg(url(path))
        .stdin(Stdio::null())
        .output()
        .map_err(|e| missing(e, "ffprobe"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let info: Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    let streams = info["streams"].as_array().cloned().unwrap_or_default();
    let v = streams.iter().find(|s| s["codec_type"] == "video").ok_or("no video stream")?;
    let (mut w, mut h) = (v["width"].as_u64().unwrap_or(0) as usize, v["height"].as_u64().unwrap_or(0) as usize);
    let rotation = v["side_data_list"].as_array().into_iter().flatten().filter_map(|d| d["rotation"].as_i64()).last().unwrap_or(0);
    if rotation.abs() % 180 == 90 {
        std::mem::swap(&mut w, &mut h); // ffmpeg turns portrait phone videos upright when decoding
    }
    let rate = v["avg_frame_rate"].as_str().filter(|r| !r.starts_with('0')).or(v["r_frame_rate"].as_str()).unwrap_or("30/1");
    let (num, den) = rate.split_once('/').unwrap_or((rate, "1"));
    let (num, den) = (num.parse::<f64>().unwrap_or(30.0), den.parse::<f64>().unwrap_or(1.0));
    let fps = if num > 0.0 && den > 0.0 { (num / den).clamp(1.0, 120.0) } else { 30.0 };
    let duration = info["format"]["duration"].as_str().or(v["duration"].as_str()).and_then(|d| d.parse().ok()).unwrap_or(0.0);
    let audio = streams.iter().any(|s| s["codec_type"] == "audio");
    if w == 0 || h == 0 {
        return Err("the video has no size".into());
    }
    Ok(Info { width: w, height: h, fps, duration, audio })
}

pub fn fit_size(w: usize, h: usize, max_side: usize) -> (usize, usize) {
    if max_side > 0 && w.max(h) > max_side {
        let k = max_side as f64 / w.max(h) as f64;
        (((w as f64 * k).round() as usize).max(1), ((h as f64 * k).round() as usize).max(1))
    } else {
        (w, h)
    }
}

/// Reads RGBA frames from an ffmpeg child.
pub struct Frames {
    child: Child,
    pub width: usize,
    pub height: usize,
}

/// An ffmpeg child writing raw RGBA frames to its stdout.
fn spawn_frames(input: &[String], vf: &str, fps: Option<f64>) -> Result<Child, String> {
    let mut cmd = tool("ffmpeg");
    cmd.args(["-v", "error", "-nostdin"]).args(input).args(["-an", "-vf", vf]);
    if let Some(fps) = fps {
        cmd.args(["-r", &format!("{fps:.6}")]);
    }
    cmd.args(["-f", "rawvideo", "-pix_fmt", "rgba", "-"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    cmd.spawn().map_err(|e| missing(e, "ffmpeg"))
}

impl Frames {
    /// Every frame of a file at a constant rate.
    pub fn file(path: &Path, w: usize, h: usize, fps: f64) -> Result<Frames, String> {
        let child = spawn_frames(&["-i".into(), url(path)], &format!("scale={w}:{h}:flags=area"), Some(fps))?;
        Ok(Frames { child, width: w, height: h })
    }

    pub fn next_frame(&mut self) -> Option<Image> {
        let mut data = vec![0u8; self.width * self.height * 4];
        self.child.stdout.as_mut()?.read_exact(&mut data).ok()?;
        Some(Image { width: self.width, height: self.height, data })
    }
}

impl Drop for Frames {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Smoothed loudness (0-1) for each frame of a video's sound; empty if it has none.
pub fn audio_levels(path: &Path, fps: f64) -> Result<Vec<f64>, String> {
    const RATE: f64 = 8000.0;
    let out = tool("ffmpeg")
        .args(["-v", "error", "-nostdin", "-i"]).arg(url(path))
        .args(["-vn", "-ac", "1", "-ar", "8000", "-f", "f32le", "-"])
        .stdin(Stdio::null()).stderr(Stdio::null())
        .output().map_err(|e| missing(e, "ffmpeg"))?;
    let samples: Vec<f32> = out.stdout.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
    let per = RATE / fps;
    let n = (samples.len() as f64 / per) as usize;
    let mut level = 0.0;
    Ok((0..n).map(|i| {
        level = smooth(level, rms_level(&samples[(i as f64 * per) as usize..(((i + 1) as f64 * per) as usize).min(samples.len())]));
        level
    }).collect())
}

/// The sound of a video or audio file with the recipe's `audio` effects (spec §16): interleaved
/// stereo samples at 48 kHz.
/// ponytail: the whole track is in memory (11 MB a minute, about 10 times that while it is processed).
pub fn read_sound(path: &Path, recipe: &Value) -> Result<Vec<i16>, String> {
    let out = tool("ffmpeg")
        .args(["-v", "error", "-nostdin", "-i"]).arg(url(path)).arg("-vn").args(PCM).arg("-")
        .stdin(Stdio::null()).output().map_err(|e| missing(e, "ffmpeg"))?;
    if !out.status.success() {
        return Err(format!("ffmpeg failed: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    let samples: Vec<i16> = out.stdout.chunks_exact(4).flat_map(|b| [i16::from_le_bytes([b[0], b[1]]), i16::from_le_bytes([b[2], b[3]])]).collect();
    let r = engine::normalize(recipe);
    Ok(engine::apply_audio(&samples, 2, 48000, &r.to_json()["audio"], r.seed))
}

/// Samples in a temporary file, deleted when dropped.
struct TempSound(PathBuf);

impl TempSound {
    fn new(samples: &[i16]) -> Result<TempSound, String> {
        static N: AtomicU64 = AtomicU64::new(0);
        let name = format!("opendither-{}-{}.pcm", std::process::id(), N.fetch_add(1, Ordering::Relaxed));
        let t = TempSound(std::env::temp_dir().join(name));
        let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        std::fs::write(&t.0, bytes).map_err(|e| format!("{}: {e}", t.0.display()))?;
        Ok(t)
    }
}

impl Drop for TempSound {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// An audio file through the recipe's sound effects into `dst`. Returns its length in seconds.
pub fn render_audio(src: &Path, dst: &Path, recipe: &Value) -> Result<f64, String> {
    let samples = read_sound(src, recipe)?;
    let file = TempSound::new(&samples)?;
    let out = tool("ffmpeg").args(["-v", "error", "-nostdin", "-y"]).args(PCM).arg("-i").arg(url(&file.0)).arg(url_out(dst))
        .stdin(Stdio::null()).output().map_err(|e| missing(e, "ffmpeg"))?;
    if !out.status.success() {
        return Err(format!("ffmpeg failed: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(samples.len() as f64 / 2.0 / 48000.0)
}

/// The sound of an encoded video.
pub enum Sound<'a> {
    None,
    File(&'a Path),
    /// from `read_sound`
    Samples(Vec<i16>),
}

/// Pipes RGBA frames into ffmpeg, with a sound.
pub struct Encoder {
    _sound: Option<TempSound>,
    child: Child,
    stdin: Option<ChildStdin>,
    scale: usize,
}

impl Encoder {
    pub fn new(dst: &Path, w: usize, h: usize, fps: f64, sound: Sound, scale: usize) -> Result<Encoder, String> {
        let ext = dst.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        let mut cmd = tool("ffmpeg");
        cmd.args(["-v", "error", "-nostdin", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s"])
            .arg(format!("{}x{}", w * scale.max(1), h * scale.max(1)))
            .args(["-r", &format!("{fps:.6}"), "-i", "-"]);
        let has_audio = !matches!(sound, Sound::None) && ext != "gif";
        let mut temp = None;
        match sound {
            Sound::None => {}
            Sound::File(f) => { cmd.arg("-i").arg(url(f)); }
            Sound::Samples(s) => {
                let t = TempSound::new(&s)?;
                cmd.args(PCM).arg("-i").arg(url(&t.0));
                temp = Some(t);
            }
        }
        if has_audio {
            cmd.args(["-map", "0:v:0", "-map", "1:a:0?", "-shortest"]);
        }
        match ext.as_str() {
            "gif" => { cmd.args(["-an", "-f", "gif"]); }
            "webm" => {
                cmd.args(["-c:v", "libvpx-vp9", "-crf", "20", "-b:v", "0", "-pix_fmt", "yuv420p", "-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2"]);
                if has_audio { cmd.args(["-c:a", "libopus"]); } else { cmd.arg("-an"); }
            }
            _ => {
                cmd.args(["-c:v", "libx264", "-crf", "16", "-preset", "medium", "-pix_fmt", "yuv420p", "-movflags", "+faststart",
                          "-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2"]);
                if has_audio { cmd.args(["-c:a", "aac", "-b:a", "192k"]); } else { cmd.arg("-an"); }
            }
        }
        cmd.arg(url_out(dst)).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped());
        let mut child = cmd.spawn().map_err(|e| missing(e, "ffmpeg"))?;
        let stdin = child.stdin.take();
        Ok(Encoder { _sound: temp, child, stdin, scale: scale.max(1) })
    }

    pub fn write(&mut self, img: &Image) -> Result<(), String> {
        let big;
        let img = if self.scale > 1 { big = crate::io::upscale(img, self.scale); &big } else { img };
        self.stdin.as_mut().ok_or("encoder closed")?.write_all(&img.data).map_err(|e| format!("ffmpeg stopped: {e}"))
    }

    pub fn finish(mut self) -> Result<(), String> {
        drop(self.stdin.take());
        let mut err = String::new();
        if let Some(mut e) = self.child.stderr.take() {
            let _ = e.read_to_string(&mut err);
        }
        let ok = self.child.wait().map_err(|e| e.to_string())?.success();
        if ok { Ok(()) } else { Err(format!("ffmpeg failed: {}", err.trim())) }
    }

    pub fn abort(mut self) {
        drop(self.stdin.take());
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Output files may not exist yet, so they can't be canonicalized.
fn url_out(path: &Path) -> String {
    let abs = if path.is_absolute() { path.to_path_buf() } else { std::env::current_dir().unwrap_or_default().join(path) };
    format!("file:{}", abs.to_string_lossy())
}

/// Dithers every frame of a video file into `dst` (.mp4, .webm, .mov, .mkv or .gif), keeping its sound,
/// with the recipe's `audio` effects (spec §16).
/// `progress(done, total)` returns false to stop early. Returns the number of frames written.
pub fn render_video(src: &Path, dst: &Path, recipe: &Value, anim: &Anim, max_side: usize, export_scale: usize,
                    mut progress: impl FnMut(usize, usize) -> bool) -> Result<usize, String> {
    let info = probe(src)?;
    let (w, h) = fit_size(info.width, info.height, max_side);
    let total = ((info.duration * info.fps).round() as usize).max(1);
    let levels = if anim.driver == Driver::Media && info.audio { audio_levels(src, info.fps)? } else { Vec::new() };
    let keep_audio = info.audio && !dst.extension().map_or(false, |e| e.eq_ignore_ascii_case("gif"));
    let sound = match keep_audio {
        false => Sound::None,
        true if engine::normalize(recipe).audio.is_empty() => Sound::File(src),
        true => Sound::Samples(read_sound(src, recipe)?),
    };
    let mut frames = Frames::file(src, w, h, info.fps)?;
    let mut enc = Encoder::new(dst, w, h, info.fps, sound, export_scale)?;
    let mut animator = Animator::new(recipe, anim, levels);
    let mut n = 0usize;
    while let Some(frame) = frames.next_frame() {
        let res = match animator.render(&frame, n as f64 / info.fps) {
            Ok(r) => r,
            Err(e) => { enc.abort(); return Err(e); }
        };
        if let Err(e) = enc.write(&res.image) {
            enc.abort();
            return Err(e);
        }
        n += 1;
        if !progress(n, total.max(n)) {
            enc.abort();
            let _ = std::fs::remove_file(dst);
            return Ok(n);
        }
    }
    enc.finish()?;
    Ok(n)
}

/// An animation of a still image into a video file or a GIF (spec §14). `progress(done, total)` returns
/// false to stop early. Returns the number of frames.
pub fn render_still(img: &Image, dst: &Path, recipe: &Value, anim: &Anim, fps: f64, duration: Option<f64>,
                    export_scale: usize, mut progress: impl FnMut(usize, usize) -> bool) -> Result<usize, String> {
    let mut enc = Encoder::new(dst, img.width, img.height, fps, Sound::None, export_scale)?;
    let mut animator = Animator::new(recipe, anim, Vec::new());
    let times = animation_times(recipe, fps, duration);
    for (i, &t) in times.iter().enumerate() {
        let done = animator.render(img, t).and_then(|res| enc.write(&res.image));
        if let Err(e) = done {
            enc.abort();
            return Err(e);
        }
        if !progress(i + 1, times.len()) {
            enc.abort();
            let _ = std::fs::remove_file(dst);
            return Ok(i + 1);
        }
    }
    enc.finish()?;
    Ok(times.len())
}

// ------------------------------------------------------------------ live sources (desktop app)

/// The latest frame of a live source, read on a background thread.
pub struct Live {
    pub camera: bool,
    pub name: String,
    pub path: Option<PathBuf>,
    pub width: usize,
    pub height: usize,
    pub fps: f64,
    pub duration: f64,
    /// the video has a sound track
    pub sound: bool,
    pub latest: Arc<Mutex<Option<Image>>>,
    pub frames: Arc<AtomicU64>,
    pub error: Arc<Mutex<Option<String>>>,
    start: f64,
    child: Option<Child>,
    audio: Option<AudioOut>,
    pub level: Arc<AtomicU32>,
    // the sound with the recipe's effects
    raw: Arc<Mutex<Vec<i16>>>,
    wet: Option<TempSound>,
    wet_key: String,
    wet_job: Option<(String, mpsc::Receiver<Result<TempSound, String>>)>,
}

impl Live {
    pub fn video(path: &Path, repaint: impl Fn() + Send + Sync + Clone + 'static) -> Result<Live, String> {
        let info = probe(path)?;
        let (w, h) = fit_size(info.width, info.height, LIVE_MAX);
        let mut live = Live {
            camera: false,
            name: path.file_name().and_then(|n| n.to_str()).unwrap_or("video").to_string(),
            path: Some(path.to_path_buf()),
            width: w, height: h, fps: info.fps, duration: info.duration, sound: info.audio,
            latest: Arc::default(), frames: Arc::default(), error: Arc::default(),
            start: 0.0, child: None, audio: None, level: Arc::default(),
            raw: Arc::default(), wet: None, wet_key: String::new(), wet_job: None,
        };
        live.play(repaint)?;
        Ok(live)
    }

    pub fn camera(repaint: impl Fn() + Send + Sync + Clone + 'static) -> Result<Live, String> {
        let (w, h) = CAMERA_SIZE;
        let input = camera_input()?;
        let vf = format!("scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h}");
        let mut live = Live {
            camera: true, name: "Camera".into(), path: None, width: w, height: h, fps: 30.0, duration: 0.0, sound: false,
            latest: Arc::default(), frames: Arc::default(), error: Arc::default(),
            start: 0.0, child: None, audio: None, level: Arc::default(),
            raw: Arc::default(), wet: None, wet_key: String::new(), wet_job: None,
        };
        let child = spawn_frames(&input, &vf, None)?;
        live.read(child, repaint);
        Ok(live)
    }

    fn read(&mut self, mut child: Child, repaint: impl Fn() + Send + Sync + 'static) {
        let stdout = child.stdout.take();
        let (latest, count, error, (w, h)) = (self.latest.clone(), self.frames.clone(), self.error.clone(), (self.width, self.height));
        let camera = self.camera;
        std::thread::spawn(move || {
            let Some(mut out) = stdout else { return };
            loop {
                let mut data = vec![0u8; w * h * 4];
                if out.read_exact(&mut data).is_err() {
                    if count.load(Ordering::Relaxed) == 0 {
                        *error.lock().unwrap() = Some(if camera { "The camera could not be opened".into() } else { "The video could not be read".into() });
                        repaint();
                    }
                    return;
                }
                *latest.lock().unwrap() = Some(Image { width: w, height: h, data });
                count.fetch_add(1, Ordering::Relaxed);
                repaint();
            }
        });
        self.child = Some(child);
    }

    pub fn playing(&self) -> bool {
        self.child.is_some()
    }

    /// Seconds into the video.
    pub fn position(&self) -> f64 {
        let t = self.start + self.frames.load(Ordering::Relaxed) as f64 / self.fps;
        if self.duration > 0.0 { t % self.duration } else { t }
    }

    pub fn play(&mut self, repaint: impl Fn() + Send + Sync + Clone + 'static) -> Result<(), String> {
        let Some(path) = self.path.clone() else { return Ok(()) };
        if self.child.is_some() {
            return Ok(());
        }
        self.start = self.position();
        self.frames.store(0, Ordering::Relaxed);
        let (w, h) = (self.width, self.height);
        let input: Vec<String> = ["-re", "-stream_loop", "-1", "-ss", &format!("{:.3}", self.start), "-i"].iter().map(|s| s.to_string())
            .chain([url(&path)]).collect();
        let child = spawn_frames(&input, &format!("scale={w}:{h}:flags=area"), Some(self.fps))?;
        self.read(child, repaint);
        if self.sound {
            self.play_sound(self.start);
        }
        Ok(())
    }

    fn play_sound(&mut self, at: f64) {
        let input = match (&self.wet, &self.path) {
            (Some(t), _) => PCM.iter().map(|s| s.to_string()).chain(["-i".into(), url(&t.0)]).collect(),
            (None, Some(p)) => vec!["-i".into(), url(p)],
            _ => return,
        };
        self.audio = AudioOut::start(&input, at, self.level.clone()).ok();
    }

    /// Plays the video's sound through the recipe's `audio` effects (spec §16). Call it on every UI
    /// frame: the work runs on a thread and the sound changes when it is ready. Returns true while it works.
    pub fn set_effects(&mut self, effects: &Value, seed: i64) -> Result<bool, String> {
        if !self.sound {
            return Ok(false);
        }
        if let Some((key, rx)) = &self.wet_job {
            let done = match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return Ok(true),
                Err(_) => Err("The sound effects failed".to_string()),
                Ok(r) => r,
            };
            self.wet_key = key.clone(); // a failure is not tried again until the sliders move
            self.wet_job = None;
            self.swap_sound(Some(done?));
        }
        let key = if effects.as_object().map_or(true, |e| e.is_empty()) { String::new() } else { format!("{effects} {seed}") };
        if key == self.wet_key {
            return Ok(false);
        }
        if key.is_empty() {
            self.wet_key = key;
            self.swap_sound(None);
            return Ok(false);
        }
        let (tx, rx) = mpsc::channel();
        let (raw, path, effects) = (self.raw.clone(), self.path.clone().unwrap_or_default(), effects.clone());
        std::thread::spawn(move || {
            let mut raw = raw.lock().unwrap();
            if raw.is_empty() {
                match read_sound(&path, &Value::Null) {
                    Ok(s) => *raw = s,
                    Err(e) => { let _ = tx.send(Err(e)); return; }
                }
            }
            let _ = tx.send(TempSound::new(&engine::apply_audio(&raw, 2, 48000, &effects, seed)));
        });
        self.wet_job = Some((key, rx));
        Ok(true)
    }

    fn swap_sound(&mut self, wet: Option<TempSound>) {
        self.audio = None; // lets go of the old file before it is deleted
        self.wet = wet;
        if self.playing() {
            self.play_sound(self.position());
        }
    }

    pub fn pause(&mut self) {
        let pos = self.position();
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        self.audio = None;
        self.start = pos;
        self.frames.store(0, Ordering::Relaxed);
    }

    pub fn has_audio(&self) -> bool {
        self.audio.is_some()
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        self.pause();
    }
}

fn camera_input() -> Result<Vec<String>, String> {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    if cfg!(target_os = "windows") {
        let out = tool("ffmpeg").args(["-hide_banner", "-list_devices", "true", "-f", "dshow", "-i", "dummy"])
            .stdin(Stdio::null()).output().map_err(|e| missing(e, "ffmpeg"))?;
        let text = String::from_utf8_lossy(&out.stderr);
        let name = text.lines().filter(|l| l.contains("(video)"))
            .find_map(|l| l.split('"').nth(1).map(String::from))
            .ok_or("No camera was found")?;
        Ok(vec!["-f".into(), "dshow".into(), "-i".into(), format!("video={name}")])
    } else if cfg!(target_os = "macos") {
        Ok(s(&["-f", "avfoundation", "-framerate", "30", "-i", "0:none"]))
    } else {
        Ok(s(&["-f", "v4l2", "-i", "/dev/video0"]))
    }
}

// ------------------------------------------------------------------ sound

/// Plays a video's sound (decoded by ffmpeg in real time) and measures its loudness.
struct AudioOut {
    _stream: cpal::Stream,
    child: Child,
    stop: Arc<AtomicBool>,
}

impl AudioOut {
    fn start(input: &[String], at: f64, level: Arc<AtomicU32>) -> Result<AudioOut, String> {
        let device = cpal::default_host().default_output_device().ok_or("no audio output")?;
        let config = device.default_output_config().map_err(|e| e.to_string())?;
        if config.sample_format() != cpal::SampleFormat::F32 {
            return Err("unsupported audio output format".into());
        }
        let (ch, rate) = (config.channels() as usize, config.sample_rate());
        let mut child = tool("ffmpeg")
            .args(["-v", "error", "-nostdin", "-re", "-stream_loop", "-1", "-ss", &format!("{at:.3}")]).args(input)
            .args(["-vn", "-f", "f32le", "-ac", &ch.to_string(), "-ar", &rate.to_string(), "-"])
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null())
            .spawn().map_err(|e| missing(e, "ffmpeg"))?;
        let mut out = child.stdout.take().ok_or("no audio pipe")?;
        let buf: Arc<Mutex<VecDeque<f32>>> = Arc::default();
        let stop = Arc::new(AtomicBool::new(false));
        let (b2, s2) = (buf.clone(), stop.clone());
        std::thread::spawn(move || {
            let mut chunk = [0u8; 4096];
            while !s2.load(Ordering::Relaxed) {
                let Ok(n) = out.read(&mut chunk) else { return };
                if n == 0 {
                    return;
                }
                let mut q = b2.lock().unwrap();
                q.extend(chunk[..n - n % 4].chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])));
                let cap = rate as usize * ch; // keep at most a second queued
                while q.len() > cap {
                    q.pop_front();
                }
            }
        });
        let stream = device.build_output_stream::<f32, _, _>(
            config.config(),
            move |data: &mut [f32], _| {
                let mut q = buf.lock().unwrap();
                for s in data.iter_mut() {
                    *s = q.pop_front().unwrap_or(0.0);
                }
                level.store((rms_level(data) as f32).to_bits(), Ordering::Relaxed);
            },
            |_e| {},
            None,
        ).map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(AudioOut { _stream: stream, child, stop })
    }
}

impl Drop for AudioOut {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The default microphone; `level` holds the loudness of the latest buffer (f32 bits).
pub struct Mic {
    _stream: cpal::Stream,
    pub level: Arc<AtomicU32>,
}

impl Mic {
    pub fn start() -> Result<Mic, String> {
        let device = cpal::default_host().default_input_device().ok_or("No microphone was found")?;
        let config = device.default_input_config().map_err(|e| e.to_string())?;
        let level: Arc<AtomicU32> = Arc::default();
        let l2 = level.clone();
        let err = |_e| {};
        let stream = match config.sample_format() {
            cpal::SampleFormat::F32 => device.build_input_stream::<f32, _, _>(config.config(), move |d: &[f32], _| {
                l2.store((rms_level(d) as f32).to_bits(), Ordering::Relaxed);
            }, err, None),
            cpal::SampleFormat::I16 => device.build_input_stream::<i16, _, _>(config.config(), move |d: &[i16], _| {
                let f: Vec<f32> = d.iter().map(|s| *s as f32 / 32768.0).collect();
                l2.store((rms_level(&f) as f32).to_bits(), Ordering::Relaxed);
            }, err, None),
            other => return Err(format!("unsupported microphone format {other}")),
        }.map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Mic { _stream: stream, level })
    }
}

pub fn load_level(a: &AtomicU32) -> f64 {
    f32::from_bits(a.load(Ordering::Relaxed)) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animate_matches_the_other_apps() {
        let base = json!({"algorithm": "bayer-4", "scale": 2, "seed": 5});
        assert_eq!(animate(&base, &Anim::default(), 1.0, 3, 0.0), engine::normalize(&base).to_json());
        let a = Anim { driver: Driver::Pulse, amount: 1.0, boil: true, ..Anim::default() };
        let r = animate(&base, &a, 1.0, 3, 0.0);
        assert_eq!((r["scale"].as_f64(), r["seed"].as_i64()), (Some(17.0), Some(8)));
        let a = Anim { driver: Driver::Mic, target: "lowpoly".into(), amount: 0.5, ..Anim::default() };
        assert_eq!(animate(&base, &a, 0.02, 0, 0.0)["lowpoly"].as_f64(), Some(0.0));
        let a = Anim { driver: Driver::Mic, target: "invert".into(), amount: 1.0, ..Anim::default() };
        assert_eq!(animate(&base, &a, 0.9, 0, 0.0)["invert"], json!(true));
        // keyframes come first, then the driver moves the value
        let k = json!({"scale": 2, "keyframes": [{"time": 2, "set": {"scale": 10}}]});
        assert_eq!(animate(&k, &Anim::default(), 0.0, 0, 1.0)["scale"].as_f64(), Some(6.0));
        assert_eq!(animation_times(&k, 2.0, None), vec![0.0, 0.5, 1.0, 1.5, 2.0]);
        assert_eq!(animation_times(&json!({"loop": true, "keyframes": [{"time": 1}]}), 2.0, None), vec![0.0, 0.5]);
        // a loop so short that t / T overflows starts again at 0
        assert_eq!(animate(&json!({"loop": true, "keyframes": [{"time": 1e-320, "set": {"scale": 9}}]}), &Anim::default(), 0.0, 0, 1.0)["scale"], json!(1));
        assert!((pulse(0.25, 120.0) - (-2.5f64).exp()).abs() < 1e-12);
        assert_eq!(smooth(0.2, 0.9), 0.9);
        assert!((smooth(0.9, 0.0) - 0.792).abs() < 1e-12);
    }

    #[test]
    fn live_video_and_export_through_ffmpeg() {
        if Command::new("ffmpeg").arg("-version").output().is_err() {
            eprintln!("skipped: needs ffmpeg");
            return;
        }
        let dir = std::env::temp_dir().join(format!("opendither-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (src, dst) = (dir.join("in.mp4"), dir.join("out.mp4"));
        let ok = Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc2=size=96x64:rate=10:duration=1",
            "-f", "lavfi", "-i", "sine=frequency=300:duration=1", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest"])
            .arg(&src).status().unwrap().success();
        assert!(ok);
        let a = Anim { driver: Driver::Media, amount: 1.0, ..Anim::default() };
        let n = render_video(&src, &dst, &json!({"algorithm": "bayer-4"}), &a, 0, 1, |_, _| true).unwrap();
        assert_eq!(n, 10);
        let info = probe(&dst).unwrap();
        assert_eq!((info.width, info.height, info.audio), (96, 64, true));

        let live = Live::video(&src, || {}).unwrap();
        for _ in 0..300 {
            if live.frames.load(Ordering::Relaxed) > 2 { break; }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(live.frames.load(Ordering::Relaxed) > 2, "live frames arrive");
        // the sound goes through the effects in the background
        let mut live = live;
        let fx = json!({"echo": 60});
        assert_eq!(live.set_effects(&fx, 1), Ok(true));
        for _ in 0..500 {
            if live.set_effects(&fx, 1) == Ok(false) { break; }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let wet = live.wet.as_ref().expect("processed sound").0.clone();
        assert!(std::fs::metadata(&wet).unwrap().len() > 100_000);
        assert_eq!(live.set_effects(&json!({}), 1), Ok(false));
        assert!(live.wet.is_none() && !wet.exists(), "the original sound is back and the file is gone");
        assert_eq!(live.latest.lock().unwrap().as_ref().map(|i| (i.width, i.height)), Some((96, 64)));
        drop(live);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
