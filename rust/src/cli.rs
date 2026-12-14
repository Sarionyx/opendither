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
      --list            list algorithms, looks and palettes
      --version         show the version

Video (needs FFmpeg; without it, a video command says how to install it): .mp4 .mov .m4v .webm
.mkv .avi inputs become .mp4 (or --format webm/gif), keeping their sound.
      --max-size N      limit the long side of video frames
      --react D         animate a setting: media = the video's sound, pulse = a beat
      --react-target T  setting moved by --react: scale, strength, brightness, contrast, gamma, lowpoly,
                        seed or invert (default scale)
      --amount X        how far --react moves it, 0-1 (default 0.6)
      --bpm X           tempo of --react pulse (default 120)
      --boil            new seed every frame (noise and glitch styles shimmer)

Animated GIFs keep every frame when the output is .gif.";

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
            "--boil" => anim.boil = true,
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
    for f in &files {
        if media::is_video(f) {
            let ext = format.clone().unwrap_or_else(|| "mp4".into());
            let stem = f.file_stem().and_then(|s| s.to_str()).unwrap_or("video");
            let dst = match (&out_dir, &output) {
                (None, Some(o)) => PathBuf::from(o),
                (None, None) => f.with_file_name(format!("{stem}-dithered.{}", ext.trim_start_matches('.'))),
                (Some(d), _) => d.join(format!("{stem}-dithered.{}", ext.trim_start_matches('.'))),
            };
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
        let done = if animated && dst.extension().map_or(false, |e| e.eq_ignore_ascii_case("gif")) {
            dither_gif(f, &dst, &recipe, export_scale).map(|(n, ms)| format!("{n} frames, {ms:.0} ms"))
        } else {
            io::load(f).and_then(|img| engine::dither(&img, &recipe)).and_then(|res: DitherResult| {
                io::save(&res, &dst, export_scale)?;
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
    Ok(if failed > 0 { 1 } else { 0 })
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

/// Dithers every frame of an animated GIF, keeping frame delays and looping.
fn dither_gif(src: &Path, dst: &Path, recipe: &Value, scale: usize) -> Result<(usize, f64), String> {
    use image::{codecs::gif::{GifDecoder, GifEncoder, Repeat}, AnimationDecoder, Frame};
    let file = std::fs::File::open(src).map_err(|e| e.to_string())?;
    let frames = GifDecoder::new(std::io::BufReader::new(file)).map_err(|e| e.to_string())?
        .into_frames().collect_frames().map_err(|e| e.to_string())?;
    let mut out = Vec::with_capacity(frames.len());
    let mut total = 0.0;
    for fr in frames {
        let delay = fr.delay();
        let buf = fr.into_buffer();
        if buf.width() as u64 * buf.height() as u64 > io::MAX_PIXELS {
            return Err("frame is too large".into());
        }
        let img = engine::Image { width: buf.width() as usize, height: buf.height() as usize, data: buf.into_raw() };
        let res = engine::dither(&img, recipe)?;
        total += res.ms;
        let big = io::upscale(&res.image, scale);
        let rgba = image::RgbaImage::from_raw(big.width as u32, big.height as u32, big.data).ok_or("bad frame")?;
        out.push(Frame::from_parts(rgba, 0, 0, delay));
    }
    let n = out.len();
    let file = std::fs::File::create(dst).map_err(|e| e.to_string())?;
    let mut enc = GifEncoder::new(std::io::BufWriter::new(file));
    enc.set_repeat(Repeat::Infinite).map_err(|e| e.to_string())?;
    enc.encode_frames(out).map_err(|e| e.to_string())?;
    Ok((n, total))
}
