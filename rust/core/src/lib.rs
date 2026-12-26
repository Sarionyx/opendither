//! OpenDither core engine: a port of `spec/ALGORITHMS.md`, with no I/O and one dependency
//! (serde_json). The apps, CLI and MCP server are in the `opendither` crate.
//!
//! Every expression follows the spec's evaluation order so results match the JavaScript and
//! Python engines bit for bit. The spec's data files are compiled in, so they cannot drift.
use serde_json::{json, Map, Value};
use std::sync::OnceLock;
use std::time::Instant;

mod sound;
pub use sound::{apply_audio, audio_effects, AudioEffect};

const PALETTES_JSON: &str = include_str!("../../../spec/palettes.json");
const LOOKS_JSON: &str = include_str!("../../../spec/looks.json");
const FONT_JSON: &str = include_str!("../../../spec/ascii-font.json");
const BLUE_NOISE_B64: &str = include_str!("../../../spec/blue-noise-64.txt");

pub const MAX_PALETTE: usize = 256;
pub const MAX_PASSES: usize = 8;
pub const MAX_LAYERS: usize = 8;
pub const DEFAULT_RAMP: &str = " .:-=+*#%@";

pub struct Algorithm {
    pub id: &'static str,
    pub name: &'static str,
    pub group: &'static str,
}

/// Every algorithm, in the order of spec/algorithms.json (generated at build time by build.rs).
pub const ALGORITHMS: &[Algorithm] = include!(concat!(env!("OUT_DIR"), "/algorithms.rs"));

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
        "vertical" => (1.0, &[(0, 1, 1)]),
        "diagonal-1d" => (1.0, &[(1, 1, 1)]),
        "wide-fan" => (32.0, &[(1, 0, 10), (2, 0, 4), (-3, 1, 2), (-2, 1, 3), (-1, 1, 5), (0, 1, 6), (1, 1, 2)]),
        "cross-diffusion" => (4.0, &[(1, 0, 1), (2, 0, 1), (0, 1, 1), (0, 2, 1)]),
        "rain" => (8.0, &[(0, 1, 4), (0, 2, 2), (0, 3, 1), (1, 1, 1)]),
        "streaks" => (8.0, &[(1, 0, 3), (2, 0, 2), (3, 0, 1), (4, 0, 1), (0, 1, 1)]),
        "crisscross" => (4.0, &[(-2, 1, 1), (-1, 1, 1), (1, 1, 1), (2, 1, 1)]),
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
    /// glyphs for printable ASCII 32-126, in code order
    glyphs: Vec<[u8; 8]>,
}

fn font() -> &'static Font {
    static F: OnceLock<Font> = OnceLock::new();
    F.get_or_init(|| {
        let v: Value = serde_json::from_str(FONT_JSON).expect("spec/ascii-font.json");
        Font {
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
    /// ASCII ramp, lightest first (printable ASCII only, 2-64 characters)
    pub chars: String,
    pub lowpoly: usize,
    pub then: Vec<Settings>,
    pub layers: Vec<Layer>,
    /// spec §14.1, sorted by time
    pub keyframes: Vec<Keyframe>,
    /// `loop`: repeat the keyframes
    pub looped: bool,
    /// sound effects that are on and their amounts, in the order they apply (spec §16)
    pub audio: Vec<(String, f64)>,
}

/// A keyframe (spec §14.1): the recipe values `set` at `time` seconds.
#[derive(Clone, Debug)]
pub struct Keyframe {
    pub time: f64,
    pub ease: String,
    /// normalized values of the moving and switching keys it sets
    pub set: Map<String, Value>,
}

pub const MAX_KEYFRAMES: usize = 64;
/// 2^53: every engine stores it exactly
const MAX_SEED: f64 = 9007199254740992.0;
pub const MOVING: [&str; 9] = ["strength", "seed", "scale", "brightness", "contrast", "saturation", "gamma", "sharpen", "lowpoly"];
pub const SWITCHING: [&str; 7] = ["algorithm", "colorMode", "palette", "invert", "ascii", "chars", "serpentine"];
pub const EASES: [&str; 5] = ["linear", "ease-in", "ease-out", "ease-in-out", "step"];

/// The lowest and highest value of a moving key.
pub fn range_of(key: &str) -> Option<(f64, f64)> {
    Some(match key {
        "seed" => (-MAX_SEED, MAX_SEED),
        "strength" => (0.0, 2.0),
        "scale" => (1.0, 64.0),
        "brightness" | "contrast" | "saturation" => (-100.0, 100.0),
        "gamma" => (0.1, 5.0),
        "sharpen" => (0.0, 100.0),
        "lowpoly" => (0.0, 64.0),
        _ => return None,
    })
}

/// A number as JSON, written as an integer when it is one (like the other engines).
fn jnum(x: f64) -> Value {
    if x.fract() == 0.0 && x.abs() < 1e15 { json!(x as i64) } else { json!(x) }
}

fn normalize_keyframe(v: &Value) -> Keyframe {
    let empty = Map::new();
    let set = v.get("set").and_then(Value::as_object).unwrap_or(&empty);
    let mut o = Map::new();
    for key in MOVING {
        if let Some(x) = set.get(key) {
            let n = num(Some(x), f64::NAN);
            if !n.is_nan() {
                o.insert(key.into(), jnum(range_of(key).map_or(n, |(lo, hi)| clamp(n, lo, hi))));
            }
        }
    }
    for key in SWITCHING {
        if let Some(x) = set.get(key) {
            let one = normalize_inner(&json!({ key: x }), true).to_json();
            o.insert(key.into(), one[key].clone());
        }
    }
    let ease = v.get("ease").and_then(Value::as_str).filter(|e| EASES.contains(e)).unwrap_or("linear");
    Keyframe { time: clamp(num(v.get("time"), 0.0), 0.0, 3600.0), ease: ease.into(), set: o }
}

fn ease(e: &str, p: f64) -> f64 {
    match e {
        "ease-in" => p * p,
        "ease-out" => p * (2.0 - p),
        "ease-in-out" => if p < 0.5 { 2.0 * p * p } else { 1.0 - 2.0 * (1.0 - p) * (1.0 - p) },
        "step" => 0.0,
        _ => p,
    }
}

/// The normalized recipe at `t` seconds: its keyframes applied (spec §14.1).
pub fn recipe_at(recipe: &Value, t: f64) -> Settings {
    let n = normalize(recipe);
    let Some(last) = n.keyframes.last() else { return n };
    let mut t = t.max(0.0); // NaN gives 0 too
    if n.looped && last.time > 0.0 {
        t = if (t / last.time).is_finite() { t - last.time * (t / last.time).floor() } else { 0.0 };
    }
    let mut j = n.to_json();
    let mut changes = Vec::new();
    for key in MOVING.iter().chain(SWITCHING.iter()) {
        let mut pts: Vec<(f64, &Value, &str)> = vec![(0.0, &j[*key], "linear")];
        for k in &n.keyframes {
            if let Some(v) = k.set.get(*key) {
                pts.push((k.time, v, &k.ease));
            }
        }
        if pts.len() == 1 {
            continue;
        }
        let mut i = 0;
        while i + 1 < pts.len() && pts[i + 1].0 <= t {
            i += 1;
        }
        let value = if i == pts.len() - 1 || SWITCHING.contains(key) {
            pts[i].1.clone()
        } else {
            let a = pts[i].1.as_f64().unwrap_or(0.0);
            let (tj, b, e) = pts[i + 1];
            let b = b.as_f64().unwrap_or(0.0);
            let p = (t - pts[i].0) / (tj - pts[i].0);
            json!(a + (b - a) * ease(e, p))
        };
        changes.push((*key, value));
    }
    let m = j.as_object_mut().unwrap();
    for (k, v) in changes {
        m.insert(k.into(), v);
    }
    m.insert("keyframes".into(), json!([]));
    m.insert("loop".into(), json!(false));
    normalize(&j)
}

/// The last keyframe's time, in seconds (0 without keyframes).
pub fn duration(recipe: &Value) -> f64 {
    normalize(recipe).keyframes.last().map_or(0.0, |k| k.time)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Select {
    Luminance,
    Edge,
    Hue,
    Group,
}

impl Select {
    pub fn as_str(self) -> &'static str {
        match self {
            Select::Luminance => "luminance",
            Select::Edge => "edge",
            Select::Hue => "hue",
            Select::Group => "group",
        }
    }
}

/// A layer (spec §13): cells picked by `select` are restyled with `recipe`.
#[derive(Clone, Debug)]
pub struct Layer {
    pub select: Select,
    pub min: f64,
    pub max: f64,
    pub groups: usize,
    pub group: usize,
    /// fixed group colors, lower-case "#rrggbb" (spec §13)
    pub colors: Vec<String>,
    pub recipe: Settings,
}

/// "#rrggbb" or "#rgb" (the "#" optional, spaces trimmed) as lower-case "#rrggbb".
fn hex_color(v: &Value) -> Option<String> {
    let s = trim_spaces(v.as_str()?);
    let s = s.strip_prefix('#').unwrap_or(s);
    let hex = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_hexdigit());
    let full = if hex(s, 3) { s.chars().flat_map(|c| [c, c]).collect() } else { s.to_string() };
    hex(&full, 6).then(|| format!("#{}", full.to_ascii_lowercase()))
}

fn normalize_layer(v: &Value) -> Layer {
    let select = match v.get("select").and_then(Value::as_str) {
        Some("edge") => Select::Edge,
        Some("hue") => Select::Hue,
        Some("group") => Select::Group,
        _ => Select::Luminance,
    };
    let top = if select == Select::Hue { 360.0 } else { 255.0 };
    let colors: Vec<String> = match v.get("colors") {
        Some(Value::Array(list)) => list.iter().filter_map(hex_color).take(16).collect(),
        _ => Vec::new(),
    };
    let groups = if colors.is_empty() { clamp(num(v.get("groups"), 4.0).trunc(), 2.0, 16.0) as usize } else { colors.len() };
    Layer {
        colors,
        select,
        min: clamp(num(v.get("min"), 0.0), 0.0, top),
        max: clamp(num(v.get("max"), top), 0.0, top),
        groups,
        group: clamp(num(v.get("group"), 0.0).trunc(), 0.0, groups as f64 - 1.0) as usize,
        recipe: normalize_inner(v.get("recipe").filter(|r| r.is_object()).unwrap_or(&Value::Null), true),
    }
}

impl Default for Settings {
    fn default() -> Self {
        normalize(&Value::Null)
    }
}

fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    if v < lo { lo } else if v > hi { hi } else { v }
}

// Reading values of the wrong type (spec §1).
fn trim_spaces(s: &str) -> &str {
    s.trim_matches(|c| matches!(c, ' ' | '\t' | '\r' | '\n'))
}

/// `[+-]D[.D][(e|E)[+-]D]` or `[+-].D[(e|E)[+-]D]`, D being one or more ASCII digits.
fn is_decimal(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = usize::from(matches!(b.first(), Some(b'+' | b'-')));
    let digits = |i: &mut usize| {
        let start = *i;
        while *i < b.len() && b[*i].is_ascii_digit() {
            *i += 1;
        }
        *i > start
    };
    let int = digits(&mut i);
    if i < b.len() && b[i] == b'.' {
        i += 1;
        if !digits(&mut i) {
            return false;
        }
    } else if !int {
        return false;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        i += 1;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            i += 1;
        }
        if !digits(&mut i) {
            return false;
        }
    }
    i == b.len()
}

fn num(v: Option<&Value>, d: f64) -> f64 {
    let n = match v {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(d),
        Some(Value::Bool(b)) => if *b { 1.0 } else { 0.0 },
        Some(Value::String(s)) if is_decimal(trim_spaces(s)) => trim_spaces(s).parse::<f64>().unwrap_or(d),
        _ => d,
    };
    if n.is_finite() { n } else { d }
}

fn boolean(v: Option<&Value>, d: bool) -> bool {
    match v {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => !matches!(trim_spaces(s).to_ascii_lowercase().as_str(), "false" | "0" | "off" | "" | "no"),
        Some(Value::Number(n)) => n.as_f64().map_or(true, |x| x != 0.0),
        _ => d,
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
    let layers = match (nested, s.get("layers")) {
        (false, Some(Value::Array(list))) => list.iter().take(MAX_LAYERS).filter(|p| p.is_object()).map(normalize_layer).collect(),
        _ => Vec::new(),
    };
    let chars: String = match s.get("chars") {
        Some(Value::String(c)) => c.chars().filter(|ch| (' '..='~').contains(ch)).take(64).collect(),
        _ => String::new(),
    };
    let lowpoly = clamp(num(s.get("lowpoly"), 0.0).trunc(), 0.0, 64.0) as usize;
    let mut keyframes: Vec<Keyframe> = match (nested, s.get("keyframes")) {
        (false, Some(Value::Array(list))) => list.iter().take(MAX_KEYFRAMES).filter(|k| k.is_object()).map(normalize_keyframe).collect(),
        _ => Vec::new(),
    };
    keyframes.sort_by(|a, b| a.time.total_cmp(&b.time)); // stable
    Settings {
        keyframes,
        looped: !nested && boolean(s.get("loop"), false),
        audio: if nested { Vec::new() } else { sound::normalize(s.get("audio")) },
        algorithm: algorithm.to_string(),
        strength: clamp(num(s.get("strength"), 1.0), 0.0, 2.0),
        serpentine: boolean(s.get("serpentine"), true),
        seed: clamp(num(s.get("seed"), 1.0).trunc(), -MAX_SEED, MAX_SEED) as i64,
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
        chars: if chars.len() >= 2 { chars } else { DEFAULT_RAMP.into() },
        lowpoly: if lowpoly < 2 { 0 } else { lowpoly },
        then,
        layers,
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
        m.insert("chars".into(), json!(self.chars));
        m.insert("lowpoly".into(), json!(self.lowpoly));
        m.insert("then".into(), Value::Array(self.then.iter().map(Settings::to_json).collect()));
        m.insert("layers".into(), Value::Array(self.layers.iter().map(|l| json!({
            "select": l.select.as_str(), "min": n(l.min), "max": n(l.max),
            "groups": l.groups, "group": l.group, "colors": l.colors, "recipe": l.recipe.to_json(),
        })).collect()));
        m.insert("keyframes".into(), Value::Array(self.keyframes.iter().map(|k| json!({
            "time": n(k.time), "ease": k.ease, "set": k.set,
        })).collect()));
        m.insert("loop".into(), json!(self.looped));
        m.insert("audio".into(), Value::Object(self.audio.iter().map(|(id, v)| (id.clone(), n(*v))).collect()));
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
        "cluster-8" => (8, |x, y, n| { let (a, b) = (2 * x + 1 - n, 2 * y + 1 - n); a * a + b * b }),
        "lines-h-8" => (8, |_, y, n| (2 * y + 1 - n).abs()),
        "lines-v-8" => (8, |x, _, n| (2 * x + 1 - n).abs()),
        "anti-diagonal" => (8, |x, y, n| (2 * ((x - y + n) % n) + 1 - n).abs()),
        "dots-offset-8" => (8, |x, y, _| {
            const CENTRES: [(i64, i64); 6] = [(8, 4), (0, 12), (16, 12), (8, 20), (0, -4), (16, -4)];
            CENTRES.iter().map(|&(cx, cy)| (2 * x + 1 - cx).pow(2) + (2 * y + 1 - cy).pow(2)).min().unwrap()
        }),
        "donut-8" => (8, |x, y, n| ((2 * x + 1 - n).pow(2) + (2 * y + 1 - n).pow(2) - 32).abs()),
        "star-8" => (8, |x, y, n| {
            let (a, b) = ((2 * x + 1 - n).abs(), (2 * y + 1 - n).abs());
            4 * a.min(b).min((a - b).abs()) + a.max(b)
        }),
        "triangle-8" => (8, |x, y, n| { let (u, v) = (2 * x + 1 - n, 2 * y + 1 - n); (2 * u.abs() + v).max(-2 * v) }),
        "weave-8" => (8, |x, y, _| if (x / 4 + y / 4) % 2 == 0 { (2 * (y % 4) + 1 - 4).abs() } else { (2 * (x % 4) + 1 - 4).abs() }),
        "waves-16" => (16, |x, y, n| { let d = (x % 16) - 8; (2 * ((y + d * d / 8) % 16) + 1 - n).abs() }),
        "scales-16" => (16, |x, y, _| {
            let (u, v) = (2 * ((x + 8 * (y / 8)) % 16) - 15, 2 * (y % 8) + 1);
            (u * u + v * v - 160).abs()
        }),
        "bubbles-16" => (16, |x, y, n| (((2 * x + 1 - n).pow(2) + (2 * y + 1 - n).pow(2)) % 128 - 64).abs()),
        "stairs-8" => (8, |x, y, _| (2 * ((x + 2 * (y / 2)) % 8) - 7).abs()),
        "heart-16" => (16, |x, y, n| {
            let (u, v) = (2 * x + 1 - n, 4 - (2 * y + 1 - n));
            (u * u + v * v - 100).pow(3) - 10 * u * u * v.pow(3)
        }),
        _ => return None,
    })
}

/// Threshold matrix `(n, t)` with `t` in raster order, or `None` if `id` is not a matrix.
pub fn get_matrix(id: &str) -> Option<(usize, Vec<f64>)> {
    let bayer_n = match id { "bayer-2" => 2, "bayer-4" => 4, "bayer-8" => 8, "bayer-16" => 16, "bayer-32" => 32, _ => 0 };
    if bayer_n > 0 {
        let b = bayer(bayer_n);
        let nn = (bayer_n * bayer_n) as f64;
        return Some((bayer_n, b.iter().flatten().map(|&v| (v as f64 + 0.5) / nn).collect()));
    }
    if id == "ordered-3" {
        return Some((3, [0, 7, 3, 6, 5, 2, 4, 1, 8].iter().map(|&v| (v as f64 + 0.5) / 9.0).collect()));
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
    // gamma through a table of 256 rounded pow() results, so every engine agrees (spec §4 step 4)
    let mut gt = [0.0f64; 257];
    if gm != 1.0 {
        let ig = 1.0 / gm;
        for (i, t) in gt.iter_mut().take(256).enumerate() {
            *t = (255.0 * (i as f64 / 255.0).powf(ig) * 65536.0 + 0.5).floor() / 65536.0;
        }
        gt[256] = gt[255];
    }
    let gamma = |v: f64| {
        let v = clamp(v, 0.0, 255.0);
        let k = v.floor();
        let i = k as usize;
        gt[i] + (gt[i + 1] - gt[i]) * (v - k)
    };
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
            r = gamma(r);
            g = gamma(g);
            b = gamma(b);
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

fn error_diffuse(buf: &mut [f64], j: &Job, kern: (f64, &[(i64, i64, i64)]), serpentine: bool, strength: f64, out: &mut [u16], offs: Option<&[f64]>) {
    let (div, ent) = kern;
    let cf: Vec<f64> = ent.iter().map(|e| e.2 as f64 / div).collect();
    let mut e = vec![0.0; j.cc];
    let mut sh = vec![0.0; j.cc];
    for y in 0..j.h {
        let rev = serpentine && y % 2 == 1;
        for i in 0..j.w {
            let x = if rev { j.w - 1 - i } else { i };
            let o = (y * j.w + x) * j.cc;
            let p = match offs {
                // pick for a shifted value, keep the error of the real one (spec §7.4)
                Some(off) => {
                    for c in 0..j.cc {
                        sh[c] = buf[o + c] + off[o + c];
                    }
                    nearest(&sh, 0, j.pv, j.k, j.cc)
                }
                None => nearest(buf, o, j.pv, j.k, j.cc),
            };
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

/// Scan paths of spec §7.1 as flat pixel indices.
fn scan_path(algo: &str, w: usize, h: usize) -> Vec<usize> {
    let mut path = Vec::with_capacity(w * h);
    if algo == "spiral-scan" {
        let mut k = 0i64;
        let (w, h) = (w as i64, h as i64);
        loop {
            let (x0, y0, x1, y1) = (k, k, w - 1 - k, h - 1 - k);
            if x0 > x1 || y0 > y1 {
                return path;
            }
            let mut push = |x: i64, y: i64| path.push((y * w + x) as usize);
            for x in x0..=x1 { push(x, y0); }
            for y in y0 + 1..=y1 { push(x1, y); }
            if y1 > y0 { for x in (x0..x1).rev() { push(x, y1); } }
            if x1 > x0 { for y in (y0 + 1..y1).rev() { push(x0, y); } }
            k += 1;
        }
    }
    let mut n = 1usize;
    while n < w || n < h {
        n *= 2;
    }
    for d in 0..n * n {
        let (mut x, mut y) = (0usize, 0usize);
        if algo == "z-order" {
            let mut b = 0;
            while (1usize << b) < n {
                x |= ((d >> (2 * b)) & 1) << b;
                y |= ((d >> (2 * b + 1)) & 1) << b;
                b += 1;
            }
        } else {
            let (mut t, mut s) = (d, 1usize);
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
        }
        if x < w && y < h {
            path.push(y * w + x);
        }
    }
    path
}

/// Error carried along a scan path through a 16-entry weighted queue (spec §7.1).
fn queue_diffuse(buf: &[f64], j: &Job, strength: f64, out: &mut [u16], path: &[usize]) {
    let rw: Vec<f64> = (0..16).map(|i| (i as f64 + 1.0) / 136.0).collect();
    let mut q = vec![0.0; 16 * j.cc];
    let mut v = vec![0.0; j.cc];
    let mut head = 0usize;
    for &pix in path {
        let o = pix * j.cc;
        for c in 0..j.cc {
            let mut acc = 0.0;
            for (i, wgt) in rw.iter().enumerate() {
                acc += wgt * q[((head + i) % 16) * j.cc + c];
            }
            v[c] = buf[o + c] + acc;
        }
        let p = nearest(&v, 0, j.pv, j.k, j.cc);
        out[pix] = p as u16;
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

fn knoll(buf: &[f64], j: &Job, strength: f64, out: &mut [u16], bn: usize) {
    const N: usize = 16;
    let b8 = bayer(bn);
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
            out[y * j.w + x] = cand[(b8[y % bn][x % bn] as usize * N) / (bn * bn)] as u16;
        }
    }
}

fn rnd(seed_hash: u32, x: u32, y: u32) -> f64 {
    lowbias32(lowbias32(seed_hash ^ y) ^ x) as f64 / 4294967296.0
}

/// spec §8 value noise with lattice spacing `sp`.
fn value_noise(seed_hash: u32, x: usize, y: usize, sp: usize) -> f64 {
    let (i, jj) = (x / sp, y / sp);
    let fx = (x - sp * i) as f64 / sp as f64;
    let fy = (y - sp * jj) as f64 / sp as f64;
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);
    let (i, jj) = (i as u32, jj as u32);
    let (r00, r10) = (rnd(seed_hash, i, jj), rnd(seed_hash, i + 1, jj));
    let (r01, r11) = (rnd(seed_hash, i, jj + 1), rnd(seed_hash, i + 1, jj + 1));
    let a = r00 + (r10 - r00) * sx;
    let b = r01 + (r11 - r01) * sx;
    a + (b - a) * sy
}

fn fract(v: f64) -> f64 {
    v - v.floor()
}

fn dist(x: f64, y: f64) -> f64 {
    (x * x + y * y).sqrt()
}

/// spec §8: nearness of the closest of one random point per 16x16 cell.
fn cell_noise(hx: u32, hy: u32, x: usize, y: usize) -> f64 {
    let (ci, cj) = ((x / 16) as i64, (y / 16) as i64);
    let mut best = f64::INFINITY;
    for j in cj - 1..=cj + 1 {
        for i in ci - 1..=ci + 1 {
            let dx = x as f64 - (i as f64 + rnd(hx, i as u32, j as u32)) * 16.0;
            let dy = y as f64 - (j as f64 + rnd(hy, i as u32, j as u32)) * 16.0;
            best = best.min(dx * dx + dy * dy);
        }
    }
    best / (best + 46.0)
}

/// spec §8 pseudo-angle in [0, 4).
fn pseudo_angle(dx: f64, dy: f64) -> f64 {
    if dx == 0.0 && dy == 0.0 {
        0.0
    } else if dy >= 0.0 {
        if dx >= 0.0 { dy / (dx + dy) } else { 1.0 - dx / (-dx + dy) }
    } else if dx < 0.0 {
        2.0 - dy / (-dx - dy)
    } else {
        3.0 + dx / (dx - dy)
    }
}

fn key_of(buf: &[f64], o: usize, cc: usize) -> f64 {
    if cc == 1 { buf[o] } else { lum(buf[o], buf[o + 1], buf[o + 2]) }
}

fn threshold_dither(buf: &[f64], j: &Job, s: &Settings, out: &mut [u16]) {
    let algo = s.algorithm.as_str();
    let spread = spread_of(j.pv, j.k, j.cc);
    let mat = get_matrix(algo);
    let seed = seed32(s.seed);
    let seed_hash = lowbias32(seed);
    let seed_hash2 = lowbias32(seed ^ 0x9E37_79B9);
    let chan_hash: Vec<u32> = (0..j.cc).map(|c| lowbias32(seed32(s.seed + c as i64))).collect();
    let oct_hash: Vec<u32> = (0..3).map(|c| lowbias32(seed32(s.seed + c as i64))).collect();
    let ht = if algo == "rgb-halftone" { get_matrix("halftone-8") } else { None };
    let eng: Vec<(usize, Vec<f64>)> = if algo == "engrave" {
        ["crosshatch-8", "diagonal", "lines-h"].iter().map(|id| get_matrix(id).unwrap()).collect()
    } else {
        Vec::new()
    };
    let (cx, cy) = ((j.w as f64 - 1.0) / 2.0, (j.h as f64 - 1.0) / 2.0);
    let st = s.strength;
    let mut v = vec![0.0; j.cc];
    for y in 0..j.h {
        let row_hash = lowbias32(seed_hash ^ y as u32);
        for x in 0..j.w {
            let o = (y * j.w + x) * j.cc;
            let (dx, dy) = (x as f64 - cx, y as f64 - cy);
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
                    "rings" => fract((dx * dx + dy * dy).sqrt() / 8.0),
                    "triangular" => {
                        let u1 = lowbias32(row_hash ^ x as u32) as f64 / 4294967296.0;
                        let u2 = lowbias32(lowbias32(seed_hash2 ^ y as u32) ^ x as u32) as f64 / 4294967296.0;
                        (u1 + u2) * 0.5
                    }
                    "sunburst" => fract(pseudo_angle(dx, dy) * 8.0),
                    "vortex" => fract((dx * dx + dy * dy).sqrt() / 8.0 + pseudo_angle(dx, dy) / 4.0),
                    "value-noise" => value_noise(seed_hash, x, y, 8),
                    "clouds" => (4.0 * value_noise(oct_hash[0], x, y, 32) + 2.0 * value_noise(oct_hash[1], x, y, 16) + value_noise(oct_hash[2], x, y, 8)) / 7.0,
                    "block-noise" => rnd(seed_hash, (x / 4) as u32, (y / 4) as u32),
                    "line-noise" => rnd(seed_hash, 0, y as u32),
                    "column-noise" => rnd(seed_hash, x as u32, 0),
                    "r2" => fract(0.5 + x as f64 * 0.7548776662466927 + y as f64 * 0.5698402909980532),
                    "engrave" => {
                        let kk = key_of(buf, o, j.cc);
                        let (n, m) = &eng[if kk < 85.0 { 0 } else if kk < 170.0 { 1 } else { 2 }];
                        m[(y % n) * n + (x % n)]
                    }
                    "isolines" => fract(key_of(buf, o, j.cc) / 32.0),
                    "ripples" => {
                        let (xf, wf) = (x as f64, j.w as f64);
                        (fract(dist(xf - wf / 4.0, dy) / 12.0) + fract(dist(xf - wf * 3.0 / 4.0, dy) / 12.0)) * 0.5
                    }
                    "marble" => fract(4.0 * value_noise(seed_hash, x, y, 32)),
                    "zebra" => fract((y as f64 + 24.0 * value_noise(seed_hash, x, y, 32)) / 8.0),
                    "brushed" => {
                        let i = (x / 16) as u32;
                        let a = rnd(seed_hash, i, y as u32);
                        a + (rnd(seed_hash, i + 1, y as u32) - a) * ((x % 16) as f64 / 16.0)
                    }
                    "truchet" => {
                        let (ux, uy) = ((x % 8) as f64 + 0.5, (y % 8) as f64 + 0.5);
                        let ux = if rnd(seed_hash, (x / 8) as u32, (y / 8) as u32) < 0.5 { 8.0 - ux } else { ux };
                        ((dist(ux, uy).min(dist(8.0 - ux, 8.0 - uy)) - 4.0).abs() * 0.375).min(0.999999)
                    }
                    "cells" => cell_noise(oct_hash[0], oct_hash[1], x, y),
                    _ => 0.5,
                }
            };
            let mut off = if algo == "threshold" { 0.0 } else { (t - 0.5) * st * spread };
            for c in 0..j.cc {
                if algo == "rgb-noise" {
                    // one independent threshold per channel (spec §8)
                    off = (rnd(chan_hash[c], x as u32, y as u32) - 0.5) * st * spread;
                } else if let Some((_, m)) = &ht {
                    off = (m[((y + 5 * c) % 8) * 8 + ((x + 3 * c) % 8)] - 0.5) * st * spread;
                }
                v[c] = buf[o + c] + off;
            }
            out[y * j.w + x] = nearest(&v, 0, j.pv, j.k, j.cc) as u16;
        }
    }
}

/// spec §7.4: per-value pick offsets for the Floyd–Steinberg variants.
fn pick_offsets(buf: &[f64], j: &Job, s: &Settings) -> Vec<f64> {
    let mut offs = vec![0.0; buf.len()];
    let (w, h, cc) = (j.w, j.h, j.cc);
    if s.algorithm == "edge-floyd" {
        for y in 0..h {
            for x in 0..w {
                for c in 0..cc {
                    let mut sum = 0.0;
                    for dy in -1i64..=1 {
                        let yy = (y as i64 + dy).clamp(0, h as i64 - 1) as usize;
                        for dx in -1i64..=1 {
                            let xx = (x as i64 + dx).clamp(0, w as i64 - 1) as usize;
                            sum += buf[(yy * w + xx) * cc + c];
                        }
                    }
                    let o = (y * w + x) * cc + c;
                    offs[o] = (buf[o] - sum / 9.0) * 2.0;
                }
            }
        }
        return offs;
    }
    let spread = spread_of(j.pv, j.k, cc);
    let sh = lowbias32(seed32(s.seed));
    let bn = if s.algorithm == "floyd-blue" { get_matrix("blue-noise") } else { None };
    for y in 0..h {
        for x in 0..w {
            let t = match &bn {
                Some((n, m)) => m[(y % n) * n + (x % n)],
                None => rnd(sh, x as u32, y as u32),
            };
            let off = (t - 0.5) * spread * 0.5;
            for c in 0..cc {
                offs[(y * w + x) * cc + c] = off;
            }
        }
    }
    offs
}

/// spec §7.5: glitch rearrangements of the working buffer.
fn glitch(buf: &mut [f64], j: &Job, s: &Settings) {
    let (w, h, cc) = (j.w, j.h, j.cc);
    let src = buf.to_vec();
    if !s.algorithm.starts_with("pixel-sort") {
        // every pixel takes the value of another one
        let sh = lowbias32(seed32(s.seed));
        let shift = |u: f64, n: usize| if u >= 0.5 { (u * n as f64 / 4.0).floor() as i64 } else { 0 };
        for y in 0..h {
            let d = shift(rnd(sh, 1, (y / 4) as u32), w);
            for x in 0..w {
                let (xi, yi) = (x as i64, y as i64);
                let (fx, fy) = match s.algorithm.as_str() {
                    "row-shift" => (xi - d, yi),
                    "wave-shift" => (xi - (yi % 64 - 32).abs() + 16, yi),
                    "column-shift" => (xi, yi - shift(rnd(sh, (x / 4) as u32, 1), h)),
                    "melt" => {
                        let d = rnd(sh, (x / 2) as u32, 2) * rnd(sh, (x / 16) as u32, 3) * h as f64 / 2.0;
                        (xi, (yi - d.floor() as i64).max(0))
                    }
                    _ => {
                        let (bi, bj) = ((x / 16) as u32, (y / 16) as u32);
                        if rnd(sh, bi, bj) >= 0.6 {
                            (xi + (rnd(sh, bi + 1000, bj) * 65.0).floor() as i64 - 32, yi + (rnd(sh, bi, bj + 1000) * 17.0).floor() as i64 - 8)
                        } else {
                            (xi, yi)
                        }
                    }
                };
                let from = fy.rem_euclid(h as i64) as usize * w + fx.rem_euclid(w as i64) as usize;
                for c in 0..cc {
                    buf[(y * w + x) * cc + c] = src[from * cc + c];
                }
            }
        }
        return;
    }
    let horiz = s.algorithm == "pixel-sort-h";
    let (lines, len) = if horiz { (h, w) } else { (w, h) };
    for l in 0..lines {
        let pos = |i: usize| if horiz { l * w + i } else { i * w + l };
        let mut i = 0;
        while i < len {
            if key_of(&src, pos(i) * cc, cc) < 64.0 {
                i += 1;
                continue;
            }
            let mut e = i;
            while e < len && key_of(&src, pos(e) * cc, cc) >= 64.0 {
                e += 1;
            }
            let run: Vec<usize> = (i..e).map(pos).collect();
            let mut sorted = run.clone();
            sorted.sort_by(|a, b| key_of(&src, a * cc, cc).partial_cmp(&key_of(&src, b * cc, cc)).unwrap()); // stable
            for (r, &from) in run.iter().zip(sorted.iter()) {
                for c in 0..cc {
                    buf[r * cc + c] = src[from * cc + c];
                }
            }
            i = e;
        }
    }
}

fn run_algorithm(work: &mut [f64], j: &Job, s: &Settings, idx: &mut [u16]) {
    let fs = kernel("floyd-steinberg").unwrap();
    match s.algorithm.as_str() {
        a if kernel(a).is_some() => error_diffuse(work, j, kernel(a).unwrap(), s.serpentine, s.strength, idx, None),
        "floyd-noise" | "floyd-blue" | "edge-floyd" => {
            let offs = pick_offsets(work, j, s);
            error_diffuse(work, j, fs, s.serpentine, s.strength, idx, Some(&offs));
        }
        "pixel-sort-h" | "pixel-sort-v" | "row-shift" | "column-shift" | "block-shift" | "wave-shift" | "melt" => {
            glitch(work, j, s);
            error_diffuse(work, j, fs, s.serpentine, s.strength, idx, None);
        }
        a @ ("riemersma" | "z-order" | "spiral-scan") => queue_diffuse(work, j, s.strength, idx, &scan_path(a, j.w, j.h)),
        "dot-diffusion" => dot_diffuse(work, j, s.strength, idx),
        "knoll-8" => knoll(work, j, s.strength, idx, 8),
        "knoll-4" => knoll(work, j, s.strength, idx, 4),
        _ => threshold_dither(work, j, s, idx),
    }
}

/// spec §12: flat triangles over a jittered grid (experimental).
fn low_poly(buf: &mut [f64], w: usize, h: usize, c: usize, seed: i64) {
    let (gw, gh) = (w.div_ceil(c), h.div_ceil(c));
    let jit = (c / 3) as i64;
    let sh = lowbias32(seed32(seed));
    let nv = (gw + 1) * (gh + 1);
    let (mut vx, mut vy, mut diag) = (vec![0i64; nv], vec![0i64; nv], vec![0u32; nv]);
    for j in 0..=gh {
        for i in 0..=gw {
            let hv = lowbias32(lowbias32(sh ^ j as u32) ^ i as u32);
            let vi = j * (gw + 1) + i;
            let jx = if i > 0 && i < gw { (hv & 0xFFFF) as i64 % (2 * jit + 1) - jit } else { 0 };
            let jy = if j > 0 && j < gh { (hv >> 16) as i64 % (2 * jit + 1) - jit } else { 0 };
            vx[vi] = 2 * ((i * c) as i64 + jx);
            vy[vi] = 2 * ((j * c) as i64 + jy);
            diag[vi] = lowbias32(hv) & 1;
        }
    }
    let inside = |a: usize, b: usize, d: usize, px: i64, py: i64| {
        let e0 = (vx[b] - vx[a]) * (py - vy[a]) - (vy[b] - vy[a]) * (px - vx[a]);
        let e1 = (vx[d] - vx[b]) * (py - vy[b]) - (vy[d] - vy[b]) * (px - vx[b]);
        let e2 = (vx[a] - vx[d]) * (py - vy[d]) - (vy[a] - vy[d]) * (px - vx[d]);
        (e0 >= 0 && e1 >= 0 && e2 >= 0) || (e0 <= 0 && e1 <= 0 && e2 <= 0)
    };
    const ORDER: [(i64, i64); 9] = [(0, 0), (-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)];
    let mut tri = vec![-1i64; w * h];
    for y in 0..h {
        for x in 0..w {
            let (px, py) = (2 * x as i64 + 1, 2 * y as i64 + 1);
            let (qi, qj) = ((x / c) as i64, (y / c) as i64);
            for &(di, dj) in &ORDER {
                let (ii, jj) = (qi + di, qj + dj);
                if ii < 0 || jj < 0 || ii >= gw as i64 || jj >= gh as i64 {
                    continue;
                }
                let a = jj as usize * (gw + 1) + ii as usize;
                let (b, cc, d) = (a + 1, a + gw + 1, a + gw + 2);
                let base = 2 * (jj * gw as i64 + ii);
                let id = if diag[a] == 0 {
                    if inside(a, b, d, px, py) { base } else if inside(a, d, cc, px, py) { base + 1 } else { -1 }
                } else if inside(a, b, cc, px, py) { base } else if inside(b, d, cc, px, py) { base + 1 } else { -1 };
                if id >= 0 {
                    tri[y * w + x] = id;
                    break;
                }
            }
        }
    }
    let nt = 2 * gw * gh;
    let (mut sum, mut cnt) = (vec![0.0; nt * 3], vec![0.0; nt]);
    for (i, &t) in tri.iter().enumerate() {
        if t < 0 {
            continue;
        }
        for ch in 0..3 {
            sum[t as usize * 3 + ch] += buf[i * 3 + ch];
        }
        cnt[t as usize] += 1.0;
    }
    for (i, &t) in tri.iter().enumerate() {
        if t < 0 {
            continue;
        }
        for ch in 0..3 {
            buf[i * 3 + ch] = sum[t as usize * 3 + ch] / cnt[t as usize];
        }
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
    if s.lowpoly >= 2 {
        low_poly(&mut buf, w2, h2, s.lowpoly, s.seed);
    }
    let original = s.color_mode == ColorMode::Original;
    let pal = if original { Vec::new() } else if s.adaptive >= 2 { median_cut(&buf, n, s.adaptive) } else { resolve_palette(&s.palette)? };
    let k = pal.len();
    let mut idx = vec![0u16; n];
    let mut out = vec![0u8; w * h * 4];
    let mut text = None;
    let lumf = |b: &[f64], i: usize| lum(b[i * 3], b[i * 3 + 1], b[i * 3 + 2]);

    if s.ascii {
        // spec §10: dither cell luminance against one level per ramp character
        let ramp: Vec<char> = s.chars.chars().collect();
        let nl = ramp.len();
        let levels: Vec<f64> = (0..nl).map(|i| 255.0 * i as f64 / (nl - 1) as f64).collect();
        let mut work: Vec<f64> = (0..n).map(|i| lumf(&buf, i)).collect();
        run_algorithm(&mut work, &Job { w: w2, h: h2, cc: 1, pv: &levels, k: nl }, s, &mut idx);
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
        let glyphs: Vec<[u8; 8]> = ramp.iter().map(|&ch| font().glyphs[ch as usize - 32]).collect();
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
        text = Some(idx.chunks(w2).map(|row| row.iter().map(|&i| ramp[i as usize]).collect::<String>()).collect::<Vec<_>>().join("\n"));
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

/// spec §13 color groups: median cut of the source at scale 1.
fn group_colors(img: &Image, n: usize) -> Vec<[u8; 3]> {
    let (buf, w, h) = downscale(&img.data, img.width, img.height, 1);
    median_cut(&buf, w * h, n)
}

/// Detect `n` (2-16) color groups in an image, for layer UIs. Returns hex colors.
pub fn detect_groups(img: &Image, n: usize) -> Vec<String> {
    group_colors(img, n.clamp(2, 16)).into_iter().map(to_hex).collect()
}

fn in_range(v: f64, lo: f64, hi: f64) -> bool {
    if lo <= hi { v >= lo && v <= hi } else { v >= lo || v <= hi }
}

/// spec §13: composite each layer's own pass (on the source) where its cells are selected.
fn apply_layers(out: &mut Image, src: &Image, layers: &[Layer]) -> Result<(), String> {
    let (w, h) = (src.width, src.height);
    let mut group_cache: Vec<(usize, Vec<f64>)> = Vec::new();
    for lay in layers {
        let r = &lay.recipe;
        let ss = if r.ascii { 8 * r.scale } else { r.scale };
        let (o_img, _, _) = one_pass(src, r)?;
        let (m, cw, ch) = downscale(&src.data, w, h, ss);
        let lums: Vec<f64> = (0..cw * ch).map(|i| lum(m[i * 3], m[i * 3 + 1], m[i * 3 + 2])).collect();
        let groups: Option<Vec<f64>> = if lay.select == Select::Group && !lay.colors.is_empty() {
            Some(lay.colors.iter().flat_map(|c| parse_hex(c).unwrap_or([0, 0, 0]).map(|v| v as f64)).collect())
        } else if lay.select == Select::Group {
            if !group_cache.iter().any(|(n, _)| *n == lay.groups) {
                let g: Vec<f64> = group_colors(src, lay.groups).iter().flat_map(|c| c.map(|v| v as f64)).collect();
                group_cache.push((lay.groups, g));
            }
            group_cache.iter().find(|(n, _)| *n == lay.groups).map(|(_, g)| g.clone())
        } else {
            None
        };
        let mut sel = vec![false; cw * ch];
        for y in 0..ch {
            for x in 0..cw {
                let i = y * cw + x;
                sel[i] = match lay.select {
                    Select::Luminance => in_range(lums[i], lay.min, lay.max),
                    Select::Edge => {
                        let (xa, xb) = (x.saturating_sub(1), (x + 1).min(cw - 1));
                        let (ya, yb) = (y.saturating_sub(1), (y + 1).min(ch - 1));
                        let p = |px: usize, py: usize| lums[py * cw + px];
                        let gx = (p(xb, ya) + 2.0 * p(xb, y) + p(xb, yb)) - (p(xa, ya) + 2.0 * p(xa, y) + p(xa, yb));
                        let gy = (p(xa, yb) + 2.0 * p(x, yb) + p(xb, yb)) - (p(xa, ya) + 2.0 * p(x, ya) + p(xb, ya));
                        in_range((gx.abs() + gy.abs()) / 8.0, lay.min, lay.max)
                    }
                    Select::Hue => {
                        let (rr, gg, bb) = (m[i * 3], m[i * 3 + 1], m[i * 3 + 2]);
                        let mx = rr.max(gg).max(bb);
                        let mn = rr.min(gg).min(bb);
                        let d = mx - mn;
                        if d < 8.0 {
                            false
                        } else {
                            let v = if mx == rr {
                                let v = (gg - bb) / d;
                                if v < 0.0 { v + 6.0 } else { v }
                            } else if mx == gg {
                                (bb - rr) / d + 2.0
                            } else {
                                (rr - gg) / d + 4.0
                            };
                            in_range(60.0 * v, lay.min, lay.max)
                        }
                    }
                    Select::Group => {
                        let g = groups.as_ref().unwrap();
                        let gk = g.len() / 3;
                        lay.group < gk && nearest(&m, i * 3, g, gk, 3) == lay.group
                    }
                };
            }
        }
        for y in 0..h {
            let row = (y / ss) * cw;
            for x in 0..w {
                if sel[row + x / ss] {
                    let jj = (y * w + x) * 4;
                    out.data[jj..jj + 3].copy_from_slice(&o_img.data[jj..jj + 3]);
                }
            }
        }
    }
    Ok(())
}

/// Dither an RGBA image with a recipe (any JSON value; see spec §1).
pub fn dither(img: &Image, recipe: &Value) -> Result<DitherResult, String> {
    let t0 = Instant::now();
    let s = recipe_at(recipe, 0.0); // spec §14.1: a recipe is rendered at time 0
    if img.width == 0 || img.height == 0 || img.data.len() < img.width * img.height * 4 {
        return Err("OpenDither: expected RGBA image data".into());
    }
    let (mut image, mut pal, mut text) = one_pass(img, &s)?;
    if !s.layers.is_empty() {
        apply_layers(&mut image, img, &s.layers)?;
    }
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

// ------------------------------------------------------------------ steady frames (spec §14.3)

/// Keeps the previous output where the source did not change. Call `apply` after rendering each frame,
/// in order.
#[derive(Default)]
pub struct Steady {
    key: Option<(usize, usize, String)>,
    reference: Vec<f64>,
    prev: Vec<u8>,
}

impl Steady {
    pub fn new() -> Self {
        Self::default()
    }

    /// `recipe`: the frame's recipe; `amount`: the steady setting (0 = off).
    pub fn apply(&mut self, src: &Image, out: &mut Image, recipe: &Value, amount: f64) {
        let amount = clamp(if amount.is_finite() { amount } else { 0.0 }, 0.0, 64.0);
        if amount <= 0.0 {
            self.key = None;
            return;
        }
        let r = normalize(recipe);
        let cell = if r.ascii { 8 * r.scale } else { r.scale }.max(1);
        let mut look = r.to_json();
        look["seed"] = json!(0);
        let key = (src.width, src.height, look.to_string());
        let (w, h) = (src.width, src.height);
        let (cw, ch) = (w.div_ceil(cell), h.div_ceil(cell));
        let mut sums = vec![0.0f64; cw * ch * 3];
        let mut n = vec![0.0f64; cw * ch];
        for y in 0..h {
            for x in 0..w {
                let c = (y / cell) * cw + x / cell;
                let i = (y * w + x) * 4;
                for k in 0..3 {
                    sums[c * 3 + k] += src.data[i + k] as f64;
                }
                n[c] += 1.0;
            }
        }
        if self.key.as_ref() != Some(&key) || self.prev.len() != out.data.len() {
            self.key = Some(key);
            self.reference = sums;
            self.prev = out.data.clone();
            return;
        }
        let mut held = vec![false; cw * ch];
        for c in 0..cw * ch {
            let lim = amount * n[c];
            held[c] = (0..3).all(|k| (sums[c * 3 + k] - self.reference[c * 3 + k]).abs() <= lim);
            if !held[c] {
                self.reference[c * 3..c * 3 + 3].copy_from_slice(&sums[c * 3..c * 3 + 3]);
            }
        }
        for y in 0..h {
            for x in 0..w {
                if held[(y / cell) * cw + x / cell] {
                    let j = (y * w + x) * 4;
                    out.data[j..j + 3].copy_from_slice(&self.prev[j..j + 3]);
                }
            }
        }
        self.prev.clone_from(&out.data);
    }
}

// ------------------------------------------------------------------ files (spec §15)

/// An RGBA image as SVG text: one rectangle per area of one color (spec §15.1).
pub fn to_svg(img: &Image) -> String {
    use std::fmt::Write;
    let (w, h, d) = (img.width, img.height, &img.data);
    // (x, y, width, height, color); `open` maps a column to the rectangle that ended on the last row
    let mut rects: Vec<(usize, usize, usize, usize, u32)> = Vec::new();
    let mut open: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for y in 0..h {
        let mut next = std::collections::HashMap::new();
        let mut x = 0;
        while x < w {
            let i = (y * w + x) * 4;
            if d[i + 3] < 128 {
                x += 1;
                continue;
            }
            let (x0, c) = (x, (d[i] as u32) << 16 | (d[i + 1] as u32) << 8 | d[i + 2] as u32);
            x += 1;
            while x < w {
                let j = (y * w + x) * 4;
                if d[j + 3] < 128 || d[j..j + 3] != d[i..i + 3] {
                    break;
                }
                x += 1;
            }
            let ri = match open.get(&x0) {
                Some(&ri) if rects[ri].2 == x - x0 && rects[ri].4 == c => {
                    rects[ri].3 += 1;
                    ri
                }
                _ => {
                    rects.push((x0, y, x - x0, 1, c));
                    rects.len() - 1
                }
            };
            next.insert(x0, ri);
        }
        open = next;
    }
    // rectangles are created top to bottom, left to right: already in the spec's order
    let mut out = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" shape-rendering="crispEdges">"#);
    out.push('\n');
    for (x, y, rw, rh, c) in rects {
        let _ = writeln!(out, r##"<rect x="{x}" y="{y}" width="{rw}" height="{rh}" fill="#{c:06x}"/>"##);
    }
    out.push_str("</svg>\n");
    out
}

/// A palette as a GIMP (`gpl`) or Lospec (`hex`) file (spec §15.2).
pub fn palette_file(colors: &[[u8; 3]], format: &str) -> String {
    if format == "hex" {
        return colors.iter().map(|c| format!("{}\n", &to_hex(*c)[1..])).collect();
    }
    let mut out = String::from("GIMP Palette\nName: OpenDither\n#\n");
    for c in colors {
        out += &format!("{:>3} {:>3} {:>3}\t{}\n", c[0], c[1], c[2], to_hex(*c));
    }
    out
}

/// The colors of a palette file (GIMP .gpl, Lospec .hex, paint.net .txt) as "#rrggbb" (spec §15.2).
pub fn read_palette_file(text: &str) -> Result<Vec<String>, String> {
    let lines: Vec<&str> = text.split('\n').map(trim_spaces).collect();
    let mut out = Vec::new();
    let first = lines.iter().position(|l| !l.is_empty());
    if first.is_some_and(|i| lines[i] == "GIMP Palette") {
        for l in &lines[first.unwrap() + 1..] {
            if out.len() >= MAX_PALETTE {
                break;
            }
            // three numbers made of digits, separated by spaces or tabs
            let b = l.as_bytes();
            let mut i = 0;
            let mut v = [0u8; 3];
            let mut ok = true;
            for (k, slot) in v.iter_mut().enumerate() {
                if k > 0 {
                    let s = i;
                    while i < b.len() && (b[i] == b' ' || b[i] == b'\t') {
                        i += 1;
                    }
                    if i == s {
                        ok = false;
                        break;
                    }
                }
                let s = i;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
                if i == s {
                    ok = false;
                    break;
                }
                *slot = l[s..i].parse::<u64>().map_or(255, |n| n.min(255)) as u8;
            }
            if ok {
                out.push(to_hex(v));
            }
        }
    } else {
        for l in &lines {
            if out.len() >= MAX_PALETTE {
                break;
            }
            if l.is_empty() || l.starts_with(';') {
                continue;
            }
            let mut l = l.strip_prefix('#').unwrap_or(l);
            let hex = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_hexdigit());
            if hex(l, 8) {
                l = &l[2..];
            }
            if hex(l, 6) {
                out.push(format!("#{}", l.to_ascii_lowercase()));
            }
        }
    }
    if out.is_empty() {
        return Err("OpenDither: no colors in this palette file".into());
    }
    Ok(out)
}
