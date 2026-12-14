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
        let img = Image {
            width: c["width"].as_u64().unwrap() as usize,
            height: c["height"].as_u64().unwrap() as usize,
            data: unhex(c["rgba"].as_str().unwrap()),
        };
        let out = match engine::dither(&img, &c["recipe"]) {
            Ok(res) => {
                let mut o = json!({"sha256": hex(&res.image.data)});
                if let Some(t) = &res.text {
                    o["text_sha256"] = json!(hex(t.as_bytes()));
                }
                o
            }
            Err(e) => json!({"error": e}),
        };
        println!("{out}");
    }
}
