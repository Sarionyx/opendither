//! Generates the algorithm table from spec/algorithms.json, the single source of truth.
use std::fmt::Write;

fn main() {
    let path = "../../spec/algorithms.json";
    println!("cargo:rerun-if-changed={path}");
    let text = std::fs::read_to_string(path).expect("spec/algorithms.json");
    let list: Vec<serde_json::Value> = serde_json::from_str(&text).expect("spec/algorithms.json is a JSON list");
    let mut out = String::from("&[\n");
    for a in &list {
        let field = |k: &str| a[k].as_str().unwrap_or_else(|| panic!("algorithm without {k}: {a}")).to_string();
        writeln!(out, "    Algorithm {{ id: {:?}, name: {:?}, group: {:?} }},", field("id"), field("name"), field("group")).unwrap();
    }
    out.push(']');
    let dest = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("algorithms.rs");
    std::fs::write(dest, out).unwrap();
}
