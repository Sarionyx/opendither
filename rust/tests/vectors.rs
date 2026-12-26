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

/// Sequence frame k: the left half (x < 32) moved right by 2k pixels, wrapping.
fn frame_of(img: &Image, k: usize) -> Image {
    let mut f = img.clone();
    for y in 0..img.height {
        for x in 0..32 {
            let sx = (x + 32 * 8 - 2 * k % 32) % 32;
            let (i, j) = ((y * img.width + x) * 4, (y * img.width + sx) * 4);
            f.data[i..i + 4].copy_from_slice(&img.data[j..j + 4]);
        }
    }
    f
}

#[test]
fn reproduces_reference_sequences() {
    let spec: Value = serde_json::from_str(include_str!("../../spec/test-vectors.json")).unwrap();
    let img = test_image(spec["width"].as_u64().unwrap() as usize, spec["height"].as_u64().unwrap() as usize);
    let (frames, fps) = (spec["frames"].as_u64().unwrap() as usize, spec["fps"].as_f64().unwrap());
    let mut failed = Vec::new();
    let seqs = spec["sequences"].as_array().unwrap();
    for q in seqs {
        let mut digest = Sha256::new();
        let mut steady = engine::Steady::new();
        let amount = q["anim"]["steady"].as_f64().unwrap_or(0.0);
        for k in 0..frames {
            let frame = frame_of(&img, k);
            let mut r = engine::recipe_at(&q["settings"], k as f64 / fps);
            if q["anim"]["boil"].as_bool().unwrap_or(false) {
                r.seed += k as i64;
            }
            let mut res = engine::dither(&frame, &r.to_json()).unwrap();
            if amount > 0.0 {
                steady.apply(&frame, &mut res.image, &r.to_json(), amount);
            }
            digest.update(&res.image.data);
        }
        let got: String = digest.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if got != q["sha256"].as_str().unwrap() {
            failed.push(q.to_string());
        }
    }
    assert!(failed.is_empty(), "{} of {} sequences differ:\n{}", failed.len(), seqs.len(), failed.join("\n"));
}

#[test]
fn reproduces_reference_sounds() {
    let spec: Value = serde_json::from_str(include_str!("../../spec/test-vectors.json")).unwrap();
    let mut samples = Vec::new();
    for i in 0..spec["sound_length"].as_i64().unwrap() {
        samples.push(((i * 7 % 800 - 400).abs() * 60 - 12000 + i * i % 4001) as i16);
        samples.push(if i % 12000 < 5000 { ((i * 37 % 400 - 200).abs() - 100) * 320 } else { 0 } as i16);
    }
    for c in spec["sounds"].as_array().unwrap() {
        let out = engine::apply_audio(&samples, 2, c["rate"].as_u64().unwrap() as u32, &c["audio"], c["seed"].as_i64().unwrap());
        let bytes: Vec<u8> = out.iter().flat_map(|v| v.to_le_bytes()).collect();
        assert_eq!(hex(&bytes), c["sha256"].as_str().unwrap(), "{c}");
    }
}

#[test]
fn keyframes_layer_colors_svg_and_palette_files() {
    use serde_json::json;
    let r = json!({"loop": true, "keyframes": [{"time": 0.5, "ease": "ease-out", "set": {"contrast": 60}}]});
    let c: Vec<f64> = [0.0, 0.25, 0.5, 0.75].iter().map(|&t| engine::recipe_at(&r, t).contrast).collect();
    assert_eq!(c, vec![0.0, 45.0, 0.0, 45.0]);
    let n = engine::normalize(&json!({"keyframes": [{"time": "2", "set": {"scale": "x", "gamma": 9, "invert": "yes"}}, {"time": -1, "ease": "bounce"}, 5]}));
    assert_eq!(n.keyframes.len(), 2);
    assert_eq!(n.to_json()["keyframes"], json!([{"time": 0, "ease": "linear", "set": {}}, {"time": 2, "ease": "linear", "set": {"gamma": 5, "invert": true}}]));
    let lay = &engine::normalize(&json!({"layers": [{"select": "group", "colors": ["#F00", " #00ff00 ", "nope", 3], "group": 9}]})).layers[0];
    assert_eq!((lay.colors.clone(), lay.groups, lay.group), (vec!["#ff0000".to_string(), "#00ff00".into()], 2, 1));
    let img = Image { width: 3, height: 2, data: vec![255, 0, 0, 255, 255, 0, 0, 255, 0, 0, 0, 0, 255, 0, 0, 255, 255, 0, 0, 255, 0, 0, 255, 255] };
    assert_eq!(engine::to_svg(&img), "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"3\" height=\"2\" viewBox=\"0 0 3 2\" shape-rendering=\"crispEdges\">\n\
        <rect x=\"0\" y=\"0\" width=\"2\" height=\"2\" fill=\"#ff0000\"/>\n<rect x=\"2\" y=\"1\" width=\"1\" height=\"1\" fill=\"#0000ff\"/>\n</svg>\n");
    assert_eq!(engine::palette_file(&[[255, 0, 0], [0, 17, 34]], "gpl"), "GIMP Palette\nName: OpenDither\n#\n255   0   0\t#ff0000\n  0  17  34\t#001122\n");
    assert_eq!(engine::palette_file(&[[255, 0, 0]], "hex"), "ff0000\n");
    assert_eq!(engine::read_palette_file("GIMP Palette\nName: x\n#\n255   0  0\tRed\n 1 2 300 \n").unwrap(), vec!["#ff0000", "#0102ff"]);
    assert_eq!(engine::read_palette_file(";paint\r\nFFAABBCC\r\n#00ff00\nzzz\n").unwrap(), vec!["#aabbcc", "#00ff00"]);
    assert!(engine::read_palette_file("nothing here").is_err());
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
