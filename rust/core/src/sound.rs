//! Sound effects of a recipe's `audio` (spec §16), bit-exact with the other engines.
use crate::{clamp, fract, lowbias32, num, rnd, seed32};
use serde_json::{Map, Value};
use std::sync::OnceLock;

pub struct AudioEffect {
    pub id: String,
    pub name: String,
    pub hint: String,
}

/// Every effect, in the order they apply (spec/audio-effects.json).
pub fn audio_effects() -> &'static [AudioEffect] {
    static E: OnceLock<Vec<AudioEffect>> = OnceLock::new();
    E.get_or_init(|| {
        let v: Value = serde_json::from_str(include_str!("../../../spec/audio-effects.json")).expect("spec/audio-effects.json");
        let field = |e: &Value, k: &str| e[k].as_str().unwrap().to_string();
        v.as_array().unwrap().iter().map(|e| AudioEffect { id: field(e, "id"), name: field(e, "name"), hint: field(e, "hint") }).collect()
    })
}

/// The effects that are on and their amounts, in order.
pub(crate) fn normalize(v: Option<&Value>) -> Vec<(String, f64)> {
    let empty = Map::new();
    let m = v.and_then(Value::as_object).unwrap_or(&empty);
    audio_effects().iter().map(|e| (e.id.clone(), clamp(num(m.get(&e.id), 0.0), 0.0, 100.0))).filter(|(_, a)| *a > 0.0).collect()
}

/// Apply `effects` ({id: amount}) to interleaved 16-bit samples. The seed is the recipe's.
pub fn apply_audio(samples: &[i16], channels: usize, rate: u32, effects: &Value, seed: i64) -> Vec<i16> {
    let fx = normalize(Some(effects));
    let mut out = samples.to_vec();
    let h = lowbias32(seed32(seed));
    for c in 0..channels {
        let mut x: Vec<f64> = samples.iter().skip(c).step_by(channels).map(|&v| v as f64).collect();
        for (id, amount) in &fx {
            for v in effect(id, &mut x, amount / 100.0, rate as usize, h, c) {
                *v = clamp((*v + 0.5).floor(), -32768.0, 32767.0);
            }
        }
        for (o, v) in out.iter_mut().skip(c).step_by(channels).zip(&x) {
            *o = *v as i16;
        }
    }
    out
}

/// Replaces `x` with the effect's result, before rounding.
fn effect<'a>(id: &str, x: &'a mut Vec<f64>, p: f64, rate: usize, h: u32, c: usize) -> &'a mut [f64] {
    let (n, r) = (x.len(), rate as f64);
    let delay = |s: f64| ((r * s).floor() as usize).max(1);
    let out: Vec<f64> = match id {
        "corrupt" => corrupt(x, p, rate, h),
        "loss" => loss(x, p),
        "downsample" => {
            let hold = 1 + (p * p * r / 1600.0 + 0.5).floor() as usize;
            (0..n).map(|i| x[i - i % hold]).collect()
        }
        "bitcrush" => {
            let q = (1u32 << (13.0 * p + 0.5).floor() as u32) as f64;
            x.iter().map(|v| (v / q + 0.5).floor() * q).collect()
        }
        "drive" => {
            let g = 40.0 * p * p;
            let a = (1.0 + g) * (1.0 - 0.5 * p);
            x.iter().map(|v| v * a / (1.0 + v.abs() / 32768.0 * g)).collect()
        }
        "robot" => x.iter().enumerate().map(|(i, v)| v * (1.0 - p) + v * swing(i as f64 * 55.0 / r) * p).collect(),
        "wobble" => {
            let d = p * r * 0.012;
            (0..n).map(|i| {
                let i = i as f64;
                let t = (i - d * (0.5 + 0.4 * swing(i * 0.7 / r) + 0.1 * swing(i * 6.0 / r))).max(0.0);
                let j = t.floor() as usize;
                x[j] + (x[(j + 1).min(n - 1)] - x[j]) * (t - j as f64)
            }).collect()
        }
        "noise" => x.iter().enumerate().map(|(i, v)| {
            let u = rnd(h, i as u32, 20 + c as u32);
            v + (u - 0.5) * 6000.0 * p + if u < 0.0002 * p { 16000.0 * p } else { 0.0 }
        }).collect(),
        "telephone" => {
            let (a, b) = (box_mean(x, rate / 12000), box_mean(x, rate / 800));
            (0..n).map(|i| x[i] * (1.0 - p) + (a[i] - b[i]) * 1.5 * p).collect()
        }
        "muffle" => box_mean(x, (p * p * r / 700.0).floor() as usize),
        "echo" => {
            let (d, f, m) = (delay(0.28), 0.3 + 0.35 * p, 0.7 * p);
            let mut y = vec![0.0; n];
            (0..n).map(|i| {
                let old = if i >= d { y[i - d] } else { 0.0 };
                y[i] = x[i] + f * old;
                x[i] + m * old
            }).collect()
        }
        "reverb" => {
            let g = 0.7 + 0.2 * p;
            let (mut wet, mut y) = (vec![0.0; n], vec![0.0; n]);
            for s in [0.0297, 0.0371, 0.0411, 0.0437] {
                let d = delay(s) + 23 * c;
                for i in 0..n {
                    let (a, b) = (if i >= d { y[i - d] } else { 0.0 }, if i > d { y[i - d - 1] } else { 0.0 });
                    y[i] = x[i] + g * (a + b) * 0.5;
                    wet[i] += y[i];
                }
            }
            for s in [0.005, 0.0017] {
                let d = delay(s) + 23 * c;
                for i in 0..n {
                    let old = if i >= d { y[i - d] } else { 0.0 };
                    y[i] = wet[i] + 0.5 * old;
                    wet[i] = old - wet[i];
                }
            }
            (0..n).map(|i| x[i] * (1.0 - 0.3 * p) + wet[i] * 0.15 * p).collect()
        }
        _ => return x,
    };
    *x = out;
    x
}

fn corrupt(x: &[f64], p: f64, rate: usize, h: u32) -> Vec<f64> {
    let n = x.len();
    let b_len = (rate / 16).max(1);
    let l = (b_len / 8).max(1);
    let mut out = Vec::with_capacity(n);
    for (b, block) in x.chunks(b_len).enumerate() {
        let k = b as u32;
        if rnd(h, k, 10) >= p * 0.8 {
            out.extend_from_slice(block);
            continue;
        }
        let kind = (rnd(h, k, 11) * 5.0).floor() as u32;
        let back = (b as i64 - 1 - (rnd(h, k, 12) * 8.0).floor() as i64).max(0) as usize * b_len;
        out.extend((0..block.len()).map(|i| match kind {
            0 => 0.0,
            1 => block[i % l],
            2 => block[block.len() - 1 - i],
            3 => x[back + i],
            _ => block[i - i % 32],
        }));
    }
    out
}

/// A smooth wave in [-1, 1] with period 1, made of two parabolas.
fn swing(t: f64) -> f64 {
    let t = fract(t);
    if t < 0.5 { 16.0 * t * (0.5 - t) } else { -16.0 * (t - 0.5) * (1.0 - t) }
}

/// Mean over the samples i - r … i + r, missing ones counting as 0 (sums of integers: exact).
fn box_mean(x: &[f64], r: usize) -> Vec<f64> {
    let mut acc: f64 = x.iter().take(r).sum();
    let size = (2 * r + 1) as f64;
    (0..x.len()).map(|i| {
        if i + r < x.len() {
            acc += x[i + r];
        }
        if i > r {
            acc -= x[i - r - 1];
        }
        acc / size
    }).collect()
}

struct Tables {
    cos: Vec<f64>,
    window: Vec<f64>,
}

/// Cosines and window rounded to 2^-24, so every engine has the same ones.
fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let pi = std::f64::consts::PI;
        let round = |v: f64| (v * 16777216.0 + 0.5).floor() / 16777216.0;
        Tables {
            cos: (0..1024).map(|i| round((2.0 * pi * i as f64 / 1024.0).cos())).collect(),
            window: (0..1024).map(|i| round((pi * (i as f64 + 0.5) / 1024.0).sin())).collect(),
        }
    })
}

fn fft(re: &mut [f64; 1024], im: &mut [f64; 1024], sign: f64) {
    let cos = &tables().cos;
    for i in 0..1024usize {
        let j = i.reverse_bits() >> (usize::BITS - 10);
        if j > i {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut half = 1;
    while half < 1024 {
        let step = 512 / half;
        for j in 0..half {
            let (wr, wi) = (cos[j * step], sign * cos[(j * step + 768) % 1024]);
            for a in (j..1024).step_by(2 * half) {
                let b = a + half;
                let tr = re[b] * wr - im[b] * wi;
                let ti = re[b] * wi + im[b] * wr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        half *= 2;
    }
}

fn loss(x: &[f64], p: f64) -> Vec<f64> {
    let n = x.len() as i64;
    let window = &tables().window;
    let keep = (512.0 * (1.0 - 0.85 * p)).floor() as usize;
    let lim = 0.01 * p * p;
    let mut out = vec![0.0; x.len()];
    let mut s = -512i64;
    while s < n {
        let (mut re, mut im) = ([0.0; 1024], [0.0; 1024]);
        for i in (0..1024).filter(|&i| s + i >= 0 && s + i < n) {
            re[i as usize] = x[(s + i) as usize] * window[i as usize];
        }
        fft(&mut re, &mut im, -1.0);
        let power: Vec<f64> = (0..=512).map(|k| re[k] * re[k] + im[k] * im[k]).collect();
        let top = power.iter().fold(0.0f64, |a, &b| a.max(b));
        for k in (0..=512).filter(|&k| k > keep || power[k] < lim * top) {
            for q in [k, (1024 - k) % 1024] {
                re[q] = 0.0;
                im[q] = 0.0;
            }
        }
        fft(&mut re, &mut im, 1.0);
        for i in (0..1024).filter(|&i| s + i >= 0 && s + i < n) {
            out[(s + i) as usize] += re[i as usize] / 1024.0 * window[i as usize];
        }
        s += 512;
    }
    out
}
