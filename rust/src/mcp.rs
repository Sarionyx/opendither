//! OpenDither as an MCP server (spec/MCP.md), for Claude Code and other AI assistants.
//!
//! `opendither-mcp` speaks JSON-RPC on stdin and stdout, one message per line. The tools are
//! defined in spec/mcp-tools.json, shared with the Python server.
use crate::engine::{self, Image};
use crate::{io, media};
use serde_json::{json, Map, Value};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

const TOOLS_JSON: &str = include_str!("../../spec/mcp-tools.json");
pub const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const INSTRUCTIONS: &str = "OpenDither dithers images and videos on this computer. Call list_styles to see the algorithms, \
looks and palettes, then dither_image with a recipe. dither_image returns a preview of the result.";
const IMAGE_OUT: &[&str] = &["bmp", "gif", "jpeg", "jpg", "png", "svg", "txt", "webp"];
const VIDEO_OUT: &[&str] = &["gif", "mkv", "mov", "mp4", "webm"];
const PREVIEW_MAX: usize = 768;

pub fn tools() -> Value {
    serde_json::from_str(TOOLS_JSON).expect("spec/mcp-tools.json is valid JSON")
}

// ------------------------------------------------------------------ arguments

type Args = Map<String, Value>;

/// The argument `key`, checked against a JSON type (and an inclusive range for numbers).
fn arg<'a>(args: &'a Args, key: &str, kind: &str, range: Option<(f64, f64)>) -> Result<Option<&'a Value>, String> {
    let Some(v) = args.get(key).filter(|v| !v.is_null()) else { return Ok(None) };
    let ok = match kind {
        "string" => v.is_string(),
        "object" => v.is_object(),
        "boolean" => v.is_boolean(),
        "integer" => v.is_i64() || v.is_u64(),
        _ => v.is_number(),
    };
    let in_range = range.map_or(true, |(lo, hi)| v.as_f64().map_or(false, |n| n >= lo && n <= hi));
    if ok && in_range {
        return Ok(Some(v));
    }
    let article = if kind.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" };
    let rng = range.map_or(String::new(), |(lo, hi)| format!(" from {lo} to {hi}"));
    Err(format!("{key} must be {article} {kind}{rng}"))
}

fn arg_str<'a>(args: &'a Args, key: &str) -> Result<Option<&'a str>, String> {
    Ok(arg(args, key, "string", None)?.and_then(Value::as_str))
}

fn arg_bool(args: &Args, key: &str, default: bool) -> Result<bool, String> {
    Ok(arg(args, key, "boolean", None)?.and_then(Value::as_bool).unwrap_or(default))
}

fn arg_int(args: &Args, key: &str, default: i64, lo: i64, hi: i64) -> Result<i64, String> {
    Ok(arg(args, key, "integer", Some((lo as f64, hi as f64)))?.and_then(Value::as_i64).unwrap_or(default))
}

fn arg_num(args: &Args, key: &str, default: f64, lo: f64, hi: f64) -> Result<f64, String> {
    Ok(arg(args, key, "number", Some((lo, hi)))?.and_then(Value::as_f64).unwrap_or(default))
}

fn arg_obj(args: &Args, key: &str) -> Result<Value, String> {
    Ok(arg(args, key, "object", None)?.cloned().unwrap_or_else(|| json!({})))
}

fn ext(p: &Path) -> String {
    p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

fn absolute(p: &Path) -> PathBuf {
    std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf())
}

fn input(args: &Args) -> Result<PathBuf, String> {
    let p = PathBuf::from(arg_str(args, "input")?.unwrap_or(""));
    if p.as_os_str().is_empty() || !p.is_file() {
        return Err(format!("input not found: {}", p.display()));
    }
    Ok(p)
}

fn output(args: &Args, src: &Path, default_ext: &str, allowed: &[&str]) -> Result<PathBuf, String> {
    let out = match arg_str(args, "output")? {
        Some(o) => PathBuf::from(o),
        None => {
            let stem = src.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            src.with_file_name(format!("{stem}-dithered.{default_ext}"))
        }
    };
    if !allowed.contains(&ext(&out).as_str()) {
        let list: Vec<String> = allowed.iter().map(|e| format!(".{e}")).collect();
        return Err(format!("output must end with one of: {}", list.join(" ")));
    }
    if absolute(&out) == absolute(src) {
        return Err("output can't be the input file".into());
    }
    let parent = out.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    if !parent.is_dir() {
        return Err(format!("output folder not found: {}", parent.display()));
    }
    if out.exists() && !arg_bool(args, "overwrite", false)? {
        return Err(format!("{} already exists; pass overwrite: true to replace it", out.display()));
    }
    Ok(out)
}

fn text(v: Value) -> Value {
    json!({"type": "text", "text": v.to_string()})
}

fn load(path: &Path) -> Result<Image, String> {
    io::load(path).map_err(|e| format!("can't read {}: {e}", path.display()))
}

// ------------------------------------------------------------------ tools

/// spec/MCP.md: the k×k box mean of the result, at most PREVIEW_MAX pixels on its long side.
pub fn preview(img: &Image) -> Result<Value, String> {
    let (w, h) = (img.width, img.height);
    let k = w.max(h).div_ceil(PREVIEW_MAX).max(1);
    let (pw, ph) = (w.div_ceil(k), h.div_ceil(k));
    let mut data = vec![0u8; pw * ph * 4];
    for py in 0..ph {
        for px in 0..pw {
            let (mut sum, mut n) = ([0u64; 4], 0u64);
            for y in py * k..((py + 1) * k).min(h) {
                for x in px * k..((px + 1) * k).min(w) {
                    let i = (y * w + x) * 4;
                    for c in 0..4 {
                        sum[c] += img.data[i + c] as u64;
                    }
                    n += 1;
                }
            }
            for c in 0..4 {
                data[(py * pw + px) * 4 + c] = ((sum[c] + n / 2) / n) as u8;
            }
        }
    }
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    use image::ImageEncoder;
    let mut png = Vec::new();
    PngEncoder::new_with_quality(&mut png, CompressionType::Best, FilterType::Adaptive)
        .write_image(&data, pw as u32, ph as u32, image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    Ok(json!({"type": "image", "mimeType": "image/png", "data": base64(&png)}))
}

fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= c.len() { T[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    s
}

fn list_styles(args: &Args) -> Result<Vec<Value>, String> {
    let kind = arg_str(args, "kind")?.unwrap_or("all");
    let mut lists = Map::new();
    lists.insert("algorithms".into(), engine::ALGORITHMS.iter().map(|a| json!({"id": a.id, "name": a.name, "group": a.group})).collect());
    lists.insert("looks".into(), engine::looks().iter().map(|l| json!({"id": l.id, "name": l.name, "recipe": l.recipe})).collect());
    lists.insert("palettes".into(), engine::palettes().iter().map(|p| json!({"id": p.id, "name": p.name, "colors": p.colors})).collect());
    lists.insert("audio".into(), engine::audio_effects().iter().map(|e| json!({"id": e.id, "name": e.name, "hint": e.hint})).collect());
    if kind == "all" {
        return Ok(vec![text(Value::Object(lists))]);
    }
    let one = lists.remove(kind).ok_or("kind must be all, algorithms, looks, palettes or audio")?;
    Ok(vec![text(json!({ kind: one }))])
}

fn dither_image(args: &Args) -> Result<Vec<Value>, String> {
    let src = input(args)?;
    let recipe = arg_obj(args, "recipe")?;
    let scale = arg_int(args, "export_scale", 1, 1, 16)? as usize;
    let want_preview = arg_bool(args, "preview", true)?;
    arg_bool(args, "overwrite", false)?;
    let out = output(args, &src, "png", IMAGE_OUT)?;
    let res = engine::dither(&load(&src)?, &recipe)?;
    io::save(&res, &out, scale)?;
    let mut info = json!({
        "output": absolute(&out).to_string_lossy(),
        "width": res.image.width * scale,
        "height": res.image.height * scale,
        "palette": res.palette,
        "recipe": engine::normalize(&recipe).to_json(),
    });
    if let Some(t) = &res.text {
        info["text"] = json!(t);
    }
    let mut content = vec![text(info)];
    if want_preview {
        content.push(preview(&res.image)?);
    }
    Ok(content)
}

fn dither_video(args: &Args) -> Result<Vec<Value>, String> {
    let src = input(args)?;
    if !media::is_video(&src) {
        let mut list: Vec<String> = media::VIDEO_EXT.iter().map(|e| format!(".{e}")).collect();
        list.sort();
        return Err(format!("input must be a video: {}", list.join(" ")));
    }
    let recipe = arg_obj(args, "recipe")?;
    let a = arg_obj(args, "animation")?;
    let a = a.as_object().expect("checked object");
    let max_size = arg_int(args, "max_size", 0, 0, 4096)? as usize;
    let scale = arg_int(args, "export_scale", 1, 1, 16)? as usize;
    arg_bool(args, "overwrite", false)?;
    let mut anim = media::Anim::default();
    anim.driver = match arg_str(a, "source")?.unwrap_or("off") {
        "off" => media::Driver::Off,
        "media" => media::Driver::Media,
        "pulse" => media::Driver::Pulse,
        _ => return Err("animation.source must be off, media or pulse".into()),
    };
    let target = arg_str(a, "target")?.unwrap_or("scale");
    if !media::TARGETS.iter().any(|(t, _)| *t == target) {
        let names: Vec<&str> = media::TARGETS.iter().map(|(t, _)| *t).collect();
        return Err(format!("animation.target must be one of: {}", names.join(", ")));
    }
    anim.target = target.into();
    anim.amount = arg_num(a, "amount", 0.6, 0.0, 1.0)?;
    anim.bpm = arg_num(a, "bpm", 120.0, 20.0, 300.0)?;
    anim.boil = arg_bool(a, "boil", false)?;
    anim.steady = arg_num(a, "steady", 0.0, 0.0, 64.0)?;
    let out = output(args, &src, "mp4", VIDEO_OUT)?;
    let frames = media::render_video(&src, &out, &recipe, &anim, max_size, scale, |_, _| true)?;
    Ok(vec![text(json!({"output": absolute(&out).to_string_lossy(), "frames": frames}))])
}

fn detect_colors(args: &Args) -> Result<Vec<Value>, String> {
    let src = input(args)?;
    let count = arg_int(args, "count", 4, 2, 16)? as usize;
    Ok(vec![text(json!({"colors": engine::detect_groups(&load(&src)?, count)}))])
}

fn check_recipe(args: &Args) -> Result<Vec<Value>, String> {
    let recipe = arg(args, "recipe", "object", None)?.ok_or("recipe must be an object")?;
    Ok(vec![text(json!({"recipe": engine::normalize(recipe).to_json()}))])
}

fn call_tool(name: &str, args: &Args) -> Option<Result<Vec<Value>, String>> {
    let f: fn(&Args) -> Result<Vec<Value>, String> = match name {
        "list_styles" => list_styles,
        "dither_image" => dither_image,
        "dither_video" => dither_video,
        "detect_colors" => detect_colors,
        "check_recipe" => check_recipe,
        _ => return None,
    };
    // a bug in the engine must not take the whole server down
    Some(std::panic::catch_unwind(|| f(args)).unwrap_or_else(|_| Err(format!("{name} failed unexpectedly"))))
}

// ------------------------------------------------------------------ JSON-RPC

fn error(id: Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

/// One JSON-RPC message in, the response out (None for notifications and client responses).
pub fn handle(msg: &Value) -> Option<Value> {
    let Some(obj) = msg.as_object() else { return Some(error(Value::Null, -32600, "Invalid Request")) };
    let method = obj.get("method").and_then(Value::as_str)?;
    let id = obj.get("id")?.clone();
    let empty = Map::new();
    let params = obj.get("params").and_then(Value::as_object).unwrap_or(&empty);
    let result = match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or("");
            json!({
                "protocolVersion": if VERSIONS.contains(&asked) { asked } else { VERSIONS[0] },
                "capabilities": {"tools": {"listChanged": false}},
                "serverInfo": {"name": "opendither", "title": "OpenDither", "version": env!("CARGO_PKG_VERSION")},
                "instructions": INSTRUCTIONS,
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools": tools()}),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = match params.get("arguments") {
                None => &empty,
                Some(a) => match a.as_object() {
                    Some(a) => a,
                    None => return Some(error(id, -32602, "arguments must be an object")),
                },
            };
            match call_tool(name, args) {
                None => return Some(error(id, -32602, &format!("Unknown tool: {name}"))),
                Some(Ok(content)) => json!({"content": content, "isError": false}),
                Some(Err(e)) => json!({"content": [{"type": "text", "text": e}], "isError": true}),
            }
        }
        _ => return Some(error(id, -32601, &format!("Method not found: {method}"))),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

/// Serve until `input` closes.
pub fn serve(input: impl BufRead, mut out: impl Write) -> std::io::Result<()> {
    for line in input.split(b'\n') {
        let line = line?;
        let line = String::from_utf8_lossy(&line);
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(msg) => handle(&msg),
            Err(_) => Some(error(Value::Null, -32700, "Parse error")),
        };
        if let Some(r) = reply {
            writeln!(out, "{r}")?;
            out.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(lines: &[&str]) -> Vec<Value> {
        let mut out = Vec::new();
        serve(lines.join("\n").as_bytes(), &mut out).unwrap();
        String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }

    fn call(name: &str, args: Value) -> Value {
        let msg = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}});
        run(&[&msg.to_string()]).remove(0)["result"].clone()
    }

    fn data(r: &Value) -> Value {
        assert_eq!(r["isError"], false, "{r}");
        serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap()
    }

    fn sample() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../js/examples/sample.png")
    }

    #[test]
    fn base64_matches_rfc_4648() {
        for (raw, enc) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("foobar", "Zm9vYmFy")] {
            assert_eq!(base64(raw.as_bytes()), enc);
        }
    }

    #[test]
    fn protocol() {
        let r = run(&[
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05"}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            "",
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"ping"}"#,
            r#"{"jsonrpc":"2.0","id":4,"method":"resources/list"}"#,
            r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"nope"}}"#,
            r#"{"jsonrpc":"2.0","id":9,"result":{}}"#,
            "{oops",
            "[1, 2]",
        ]);
        assert_eq!(r.len(), 7);
        assert_eq!(r[0]["result"]["protocolVersion"], "2024-11-05");
        assert_eq!(r[1]["result"]["tools"], tools());
        assert_eq!(r[2], json!({"jsonrpc": "2.0", "id": 3, "result": {}}));
        assert_eq!(r[3]["error"]["code"], -32601);
        assert_eq!(r[4]["error"]["code"], -32602);
        assert_eq!(r[5]["error"]["code"], -32700);
        assert_eq!(r[6]["error"]["code"], -32600);
        let all = tools();
        let names: Vec<&str> = all.as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        for n in names {
            assert!(call_tool(n, &Map::new()).is_some(), "{n} has no handler");
        }
    }

    #[test]
    fn dither_image_writes_and_previews() {
        let dir = std::env::temp_dir().join(format!("opendither-mcp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("in.png");
        std::fs::copy(sample(), &src).unwrap();
        let r = call("dither_image", json!({"input": src, "recipe": {"look": "newspaper"}, "export_scale": 2}));
        let info = data(&r);
        assert_eq!(info["output"], absolute(&dir.join("in-dithered.png")).to_string_lossy().as_ref());
        assert_eq!((info["width"].as_u64(), info["height"].as_u64()), (Some(1920), Some(1280)));
        assert_eq!(info["palette"], json!(["#1b1b1b", "#f2ecd9"]));
        assert_eq!(info["recipe"]["algorithm"], "halftone-8");
        assert_eq!(r["content"][1]["mimeType"], "image/png");
        let again = call("dither_image", json!({"input": src}));
        assert!(again["content"][0]["text"].as_str().unwrap().contains("already exists"));
        let txt = dir.join("art.txt");
        let info = data(&call("dither_image", json!({"input": src, "output": txt, "recipe": {"ascii": true}, "preview": false})));
        assert_eq!(std::fs::read_to_string(&txt).unwrap(), format!("{}\n", info["text"].as_str().unwrap()));
        for (args, message) in [
            (json!({"input": "missing.png"}), "input not found"),
            (json!({"input": src, "output": src}), "can't be the input"),
            (json!({"input": src, "output": "out.exe"}), "output must end with"),
            (json!({"input": src, "export_scale": 40}), "export_scale must be an integer from 1 to 16"),
            (json!({"input": src, "recipe": "newspaper"}), "recipe must be an object"),
            (json!({"input": 3}), "input must be a string"),
        ] {
            let r = call("dither_image", args);
            assert_eq!(r["isError"], true);
            assert!(r["content"][0]["text"].as_str().unwrap().contains(message), "{r}");
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn preview_is_the_box_mean() {
        let (w, h) = (1537, 1000);
        let mut data = vec![0u8; w * h * 4];
        for p in data.chunks_mut(4) {
            p[3] = 255;
        }
        data[0] = 255;
        let p = preview(&Image { width: w, height: h, data }).unwrap();
        let png = decode64(p["data"].as_str().unwrap());
        let img = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(img.dimensions(), (513, 334));
        assert_eq!(img.get_pixel(0, 0).0, [28, 0, 0, 255]);
    }

    fn decode64(s: &str) -> Vec<u8> {
        const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let v: Vec<u32> = s.bytes().filter(|&b| b != b'=').map(|b| T.iter().position(|&t| t == b).unwrap() as u32).collect();
        let mut out = Vec::new();
        for c in v.chunks(4) {
            let n = c.iter().enumerate().fold(0, |n, (i, &d)| n | d << (18 - 6 * i));
            out.extend(&[(n >> 16) as u8, (n >> 8) as u8, n as u8][..c.len() - 1]);
        }
        out
    }

    #[test]
    fn list_detect_check() {
        let all = data(&call("list_styles", json!({})));
        assert_eq!(all["algorithms"].as_array().unwrap().len(), engine::ALGORITHMS.len());
        assert_eq!(all["algorithms"][0], json!({"id": "threshold", "name": "Threshold", "group": "None"}));
        assert!(data(&call("list_styles", json!({"kind": "palettes"}))).get("looks").is_none());
        assert_eq!(call("list_styles", json!({"kind": "fonts"}))["isError"], true);
        let colors = data(&call("detect_colors", json!({"input": sample(), "count": 3})));
        assert_eq!(colors["colors"].as_array().unwrap().len(), 3);
        let r = data(&call("check_recipe", json!({"recipe": {"look": "newspaper", "scale": 999, "junk": 1}})));
        assert_eq!(r["recipe"]["scale"], 64);
        assert!(r["recipe"].get("junk").is_none());
    }
}
