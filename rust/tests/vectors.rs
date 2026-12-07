//! The Rust engine must reproduce spec/test-vectors.json bit for bit, like the JS and Python engines.
use opendither::engine::{self, Image};
use serde_json::Value;
use sha2::{Digest, Sha256};

fn test_image(w: usize, h: usize) -> Image {
    let mut data = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) * 4;
            data[i] = ((x * 255) / (w - 1)) as u8;
            data[i + 1] = ((y * 255) / (h - 1)) as u8;
            data[i + 2] = ((x * x + 3 * x * y) % 256) as u8;
            data[i + 3] = (255 - (x * y) % 64) as u8;
        }
    }
    Image { width: w, height: h, data }
}

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn reproduces_reference_vectors() {
    let spec: Value = serde_json::from_str(include_str!("../../spec/test-vectors.json")).unwrap();
    let img = test_image(spec["width"].as_u64().unwrap() as usize, spec["height"].as_u64().unwrap() as usize);
    let mut failed = Vec::new();
    let cases = spec["cases"].as_array().unwrap();
    for case in cases {
        let res = engine::dither(&img, &case["settings"]).unwrap();
        let text = res.text.as_ref().map(|t| hex(t.as_bytes()));
        if hex(&res.image.data) != case["sha256"].as_str().unwrap() || text.as_deref() != case["text_sha256"].as_str() {
            failed.push(case["settings"].to_string());
        }
    }
    assert!(failed.is_empty(), "{} of {} vectors differ:\n{}", failed.len(), cases.len(), failed.join("\n"));
}

#[test]
fn every_algorithm_has_a_vector_and_matrices_are_permutations() {
    let spec = include_str!("../../spec/test-vectors.json");
    for a in engine::ALGORITHMS {
        assert!(spec.contains(&format!("\"algorithm\": \"{}\"", a.id)), "no vector for {}", a.id);
        if let Some((n, t)) = engine::get_matrix(a.id) {
            let mut ranks: Vec<usize> = t.iter().map(|v| (v * (n * n) as f64 - 0.5).round() as usize).collect();
            ranks.sort();
            assert_eq!(ranks, (0..n * n).collect::<Vec<_>>(), "{}", a.id);
        }
    }
}

#[test]
fn hostile_recipes_are_bounded() {
    let many: Vec<Value> = (0..300).map(|_| Value::from("#000")).collect();
    assert!(engine::resolve_palette(&Value::Array(many)).is_err());
    let s = engine::normalize(&serde_json::json!({"algorithm": "<script>", "scale": 1e9, "then": vec![serde_json::json!({"then": [{}]}); 20]}));
    assert_eq!(s.algorithm, "floyd-steinberg");
    assert_eq!(s.scale, 64);
    assert_eq!(s.then.len(), engine::MAX_PASSES);
    assert!(s.then[0].then.is_empty());
}

#[test]
fn chars_lowpoly_and_layers_are_normalized_and_bounded() {
    use serde_json::json;
    assert_eq!(engine::normalize(&json!({"chars": "a\u{e9}"})).chars, engine::DEFAULT_RAMP);
    assert_eq!(engine::normalize(&json!({"chars": "x".repeat(100)})).chars.len(), 64);
    assert_eq!(engine::normalize(&json!({"lowpoly": 1})).lowpoly, 0);
    assert_eq!(engine::normalize(&json!({"lowpoly": 999})).lowpoly, 64);
    let layer = json!({"select": "nope", "group": 99, "recipe": {"layers": [{}], "then": [{}]}});
    let s = engine::normalize(&json!({"layers": vec![layer; 20]}));
    assert_eq!(s.layers.len(), engine::MAX_LAYERS);
    assert_eq!(s.layers[0].select, engine::Select::Luminance);
    assert_eq!(s.layers[0].group, 3);
    assert!(s.layers[0].recipe.layers.is_empty() && s.layers[0].recipe.then.is_empty());
    assert_eq!(engine::normalize(&json!({"layers": [{"select": "hue"}]})).layers[0].max, 360.0);
}

#[test]
fn detect_groups_finds_the_colors() {
    let mut data = vec![0u8; 8 * 8 * 4];
    for i in 0..64 {
        data[i * 4 + 3] = 255;
        if i < 32 {
            data[i * 4] = 255;
        }
    }
    let mut g = engine::detect_groups(&Image { width: 8, height: 8, data }, 2);
    g.sort();
    assert_eq!(g, vec!["#000000", "#ff0000"]);
}
