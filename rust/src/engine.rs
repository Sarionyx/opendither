//! OpenDither engine: a port of `spec/ALGORITHMS.md`.
//!
//! Every expression follows the spec's evaluation order so results match the JavaScript and
//! Python engines bit for bit. The spec's data files are compiled in, so they cannot drift.
use serde_json::{json, Map, Value};
use std::sync::OnceLock;
use std::time::Instant;

const PALETTES_JSON: &str = include_str!("../../spec/palettes.json");
const LOOKS_JSON: &str = include_str!("../../spec/looks.json");
const FONT_JSON: &str = include_str!("../../spec/ascii-font.json");
const BLUE_NOISE_B64: &str = include_str!("../../spec/blue-noise-64.txt");

pub const MAX_PALETTE: usize = 256;
pub const MAX_PASSES: usize = 8;

pub struct Algorithm {
    pub id: &'static str,
    pub name: &'static str,
    pub group: &'static str,
}

macro_rules! algos {
    ($($id:literal $name:literal $group:literal),* $(,)?) => { &[$(Algorithm { id: $id, name: $name, group: $group }),*] };
}

/// Same ids, names, groups and order as the JS and Python engines.
pub const ALGORITHMS: &[Algorithm] = algos![
    "threshold" "Threshold" "None",
    "floyd-steinberg" "Floyd–Steinberg" "Error diffusion",
    "false-floyd-steinberg" "False Floyd–Steinberg" "Error diffusion",
    "jarvis-judice-ninke" "Jarvis–Judice–Ninke" "Error diffusion",
    "stucki" "Stucki" "Error diffusion",
    "burkes" "Burkes" "Error diffusion",
    "sierra" "Sierra" "Error diffusion",
    "sierra-two-row" "Sierra Two-Row" "Error diffusion",
    "sierra-lite" "Sierra Lite" "Error diffusion",
    "atkinson" "Atkinson" "Error diffusion",
    "stevenson-arce" "Stevenson–Arce" "Error diffusion",
    "fan" "Fan" "Error diffusion",
    "shiau-fan" "Shiau–Fan" "Error diffusion",
    "shiau-fan-2" "Shiau–Fan 2" "Error diffusion",
    "riemersma" "Riemersma (Hilbert)" "Error diffusion",
    "dot-diffusion" "Dot Diffusion (Knuth)" "Error diffusion",
    "simple-2d" "Simple 2D" "Error diffusion",
    "horizontal" "Horizontal (1D)" "Error diffusion",
    "knoll-8" "Knoll Pattern 8×8" "Pattern",
    "bayer-2" "Bayer 2×2" "Ordered",
    "bayer-4" "Bayer 4×4" "Ordered",
    "bayer-8" "Bayer 8×8" "Ordered",
    "bayer-16" "Bayer 16×16" "Ordered",
    "cluster-4" "Clustered Dot 4×4" "Ordered",
    "halftone-8" "Halftone 8×8" "Ordered",
    "lines-h" "Lines Horizontal" "Ordered",
    "lines-v" "Lines Vertical" "Ordered",
    "diagonal" "Diagonal Lines" "Ordered",
    "blue-noise" "Blue Noise" "Ordered",
    "halftone-16" "Halftone 16×16" "Ordered",
    "diamond-8" "Diamonds" "Ordered",
    "square-8" "Squares" "Ordered",
    "cross-8" "Crosses" "Ordered",
    "grid-8" "Grid" "Ordered",
    "crosshatch-8" "Crosshatch" "Ordered",
    "zigzag-8" "Zigzag" "Ordered",
    "spiral-8" "Spiral" "Ordered",
    "bricks-8" "Bricks" "Ordered",
    "rings" "Rings" "Ordered",
    "random" "Random Noise" "Noise",
    "ign" "Interleaved Gradient" "Noise",
    "triangular" "Triangular Noise" "Noise",
    "rgb-noise" "RGB Noise" "Noise",
];

/// Error-diffusion kernels: (divisor, [(dx, dy, weight)]).
pub fn kernel(id: &str) -> Option<(f64, &'static [(i64, i64, i64)])> {
    Some(match id {
        "floyd-steinberg" => (16.0, &[(1, 0, 7), (-1, 1, 3), (0, 1, 5), (1, 1, 1)]),
        "false-floyd-steinberg" => (8.0, &[(1, 0, 3), (0, 1, 3), (1, 1, 2)]),
        "jarvis-judice-ninke" => (48.0, &[(1, 0, 7), (2, 0, 5), (-2, 1, 3), (-1, 1, 5), (0, 1, 7), (1, 1, 5), (2, 1, 3), (-2, 2, 1), (-1, 2, 3), (0, 2, 5), (1, 2, 3), (2, 2, 1)]),
        "stucki" => (42.0, &[(1, 0, 8), (2, 0, 4), (-2, 1, 2), (-1, 1, 4), (0, 1, 8), (1, 1, 4), (2, 1, 2), (-2, 2, 1), (-1, 2, 2), (0, 2, 4), (1, 2, 2), (2, 2, 1)]),
        "burkes" => (32.0, &[(1, 0, 8), (2, 0, 4), (-2, 1, 2), (-1, 1, 4), (0, 1, 8), (1, 1, 4), (2, 1, 2)]),
        "sierra" => (32.0, &[(1, 0, 5), (2, 0, 3), (-2, 1, 2), (-1, 1, 4), (0, 1, 5), (1, 1, 4), (2, 1, 2), (-1, 2, 2), (0, 2, 3), (1, 2, 2)]),
        "sierra-two-row" => (16.0, &[(1, 0, 4), (2, 0, 3), (-2, 1, 1), (-1, 1, 2), (0, 1, 3), (1, 1, 2), (2, 1, 1)]),
        "sierra-lite" => (4.0, &[(1, 0, 2), (-1, 1, 1), (0, 1, 1)]),
        "atkinson" => (8.0, &[(1, 0, 1), (2, 0, 1), (-1, 1, 1), (0, 1, 1), (1, 1, 1), (0, 2, 1)]),
        "stevenson-arce" => (200.0, &[(2, 0, 32), (-3, 1, 12), (-1, 1, 26), (1, 1, 30), (3, 1, 16), (-2, 2, 12), (0, 2, 26), (2, 2, 12), (-3, 3, 5), (-1, 3, 12), (1, 3, 12), (3, 3, 5)]),
        "fan" => (16.0, &[(1, 0, 7), (-2, 1, 1), (-1, 1, 3), (0, 1, 5)]),
        "shiau-fan" => (8.0, &[(1, 0, 4), (-3, 1, 1), (-2, 1, 1), (-1, 1, 2)]),
        "shiau-fan-2" => (16.0, &[(1, 0, 8), (-4, 1, 1), (-3, 1, 1), (-2, 1, 2), (-1, 1, 4)]),
        "simple-2d" => (2.0, &[(1, 0, 1), (0, 1, 1)]),
        "horizontal" => (1.0, &[(1, 0, 1)]),
        _ => return None,
    })
}

// ------------------------------------------------------------------ spec data

pub struct Palette {
    pub id: String,
    pub name: String,
    pub colors: Vec<String>,
}

pub struct Look {
    pub id: String,
    pub name: String,
    pub recipe: Value,
}

pub fn palettes() -> &'static [Palette] {
    static P: OnceLock<Vec<Palette>> = OnceLock::new();
    P.get_or_init(|| {
        let v: Value = serde_json::from_str(PALETTES_JSON).expect("spec/palettes.json");
        v.as_array().unwrap().iter().map(|p| Palette {
            id: p["id"].as_str().unwrap().into(),
            name: p["name"].as_str().unwrap().into(),
            colors: p["colors"].as_array().unwrap().iter().map(|c| c.as_str().unwrap().into()).collect(),
        }).collect()
    })
}

pub fn looks() -> &'static [Look] {
    static L: OnceLock<Vec<Look>> = OnceLock::new();
    L.get_or_init(|| {
        let v: Value = serde_json::from_str(LOOKS_JSON).expect("spec/looks.json");
        v.as_array().unwrap().iter().map(|l| Look {
            id: l["id"].as_str().unwrap().into(),
            name: l["name"].as_str().unwrap().into(),
            recipe: l["recipe"].clone(),
        }).collect()
    })
}

struct Font {
    chars: Vec<char>,
    glyphs: Vec<[u8; 8]>,
}

fn font() -> &'static Font {
    static F: OnceLock<Font> = OnceLock::new();
    F.get_or_init(|| {
        let v: Value = serde_json::from_str(FONT_JSON).expect("spec/ascii-font.json");
        Font {
            chars: v["chars"].as_str().unwrap().chars().collect(),
            glyphs: v["glyphs"].as_array().unwrap().iter().map(|g| {
                let mut rows = [0u8; 8];
                for (i, r) in g.as_array().unwrap().iter().enumerate() {
                    rows[i] = r.as_u64().unwrap() as u8;
                }
                rows
            }).collect(),
        }
    })
}

pub fn find_palette(id: &str) -> Option<&'static Palette> {
    palettes().iter().find(|p| p.id == id)
}

pub fn find_look(id: &str) -> Option<&'static Look> {
    looks().iter().find(|l| l.id == id)
}

// ------------------------------------------------------------------ settings

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorMode {
    Luminance,
    Rgb,
    Original,
}

impl ColorMode {
    pub fn as_str(self) -> &'static str {
        match self {
            ColorMode::Luminance => "luminance",
            ColorMode::Rgb => "rgb",
            ColorMode::Original => "original",
        }
    }
}

/// A normalized recipe (spec §1).
#[derive(Clone, Debug)]
pub struct Settings {
    pub algorithm: String,
    pub strength: f64,
    pub serpentine: bool,
    pub seed: i64,
    pub scale: usize,
    pub brightness: f64,
    pub contrast: f64,
    pub saturation: f64,
    pub gamma: f64,
    pub invert: bool,
    pub color_mode: ColorMode,
    /// Preset id, a color list, or a separated string; kept as given (like the other engines).
    pub palette: Value,
    pub adaptive: usize,
    pub sharpen: f64,
    pub ascii: bool,
    pub then: Vec<Settings>,
}

impl Default for Settings {
    fn default() -> Self {
        normalize(&Value::Null)
    }
}

fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    if v < lo { lo } else if v > hi { hi } else { v }
}

fn num(v: Option<&Value>, d: f64) -> f64 {
    let n = match v {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(d),
        Some(Value::Bool(b)) => if *b { 1.0 } else { 0.0 },
        Some(Value::String(s)) => s.trim().parse::<f64>().unwrap_or(d),
        _ => d,
    };
    if n.is_finite() { n } else { d }
}

fn boolean(v: Option<&Value>, d: bool) -> bool {
    match v {
        None | Some(Value::Null) => d,
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => !matches!(s.trim().to_ascii_lowercase().as_str(), "false" | "0" | "off" | "" | "no"),
        Some(Value::Number(n)) => n.as_f64().map_or(false, |x| x != 0.0),
        Some(_) => true,
    }
}

/// Normalizes any JSON value into settings: unknown keys are ignored, numbers are clamped.
pub fn normalize(v: &Value) -> Settings {
    normalize_inner(v, false)
}

fn normalize_inner(v: &Value, nested: bool) -> Settings {
    let empty = Map::new();
    let mut s = v.as_object().unwrap_or(&empty).clone();
    if let Some(look) = s.get("look").and_then(Value::as_str).and_then(find_look) {
        let mut merged = look.recipe.as_object().cloned().unwrap_or_default();
        for (k, val) in s {
            merged.insert(k, val); // the look is the base, explicit keys win
        }
        s = merged;
    }
    let algo = s.get("algorithm").and_then(Value::as_str).unwrap_or("floyd-steinberg");
    let algorithm = if ALGORITHMS.iter().any(|a| a.id == algo) { algo } else { "floyd-steinberg" };
    let adaptive = clamp(num(s.get("adaptive"), 0.0).trunc(), 0.0, 256.0) as usize;
    let color_mode = match s.get("colorMode").and_then(Value::as_str) {
        Some("rgb") => ColorMode::Rgb,
        Some("original") => ColorMode::Original,
        _ => ColorMode::Luminance,
    };
    let then = match (nested, s.get("then")) {
        (false, Some(Value::Array(list))) => list.iter().take(MAX_PASSES).filter(|p| p.is_object())
            .map(|p| normalize_inner(p, true)).collect(),
        _ => Vec::new(),
    };
    Settings {
        algorithm: algorithm.to_string(),
        strength: clamp(num(s.get("strength"), 1.0), 0.0, 2.0),
        serpentine: boolean(s.get("serpentine"), true),
        seed: num(s.get("seed"), 1.0).trunc() as i64,
        scale: clamp(num(s.get("scale"), 1.0).trunc(), 1.0, 64.0) as usize,
        brightness: clamp(num(s.get("brightness"), 0.0), -100.0, 100.0),
        contrast: clamp(num(s.get("contrast"), 0.0), -100.0, 100.0),
        saturation: clamp(num(s.get("saturation"), 0.0), -100.0, 100.0),
        gamma: clamp(num(s.get("gamma"), 1.0), 0.1, 5.0),
        invert: boolean(s.get("invert"), false),
        color_mode,
        palette: match s.get("palette") {
            Some(p) if !p.is_null() => p.clone(),
            _ => json!("1-bit"),
        },
        adaptive: if adaptive < 2 { 0 } else { adaptive },
        sharpen: clamp(num(s.get("sharpen"), 0.0), 0.0, 100.0),
        ascii: boolean(s.get("ascii"), false),
        then,
    }
}

impl Settings {
    /// The recipe as JSON, with every key (same shape as the other engines' normalized recipes).
    pub fn to_json(&self) -> Value {
        let n = |x: f64| if x.fract() == 0.0 && x.abs() < 1e15 { json!(x as i64) } else { json!(x) };
        let mut m = Map::new();
        m.insert("algorithm".into(), json!(self.algorithm));
        m.insert("strength".into(), n(self.strength));
        m.insert("serpentine".into(), json!(self.serpentine));
        m.insert("seed".into(), json!(self.seed));
        m.insert("scale".into(), json!(self.scale));
        m.insert("brightness".into(), n(self.brightness));
        m.insert("contrast".into(), n(self.contrast));
        m.insert("saturation".into(), n(self.saturation));
        m.insert("gamma".into(), n(self.gamma));
        m.insert("invert".into(), json!(self.invert));
        m.insert("colorMode".into(), json!(self.color_mode.as_str()));
        m.insert("palette".into(), self.palette.clone());
        m.insert("adaptive".into(), json!(self.adaptive));
        m.insert("sharpen".into(), n(self.sharpen));
        m.insert("ascii".into(), json!(self.ascii));
        if !self.then.is_empty() {
            m.insert("then".into(), Value::Array(self.then.iter().map(Settings::to_json).collect()));
        }
        Value::Object(m)
    }
}

// ------------------------------------------------------------------ colors & palettes

pub fn parse_color(c: &Value) -> Result<[u8; 3], String> {
    match c {
        Value::Array(a) => {
            let ch = |i: usize| clamp(a.get(i).and_then(Value::as_f64).unwrap_or(0.0).trunc(), 0.0, 255.0) as u8;
            Ok([ch(0), ch(1), ch(2)])
        }
        Value::String(s) => parse_hex(s),
        _ => Err(format!("OpenDither: invalid color \"{c}\"")),
    }
}

pub fn parse_hex(s: &str) -> Result<[u8; 3], String> {
    let t = s.trim();
    let t = t.strip_prefix('#').unwrap_or(t);
    let full: String = if t.len() == 3 { t.chars().flat_map(|c| [c, c]).collect() } else { t.to_string() };
    if full.len() != 6 || !full.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!("OpenDither: invalid color \"{s}\""));
    }
    let n = u32::from_str_radix(&full, 16).unwrap();
    Ok([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

pub fn to_hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// Preset id, list of colors, or a comma/space separated string of hex colors.
pub fn resolve_palette(p: &Value) -> Result<Vec<[u8; 3]>, String> {
    let list: Vec<Value> = match p {
        Value::String(s) => {
            if let Some(preset) = find_palette(s.trim()) {
                return preset.colors.iter().map(|c| parse_hex(c)).collect();
            }
            s.split(|ch: char| ch.is_whitespace() || ch == ',' || ch == ';').filter(|x| !x.is_empty())
                .map(|x| Value::String(x.into())).collect()
        }
        Value::Array(a) => a.clone(),
        _ => Vec::new(),
    };
    if list.is_empty() {
        return resolve_palette(&json!("1-bit"));
    }
    if list.len() > MAX_PALETTE {
        // recipes can come from anyone: bound the work they can ask for
        return Err(format!("OpenDither: palettes are limited to {MAX_PALETTE} colors"));
    }
    list.iter().map(parse_color).collect()
}

// ------------------------------------------------------------------ matrices & noise

fn bayer(n: usize) -> Vec<Vec<i64>> {
    let mut m = vec![vec![0i64]];
    let mut size = 1;
    while size < n {
        let mut next = vec![vec![0i64; size * 2]; size * 2];
        for y in 0..size {
            for x in 0..size {
                let b = m[y][x] * 4;
                next[y][x] = b;
                next[y][x + size] = b + 2;
                next[y + size][x] = b + 3;
                next[y + size][x + size] = b + 1;
            }
        }
        m = next;
        size *= 2;
    }
    m
}

fn halftone_f(x: i64, y: i64, n: i64) -> i64 {
    let (xx, yy) = (2 * x + 1, 2 * y + 1);
    let dc = (xx - n) * (xx - n) + (yy - n) * (yy - n);
    let dk = (xx * xx).min((2 * n - xx) * (2 * n - xx)) + (yy * yy).min((2 * n - yy) * (2 * n - yy));
    dc.min(dk)
}

fn spiral_f(x: i64, y: i64, n: i64) -> i64 {
    let (u, v) = (2 * x + 1 - n, 2 * y + 1 - n);
    let r = u.abs().max(v.abs());
    let p = if v == -r { u + r } else if u == r { 2 * r + v + r } else if v == r { 4 * r + r - u } else { 6 * r + r - v };
    r * 8 * n + p
}

/// Rank function and size of a generated matrix (spec §8).
fn ranked_def(id: &str) -> Option<(i64, fn(i64, i64, i64) -> i64)> {
    Some(match id {
        "cluster-4" => (4, |x, y, n| { let (a, b) = (2 * x + 1 - n, 2 * y + 1 - n); a * a + b * b }),
        "halftone-8" => (8, halftone_f),
        "halftone-16" => (16, halftone_f),
        "lines-h" => (4, |_, y, n| (2 * y + 1 - n).abs()),
        "lines-v" => (4, |x, _, n| (2 * x + 1 - n).abs()),
        "diagonal" => (8, |x, y, n| (2 * ((x + y) % n) + 1 - n).abs()),
        "diamond-8" => (8, |x, y, n| (2 * x + 1 - n).abs() + (2 * y + 1 - n).abs()),
        "square-8" => (8, |x, y, n| (2 * x + 1 - n).abs().max((2 * y + 1 - n).abs())),
        "grid-8" => (8, |x, y, n| (2 * x + 1 - n).abs().min((2 * y + 1 - n).abs())),
        "cross-8" => (8, |x, y, n| {
            let (a, b) = ((2 * x + 1 - n).abs(), (2 * y + 1 - n).abs());
            a.max(b) + 2 * a.min(b)
        }),
        "crosshatch-8" => (8, |x, y, n| (2 * ((x + y) % n) + 1 - n).abs().min((2 * ((x - y + n) % n) + 1 - n).abs())),
        "zigzag-8" => (8, |x, y, n| { let z = ((x % n) - n / 2).abs(); (2 * ((y + z) % n) + 1 - n).abs() }),
        "spiral-8" => (8, spiral_f),
        "bricks-8" => (8, |x, y, _| {
            let a = (y % 4).min(3 - y % 4);
            let b = (x + 4 * ((y / 4) % 2)) % 8;
            (2 * a).min(b.min(7 - b))
        }),
        _ => return None,
    })
}

/// Threshold matrix `(n, t)` with `t` in raster order, or `None` if `id` is not a matrix.
pub fn get_matrix(id: &str) -> Option<(usize, Vec<f64>)> {
    let bayer_n = match id { "bayer-2" => 2, "bayer-4" => 4, "bayer-8" => 8, "bayer-16" => 16, _ => 0 };
    if bayer_n > 0 {
        let b = bayer(bayer_n);
        let nn = (bayer_n * bayer_n) as f64;
        return Some((bayer_n, b.iter().flatten().map(|&v| (v as f64 + 0.5) / nn).collect()));
    }
    if id == "blue-noise" {
        let bytes = base64_decode(BLUE_NOISE_B64);
        let ranks: Vec<f64> = bytes.chunks(2).map(|c| (c[0] as u16 | (c[1] as u16) << 8) as f64).collect();
        let n = (ranks.len() as f64).sqrt().round() as usize;
        let nn = (n * n) as f64;
        return Some((n, ranks.iter().map(|r| (r + 0.5) / nn).collect()));
    }
    let (n, f) = ranked_def(id)?;
    let b = bayer(n as usize);
    let mut cells: Vec<(i64, i64, usize)> = Vec::with_capacity((n * n) as usize);
    for y in 0..n {
        for x in 0..n {
            cells.push((f(x, y, n), b[y as usize][x as usize], (y * n + x) as usize));
        }
    }
    cells.sort();
    let nn = (n * n) as f64;
    let mut t = vec![0.0; (n * n) as usize];
    for (rank, c) in cells.iter().enumerate() {
        t[c.2] = (rank as f64 + 0.5) / nn;
    }
    Some((n as usize, t))
}

fn base64_decode(s: &str) -> Vec<u8> {
    let val = |c: u8| -> u32 {
        match c {
            b'A'..=b'Z' => (c - b'A') as u32,
            b'a'..=b'z' => (c - b'a' + 26) as u32,
            b'0'..=b'9' => (c - b'0' + 52) as u32,
            b'+' => 62,
            _ => 63,
        }
    };
    let data: Vec<u8> = s.bytes().filter(|c| c.is_ascii_alphanumeric() || *c == b'+' || *c == b'/').collect();
    let mut out = Vec::with_capacity(data.len() * 3 / 4);
    for chunk in data.chunks(4) {
        let mut acc = 0u32;
        for (i, &c) in chunk.iter().enumerate() {
            acc |= val(c) << (18 - 6 * i);
        }
        let bytes = [(acc >> 16) as u8, (acc >> 8) as u8, acc as u8];
        out.extend_from_slice(&bytes[..chunk.len() - 1]);
    }
    out
}

pub fn lowbias32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

fn seed32(seed: i64) -> u32 {
    seed.rem_euclid(1 << 32) as u32
}

fn lum(r: f64, g: f64, b: f64) -> f64 {
    0.299 * r + 0.587 * g + 0.114 * b
}

// ------------------------------------------------------------------ pipeline stages

fn downscale(src: &[u8], w: usize, h: usize, s: usize) -> (Vec<f64>, usize, usize) {
    let (w2, h2) = (w.div_ceil(s), h.div_ceil(s));
    let mut out = vec![0.0; w2 * h2 * 3];
    if s == 1 {
        for i in 0..w * h {
            for c in 0..3 {
                out[i * 3 + c] = src[i * 4 + c] as f64;
            }
        }
        return (out, w2, h2);
    }
    for by in 0..h2 {
        let y1 = ((by + 1) * s).min(h);
        for bx in 0..w2 {
            let x1 = ((bx + 1) * s).min(w);
            let (mut r, mut g, mut b, mut c) = (0.0, 0.0, 0.0, 0.0);
            for y in by * s..y1 {
                for x in bx * s..x1 {
                    let k = (y * w + x) * 4;
                    r += src[k] as f64;
                    g += src[k + 1] as f64;
                    b += src[k + 2] as f64;
                    c += 1.0;
                }
            }
            let o = (by * w2 + bx) * 3;
            out[o] = r / c;
            out[o + 1] = g / c;
            out[o + 2] = b / c;
        }
    }
    (out, w2, h2)
}

fn adjust(buf: &mut [f64], s: &Settings, w: usize, h: usize) {
    let (br, ct, sat, gm, inv) = (s.brightness, s.contrast, s.saturation, s.gamma, s.invert);
    let b_off = br * 2.55;
    let ck = (100.0 + ct) / 100.0;
    let cf = ck * ck;
    let sk = 1.0 + sat / 100.0;
    let ig = 1.0 / gm;
    for px in buf.chunks_mut(3) {
        let (mut r, mut g, mut b) = (px[0], px[1], px[2]);
        if br != 0.0 {
            r = r + b_off;
            g = g + b_off;
            b = b + b_off;
        }
        if ct != 0.0 {
            r = (r - 127.5) * cf + 127.5;
            g = (g - 127.5) * cf + 127.5;
            b = (b - 127.5) * cf + 127.5;
        }
        if sat != 0.0 {
            let l = 0.299 * r + 0.587 * g + 0.114 * b;
            r = l + (r - l) * sk;
            g = l + (g - l) * sk;
            b = l + (b - l) * sk;
        }
        if gm != 1.0 {
            r = 255.0 * (clamp(r, 0.0, 255.0) / 255.0).powf(ig);
            g = 255.0 * (clamp(g, 0.0, 255.0) / 255.0).powf(ig);
            b = 255.0 * (clamp(b, 0.0, 255.0) / 255.0).powf(ig);
        }
        if inv {
            r = 255.0 - r;
            g = 255.0 - g;
            b = 255.0 - b;
        }
        px[0] = clamp(r, 0.0, 255.0);
        px[1] = clamp(g, 0.0, 255.0);
        px[2] = clamp(b, 0.0, 255.0);
    }
    if s.sharpen > 0.0 {
        // unsharp mask, 3x3 box blur with clamped edges (spec §4 step 7)
        let src = buf.to_vec();
        let k = s.sharpen / 50.0;
        for y in 0..h {
            for x in 0..w {
                for c in 0..3 {
                    let mut sum = 0.0;
                    for dy in -1i64..=1 {
                        let yy = (y as i64 + dy).clamp(0, h as i64 - 1) as usize;
                        for dx in -1i64..=1 {
                            let xx = (x as i64 + dx).clamp(0, w as i64 - 1) as usize;
                            sum += src[(yy * w + xx) * 3 + c];
                        }
                    }
                    let o = (y * w + x) * 3 + c;
                    let v = src[o];
                    buf[o] = clamp(v + (v - sum / 9.0) * k, 0.0, 255.0);
                }
            }
        }
    }
}

/// Median-cut palette (spec §5).
pub fn median_cut(buf: &[f64], count: usize, n: usize) -> Vec<[u8; 3]> {
    let stride = if count <= 65536 { 1 } else { count.div_ceil(65536) };
    let mut boxes: Vec<Vec<usize>> = vec![(0..count).step_by(stride).collect()];
    while boxes.len() < n {
        let (mut best, mut best_score, mut best_ch) = (None, 0.0, 0);
        for (bi, bx) in boxes.iter().enumerate() {
            if bx.len() < 2 {
                continue;
            }
            let (mut score, mut ch) = (-1.0, 0);
            for c in 0..3 {
                let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
                for &i in bx {
                    let v = buf[i * 3 + c];
                    if v < lo { lo = v; }
                    if v > hi { hi = v; }
                }
                if hi - lo > score {
                    score = hi - lo;
                    ch = c;
                }
            }
            if score > best_score {
                best_score = score;
                best = Some(bi);
                best_ch = ch;
            }
        }
        let Some(bi) = best else { break };
        let mut target = boxes[bi].clone();
        target.sort_by(|a, b| buf[a * 3 + best_ch].partial_cmp(&buf[b * 3 + best_ch]).unwrap()); // stable
        let m = target.len() / 2;
        let rest = target.split_off(m);
        boxes[bi] = target;
        boxes.push(rest);
    }
    boxes.iter().map(|bx| {
        let mut rgb = [0u8; 3];
        for (c, out) in rgb.iter_mut().enumerate() {
            let mut sum = 0.0;
            for &i in bx {
                sum += buf[i * 3 + c];
            }
            *out = (sum / bx.len() as f64 + 0.5).floor() as u8;
        }
        rgb
    }).collect()
}

fn spread_of(pv: &[f64], k: usize, cc: usize) -> f64 {
    if k < 2 {
        return 0.0;
    }
    let mut total = 0.0;
    for i in 0..k {
        let mut best = f64::INFINITY;
        for j in 0..k {
            if j == i {
                continue;
            }
            let mut d = 0.0;
            for c in 0..cc {
                let dd = pv[i * cc + c] - pv[j * cc + c];
                d += dd * dd;
            }
            if d < best {
                best = d;
            }
        }
        total += best.sqrt();
    }
    let mean = total / k as f64;
    if cc == 3 { mean / 3f64.sqrt() } else { mean }
}

fn nearest(v: &[f64], o: usize, pv: &[f64], k: usize, cc: usize) -> usize {
    let (mut best, mut best_d) = (0, f64::INFINITY);
    for i in 0..k {
        let mut d = 0.0;
        for c in 0..cc {
            let dd = v[o + c] - pv[i * cc + c];
            d += dd * dd;
        }
        if d < best_d {
            best_d = d;
            best = i;
        }
    }
    best
}

struct Job<'a> {
    w: usize,
    h: usize,
    cc: usize,
    pv: &'a [f64],
    k: usize,
}

fn error_diffuse(buf: &mut [f64], j: &Job, kern: (f64, &[(i64, i64, i64)]), serpentine: bool, strength: f64, out: &mut [u16]) {
    let (div, ent) = kern;
    let cf: Vec<f64> = ent.iter().map(|e| e.2 as f64 / div).collect();
    let mut e = vec![0.0; j.cc];
    for y in 0..j.h {
        let rev = serpentine && y % 2 == 1;
        for i in 0..j.w {
            let x = if rev { j.w - 1 - i } else { i };
            let o = (y * j.w + x) * j.cc;
            let p = nearest(buf, o, j.pv, j.k, j.cc);
            out[y * j.w + x] = p as u16;
            for c in 0..j.cc {
                e[c] = (buf[o + c] - j.pv[p * j.cc + c]) * strength;
            }
            for (q, &(dx, dy, _)) in ent.iter().enumerate() {
                let nx = x as i64 + if rev { -dx } else { dx };
                let ny = y as i64 + dy;
                if nx < 0 || nx >= j.w as i64 || ny >= j.h as i64 {
                    continue;
                }
                let no = (ny as usize * j.w + nx as usize) * j.cc;
                for c in 0..j.cc {
                    buf[no + c] += e[c] * cf[q];
                }
            }
        }
    }
}

fn riemersma(buf: &[f64], j: &Job, strength: f64, out: &mut [u16]) {
    let mut n = 1usize;
    while n < j.w || n < j.h {
        n *= 2;
    }
    let rw: Vec<f64> = (0..16).map(|i| (i as f64 + 1.0) / 136.0).collect();
    let mut q = vec![0.0; 16 * j.cc];
    let mut v = vec![0.0; j.cc];
    let mut head = 0usize;
    for d in 0..n * n {
        let (mut x, mut y, mut t, mut s) = (0usize, 0usize, d, 1usize);
        while s < n {
            let rx = 1 & (t >> 1);
            let ry = 1 & (t ^ rx);
            if ry == 0 {
                if rx == 1 {
                    x = s - 1 - x;
                    y = s - 1 - y;
                }
                std::mem::swap(&mut x, &mut y);
            }
            x += s * rx;
            y += s * ry;
            t >>= 2;
            s <<= 1;
        }
        if x >= j.w || y >= j.h {
            continue;
        }
        let o = (y * j.w + x) * j.cc;
        for c in 0..j.cc {
            let mut acc = 0.0;
            for (i, wgt) in rw.iter().enumerate() {
                acc += wgt * q[((head + i) % 16) * j.cc + c];
            }
            v[c] = buf[o + c] + acc;
        }
        let p = nearest(&v, 0, j.pv, j.k, j.cc);
        out[y * j.w + x] = p as u16;
        for c in 0..j.cc {
            q[head * j.cc + c] = (v[c] - j.pv[p * j.cc + c]) * strength;
        }
        head = (head + 1) % 16;
    }
}

const DOT_CLASS: [usize; 64] = [
    34, 48, 40, 32, 29, 15, 23, 31, 42, 58, 56, 53, 21, 5, 7, 10, 50, 62, 61, 45, 13, 1, 2, 18,
    38, 46, 54, 37, 25, 17, 9, 26, 28, 14, 22, 30, 35, 49, 41, 33, 20, 4, 6, 11, 43, 59, 57, 52,
    12, 0, 3, 19, 51, 63, 60, 44, 24, 16, 8, 27, 39, 47, 55, 36,
];
const DOT_NEIGHBOURS: [(i64, i64, f64); 8] = [(-1, -1, 1.0), (0, -1, 2.0), (1, -1, 1.0), (-1, 0, 2.0), (1, 0, 2.0), (-1, 1, 1.0), (0, 1, 2.0), (1, 1, 1.0)];

fn dot_diffuse(buf: &mut [f64], j: &Job, strength: f64, out: &mut [u16]) {
    let mut e = vec![0.0; j.cc];
    let (w, h) = (j.w as i64, j.h as i64);
    let eligible = |nx: i64, ny: i64, cls: usize| {
        nx >= 0 && nx < w && ny >= 0 && ny < h && DOT_CLASS[(ny % 8) as usize * 8 + (nx % 8) as usize] > cls
    };
    for cls in 0..64 {
        let pos = DOT_CLASS.iter().position(|&c| c == cls).unwrap();
        let (cx, cy) = (pos % 8, pos / 8);
        for y in (cy..j.h).step_by(8) {
            for x in (cx..j.w).step_by(8) {
                let o = (y * j.w + x) * j.cc;
                let p = nearest(buf, o, j.pv, j.k, j.cc);
                out[y * j.w + x] = p as u16;
                for c in 0..j.cc {
                    e[c] = (buf[o + c] - j.pv[p * j.cc + c]) * strength;
                }
                let mut wsum = 0.0;
                for &(dx, dy, wt) in &DOT_NEIGHBOURS {
                    if eligible(x as i64 + dx, y as i64 + dy, cls) {
                        wsum += wt;
                    }
                }
                if wsum == 0.0 {
                    continue;
                }
                for &(dx, dy, wt) in &DOT_NEIGHBOURS {
                    let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                    if !eligible(nx, ny, cls) {
                        continue;
                    }
                    let no = (ny as usize * j.w + nx as usize) * j.cc;
                    let co = wt / wsum;
                    for c in 0..j.cc {
                        buf[no + c] += e[c] * co;
                    }
                }
            }
        }
    }
}

fn knoll(buf: &[f64], j: &Job, strength: f64, out: &mut [u16]) {
    const N: usize = 16;
    let b8 = bayer(8);
    let lum_p: Vec<f64> = (0..j.k).map(|i| if j.cc == 1 { j.pv[i] } else { lum(j.pv[i * 3], j.pv[i * 3 + 1], j.pv[i * 3 + 2]) }).collect();
    let mut err = vec![0.0; j.cc];
    let mut att = vec![0.0; j.cc];
    let mut cand = [0usize; N];
    for y in 0..j.h {
        for x in 0..j.w {
            let o = (y * j.w + x) * j.cc;
            err.iter_mut().for_each(|e| *e = 0.0);
            for slot in cand.iter_mut() {
                for c in 0..j.cc {
                    att[c] = buf[o + c] + err[c] * strength;
                }
                let p = nearest(&att, 0, j.pv, j.k, j.cc);
                *slot = p;
                for c in 0..j.cc {
                    err[c] = err[c] + (buf[o + c] - j.pv[p * j.cc + c]);
                }
            }
            cand.sort_by(|a, b| lum_p[*a].partial_cmp(&lum_p[*b]).unwrap()); // stable
            out[y * j.w + x] = cand[(b8[y % 8][x % 8] as usize * N) / 64] as u16;
        }
    }
}

fn threshold_dither(buf: &[f64], j: &Job, s: &Settings, out: &mut [u16]) {
    let algo = s.algorithm.as_str();
    let spread = spread_of(j.pv, j.k, j.cc);
    let mat = get_matrix(algo);
    let seed = seed32(s.seed);
    let seed_hash = lowbias32(seed);
    let seed_hash2 = lowbias32(seed ^ 0x9E37_79B9);
    let chan_hash: Vec<u32> = (0..j.cc).map(|c| lowbias32(seed32(s.seed + c as i64))).collect();
    let (cx, cy) = ((j.w as f64 - 1.0) / 2.0, (j.h as f64 - 1.0) / 2.0);
    let mut v = vec![0.0; j.cc];
    for y in 0..j.h {
        let row_hash = lowbias32(seed_hash ^ y as u32);
        for x in 0..j.w {
            let t = if let Some((n, m)) = &mat {
                m[(y % n) * n + (x % n)]
            } else {
                match algo {
                    "random" => lowbias32(row_hash ^ x as u32) as f64 / 4294967296.0,
                    "ign" => {
                        let f = 0.06711056 * x as f64 + 0.00583715 * y as f64;
                        let f = 52.9829189 * (f - f.floor());
                        f - f.floor()
                    }
                    "rings" => {
                        let (dx, dy) = (x as f64 - cx, y as f64 - cy);
                        let f = (dx * dx + dy * dy).sqrt() / 8.0;
                        f - f.floor()
                    }
                    "triangular" => {
                        let u1 = lowbias32(row_hash ^ x as u32) as f64 / 4294967296.0;
                        let u2 = lowbias32(lowbias32(seed_hash2 ^ y as u32) ^ x as u32) as f64 / 4294967296.0;
                        (u1 + u2) * 0.5
                    }
                    _ => 0.5,
                }
            };
            let mut off = if algo == "threshold" { 0.0 } else { (t - 0.5) * s.strength * spread };
            let o = (y * j.w + x) * j.cc;
            for c in 0..j.cc {
                if algo == "rgb-noise" {
                    // one independent threshold per channel (spec §8)
                    let tc = lowbias32(lowbias32(chan_hash[c] ^ y as u32) ^ x as u32) as f64 / 4294967296.0;
                    off = (tc - 0.5) * s.strength * spread;
                }
                v[c] = buf[o + c] + off;
            }
            out[y * j.w + x] = nearest(&v, 0, j.pv, j.k, j.cc) as u16;
        }
    }
}

fn run_algorithm(work: &mut [f64], j: &Job, s: &Settings, idx: &mut [u16]) {
    match s.algorithm.as_str() {
        a if kernel(a).is_some() => error_diffuse(work, j, kernel(a).unwrap(), s.serpentine, s.strength, idx),
        "riemersma" => riemersma(work, j, s.strength, idx),
        "dot-diffusion" => dot_diffuse(work, j, s.strength, idx),
        "knoll-8" => knoll(work, j, s.strength, idx),
        _ => threshold_dither(work, j, s, idx),
    }
}

fn round255(v: f64) -> u8 {
    (v + 0.5).floor() as u8
}

// ------------------------------------------------------------------ public API

/// An RGBA image.
#[derive(Clone)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

pub struct DitherResult {
    pub image: Image,
    /// Hex colors of the last pass's palette (empty for `original` colors).
    pub palette: Vec<String>,
    /// ASCII art text when the last pass used `ascii`.
    pub text: Option<String>,
    pub settings: Settings,
    pub ms: f64,
}

fn one_pass(img: &Image, s: &Settings) -> Result<(Image, Vec<[u8; 3]>, Option<String>), String> {
    let (w, h, src) = (img.width, img.height, &img.data);
    let sc = s.scale;
    let cell = if s.ascii { 8 * sc } else { sc };
    let (mut buf, w2, h2) = downscale(src, w, h, cell);
    let n = w2 * h2;
    adjust(&mut buf, s, w2, h2);
    let original = s.color_mode == ColorMode::Original;
    let pal = if original { Vec::new() } else if s.adaptive >= 2 { median_cut(&buf, n, s.adaptive) } else { resolve_palette(&s.palette)? };
    let k = pal.len();
    let mut idx = vec![0u16; n];
    let mut out = vec![0u8; w * h * 4];
    let mut text = None;
    let lumf = |b: &[f64], i: usize| lum(b[i * 3], b[i * 3 + 1], b[i * 3 + 2]);

    if s.ascii {
        // spec §10: dither cell luminance against 10 glyph levels
        let levels: Vec<f64> = (0..10).map(|i| 255.0 * i as f64 / 9.0).collect();
        let mut work: Vec<f64> = (0..n).map(|i| lumf(&buf, i)).collect();
        run_algorithm(&mut work, &Job { w: w2, h: h2, cc: 1, pv: &levels, k: 10 }, s, &mut idx);
        let lums: Vec<f64> = pal.iter().map(|p| lum(p[0] as f64, p[1] as f64, p[2] as f64)).collect();
        let (mut lo, mut hi) = (0, 0);
        for i in 1..k {
            if lums[i] < lums[lo] { lo = i; }
            if lums[i] > lums[hi] { hi = i; }
        }
        let bg = if original { [0, 0, 0] } else { pal[lo] };
        let prgb: Vec<f64> = pal.iter().flat_map(|p| p.map(|v| v as f64)).collect();
        let fg: Vec<[u8; 3]> = (0..n).map(|i| match s.color_mode {
            ColorMode::Original => [round255(buf[i * 3]), round255(buf[i * 3 + 1]), round255(buf[i * 3 + 2])],
            ColorMode::Rgb => pal[nearest(&buf, i * 3, &prgb, k, 3)],
            ColorMode::Luminance => pal[hi],
        }).collect();
        let glyphs = &font().glyphs;
        for y in 0..h {
            let (cy, gy) = (y / cell, (y % cell) / sc);
            for x in 0..w {
                let ci = cy * w2 + x / cell;
                let gx = (x % cell) / sc;
                let on = (glyphs[idx[ci] as usize][gy] >> (7 - gx)) & 1 == 1;
                let c = if on { fg[ci] } else { bg };
                let jj = (y * w + x) * 4;
                out[jj..jj + 3].copy_from_slice(&c);
                out[jj + 3] = src[jj + 3];
            }
        }
        let chars = &font().chars;
        text = Some(idx.chunks(w2).map(|row| row.iter().map(|&i| chars[i as usize]).collect::<String>()).collect::<Vec<_>>().join("\n"));
    } else if original {
        // spec §9: pixelate in the image's own colors
        for y in 0..h {
            for x in 0..w {
                let b0 = ((y / sc) * w2 + x / sc) * 3;
                let jj = (y * w + x) * 4;
                out[jj] = round255(buf[b0]);
                out[jj + 1] = round255(buf[b0 + 1]);
                out[jj + 2] = round255(buf[b0 + 2]);
                out[jj + 3] = src[jj + 3];
            }
        }
    } else {
        let (cc, pv, mut work) = if s.color_mode == ColorMode::Luminance {
            let pv: Vec<f64> = pal.iter().map(|p| lum(p[0] as f64, p[1] as f64, p[2] as f64)).collect();
            (1, pv, (0..n).map(|i| lumf(&buf, i)).collect::<Vec<f64>>())
        } else {
            (3, pal.iter().flat_map(|p| p.map(|v| v as f64)).collect(), buf.clone())
        };
        run_algorithm(&mut work, &Job { w: w2, h: h2, cc, pv: &pv, k }, s, &mut idx);
        for y in 0..h {
            let row = (y / sc) * w2;
            for x in 0..w {
                let p = pal[idx[row + x / sc] as usize];
                let jj = (y * w + x) * 4;
                out[jj..jj + 3].copy_from_slice(&p);
                out[jj + 3] = src[jj + 3];
            }
        }
    }
    Ok((Image { width: w, height: h, data: out }, pal, text))
}

/// Dither an RGBA image with a recipe (any JSON value; see spec §1).
pub fn dither(img: &Image, recipe: &Value) -> Result<DitherResult, String> {
    let t0 = Instant::now();
    let s = normalize(recipe);
    if img.width == 0 || img.height == 0 || img.data.len() < img.width * img.height * 4 {
        return Err("OpenDither: expected RGBA image data".into());
    }
    let (mut image, mut pal, mut text) = one_pass(img, &s)?;
    for p in &s.then {
        // layered recipes (spec §11)
        (image, pal, text) = one_pass(&image, p)?;
    }
    Ok(DitherResult {
        image,
        palette: pal.into_iter().map(to_hex).collect(),
        text,
        settings: s,
        ms: t0.elapsed().as_secs_f64() * 1000.0,
    })
}
