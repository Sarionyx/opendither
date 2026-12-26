//! Command line interface, with the same flags as the Python CLI.
use crate::engine::{self, DitherResult};
use crate::io;
use crate::media::{self, Anim, Driver};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

const IMAGE_EXT: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff"];

const HELP: &str = "usage: opendither-cli [options] INPUT [INPUT ...]

Dither images from the command line. Settings mirror the OpenDither recipe format.

  -o, --output PATH     output file (single input) or folder
  -r, --recipe FILE     JSON recipe file (from any OpenDither app)
  -l, --look ID         start from a ready-made look (see --list)
  -a, --algorithm ID    dithering algorithm (see --list)
  -p, --palette P       preset id or colors, e.g. '#000,#fff'
      --palette-file F  read the palette from a GIMP .gpl, Lospec .hex or paint.net .txt file
  -m, --color-mode M    luminance, rgb or original (keep the image's colors: pixelate)
  -s, --scale N         pixel size (1-64)
      --strength X      diffusion / spread amount, 0-2 (1 = 100%)
      --no-serpentine   scan every row left to right
      --seed N          seed for the noise algorithms
      --brightness X    --contrast X    --saturation X    --gamma X    --sharpen X
      --invert          invert the image
      --ascii           ASCII art; write a .txt output to get the text
      --chars S         ASCII characters from dark to light, e.g. ' .oO@'
      --lowpoly N       flat triangles of this size before dithering (experimental)
      --adaptive N      build an N-color palette from the image
      --export-scale N  upscale the output N times (nearest neighbour)
      --format EXT      output format when writing to a folder (default png, gif for animations)
      --save-recipe F   write the effective recipe to this JSON file
      --save-palette F  write the palette of the last image to a .gpl or .hex file
      --list            list algorithms, looks and palettes
      --version         show the version

Video (needs FFmpeg; without it, a video command says how to install it): .mp4 .mov .m4v .webm
.mkv .avi inputs become .mp4 (or --format mov/webm/gif), keeping their sound. Audio files (.wav .mp3
.flac .ogg .opus .m4a .aac) go through the sound effects and become .wav (or --format).
      --audio FX=N,...  sound effects and their amounts, 0-100, e.g. corrupt=40,reverb=30 (see --list)
      --max-size N      limit the long side of video frames
      --react D         animate a setting: media = the video's sound, pulse = a beat
      --react-target T  setting moved by --react: scale, strength, brightness, contrast, gamma, lowpoly,
                        seed or invert (default scale)
      --amount X        how far --react moves it, 0-1 (default 0.6)
      --bpm X           tempo of --react pulse (default 120)
      --boil            new seed every frame (noise and glitch styles shimmer)
      --steady X        keep the dots still where the picture does not change, 0-64 (how much change
                        is ignored; 0 = off)
      --fps X           frame rate when a still image becomes an animation (default 25)
      --duration S      seconds of animation from a still image (default: up to the last keyframe)

Animated GIFs keep every frame when the output is .gif. A still image whose recipe has keyframes (or
with --duration) becomes an animation when the output is .gif or a video. Write .svg for vector
output.";

/// Runs the CLI and returns the process exit code.
pub fn run(args: Vec<String>) -> i32 {
    match run_inner(args) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("opendither: {e}");
            2
        }
    }
}

fn run_inner(args: Vec<String>) -> Result<i32, String> {
    let mut recipe = Map::new();
    let mut inputs: Vec<String> = Vec::new();
    let (mut output, mut recipe_file, mut format, mut save_recipe) = (None, None, None, None);
    let mut export_scale = 1usize;
    let (mut anim, mut max_size) = (Anim::default(), 0usize);
    let (mut fps, mut duration, mut save_palette) = (25.0f64, None::<f64>, None::<String>);
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        let mut value = |name: &str| it.next().ok_or(format!("{name} needs a value"));
        let mut number = |key: &str, raw: String| -> Result<(), String> {
            let n: f64 = raw.parse().map_err(|_| format!("{key}: not a number: {raw}"))?;
            recipe.insert(key.into(), json!(n));
            Ok(())
        };
        match a.as_str() {
            "-h" | "--help" => { println!("{HELP}"); return Ok(0); }
            "--version" => { println!("opendither {} (engine: rust)", env!("CARGO_PKG_VERSION")); return Ok(0); }
            "--list" => { list(); return Ok(0); }
            "-o" | "--output" => output = Some(value(&a)?),
            "-r" | "--recipe" => recipe_file = Some(value(&a)?),
            "--format" => format = Some(value(&a)?),
            "--save-recipe" => save_recipe = Some(value(&a)?),
            "--export-scale" => export_scale = value(&a)?.parse().map_err(|_| "--export-scale needs an integer")?,
            "-l" | "--look" => { let v = value(&a)?; recipe.insert("look".into(), json!(v)); }
            "-a" | "--algorithm" => { let v = value(&a)?; recipe.insert("algorithm".into(), json!(v)); }
            "-p" | "--palette" => { let v = value(&a)?; recipe.insert("palette".into(), json!(v)); }
            "-m" | "--color-mode" => { let v = value(&a)?; recipe.insert("colorMode".into(), json!(v)); }
            "-s" | "--scale" => { let v = value(&a)?; number("scale", v)? }
            "--strength" | "--seed" | "--brightness" | "--contrast" | "--saturation" | "--gamma" | "--sharpen" | "--adaptive" => {
                let v = value(&a)?;
                number(&a[2..], v)?
            }
            "--no-serpentine" => { recipe.insert("serpentine".into(), json!(false)); }
            "--invert" => { recipe.insert("invert".into(), json!(true)); }
            "--ascii" => { recipe.insert("ascii".into(), json!(true)); }
            "--chars" => { let v = value(&a)?; recipe.insert("chars".into(), json!(v)); }
            "--lowpoly" => { let v = value(&a)?; number("lowpoly", v)? }
            "--max-size" => max_size = value(&a)?.parse().map_err(|_| "--max-size needs an integer")?,
            "--react" => anim.driver = match value(&a)?.as_str() {
                "media" => Driver::Media,
                "pulse" => Driver::Pulse,
                d => return Err(format!("--react: unknown driver {d} (media or pulse)")),
            },
            "--react-target" => {
                let t = value(&a)?;
                if !media::TARGETS.iter().any(|(id, _)| *id == t) {
                    return Err(format!("--react-target: unknown setting {t}"));
                }
                anim.target = t;
            }
            "--amount" => anim.amount = value(&a)?.parse().map_err(|_| "--amount needs a number")?,
            "--bpm" => anim.bpm = value(&a)?.parse().map_err(|_| "--bpm needs a number")?,
            "--audio" => { let v = parse_audio(&value(&a)?)?; recipe.insert("audio".into(), v); }
            "--boil" => anim.boil = true,
            "--steady" => anim.steady = value(&a)?.parse().map_err(|_| "--steady needs a number")?,
            "--fps" => fps = value(&a)?.parse().ok().filter(|f: &f64| *f > 0.0 && f.is_finite()).ok_or("--fps needs a positive number")?,
            "--duration" => duration = Some(value(&a)?.parse().map_err(|_| "--duration needs a number")?),
            "--save-palette" => save_palette = Some(value(&a)?),
            "--palette-file" => {
                let f = value(&a)?;
                let bytes = std::fs::read(&f).map_err(|e| format!("{f}: {e}"))?;
                let colors = engine::read_palette_file(&String::from_utf8_lossy(&bytes)).map_err(|e| format!("{f}: {e}"))?;
                recipe.insert("palette".into(), json!(colors));
            }
            s if s.starts_with('-') && s.len() > 1 => return Err(format!("unknown option {s} (see --help)")),
            _ => inputs.push(a),
        }
    }
    if inputs.is_empty() {
        println!("{HELP}");
        return Ok(1);
    }
    // the recipe file is the base; flags override it
    let mut base = match &recipe_file {
        Some(f) => {
            let text = std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?;
            match serde_json::from_str::<Value>(&text).map_err(|e| format!("{f}: {e}"))? {
                Value::Object(m) => m,
                _ => return Err(format!("{f}: a recipe must be a JSON object")),
            }
        }
        None => Map::new(),
    };
    base.extend(recipe);
    let recipe = Value::Object(base);

    let files = collect(&inputs)?;
    if files.is_empty() {
        return Err("no images found".into());
    }
    let single = files.len() == 1 && !output.as_deref().map_or(false, |o| Path::new(o).is_dir());
    let out_dir = if single { None } else { Some(PathBuf::from(output.clone().unwrap_or_else(|| ".".into()))) };
    if let Some(d) = &out_dir {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let mut failed = 0;
    let mut palette: Vec<String> = Vec::new();
    for f in &files {
        if media::is_video(f) || media::is_audio(f) {
            let audio = media::is_audio(f);
            let ext = format.clone().unwrap_or_else(|| if audio { "wav" } else { "mp4" }.into());
            let stem = f.file_stem().and_then(|s| s.to_str()).unwrap_or("video");
            let dst = match (&out_dir, &output) {
                (None, Some(o)) => PathBuf::from(o),
                (None, None) => f.with_file_name(format!("{stem}-dithered.{}", ext.trim_start_matches('.'))),
                (Some(d), _) => d.join(format!("{stem}-dithered.{}", ext.trim_start_matches('.'))),
            };
            if audio {
                match media::render_audio(f, &dst, &recipe) {
                    Ok(s) => println!("{} -> {}  ({s:.1} s)", f.display(), dst.display()),
                    Err(e) => {
                        failed += 1;
                        eprintln!("opendither: skipped {}: {e}", f.display());
                    }
                }
                continue;
            }
            let tty = std::io::IsTerminal::is_terminal(&std::io::stderr());
            let mut last = usize::MAX;
            let done = media::render_video(f, &dst, &recipe, &anim, max_size, export_scale, |n, total| {
                let pct = n * 100 / total;
                if tty && pct != last {
                    last = pct;
                    eprint!("\r  {}: {pct}%", f.display());
                }
                true
            });
            if tty {
                eprintln!();
            }
            match done {
                Ok(n) => println!("{} -> {}  ({n} frames)", f.display(), dst.display()),
                Err(e) => {
                    failed += 1;
                    eprintln!("opendither: skipped {}: {e}", f.display());
                }
            }
            continue;
        }
        let animated = is_animated_gif(f);
        let ext = format.clone().unwrap_or_else(|| if animated { "gif".into() } else { "png".into() });
        let ext = ext.trim_start_matches('.');
        let stem = f.file_stem().and_then(|s| s.to_str()).unwrap_or("image");
        let dst = match (&out_dir, &output) {
            (None, Some(o)) => PathBuf::from(o),
            (None, None) => f.with_file_name(format!("{stem}-dithered.{ext}")),
            (Some(d), _) => d.join(format!("{stem}-dithered.{ext}")),
        };
        let to_gif = dst.extension().map_or(false, |e| e.eq_ignore_ascii_case("gif"));
        let still_anim = !animated && (to_gif || media::is_video(&dst))
            && (duration.is_some() || !engine::normalize(&recipe).keyframes.is_empty());
        let done = if animated && to_gif {
            dither_gif(f, &dst, &recipe, &anim, export_scale).map(|(n, ms, pal)| {
                palette = pal;
                format!("{n} frames, {ms:.0} ms")
            })
        } else if still_anim {
            io::load(f).and_then(|img| animate_still(&img, &dst, &recipe, &anim, fps, duration, export_scale)).map(|(n, pal)| {
                palette = pal;
                format!("{n} frames")
            })
        } else {
            io::load(f).and_then(|img| engine::dither(&img, &recipe)).and_then(|res: DitherResult| {
                io::save(&res, &dst, export_scale)?;
                palette = res.palette.clone();
                Ok(format!("{}x{}, {} colors, {:.0} ms", res.image.width, res.image.height, res.palette.len(), res.ms))
            })
        };
        match done {
            Ok(info) => println!("{} -> {}  ({info})", f.display(), dst.display()),
            Err(e) => {
                failed += 1; // report and keep going with the other files
                eprintln!("opendither: skipped {}: {e}", f.display());
            }
        }
    }
    if let Some(path) = save_recipe {
        let text = serde_json::to_string_pretty(&engine::normalize(&recipe).to_json()).unwrap();
        std::fs::write(&path, text).map_err(|e| format!("{path}: {e}"))?;
    }
    if let Some(path) = save_palette {
        if palette.is_empty() {
            eprintln!("opendither: no palette to save (original colors have none)");
            return Ok(1);
        }
        let rgb: Vec<[u8; 3]> = palette.iter().filter_map(|c| engine::parse_hex(c).ok()).collect();
        let hex = Path::new(&path).extension().map_or(false, |e| e.eq_ignore_ascii_case("hex"));
        std::fs::write(&path, engine::palette_file(&rgb, if hex { "hex" } else { "gpl" })).map_err(|e| format!("{path}: {e}"))?;
    }
    Ok(if failed > 0 { 1 } else { 0 })
}

/// 'corrupt=40,reverb' -> {"corrupt": 40.0, "reverb": 50.0}
fn parse_audio(text: &str) -> Result<Value, String> {
    let mut out = Map::new();
    for part in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (name, amount) = part.split_once('=').unwrap_or((part, "50"));
        if !engine::audio_effects().iter().any(|e| e.id == name) {
            return Err(format!("--audio: unknown effect {name} (see --list)"));
        }
        let v: f64 = amount.trim().parse().map_err(|_| format!("--audio: not a number: {amount}"))?;
        out.insert(name.into(), json!(v));
    }
    Ok(Value::Object(out))
}

fn list() {
    println!("Algorithms:");
    let mut group = "";
    for a in engine::ALGORITHMS {
        if a.group != group {
            group = a.group;
            println!("  {group}");
        }
        println!("    {:<24}{}", a.id, a.name);
    }
    println!("\nLooks:");
    for l in engine::looks() {
        println!("    {:<24}{}", l.id, l.name);
    }
    println!("\nPalettes:");
    for p in engine::palettes() {
        println!("    {:<24}{} ({})", p.id, p.name, p.colors.len());
    }
    println!("\nSound effects:");
    for e in engine::audio_effects() {
        println!("    {:<24}{}", e.id, e.name);
    }
}

fn collect(inputs: &[String]) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    for item in inputs {
        let p = PathBuf::from(item);
        if p.is_dir() {
            let mut found: Vec<PathBuf> = std::fs::read_dir(&p).map_err(|e| e.to_string())?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|f| media::is_video(f) || f.extension().and_then(|e| e.to_str()).map_or(false, |e| IMAGE_EXT.contains(&e.to_ascii_lowercase().as_str())))
                .collect();
            found.sort();
            files.extend(found);
        } else if p.exists() {
            files.push(p);
        } else {
            return Err(format!("no such file: {item}"));
        }
    }
    Ok(files)
}

fn is_animated_gif(path: &Path) -> bool {
    use image::AnimationDecoder;
    if !path.extension().map_or(false, |e| e.eq_ignore_ascii_case("gif")) {
        return false;
    }
    let Ok(file) = std::fs::File::open(path) else { return false };
    let Ok(dec) = image::codecs::gif::GifDecoder::new(std::io::BufReader::new(file)) else { return false };
    dec.into_frames().take(2).count() > 1
}

/// Dithers every frame of an animated GIF, keeping frame delays and looping; keyframes, boil and steady
/// follow the frames' times (spec §14). Returns (frames, milliseconds, last palette).
fn dither_gif(src: &Path, dst: &Path, recipe: &Value, anim: &Anim, scale: usize) -> Result<(usize, f64, Vec<String>), String> {
    use image::{codecs::gif::GifDecoder, AnimationDecoder};
    let file = std::fs::File::open(src).map_err(|e| e.to_string())?;
    let frames = GifDecoder::new(std::io::BufReader::new(file)).map_err(|e| e.to_string())?
        .into_frames().collect_frames().map_err(|e| e.to_string())?;
    let mut out = Vec::with_capacity(frames.len());
    let (mut total, mut t, mut palette) = (0.0, 0.0, Vec::new());
    let mut animator = media::Animator::new(recipe, anim, Vec::new());
    for fr in frames {
        let delay = fr.delay();
        let buf = fr.into_buffer();
        if buf.width() as u64 * buf.height() as u64 > io::MAX_PIXELS {
            return Err("frame is too large".into());
        }
        let img = engine::Image { width: buf.width() as usize, height: buf.height() as usize, data: buf.into_raw() };
        let res = animator.render(&img, t)?;
        let (num, den) = delay.numer_denom_ms();
        t += num as f64 / den as f64 / 1000.0;
        total += res.ms;
        palette = res.palette.clone();
        out.push((io::upscale(&res.image, scale), delay));
    }
    let n = out.len();
    write_gif(dst, out)?;
    Ok((n, total, palette))
}

fn write_gif(dst: &Path, frames: Vec<(engine::Image, image::Delay)>) -> Result<(), String> {
    use image::{codecs::gif::{GifEncoder, Repeat}, Frame};
    let file = std::fs::File::create(dst).map_err(|e| e.to_string())?;
    let mut enc = GifEncoder::new(std::io::BufWriter::new(file));
    enc.set_repeat(Repeat::Infinite).map_err(|e| e.to_string())?;
    // identical frames in a row become one longer frame, like Pillow writes them for the Python CLI
    let mut merged: Vec<(engine::Image, f64)> = Vec::new();
    for (img, delay) in frames {
        let (num, den) = delay.numer_denom_ms();
        let ms = num as f64 / den as f64;
        match merged.last_mut() {
            Some((last, d)) if last.data == img.data => *d += ms,
            _ => merged.push((img, ms)),
        }
    }
    let frames: Result<Vec<Frame>, String> = merged.into_iter().map(|(img, ms)| {
        let rgba = image::RgbaImage::from_raw(img.width as u32, img.height as u32, img.data).ok_or("bad frame")?;
        Ok(Frame::from_parts(rgba, 0, 0, image::Delay::from_numer_denom_ms(ms.round() as u32, 1)))
    }).collect();
    enc.encode_frames(frames?).map_err(|e| e.to_string())
}

/// A still image with keyframes (or --duration) becomes an animated GIF or a video (spec §14).
fn animate_still(img: &engine::Image, dst: &Path, recipe: &Value, anim: &Anim, fps: f64, duration: Option<f64>,
                 scale: usize) -> Result<(usize, Vec<String>), String> {
    if media::is_video(dst) {
        return media::render_still(img, dst, recipe, anim, fps, duration, scale, |_, _| true).map(|n| (n, Vec::new()));
    }
    let mut animator = media::Animator::new(recipe, anim, Vec::new());
    // GIF delays are in hundredths of a second, like the Python CLI's
    let delay = image::Delay::from_numer_denom_ms((1000.0 / fps).round() as u32, 1);
    let (mut frames, mut palette) = (Vec::new(), Vec::new());
    for t in media::animation_times(recipe, fps, duration) {
        let res = animator.render(img, t)?;
        palette = res.palette.clone();
        frames.push((io::upscale(&res.image, scale), delay));
    }
    let n = frames.len();
    write_gif(dst, frames)?;
    Ok((n, palette))
}
