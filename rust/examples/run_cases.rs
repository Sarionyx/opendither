//! Runs the cases of spec/tools/differential.py through the Rust engine.
//!   cargo run --release --example run_cases -- cases.json
//! prints one JSON line per case: {"sha256", "text_sha256"} or {"error"}.
use opendither::engine::{self, Image};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
}

fn main() {
    let path = std::env::args().nth(1).expect("usage: run_cases CASES.json");
    let cases: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for c in cases {
        let (width, height) = (c["width"].as_u64().unwrap() as usize, c["height"].as_u64().unwrap() as usize);
        let out = if let Some(frames) = c["frames"].as_array() {
            sequence(&c, frames, width, height)
        } else {
            let img = Image { width, height, data: unhex(c["rgba"].as_str().unwrap()) };
            let r = engine::recipe_at(&c["recipe"], c["time"].as_f64().unwrap_or(0.0)).to_json();
            match engine::dither(&img, &r) {
                Ok(res) => {
                    let mut o = json!({"sha256": hex(&res.image.data), "recipe": r});
                    if let Some(t) = &res.text {
                        o["text_sha256"] = json!(hex(t.as_bytes()));
                    }
                    o
                }
                Err(e) => json!({"error": e}),
            }
        };
        println!("{out}");
    }
}

/// A sequence: keyframes, boil and steady (spec §14).
fn sequence(c: &Value, frames: &[Value], width: usize, height: usize) -> Value {
    let mut digest = Sha256::new();
    let mut steady = engine::Steady::new();
    for (k, fr) in frames.iter().enumerate() {
        let img = Image { width, height, data: unhex(fr.as_str().unwrap()) };
        let mut r = engine::recipe_at(&c["recipe"], k as f64 / c["fps"].as_f64().unwrap());
        if c["boil"].as_bool().unwrap_or(false) {
            r.seed += k as i64;
        }
        match engine::dither(&img, &r.to_json()) {
            Ok(mut res) => {
                steady.apply(&img, &mut res.image, if r.ascii { 8 * r.scale } else { r.scale }, c["steady"].as_f64().unwrap_or(0.0));
                digest.update(&res.image.data);
            }
            Err(e) => return json!({"error": e}),
        }
    }
    json!({"sha256": digest.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>()})
}
