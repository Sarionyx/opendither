//! OpenDither desktop app (egui). Same layout and features as the Python app: menus, options bar,
//! tools, a Properties/Recipe panel, Navigator, split compare, zoom and pan, background rendering.
use crate::engine::{self, ColorMode, DitherResult, Image, Layer, Select, Settings};
use crate::io;
use crate::media::{self, Anim, Driver, Live};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, TextureHandle, TextureOptions, Vec2};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Instant;

mod panels;

/// The app never goes online: Help opens these in the browser.
const RELEASES: &str = "https://github.com/Sarionyx/opendither/releases";
const NEW_ISSUE: &str = "https://github.com/Sarionyx/opendither/issues/new/choose";

const FRAME: Color32 = Color32::from_rgb(0x1f, 0x1f, 0x1f);
const BAR: Color32 = Color32::from_rgb(0x2b, 0x2b, 0x2b);
const PANEL: Color32 = Color32::from_rgb(0x32, 0x32, 0x32);
const INPUT: Color32 = Color32::from_rgb(0x1e, 0x1e, 0x1e);
const PASTEBOARD: Color32 = Color32::from_rgb(0x1b, 0x1b, 0x1b);
const TEXT: Color32 = Color32::from_rgb(0xd6, 0xd6, 0xd6);
const DIM: Color32 = Color32::from_rgb(0x9b, 0x9b, 0x9b);
const ACCENT: Color32 = Color32::from_rgb(0x2d, 0x7f, 0xf9);
const ZOOM_STEPS: [f32; 21] = [1. / 16., 1. / 12., 1. / 8., 1. / 6., 0.25, 1. / 3., 0.5, 2. / 3., 1., 2., 3., 4., 5., 6., 8., 12., 16., 24., 32., 48., 64.];

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Hand,
    Zoom,
    Compare,
}

#[derive(PartialEq)]
enum Tab {
    Properties,
    Recipe,
}

type RenderMsg = (u64, Result<DitherResult, String>);

const SEEDED: [&str; 18] = ["random", "triangular", "rgb-noise", "floyd-noise", "value-noise", "clouds", "block-noise",
                            "line-noise", "column-noise", "row-shift", "truchet", "cells", "marble", "brushed", "zebra",
                            "column-shift", "block-shift", "melt"];
const FS_VARIANTS: [&str; 10] = ["floyd-noise", "floyd-blue", "edge-floyd", "pixel-sort-h", "pixel-sort-v", "row-shift",
                                 "column-shift", "block-shift", "wave-shift", "melt"];
const QUEUED: [&str; 6] = ["riemersma", "z-order", "spiral-scan", "dot-diffusion", "knoll-8", "knoll-4"];
/// one distinct style per detected layer
const DETECT_STYLES: [&str; 16] = ["bayer-8", "halftone-8", "lines-h", "floyd-steinberg", "crosshatch-8", "blue-noise",
    "dots-offset-8", "atkinson", "diagonal", "cluster-8", "waves-16", "stucki", "weave-8", "lines-v", "bricks-8", "r2"];
const RECORD_FPS: f64 = 30.0;

/// Records what the canvas shows at a constant frame rate.
struct Recorder {
    enc: media::Encoder,
    t0: Instant,
    n: usize,
    last: Image,
    path: PathBuf,
}

/// A video export running on a background thread.
struct ExportJob {
    done: Arc<AtomicUsize>,
    total: Arc<AtomicUsize>,
    cancel: Arc<AtomicBool>,
    rx: mpsc::Receiver<Result<usize, String>>,
    name: String,
}

pub struct App {
    settings: Settings,
    preset: Option<String>,
    colors: Vec<[u8; 3]>,
    src: Option<Arc<Image>>,
    name: String,
    original: Option<TextureHandle>,
    result: Option<DitherResult>,
    result_tex: Option<TextureHandle>,
    // rendering: one background job at a time, latest settings win
    tx: mpsc::Sender<RenderMsg>,
    rx: mpsc::Receiver<RenderMsg>,
    busy: bool,
    job: u64,
    rendered_key: String,
    // view
    zoom: f32,
    pan: Vec2,
    fit_pending: bool,
    tool: Tool,
    compare: bool,
    split: f32,
    split_drag: bool,
    split_wheel: Option<Instant>,
    show_original: bool,
    export_scale: usize,
    tab: Tab,
    recipe_text: String,
    hex_text: Option<String>,
    status: String,
    show_about: bool,
    show_ffmpeg: bool,
    ffmpeg_found: bool,
    // live sources and animation (spec §14)
    anim: Anim,
    level: f64,
    frame: u64,
    t0: Instant,
    live: Option<Live>,
    live_first: bool,
    new_frame: bool,
    mic: Option<media::Mic>,
    recorder: Option<Recorder>,
    export_job: Option<ExportJob>,
    // layers panel
    detect_n: usize,
    groups: HashMap<usize, Vec<[u8; 3]>>,
    chars_text: String,
    steady: Arc<Mutex<engine::Steady>>,
    // undo: recipes, and where we are among them
    past: Vec<String>,
    past_at: usize,
    gallery: Option<panels::Gallery>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext, open: Option<PathBuf>) -> Self {
        style(&cc.egui_ctx);
        let (tx, rx) = mpsc::channel();
        let mut app = App {
            settings: Settings::default(),
            preset: Some("1-bit".into()),
            colors: engine::resolve_palette(&json!("1-bit")).unwrap(),
            src: None,
            name: "Untitled".into(),
            original: None,
            result: None,
            result_tex: None,
            tx,
            rx,
            busy: false,
            job: 0,
            rendered_key: String::new(),
            zoom: 1.0,
            pan: Vec2::ZERO,
            fit_pending: false,
            tool: Tool::Hand,
            compare: false,
            split: 0.5,
            split_drag: false,
            split_wheel: None,
            show_original: false,
            export_scale: 1,
            tab: Tab::Properties,
            recipe_text: String::new(),
            hex_text: None,
            status: String::new(),
            show_about: false,
            show_ffmpeg: false,
            ffmpeg_found: media::has_ffmpeg(),
            anim: Anim::default(),
            level: 0.0,
            frame: 0,
            t0: Instant::now(),
            live: None,
            live_first: false,
            new_frame: false,
            mic: None,
            recorder: None,
            export_job: None,
            detect_n: 4,
            groups: HashMap::new(),
            chars_text: String::new(),
            steady: Arc::new(Mutex::new(engine::Steady::new())),
            past: Vec::new(),
            past_at: 0,
            gallery: None,
        };
        // restore the last recipe
        if let Some(r) = cc.storage.and_then(|s| s.get_string("recipe")).and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
            app.apply_recipe(&r);
        }
        if let Some(p) = open {
            app.open_path(&cc.egui_ctx, p);
        }
        app
    }

    // ------------------------------------------------------------ recipe state
    fn recipe(&self) -> Value {
        let mut v = self.settings.to_json();
        v["palette"] = match &self.preset {
            Some(id) => json!(id),
            None => Value::Array(self.colors.iter().map(|c| json!(engine::to_hex(*c))).collect()),
        };
        v
    }

    fn apply_recipe(&mut self, v: &Value) -> bool {
        let s = engine::normalize(v);
        let colors = match engine::resolve_palette(&s.palette) {
            Ok(c) => c,
            Err(e) => {
                self.status = e;
                return false;
            }
        };
        self.preset = s.palette.as_str().filter(|id| engine::find_palette(id).is_some()).map(String::from);
        self.colors = colors;
        self.settings = s;
        true
    }

    fn set_preset(&mut self, id: &str) {
        self.preset = Some(id.into());
        self.colors = engine::resolve_palette(&json!(id)).unwrap();
    }

    fn colors_changed(&mut self) {
        self.preset = None;
        self.settings.adaptive = 0;
    }

    // ------------------------------------------------------------ documents
    fn open_path(&mut self, ctx: &egui::Context, path: PathBuf) {
        if path.extension().map_or(false, |e| e.eq_ignore_ascii_case("json")) {
            match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str::<Value>(&t).map_err(|e| e.to_string())) {
                Ok(v) => {
                    if self.apply_recipe(&v) {
                        self.status = "Recipe loaded".into();
                    }
                }
                Err(e) => self.status = format!("Invalid recipe: {e}"),
            }
            return;
        }
        if media::is_video(&path) {
            self.open_video(ctx, path);
            return;
        }
        self.stop_live();
        match io::load(&path) {
            Ok(img) => {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("image").to_string();
                self.load_image(ctx, img, name);
            }
            Err(e) => self.status = format!("Could not open {}: {e}", path.display()),
        }
    }

    fn load_image(&mut self, ctx: &egui::Context, img: Image, name: String) {
        self.original = Some(texture(ctx, "original", &img));
        self.src = Some(Arc::new(img));
        self.name = name;
        self.result = None;
        self.result_tex = None;
        self.rendered_key.clear();
        self.fit_pending = true;
        self.groups.clear();
    }

    fn close(&mut self) {
        if self.recorder.is_some() {
            self.toggle_record();
        }
        self.stop_live();
        self.src = None;
        self.original = None;
        self.result = None;
        self.result_tex = None;
    }

    fn open_dialog(&mut self, ctx: &egui::Context) {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Images and videos", &["png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff", "mp4", "mov", "m4v", "webm", "mkv", "avi"])
            .add_filter("Recipes", &["json"])
            .pick_file()
        {
            self.open_path(ctx, p);
        }
    }

    fn export_dialog(&mut self) {
        let Some(res) = &self.result else {
            self.status = "Open an image first".into();
            return;
        };
        let stem = self.name.rsplit_once('.').map_or(self.name.as_str(), |(s, _)| s).to_string();
        if let Some(src) = self.live.as_ref().and_then(|l| l.path.clone()) {
            // a video exports every frame, with its sound
            let dlg = rfd::FileDialog::new().set_file_name(format!("{stem}-dithered.mp4"))
                .add_filter("MP4 video", &["mp4"]).add_filter("QuickTime", &["mov"]).add_filter("WebM video", &["webm"]).add_filter("GIF", &["gif"])
                .add_filter("Current frame (PNG)", &["png"]);
            if let Some(p) = dlg.save_file() {
                if is_movie(&p) {
                    self.export_video(Some(src), p);
                } else {
                    self.status = match io::save(res, &p, self.export_scale) {
                        Ok(()) => "Exported the current frame".into(),
                        Err(e) => format!("Could not save: {e}"),
                    };
                }
            }
            return;
        }
        // a still image with keyframes can be saved as its animation
        let animated = self.live.is_none() && !self.settings.keyframes.is_empty();
        let mut dlg = rfd::FileDialog::new().set_file_name(format!("{stem}-dithered.{}", if animated { "gif" } else { "png" }));
        if animated {
            dlg = dlg.add_filter("GIF", &["gif"]).add_filter("MP4 video", &["mp4"]).add_filter("QuickTime", &["mov"]).add_filter("WebM video", &["webm"]);
        }
        dlg = dlg.add_filter(if animated { "Current frame (PNG)" } else { "PNG" }, &["png"]).add_filter("WebP", &["webp"]).add_filter("JPEG", &["jpg", "jpeg"])
            .add_filter("BMP", &["bmp"]).add_filter("TIFF", &["tif", "tiff"]).add_filter("SVG", &["svg"]);
        if res.text.is_some() {
            dlg = dlg.add_filter("ASCII text", &["txt"]);
        }
        if let Some(p) = dlg.save_file() {
            if animated && is_movie(&p) {
                self.export_video(None, p);
                return;
            }
            self.status = match io::save(res, &p, self.export_scale) {
                Ok(()) => format!("Exported {}", p.file_name().and_then(|n| n.to_str()).unwrap_or("")),
                Err(e) => format!("Could not save: {e}"),
            };
        }
    }

    fn save_recipe_dialog(&mut self) {
        if let Some(p) = rfd::FileDialog::new().set_file_name("my-look.recipe.json").add_filter("Recipe", &["json"]).save_file() {
            let text = serde_json::to_string_pretty(&self.recipe()).unwrap();
            self.status = match std::fs::write(&p, text) {
                Ok(()) => "Recipe saved".into(),
                Err(e) => format!("Could not save: {e}"),
            };
        }
    }

    fn copy_result(&mut self) {
        let Some(res) = &self.result else { return };
        let img = io::upscale(&res.image, self.export_scale);
        let data = arboard::ImageData { width: img.width, height: img.height, bytes: img.data.into() };
        self.status = match arboard::Clipboard::new().and_then(|mut c| c.set_image(data)) {
            Ok(()) => "Copied to clipboard".into(),
            Err(e) => format!("Copy failed: {e}"),
        };
    }

    fn paste_image(&mut self, ctx: &egui::Context) {
        match arboard::Clipboard::new().and_then(|mut c| c.get_image()) {
            Ok(img) if (img.width * img.height) as u64 <= io::MAX_PIXELS => {
                let img = Image { width: img.width, height: img.height, data: img.bytes.into_owned() };
                self.load_image(ctx, img, "Pasted image.png".into());
            }
            Ok(_) => self.status = "The pasted image is too large".into(),
            Err(_) => self.status = "No image on the clipboard".into(),
        }
    }

    // ------------------------------------------------------------ live sources, animation, recording
    /// True when FFmpeg is installed; otherwise explain how to get it.
    fn need_ffmpeg(&mut self) -> bool {
        self.ffmpeg_found = media::has_ffmpeg();
        self.show_ffmpeg = !self.ffmpeg_found;
        self.ffmpeg_found
    }

    fn open_video(&mut self, ctx: &egui::Context, path: PathBuf) {
        if !self.need_ffmpeg() {
            return;
        }
        self.stop_live();
        let c = ctx.clone();
        match Live::video(&path, move || c.request_repaint()) {
            Ok(l) => {
                self.live = Some(l);
                self.live_first = true;
            }
            Err(e) => self.status = e,
        }
    }

    fn toggle_camera(&mut self, ctx: &egui::Context) {
        if self.live.as_ref().map_or(false, |l| l.camera) {
            self.stop_live();
            return;
        }
        if !self.need_ffmpeg() {
            return;
        }
        self.stop_live();
        let c = ctx.clone();
        match Live::camera(move || c.request_repaint()) {
            Ok(l) => {
                self.live = Some(l);
                self.live_first = true;
            }
            Err(e) => self.status = e,
        }
    }

    fn toggle_play(&mut self, ctx: &egui::Context) {
        let Some(l) = &mut self.live else { return };
        if l.camera {
            return;
        }
        if l.playing() {
            l.pause();
        } else {
            let c = ctx.clone();
            if let Err(e) = l.play(move || c.request_repaint()) {
                self.status = e;
            }
        }
    }

    /// Stops the video or camera; the last frame stays open as a normal document.
    fn stop_live(&mut self) {
        if let Some(l) = self.live.take() {
            if self.src.is_some() {
                self.name = format!("{} frame.png", l.name.rsplit_once('.').map_or(l.name.as_str(), |(s, _)| s));
            }
        }
    }

    fn set_driver(&mut self, d: Driver) {
        self.anim.driver = d;
        self.mic = None;
        match d {
            Driver::Mic => match media::Mic::start() {
                Ok(m) => self.mic = Some(m),
                Err(e) => {
                    self.status = e;
                    self.anim.driver = Driver::Off;
                }
            },
            Driver::Media if !self.live.as_ref().map_or(false, |l| l.sound) => self.status = "Open a video with sound to use it".into(),
            Driver::Off => self.level = 0.0,
            _ => {}
        }
    }

    /// Runs once per UI frame: the driver level, new live frames, recording.
    fn live_tick(&mut self, ctx: &egui::Context) {
        let raw = match self.anim.driver {
            Driver::Pulse => media::pulse(self.t0.elapsed().as_secs_f64(), self.anim.bpm),
            Driver::Mic => self.mic.as_ref().map_or(0.0, |m| media::load_level(&m.level)),
            Driver::Media => self.live.as_ref().map_or(0.0, |l| media::load_level(&l.level)),
            Driver::Off => 0.0,
        };
        self.level = media::smooth(self.level, raw);
        if self.moving() || self.recorder.is_some() {
            ctx.request_repaint();
        }
        let mut frame = None;
        if let Some(l) = &self.live {
            if let Some(e) = l.error.lock().unwrap().take() {
                self.status = e;
            }
            // even while a render runs: an animation always has one running
            frame = l.latest.lock().unwrap().take();
        }
        if let Some(img) = frame {
            let resized = self.src.as_ref().map_or(true, |s| s.width != img.width || s.height != img.height);
            if self.live_first || resized {
                self.live_first = false;
                let name = self.live.as_ref().map_or_else(|| "video".into(), |l| l.name.clone());
                self.load_image(ctx, img, name);
            } else {
                self.original = Some(texture(ctx, "original", &img));
                self.src = Some(Arc::new(img));
            }
            self.new_frame = true;
        }
        self.sound_tick(ctx);
        self.record_fill();
    }

    fn toggle_record(&mut self) {
        if let Some(r) = self.recorder.take() {
            let n = r.n;
            let name = r.path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
            self.status = match r.enc.finish() {
                Ok(()) => format!("Saved {name} ({n} frames)"),
                Err(e) => e,
            };
            return;
        }
        let Some(res) = &self.result else {
            self.status = "Open an image, a video or the camera first".into();
            return;
        };
        let img = res.image.clone();
        if !self.need_ffmpeg() {
            return;
        }
        let stem = self.name.rsplit_once('.').map_or(self.name.as_str(), |(s, _)| s).to_string();
        let Some(path) = rfd::FileDialog::new().set_file_name(format!("{stem}-live.mp4"))
            .add_filter("MP4 video", &["mp4"]).add_filter("WebM video", &["webm"]).add_filter("GIF", &["gif"]).save_file() else { return };
        match media::Encoder::new(&path, img.width, img.height, RECORD_FPS, media::Sound::None, self.export_scale) {
            Ok(enc) => {
                self.recorder = Some(Recorder { enc, t0: Instant::now(), n: 0, last: img, path });
                self.status = "Recording what you see. For a video file with its sound, use Export instead.".into();
            }
            Err(e) => self.status = e,
        }
    }

    fn record_push(&mut self, img: &Image) {
        if let Some(r) = &mut self.recorder {
            if r.last.width == img.width && r.last.height == img.height {
                r.last = img.clone();
            }
        }
        self.record_fill();
    }

    /// Writes frames up to now, repeating the latest result.
    fn record_fill(&mut self) {
        let Some(r) = &mut self.recorder else { return };
        let target = (r.t0.elapsed().as_secs_f64() * RECORD_FPS) as usize + 1;
        let mut failed = None;
        while r.n < target {
            if let Err(e) = r.enc.write(&r.last) {
                failed = Some(e);
                break;
            }
            r.n += 1;
        }
        if let Some(e) = failed {
            self.status = format!("Recording stopped: {e}");
            if let Some(r) = self.recorder.take() {
                r.enc.abort();
            }
        }
    }

    /// Every frame of a video, or the animation of the still image (`src` None), on a thread.
    fn export_video(&mut self, src: Option<PathBuf>, dst: PathBuf) {
        if !self.need_ffmpeg() {
            return;
        }
        let (done, total, cancel) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(1)), Arc::new(AtomicBool::new(false)));
        let (tx, rx) = mpsc::channel();
        let mut anim = self.anim.clone();
        if anim.driver == Driver::Mic {
            anim.driver = Driver::Off; // the microphone can't follow an offline render
        }
        let (recipe, scale) = (self.recipe(), self.export_scale);
        let still = self.src.clone();
        let (d2, t2, c2) = (done.clone(), total.clone(), cancel.clone());
        std::thread::spawn(move || {
            let progress = |n, t| {
                d2.store(n, Ordering::Relaxed);
                t2.store(t, Ordering::Relaxed);
                !c2.load(Ordering::Relaxed)
            };
            let r = match (&src, &still) {
                (Some(src), _) => media::render_video(src, &dst, &recipe, &anim, 0, scale, progress),
                (None, Some(img)) => media::render_still(img, &dst, &recipe, &anim, RECORD_FPS, None, scale, progress),
                _ => Err("Open an image first".into()),
            };
            let _ = tx.send(r);
        });
        let name = self.name.clone();
        self.export_job = Some(ExportJob { done, total, cancel, rx, name });
    }

    // ------------------------------------------------------------ layers (spec §13)
    fn base_style(&self, algo: &str) -> Settings {
        let mut r = engine::normalize(&json!({
            "algorithm": algo, "colorMode": self.settings.color_mode.as_str(), "adaptive": self.settings.adaptive,
            "palette": self.recipe()["palette"].clone(),
        }));
        r.layers.clear();
        r
    }

    fn group_swatches(&mut self, n: usize) -> Vec<[u8; 3]> {
        let Some(src) = &self.src else { return Vec::new() };
        self.groups.entry(n).or_insert_with(|| {
            engine::detect_groups(src, n).iter().filter_map(|h| engine::parse_hex(h).ok()).collect()
        }).clone()
    }

    fn detect_layers(&mut self, colors: bool) {
        let mut k = self.detect_n.clamp(2, 8);
        // the detected colors are stored in the layers, so they keep following the same colors in a video (spec §13)
        let found: Vec<String> = if colors { self.group_swatches(k).into_iter().map(engine::to_hex).collect() } else { Vec::new() };
        if colors && !found.is_empty() {
            k = k.min(found.len());
        }
        self.settings.layers = (0..k).map(|i| Layer {
            select: if colors { Select::Group } else { Select::Luminance },
            min: if colors { 0.0 } else { (256.0 * i as f64 / k as f64).round() },
            max: if colors { 255.0 } else { (256.0 * (i + 1) as f64 / k as f64).round() - 1.0 },
            groups: if found.is_empty() { k } else { found.len() },
            group: i,
            colors: found.clone(),
            recipe: self.base_style(DETECT_STYLES[i]),
        }).collect();
    }

    fn layers_panel(&mut self, ui: &mut egui::Ui) {
        row(ui, "Detect", |ui, label| {
            ui.add(egui::DragValue::new(&mut self.detect_n).range(2..=8)).labelled_by(label).on_hover_text("How many layers to detect");
            if ui.small_button("Colors").on_hover_text("One layer per main color of the image").clicked() {
                self.detect_layers(true);
            }
            if ui.small_button("Tones").on_hover_text("One layer per brightness band").clicked() {
                self.detect_layers(false);
            }
            if ui.small_button("+ Add").clicked() && self.settings.layers.len() < engine::MAX_LAYERS {
                let recipe = self.base_style("bayer-8");
                self.settings.layers.push(Layer { select: Select::Luminance, min: 0.0, max: 127.0, groups: 4, group: 0, colors: Vec::new(), recipe });
            }
        });
        if self.settings.layers.is_empty() {
            ui.label(egui::RichText::new("No layers: the base settings cover the whole image. Detect or add layers to give parts of the image their own style.").small().color(DIM));
        }
        let mut remove = None;
        for i in 0..self.settings.layers.len() {
            let l = &self.settings.layers[i];
            let fixed: Vec<[u8; 3]> = l.colors.iter().filter_map(|h| engine::parse_hex(h).ok()).collect();
            let colors = if l.select != Select::Group || !fixed.is_empty() { fixed } else { self.group_swatches(l.groups) };
            let mut restyle = None;
            let mut regroup = false;
            egui::Frame::group(ui.style()).show(ui, |ui| {
                let l = &mut self.settings.layers[i];
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("{}", i + 1)).color(DIM));
                    let before = l.select;
                    egui::ComboBox::from_id_salt(("select", i)).width(ui.available_width() - 34.0).selected_text(select_name(l.select)).show_ui(ui, |ui| {
                        for sel in [Select::Luminance, Select::Edge, Select::Hue, Select::Group] {
                            ui.selectable_value(&mut l.select, sel, select_name(sel));
                        }
                    });
                    if l.select != before {
                        (l.min, l.max) = match l.select { Select::Edge => (24.0, 255.0), Select::Hue => (0.0, 60.0), _ => (0.0, 127.0) };
                        (l.groups, l.group) = (4, 0);
                        l.colors.clear();
                    }
                    if ui.small_button("×").on_hover_text("Remove layer").clicked() {
                        remove = Some(i);
                    }
                });
                if l.select == Select::Group {
                    row(ui, "Group", |ui, label| {
                        if ui.add(egui::DragValue::new(&mut l.groups).range(2..=16)).labelled_by(label).on_hover_text("Number of color groups").changed() {
                            l.group = 0;
                            regroup = !l.colors.is_empty();
                        }
                        for (k, c) in colors.iter().enumerate() {
                            let (r, resp) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
                            ui.painter().rect_filled(r, 2.0, Color32::from_rgb(c[0], c[1], c[2]));
                            let stroke = if k == l.group { Stroke::new(2.0, ACCENT) } else { Stroke::new(1.0, Color32::BLACK) };
                            ui.painter().rect_stroke(r, 2.0, stroke, egui::StrokeKind::Outside);
                            if resp.on_hover_text(format!("Group {}  {}", k + 1, engine::to_hex(*c))).clicked() {
                                l.group = k;
                            }
                        }
                    });
                } else {
                    let top = if l.select == Select::Hue { 360.0 } else { 255.0 };
                    row(ui, if l.select == Select::Hue { "Hue (°)" } else { "Range" }, |ui, label| {
                        ui.add(egui::DragValue::new(&mut l.min).range(0.0..=top)).labelled_by(label)
                            .on_hover_text("Cells between min and max. If min is above max, the range wraps around.");
                        ui.label("–");
                        ui.add(egui::DragValue::new(&mut l.max).range(0.0..=top));
                    });
                }
                row(ui, "Style", |ui, label| {
                    let (resp, picked) = panels::style_combo(ui, ("style", i), ui.available_width(), &l.recipe.algorithm);
                    resp.labelled_by(label);
                    restyle = picked;
                });
                row(ui, "Pixel Size", |ui, label| {
                    ui.add(egui::DragValue::new(&mut l.recipe.scale).range(1..=64)).labelled_by(label);
                    ui.checkbox(&mut l.recipe.ascii, "Symbols");
                });
            });
            if let Some(s) = restyle {
                let (scale, ascii) = (self.settings.layers[i].recipe.scale, self.settings.layers[i].recipe.ascii);
                let keep = matches!(s, panels::Style::Algo(_));
                let mut r = self.styled(s, scale);
                r.ascii = if keep { ascii } else { r.ascii };
                self.settings.layers[i].recipe = r;
            }
            if regroup {
                // the colors are fixed in the layer: find them again for the new count
                let found = self.group_swatches(self.settings.layers[i].groups);
                self.settings.layers[i].colors = found.into_iter().map(engine::to_hex).collect();
            }
        }
        if let Some(i) = remove {
            self.settings.layers.remove(i);
        }
    }

    fn animate_panel(&mut self, ui: &mut egui::Ui) {
        let mut driver = self.anim.driver;
        let name = |d: Driver| media::DRIVERS.iter().find(|x| x.0 == d).map_or("", |x| x.1);
        row(ui, "Driver", |ui, label| {
            egui::ComboBox::from_id_salt("driver").width(ui.available_width()).selected_text(name(driver)).show_ui(ui, |ui| {
                for (d, n) in media::DRIVERS {
                    ui.selectable_value(&mut driver, d, n);
                }
            }).response.labelled_by(label);
        });
        if driver != self.anim.driver {
            self.set_driver(driver);
        }
        if self.anim.driver != Driver::Off {
            row(ui, "Level", |ui, _label| ui.add(egui::ProgressBar::new(self.level as f32).desired_height(6.0)));
            let target = media::TARGETS.iter().find(|t| t.0 == self.anim.target).map_or("", |t| t.1);
            row(ui, "Moves", |ui, label| {
                egui::ComboBox::from_id_salt("target").width(ui.available_width()).selected_text(target).show_ui(ui, |ui| {
                    for (id, n) in media::TARGETS {
                        ui.selectable_value(&mut self.anim.target, id.to_string(), n);
                    }
                }).response.labelled_by(label);
            });
            let mut amt = self.anim.amount * 100.0;
            if slider(ui, "Amount", &mut amt, 0.0..=100.0, 1.0) {
                self.anim.amount = amt / 100.0;
            }
            if self.anim.driver == Driver::Pulse {
                slider(ui, "BPM", &mut self.anim.bpm, 30.0..=240.0, 1.0);
            }
        }
        row(ui, "", |ui, _label| ui.checkbox(&mut self.anim.boil, "Boil (new seed each frame)")
            .on_hover_text("Noise, glitch and low-poly styles shimmer"));
        ui.scope(|ui| slider(ui, "Steady", &mut self.anim.steady, 0.0..=16.0, 0.5)).response
            .on_hover_text("Keep the dots still where the picture does not change (0 = off). Higher values ignore more change, like video noise.");
    }

    // ------------------------------------------------------------ rendering
    fn pump_render(&mut self, ctx: &egui::Context) {
        while let Ok((job, res)) = self.rx.try_recv() {
            if job == self.job {
                self.busy = false;
            }
            match res {
                Ok(r) => {
                    self.result_tex = Some(texture(ctx, "result", &r.image));
                    self.record_push(&r.image);
                    self.result = Some(r);
                }
                Err(e) => self.status = e,
            }
        }
        let Some(src) = &self.src else { return };
        let key = self.recipe().to_string();
        let moving = self.moving() || self.new_frame;
        if self.busy || (key == self.rendered_key && !moving) {
            return;
        }
        self.new_frame = false;
        self.busy = true;
        self.job += 1;
        self.rendered_key = key;
        let recipe = media::animate(&self.recipe(), &self.anim, self.level, self.frame, self.anim_time());
        self.frame += 1;
        let (steady, amount) = (self.steady.clone(), self.anim.steady);
        let (job, tx, src, ctx) = (self.job, self.tx.clone(), src.clone(), ctx.clone());
        std::thread::spawn(move || {
            let res = engine::dither(&src, &recipe).map(|mut r| {
                steady.lock().unwrap().apply(&src, &mut r.image, &recipe, amount); // renders run one at a time, in order
                r
            });
            let _ = tx.send((job, res));
            ctx.request_repaint();
        });
    }

    // ------------------------------------------------------------ view
    fn image_size(&self) -> Vec2 {
        self.src.as_ref().map_or(Vec2::ZERO, |s| Vec2::new(s.width as f32, s.height as f32))
    }

    fn fit(&mut self, area: Rect, ppp: f32) {
        let size = self.image_size();
        if size.x == 0.0 {
            return;
        }
        let mut z = ((area.width() - 48.0) * ppp / size.x).min((area.height() - 48.0) * ppp / size.y);
        if z > 1.0 {
            z = z.floor();
        }
        self.zoom = z.max(1.0 / 32.0);
        self.pan = (area.size() - size * self.zoom / ppp) / 2.0;
    }

    fn zoom_at(&mut self, z: f32, at: Vec2, ppp: f32) {
        let z = z.clamp(1.0 / 32.0, 64.0);
        let img = (at - self.pan) / (self.zoom / ppp);
        self.zoom = z;
        self.pan = at - img * (z / ppp);
    }

    fn step_zoom(&mut self, dir: i32, at: Vec2, ppp: f32) {
        let z = self.zoom;
        let next = if dir > 0 {
            ZOOM_STEPS.iter().copied().find(|s| *s > z + 1e-4).unwrap_or(z)
        } else {
            ZOOM_STEPS.iter().rev().copied().find(|s| *s < z - 1e-4).unwrap_or(z)
        };
        self.zoom_at(next, at, ppp);
    }

    /// What a first launch shows: how to start, and whether video can work.
    fn welcome(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        let area = Rect::from_center_size(rect.center(), Vec2::new(520.0, 170.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new("OpenDither").size(24.0).strong());
                ui.label("Dither an image, a video or your camera.");
                ui.add_space(6.0);
                ui.allocate_ui_with_layout(Vec2::new(330.0, 26.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    if ui.add_sized([170.0, 26.0], egui::Button::new("Open Image or Video…")).clicked() { self.open_dialog(&ctx); }
                    if ui.add_sized([150.0, 26.0], egui::Button::new("Try the Sample")).clicked() {
                        self.load_image(&ctx, sample(), "sample.png".into());
                    }
                });
                ui.add_space(4.0);
                ui.label(egui::RichText::new("or drop a file here, or paste an image (Ctrl+V). Recipe files (.json) work too.").color(DIM));
                if !self.ffmpeg_found && ui.link("Video and the camera need FFmpeg: how to install it").clicked() {
                    self.show_ffmpeg = true;
                }
            });
        });
    }

    fn canvas(&mut self, ui: &mut egui::Ui) {
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let ppp = ui.ctx().pixels_per_point();
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, PASTEBOARD);
        let Some(orig) = self.original.clone() else {
            self.welcome(ui, rect);
            return;
        };
        if self.fit_pending {
            self.fit(rect, ppp);
            self.fit_pending = false;
        }
        // input: wheel zoom, tools, middle-drag or space-drag pan
        let (space, alt) = ui.input(|i| (i.key_down(egui::Key::Space), i.modifiers.alt));
        // the compare divider moves with any tool, and with the wheel over it (a scroll keeps moving it
        // when it has left the pointer behind)
        let width = self.image_size().x * self.zoom / ppp;
        let split_x = rect.min.x + self.pan.x + width * self.split;
        let near = |p: Pos2| self.compare && self.result_tex.is_some() && !space && (p.x - split_x).abs() <= 11.0;
        let over_split = resp.hover_pos().is_some_and(near);
        if resp.drag_started_by(egui::PointerButton::Primary) {
            self.split_drag = ui.input(|i| i.pointer.press_origin()).is_some_and(near);
        }
        self.split_drag &= resp.dragged_by(egui::PointerButton::Primary);
        if let Some(pos) = resp.hover_pos() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 && self.compare && (over_split || self.split_wheel.is_some_and(|t| t.elapsed().as_millis() < 700)) {
                self.split_wheel = Some(Instant::now());
                self.split = (self.split - scroll / 1500.0).clamp(0.0, 1.0);
            } else if scroll != 0.0 {
                self.zoom_at(self.zoom * (scroll * 0.0018).exp(), pos - rect.min, ppp);
            }
        }
        let panning = !self.split_drag && resp.dragged_by(egui::PointerButton::Middle) || (!self.split_drag && resp.dragged_by(egui::PointerButton::Primary) && (space || self.tool == Tool::Hand));
        if panning {
            self.pan += resp.drag_delta();
        } else if self.split_drag || self.tool == Tool::Compare && (resp.dragged_by(egui::PointerButton::Primary) || resp.clicked()) {
            if let Some(p) = resp.interact_pointer_pos() {
                self.split = ((p.x - rect.min.x - self.pan.x) / width).clamp(0.0, 1.0);
            }
        } else if self.tool == Tool::Zoom && resp.clicked() && !space {
            if let Some(p) = resp.interact_pointer_pos() {
                self.step_zoom(if alt { -1 } else { 1 }, p - rect.min, ppp);
            }
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(match (self.tool, space || panning) {
                _ if self.split_drag || over_split => egui::CursorIcon::ResizeHorizontal,
                (_, true) | (Tool::Hand, _) => if panning { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab },
                (Tool::Zoom, _) => if alt { egui::CursorIcon::ZoomOut } else { egui::CursorIcon::ZoomIn },
                (Tool::Compare, _) => egui::CursorIcon::ResizeHorizontal,
            });
        }

        let size = self.image_size() * self.zoom / ppp;
        let img_rect = Rect::from_min_size(rect.min + self.pan, size);
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        painter.rect_filled(img_rect.expand(1.0), 0.0, Color32::BLACK);
        painter.rect_filled(img_rect, 0.0, Color32::from_rgb(0x34, 0x34, 0x34));
        let shown = if self.show_original { None } else { self.result_tex.clone() };
        match shown {
            None => {
                painter.image(orig.id(), img_rect, uv, Color32::WHITE);
            }
            Some(res) if self.compare => {
                painter.image(orig.id(), img_rect, uv, Color32::WHITE);
                let sx = img_rect.min.x + img_rect.width() * self.split;
                let clip = Rect::from_min_max(Pos2::new(sx, img_rect.min.y), img_rect.max).intersect(rect);
                ui.painter_at(clip).image(res.id(), img_rect, uv, Color32::WHITE);
            }
            Some(res) => {
                painter.image(res.id(), img_rect, uv, Color32::WHITE);
            }
        }
        if self.compare && self.result_tex.is_some() {
            let sx = img_rect.min.x + img_rect.width() * self.split;
            let (top, bot) = (img_rect.min.y.max(rect.min.y), img_rect.max.y.min(rect.max.y));
            painter.line_segment([Pos2::new(sx, top), Pos2::new(sx, bot)], Stroke::new(3.0, Color32::from_black_alpha(130)));
            painter.line_segment([Pos2::new(sx, top), Pos2::new(sx, bot)], Stroke::new(1.0, Color32::WHITE));
            let c = Pos2::new(sx, (top + bot) / 2.0);
            painter.circle(c, 11.0, ACCENT, Stroke::new(2.0, Color32::WHITE));
            for d in [-1.0f32, 1.0] {
                painter.add(egui::Shape::convex_polygon(vec![
                    Pos2::new(c.x + d * 7.0, c.y), Pos2::new(c.x + d * 2.5, c.y - 4.0), Pos2::new(c.x + d * 2.5, c.y + 4.0),
                ], Color32::WHITE, Stroke::NONE));
            }
        }
    }

    fn navigator(&mut self, ui: &mut egui::Ui, canvas: Rect) {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 140.0), Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, PASTEBOARD);
        let Some(tex) = self.result_tex.clone().or_else(|| self.original.clone()) else { return };
        let size = self.image_size();
        let s = ((rect.width() - 8.0) / size.x).min((rect.height() - 8.0) / size.y);
        let r = Rect::from_center_size(rect.center(), size * s);
        painter.image(tex.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        let ppp = ui.ctx().pixels_per_point();
        let k = self.zoom / ppp;
        let x0 = (-self.pan.x / k).max(0.0);
        let y0 = (-self.pan.y / k).max(0.0);
        let x1 = ((canvas.width() - self.pan.x) / k).min(size.x);
        let y1 = ((canvas.height() - self.pan.y) / k).min(size.y);
        if x1 > x0 && y1 > y0 {
            let v = Rect::from_min_max(r.min + Vec2::new(x0, y0) * s, r.min + Vec2::new(x1, y1) * s);
            painter.rect_stroke(v, 0.0, Stroke::new(1.0, Color32::from_rgb(0xff, 0x4a, 0x4a)), egui::StrokeKind::Middle);
        }
        if let Some(p) = resp.interact_pointer_pos() {
            if resp.dragged() || resp.clicked() {
                let img = (p - r.min) / s;
                self.pan = canvas.size() / 2.0 - img * k;
            }
        }
    }

    // ------------------------------------------------------------ properties panel
    fn properties(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("Looks").default_open(true).show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Browse Looks…").clicked() { self.open_gallery(true); }
                if ui.button("Surprise Me").on_hover_text("A random style (R)").clicked() { self.surprise(); }
            });
            ui.horizontal_wrapped(|ui| {
                for look in engine::looks() {
                    if ui.small_button(&look.name).on_hover_text("Apply this look (replaces current settings)").clicked() {
                        self.apply_recipe(&look.recipe);
                    }
                }
            });
        });

        egui::CollapsingHeader::new("Dither").default_open(true).show(ui, |ui| {
            let current = engine::ALGORITHMS.iter().find(|a| a.id == self.settings.algorithm).map_or("", |a| a.name);
            row(ui, "Algorithm", |ui, label| {
                egui::ComboBox::from_id_salt("algo").width(ui.available_width()).selected_text(current).height(500.0).show_ui(ui, |ui| {
                    let mut group = "";
                    for a in engine::ALGORITHMS {
                        if a.group != group {
                            group = a.group;
                            ui.label(egui::RichText::new(group.to_uppercase()).small().strong().color(DIM));
                        }
                        ui.selectable_value(&mut self.settings.algorithm, a.id.to_string(), format!("  {}", a.name));
                    }
                }).response.labelled_by(label);
            });
            if ui.small_button("Browse Algorithms…").on_hover_text("Every algorithm, with previews").clicked() {
                self.open_gallery(false);
            }
            let algo = self.settings.algorithm.clone();
            let rows = engine::kernel(&algo).is_some() || FS_VARIANTS.contains(&algo.as_str());
            let diffusion = rows || QUEUED.contains(&algo.as_str());
            let mut pct = self.settings.strength * 100.0;
            ui.add_enabled_ui(algo != "threshold", |ui| {
                if slider(ui, if diffusion { "Diffusion %" } else { "Spread %" }, &mut pct, 0.0..=200.0, 1.0) {
                    self.settings.strength = pct / 100.0;
                }
            });
            if rows {
                row(ui, "", |ui, _label| ui.checkbox(&mut self.settings.serpentine, "Serpentine scan"));
            }
            if SEEDED.contains(&algo.as_str()) || self.settings.lowpoly >= 2 {
                row(ui, "Seed", |ui, label| {
                    ui.add(egui::DragValue::new(&mut self.settings.seed)).labelled_by(label);
                    if ui.small_button("Shuffle").clicked() {
                        self.settings.seed = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().subsec_nanos() % 1_000_000) as i64;
                    }
                });
            }
        });

        egui::CollapsingHeader::new("Adjustments").default_open(true).show(ui, |ui| {
            let s = &mut self.settings;
            slider(ui, "Brightness", &mut s.brightness, -100.0..=100.0, 1.0);
            slider(ui, "Contrast", &mut s.contrast, -100.0..=100.0, 1.0);
            ui.add_enabled_ui(s.color_mode != ColorMode::Luminance || s.ascii, |ui| {
                slider(ui, "Saturation", &mut s.saturation, -100.0..=100.0, 1.0);
            });
            slider(ui, "Gamma", &mut s.gamma, 0.1..=5.0, 0.01);
            slider(ui, "Sharpen", &mut s.sharpen, 0.0..=100.0, 1.0);
            row(ui, "", |ui, _label| {
                ui.checkbox(&mut s.invert, "Invert");
                if ui.small_button("Reset").clicked() {
                    let d = Settings::default();
                    (s.brightness, s.contrast, s.saturation, s.gamma, s.sharpen, s.invert) = (d.brightness, d.contrast, d.saturation, d.gamma, d.sharpen, d.invert);
                }
            });
        });

        egui::CollapsingHeader::new("Color").default_open(true).show(ui, |ui| {
            row(ui, "Mode", |ui, _label| {
                for (m, label, tip) in [
                    (ColorMode::Luminance, "Luminance", "Map brightness onto the palette (duotone style)"),
                    (ColorMode::Rgb, "RGB", "Match full colors against the palette"),
                    (ColorMode::Original, "Original", "Keep the image's own colors: pixelate, no palette"),
                ] {
                    ui.selectable_value(&mut self.settings.color_mode, m, label).on_hover_text(tip);
                }
            });
            let original = self.settings.color_mode == ColorMode::Original;
            ui.add_enabled_ui(!original && self.settings.adaptive == 0, |ui| {
                let shown = self.preset.as_deref().and_then(engine::find_palette).map_or("Custom".to_string(), |p| format!("{}  ({})", p.name, p.colors.len()));
                row(ui, "Palette", |ui, label| {
                    egui::ComboBox::from_id_salt("palette").width(ui.available_width()).selected_text(shown).show_ui(ui, |ui| {
                        for p in engine::palettes() {
                            if ui.selectable_label(self.preset.as_deref() == Some(&p.id), format!("{}  ({})", p.name, p.colors.len())).clicked() {
                                self.set_preset(&p.id);
                            }
                        }
                    }).response.labelled_by(label);
                });
                // swatches: click to edit, right-click to remove, + to add
                let mut remove = None;
                let mut changed = false;
                ui.horizontal_wrapped(|ui| {
                    let n = self.colors.len();
                    for (i, c) in self.colors.iter_mut().enumerate() {
                        let r = egui::color_picker::color_edit_button_srgb(ui, c);
                        changed |= r.changed();
                        r.context_menu(|ui| {
                            if ui.add_enabled(n > 1, egui::Button::new("Remove color")).clicked() {
                                remove = Some(i);
                                ui.close();
                            }
                        });
                    }
                    if n < engine::MAX_PALETTE && ui.button("+").on_hover_text("Add color").clicked() {
                        self.colors.push([128, 128, 128]);
                        changed = true;
                    }
                });
                if let Some(i) = remove {
                    self.colors.remove(i);
                    changed = true;
                }
                if changed {
                    self.colors_changed();
                }
            });
            ui.horizontal(|ui| {
                if ui.small_button("Import…").on_hover_text("Read a palette file: GIMP .gpl, Lospec .hex or paint.net .txt").clicked() { self.import_palette(); }
                if ui.small_button("Save…").on_hover_text("Save the palette as a GIMP .gpl or Lospec .hex file").clicked() { self.save_palette(); }
                if ui.small_button("Edit Hex…").clicked() {
                    self.hex_text = Some(self.colors.iter().map(|c| engine::to_hex(*c)).collect::<Vec<_>>().join("\n"));
                }
            });
            ui.add_enabled_ui(!original, |ui| {
                let mut ad = self.settings.adaptive as f64;
                if slider(ui, if ad > 0.0 { "Adaptive" } else { "Adaptive (off)" }, &mut ad, 0.0..=64.0, 1.0) {
                    self.settings.adaptive = if ad < 2.0 { 0 } else { ad as usize };
                }
                if let (Some(res), true) = (&self.result, self.settings.adaptive > 0) {
                    ui.label(egui::RichText::new(format!("Extracted: {}", res.palette.join(" "))).small().color(DIM));
                }
            });
        });

        egui::CollapsingHeader::new("Stacked Algorithms").default_open(true).show(ui, |ui| self.passes_panel(ui));
        egui::CollapsingHeader::new("Layers").default_open(true).show(ui, |ui| self.layers_panel(ui));
        egui::CollapsingHeader::new("Sound").default_open(true).show(ui, |ui| self.sound_panel(ui));
        egui::CollapsingHeader::new("Animate").default_open(true).show(ui, |ui| self.animate_panel(ui));
        egui::CollapsingHeader::new("Keyframes").default_open(true).show(ui, |ui| self.keyframes_panel(ui));

        egui::CollapsingHeader::new("Output").default_open(true).show(ui, |ui| {
            let mut sc = self.settings.scale as f64;
            if slider(ui, if self.settings.ascii { "Cell size" } else { "Pixel Size" }, &mut sc, 1.0..=32.0, 1.0) {
                self.settings.scale = sc as usize;
            }
            row(ui, "", |ui, _label| ui.checkbox(&mut self.settings.ascii, "ASCII art").on_hover_text("Each 8×8 block becomes a character; export .txt for the text"));
            if self.settings.ascii {
                row(ui, "Characters", |ui, label| {
                    let r = ui.add(egui::TextEdit::singleline(&mut self.chars_text).char_limit(64).desired_width(f32::INFINITY))
                        .labelled_by(label).on_hover_text("Characters from dark to light (printable ASCII, 2 to 64)");
                    if r.lost_focus() {
                        self.settings.chars = engine::normalize(&json!({ "chars": self.chars_text })).chars;
                    }
                    if !r.has_focus() {
                        self.chars_text = self.settings.chars.clone();
                    }
                });
            }
            let mut lp = self.settings.lowpoly as f64;
            if slider(ui, if lp >= 2.0 { "Low-poly (beta)" } else { "Low-poly (off)" }, &mut lp, 0.0..=64.0, 1.0) {
                self.settings.lowpoly = if lp < 2.0 { 0 } else { lp as usize };
            }
            row(ui, "Export Scale", |ui, _label| {
                for k in [1usize, 2, 4, 8] {
                    ui.selectable_value(&mut self.export_scale, k, format!("{k}×"));
                }
            });
        });
    }

    fn recipe_tab(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("A recipe is every setting as JSON. It works the same in this app, the web app, the Python app, the CLIs and the <open-dither> web component.").color(DIM));
        if !ui.memory(|m| m.has_focus(egui::Id::unique("opendither-recipe-edit"))) {
            self.recipe_text = serde_json::to_string_pretty(&self.recipe()).unwrap();
        }
        egui::ScrollArea::vertical().max_height(ui.available_height() - 90.0).show(ui, |ui| {
            ui.add(egui::TextEdit::multiline(&mut self.recipe_text).id(egui::Id::unique("opendither-recipe-edit")).code_editor().desired_width(f32::INFINITY));
        });
        ui.horizontal(|ui| {
            if ui.button("Apply").clicked() {
                match serde_json::from_str::<Value>(&self.recipe_text) {
                    Ok(v) => {
                        if self.apply_recipe(&v) {
                            self.status = "Recipe applied".into();
                        }
                    }
                    Err(e) => self.status = format!("Invalid JSON: {e}"),
                }
            }
            if ui.button("Copy").clicked() {
                ui.ctx().copy_text(self.recipe_text.clone());
            }
            if ui.button("Save…").clicked() {
                self.save_recipe_dialog();
            }
        });
        ui.label(egui::RichText::new("Command line equivalent").color(DIM));
        let mut cmd = format!("opendither-cli input.jpg --recipe my-look.recipe.json{}", if self.export_scale > 1 { format!(" --export-scale {}", self.export_scale) } else { String::new() });
        ui.add(egui::TextEdit::singleline(&mut cmd).desired_width(f32::INFINITY));
    }

    fn shortcuts(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let typing = ctx.egui_wants_keyboard_input();
        let ppp = ctx.pixels_per_point();
        let (o, s, c, v, z0, z1, zin, zout, h, zk, ck, back_down) = ctx.input(|i| {
            let cmd = i.modifiers.command;
            (
                cmd && i.key_pressed(egui::Key::O), cmd && i.key_pressed(egui::Key::S),
                cmd && i.key_pressed(egui::Key::C) && !typing, cmd && i.key_pressed(egui::Key::V) && !typing,
                cmd && i.key_pressed(egui::Key::Num0), cmd && i.key_pressed(egui::Key::Num1),
                cmd && (i.key_pressed(egui::Key::Equals) || i.key_pressed(egui::Key::Plus)), cmd && i.key_pressed(egui::Key::Minus),
                !cmd && !typing && i.key_pressed(egui::Key::H), !cmd && !typing && i.key_pressed(egui::Key::Z),
                !cmd && !typing && i.key_pressed(egui::Key::C), !typing && i.key_down(egui::Key::Backslash),
            )
        });
        if !typing {
            let (undo, redo, algos, looks, surprise) = ctx.input(|i| {
                let (cmd, shift) = (i.modifiers.command, i.modifiers.shift);
                (
                    cmd && !shift && i.key_pressed(egui::Key::Z), cmd && (shift && i.key_pressed(egui::Key::Z) || i.key_pressed(egui::Key::Y)),
                    cmd && i.key_pressed(egui::Key::B), cmd && i.key_pressed(egui::Key::L), !cmd && i.key_pressed(egui::Key::R),
                )
            });
            if undo { self.undo(true); }
            if redo { self.undo(false); }
            if algos { self.open_gallery(false); }
            if looks { self.open_gallery(true); }
            if surprise { self.surprise(); }
        }
        if o { self.open_dialog(&ctx); }
        if s { self.export_dialog(); }
        if c { self.copy_result(); }
        if v { self.paste_image(&ctx); }
        let center = ctx.content_rect().size() / 2.0;
        if z0 { self.fit_pending = true; }
        if z1 { self.zoom_at(1.0, center, ppp); }
        if zin { self.step_zoom(1, center, ppp); }
        if zout { self.step_zoom(-1, center, ppp); }
        if h { self.tool = Tool::Hand; }
        if zk { self.tool = Tool::Zoom; }
        if ck {
            if self.tool == Tool::Compare { self.compare = !self.compare; } else { self.tool = Tool::Compare; self.compare = true; }
        }
        self.show_original = back_down;
        for f in ctx.input(|i| i.raw.dropped_files.clone()) {
            let p = f.path().to_path_buf();
            if !p.as_os_str().is_empty() {
                self.open_path(&ctx, p);
            }
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.shortcuts(ui);
        self.live_tick(&ctx);
        self.pump_render(&ctx);
        let ppp = ctx.pixels_per_point();

        // ---- menu bar
        egui::Panel::top("menu").frame(egui::Frame::new().fill(FRAME).inner_margin(4.0)).show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("Open…   Ctrl+O").clicked() { self.open_dialog(&ctx); ui.close(); }
                    if ui.button("Open Sample Image").clicked() { self.stop_live(); self.load_image(&ctx, sample(), "sample.png".into()); ui.close(); }
                    if ui.button("Live Camera").clicked() { self.toggle_camera(&ctx); ui.close(); }
                    ui.separator();
                    if ui.button("Export…   Ctrl+S").clicked() { self.export_dialog(); ui.close(); }
                    if ui.button(if self.recorder.is_some() { "Stop Recording" } else { "Record Video…" }).clicked() { self.toggle_record(); ui.close(); }
                    ui.separator();
                    if ui.button("Import Recipe…").clicked() {
                        if let Some(p) = rfd::FileDialog::new().add_filter("Recipe", &["json"]).pick_file() { self.open_path(&ctx, p); }
                        ui.close();
                    }
                    if ui.button("Save Recipe…").clicked() { self.save_recipe_dialog(); ui.close(); }
                    ui.separator();
                    if ui.button("Close").clicked() { self.close(); ui.close(); }
                    if ui.button("Quit").clicked() { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
                });
                ui.menu_button("Edit", |ui| {
                    if ui.button("Undo   Ctrl+Z").clicked() { self.undo(true); ui.close(); }
                    if ui.button("Redo   Ctrl+Shift+Z").clicked() { self.undo(false); ui.close(); }
                    ui.separator();
                    if ui.button("Browse Algorithms…   Ctrl+B").clicked() { self.open_gallery(false); ui.close(); }
                    if ui.button("Browse Looks…   Ctrl+L").clicked() { self.open_gallery(true); ui.close(); }
                    if ui.button("Surprise Me   R").clicked() { self.surprise(); ui.close(); }
                    ui.separator();
                    if ui.button("Copy Result   Ctrl+C").clicked() { self.copy_result(); ui.close(); }
                    if ui.button("Paste Image   Ctrl+V").clicked() { self.paste_image(&ctx); ui.close(); }
                    ui.separator();
                    if ui.button("Reset All Settings").clicked() { self.apply_recipe(&Value::Null); ui.close(); }
                });
                ui.menu_button("View", |ui| {
                    let center = ctx.content_rect().size() / 2.0;
                    if ui.button("Zoom In   Ctrl++").clicked() { self.step_zoom(1, center, ppp); ui.close(); }
                    if ui.button("Zoom Out   Ctrl+-").clicked() { self.step_zoom(-1, center, ppp); ui.close(); }
                    if ui.button("Fit on Screen   Ctrl+0").clicked() { self.fit_pending = true; ui.close(); }
                    if ui.button("100%   Ctrl+1").clicked() { self.zoom_at(1.0, center, ppp); ui.close(); }
                    ui.separator();
                    ui.checkbox(&mut self.compare, "Split Compare   C");
                });
                ui.menu_button("Help", |ui| {
                    // the app never goes online: these open the project's pages in the browser
                    if ui.button("Check for Updates…").clicked() { ctx.open_url(egui::OpenUrl::new_tab(RELEASES)); ui.close(); }
                    if ui.button("Report a Bug…").clicked() { ctx.open_url(egui::OpenUrl::new_tab(NEW_ISSUE)); ui.close(); }
                    ui.separator();
                    if ui.button("About OpenDither").clicked() { self.show_about = true; ui.close(); }
                });
                let title = if self.src.is_some() { format!("{} @ {}", self.name, pct(self.zoom)) } else { "OpenDither".into() };
                ui.centered_and_justified(|ui| ui.label(egui::RichText::new(title).color(DIM)));
            });
        });

        // ---- options bar
        egui::Panel::top("options").frame(egui::Frame::new().fill(BAR).inner_margin(egui::Margin::symmetric(10, 5))).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(match self.tool { Tool::Hand => "Hand Tool", Tool::Zoom => "Zoom Tool", Tool::Compare => "Compare Tool" });
                ui.separator();
                if ui.button("Fit Screen").clicked() { self.fit_pending = true; }
                if ui.button("100%").clicked() { let c = ctx.content_rect().size() / 2.0; self.zoom_at(1.0, c, ppp); }
                let mut pct = self.zoom * 100.0;
                let zoom_label = ui.label(egui::RichText::new("Zoom").color(DIM)).id;
                if ui.add(egui::DragValue::new(&mut pct).range(3.125..=6400.0).suffix(" %").max_decimals(1)).labelled_by(zoom_label).changed() {
                    let c = ctx.content_rect().size() / 2.0;
                    self.zoom_at(pct / 100.0, c, ppp);
                }
                ui.separator();
                ui.checkbox(&mut self.compare, "Split compare");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new(egui::RichText::new("Export").color(Color32::WHITE).strong()).fill(ACCENT)).clicked() {
                        self.export_dialog();
                    }
                    if ui.button("Open").clicked() { self.open_dialog(&ctx); }
                    let cam = self.live.as_ref().map_or(false, |l| l.camera);
                    if ui.button(if cam { "Stop Camera" } else { "Camera" }).on_hover_text("Live dithered camera (needs ffmpeg). Press again to freeze the frame.").clicked() {
                        self.toggle_camera(&ctx);
                    }
                    let rec = if self.recorder.is_some() { egui::RichText::new("● Stop Recording").color(Color32::from_rgb(0xff, 0x8a, 0x8a)) } else { egui::RichText::new("Record") };
                    if ui.button(rec).on_hover_text("Record what you see to a video (needs ffmpeg)").clicked() {
                        self.toggle_record();
                    }
                    let playing = self.live.as_ref().filter(|l| !l.camera).map(|l| l.playing());
                    if let Some(playing) = playing {
                        if ui.button(if playing { "Pause" } else { "Play" }).clicked() {
                            self.toggle_play(&ctx);
                        }
                    }
                    if self.busy && self.live.is_none() && !self.moving() { ui.add(egui::Spinner::new()); }
                });
            });
        });

        // ---- status bar
        egui::Panel::bottom("status").frame(egui::Frame::new().fill(BAR).inner_margin(egui::Margin::symmetric(10, 3))).show(ui, |ui| {
            ui.horizontal(|ui| {
                let small = |t: String| egui::RichText::new(t).small().color(DIM);
                if let Some(src) = &self.src {
                    ui.label(small(pct(self.zoom)));
                    ui.separator();
                    let mut size = format!("{} × {} px", src.width, src.height);
                    if self.export_scale > 1 { size += &format!("  →  export {} × {}", src.width * self.export_scale, src.height * self.export_scale); }
                    ui.label(small(size));
                    ui.separator();
                } else {
                    ui.label(small("No document".into()));
                    ui.separator();
                }
                let s = &self.settings;
                let name = engine::ALGORITHMS.iter().find(|a| a.id == s.algorithm).map_or("", |a| a.name);
                ui.label(small(format!("{name}{} · {:?}{}{}{}{}{}", if s.scale > 1 { format!(" · {}px", s.scale) } else { String::new() }, s.color_mode,
                    if s.ascii { " · ASCII" } else { "" }, if s.lowpoly > 0 { " · low-poly" } else { "" },
                    if s.layers.is_empty() { String::new() } else { format!(" · {} layers", s.layers.len()) },
                    if s.then.is_empty() { String::new() } else { format!(" · +{} pass", s.then.len()) },
                    if self.live.is_some() { " · live" } else { "" })));
                if !self.status.is_empty() {
                    ui.separator();
                    ui.label(small(self.status.clone()));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(small("engine: rust".into()));
                    if let Some(r) = &self.result {
                        ui.separator();
                        ui.label(small(format!("{:.0} ms", r.ms)));
                        ui.separator();
                        ui.label(small(if r.palette.is_empty() { "original colors".into() } else { format!("{} colors", r.palette.len()) }));
                    }
                });
            });
        });

        // ---- tools
        egui::Panel::left("tools").exact_size(44.0).resizable(false).frame(egui::Frame::new().fill(BAR).inner_margin(6.0)).show(ui, |ui| {
            for (t, icon, tip) in [(Tool::Hand, Icon::Hand, "Hand tool (H)"), (Tool::Zoom, Icon::Zoom, "Zoom tool (Z), Alt-click zooms out"), (Tool::Compare, Icon::Compare, "Compare tool (C)")] {
                if tool_button(ui, icon, self.tool == t).on_hover_text(tip).clicked() {
                    self.tool = t;
                    if t == Tool::Compare { self.compare = true; }
                }
            }
            ui.separator();
            if tool_button(ui, Icon::Eye, self.show_original).on_hover_text("Show original (or hold \\)").clicked() {
                self.show_original = !self.show_original;
            }
            // first and last palette colors
            let (r, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
            let pal = self.shown_colors();
            let (fg, bg) = (pal.first().copied().unwrap_or([0, 0, 0]), pal.last().copied().unwrap_or([255, 255, 255]));
            for (off, c) in [(Vec2::new(10.0, 10.0), bg), (Vec2::new(2.0, 2.0), fg)] {
                let sq = Rect::from_min_size(r.min + off, Vec2::splat(17.0));
                ui.painter().rect_filled(sq.expand(1.0), 0.0, Color32::BLACK);
                ui.painter().rect_filled(sq, 0.0, Color32::from_rgb(0xdd, 0xdd, 0xdd));
                ui.painter().rect_filled(sq.shrink(1.0), 0.0, Color32::from_rgb(c[0], c[1], c[2]));
            }
        });

        // ---- dock: properties / recipe + navigator
        let mut canvas_rect = Rect::NOTHING;
        egui::Panel::right("dock").default_size(330.0).size_range(280.0..=520.0).frame(egui::Frame::new().fill(PANEL).inner_margin(8.0)).show(ui, |ui| {
            egui::Panel::bottom("navigator").frame(egui::Frame::new().fill(PANEL)).show(ui, |ui| {
                ui.label(egui::RichText::new("Navigator").strong());
                self.navigator(ui, ctx.content_rect());
            });
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Properties, egui::RichText::new("Properties").strong());
                ui.selectable_value(&mut self.tab, Tab::Recipe, egui::RichText::new("Recipe").strong());
            });
            ui.separator();
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match self.tab {
                Tab::Properties => self.properties(ui),
                Tab::Recipe => self.recipe_tab(ui),
            });
        });

        // ---- canvas
        egui::CentralPanel::no_frame().show(ui, |ui| {
            canvas_rect = ui.max_rect();
            self.canvas(ui);
        });
        let _ = canvas_rect;

        // ---- dialogs
        self.gallery_window(&ctx);
        if let Some(text) = &mut self.hex_text {
            let mut open = true;
            let mut apply = false;
            egui::Window::new("Palette Colors").open(&mut open).collapsible(false).resizable(true).show(&ctx, |ui| {
                ui.label(egui::RichText::new("One hex color per line (or comma separated).").color(DIM));
                ui.add(egui::TextEdit::multiline(text).code_editor().desired_rows(10));
                apply = ui.button("Apply").clicked();
            });
            if apply {
                match engine::resolve_palette(&Value::String(text.clone())) {
                    Ok(c) => {
                        self.colors = c;
                        self.colors_changed();
                        self.hex_text = None;
                    }
                    Err(e) => self.status = e,
                }
            } else if !open {
                self.hex_text = None;
            }
        }
        let mut finished = None;
        if let Some(job) = &self.export_job {
            let (done, total) = (job.done.load(Ordering::Relaxed), job.total.load(Ordering::Relaxed).max(1));
            egui::Window::new("Export Video").collapsible(false).resizable(false).show(&ctx, |ui| {
                ui.label(format!("Rendering every frame of {}…", job.name));
                ui.add(egui::ProgressBar::new(done as f32 / total as f32).show_percentage());
                if ui.button("Cancel").clicked() {
                    job.cancel.store(true, Ordering::Relaxed);
                }
            });
            if let Ok(r) = job.rx.try_recv() {
                finished = Some((r, job.cancel.load(Ordering::Relaxed)));
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if let Some((r, cancelled)) = finished {
            self.export_job = None;
            self.status = match r {
                Ok(_) if cancelled => "Export cancelled".into(),
                Ok(n) => format!("Exported the video ({n} frames)"),
                Err(e) => e,
            };
        }
        if self.show_ffmpeg {
            let mut open = true;
            egui::Window::new("FFmpeg needed").open(&mut open).collapsible(false).resizable(false).show(&ctx, |ui| {
                ui.label(media::ffmpeg_help());
                ui.horizontal(|ui| {
                    if ui.button("Copy Command").clicked() {
                        ctx.copy_text(media::ffmpeg_install_command().into());
                        self.status = "Copied: paste it in a terminal, then try again".into();
                    }
                    if ui.button("Download Page").clicked() { ctx.open_url(egui::OpenUrl::new_tab(media::FFMPEG_DOWNLOAD)); }
                    if ui.button("Check Again").clicked() {
                        self.ffmpeg_found = media::has_ffmpeg();
                        self.status = if self.ffmpeg_found { "FFmpeg found: video works".into() } else { "FFmpeg still not found".into() };
                    }
                });
            });
            self.show_ffmpeg = open && !self.ffmpeg_found;
        }
        if self.show_about {
            egui::Window::new("About OpenDither").open(&mut self.show_about).collapsible(false).resizable(false).show(&ctx, |ui| {
                ui.label(egui::RichText::new(format!("OpenDither {}", env!("CARGO_PKG_VERSION"))).strong());
                ui.label("Free and open-source dithering. This is the Rust app; the same engine spec also ships as a Python app and CLI, a JavaScript library, a web app and the <open-dither> web component. Recipes are portable between all of them.");
                ui.label("MIT licensed.");
            });
        }
        if !ctx.input(|i| i.pointer.any_down()) {
            self.remember(); // one undo step per gesture
        }
        if self.busy {
            ctx.request_repaint();
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string("recipe", self.recipe().to_string());
    }
}

/// A file that holds an animation.
fn is_movie(p: &std::path::Path) -> bool {
    media::is_video(p) || p.extension().is_some_and(|e| e.eq_ignore_ascii_case("gif"))
}

fn select_name(s: Select) -> &'static str {
    match s {
        Select::Luminance => "Brightness",
        Select::Edge => "Edges",
        Select::Hue => "Hue",
        Select::Group => "Color group",
    }
}

/// Zoom as a percentage: "100%", "66.7%".
fn pct(zoom: f32) -> String {
    let p = zoom * 100.0;
    if (p - p.round()).abs() < 0.05 { format!("{:.0}%", p) } else { format!("{:.1}%", p) }
}

#[derive(Clone, Copy)]
enum Icon {
    Hand,
    Zoom,
    Compare,
    Eye,
}

/// A 30x30 tool button with a painted icon (no dependency on emoji fonts).
fn tool_button(ui: &mut egui::Ui, icon: Icon, selected: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
    let name = match icon { Icon::Hand => "Hand tool", Icon::Zoom => "Zoom tool", Icon::Compare => "Compare tool", Icon::Eye => "Show original" };
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, name));
    let p = ui.painter();
    if selected {
        p.rect_filled(r, 3.0, Color32::from_rgb(0x4a, 0x4a, 0x4a));
    } else if resp.hovered() {
        p.rect_filled(r, 3.0, Color32::from_rgb(0x3a, 0x3a, 0x3a));
    }
    let c = r.center();
    let st = Stroke::new(1.5, if selected { Color32::WHITE } else { TEXT });
    match icon {
        Icon::Hand => {
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(0.0, 4.0), Vec2::new(11.0, 9.0)), 3.0, st, egui::StrokeKind::Middle);
            for dx in [-4.0f32, -1.3, 1.3, 4.0] {
                let top = if dx.abs() < 2.0 { -8.0 } else { -6.0 };
                p.line_segment([c + Vec2::new(dx, top), c + Vec2::new(dx, 0.0)], st);
            }
            p.line_segment([c + Vec2::new(-5.5, 3.0), c + Vec2::new(-8.0, 0.0)], st);
        }
        Icon::Zoom => {
            p.circle_stroke(c + Vec2::new(-2.0, -2.0), 5.5, st);
            p.line_segment([c + Vec2::new(2.0, 2.0), c + Vec2::new(7.0, 7.0)], Stroke::new(2.2, st.color));
        }
        Icon::Compare => {
            let b = Rect::from_center_size(c, Vec2::new(16.0, 13.0));
            p.rect_stroke(b, 1.5, st, egui::StrokeKind::Middle);
            p.rect_filled(Rect::from_min_max(Pos2::new(c.x, b.min.y), b.max), 1.0, st.color.gamma_multiply(0.55));
            p.line_segment([Pos2::new(c.x, b.min.y - 3.0), Pos2::new(c.x, b.max.y + 3.0)], st);
        }
        Icon::Eye => {
            let pts: Vec<Pos2> = (0..=24).map(|i| {
                let a = i as f32 / 24.0 * std::f32::consts::TAU;
                c + Vec2::new(8.0 * a.cos(), 4.5 * a.sin())
            }).collect();
            p.add(egui::Shape::closed_line(pts, st));
            p.circle_filled(c, 2.4, st.color);
        }
    }
    resp
}

fn texture(ctx: &egui::Context, name: &str, img: &Image) -> TextureHandle {
    let ci = egui::ColorImage::from_rgba_unmultiplied([img.width, img.height], &img.data);
    let opts = TextureOptions { magnification: egui::TextureFilter::Nearest, minification: egui::TextureFilter::Linear, ..Default::default() };
    ctx.load_texture(name, ci, opts)
}

/// Label | slider with value box. Returns true when changed.
fn slider(ui: &mut egui::Ui, label: &str, v: &mut f64, range: std::ops::RangeInclusive<f64>, step: f64) -> bool {
    let mut changed = false;
    row(ui, label, |ui, label| {
        let decimals = if step < 1.0 { 2 } else { 0 };
        let a = ui.add(egui::Slider::new(v, range.clone()).step_by(step).show_value(false)).labelled_by(label);
        let b = ui.add(egui::DragValue::new(v).range(range).speed(step).max_decimals(decimals).min_decimals(decimals)).labelled_by(label);
        changed = a.changed() || b.changed();
    });
    changed
}

/// Label column + widgets. The closure gets the label's id so widgets can name themselves after it
/// for screen readers (`response.labelled_by(id)`).
fn row<R>(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui, egui::Id) -> R) -> R {
    ui.horizontal(|ui| {
        // fixed-width, left-aligned label column like the other OpenDither apps
        let id = ui.allocate_ui_with_layout(Vec2::new(88.0, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(88.0);
            ui.add(egui::Label::new(egui::RichText::new(label).color(DIM)).truncate()).id
        }).inner;
        add(ui, id)
    }).inner
}

fn style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.extreme_bg_color = INPUT;
    v.faint_bg_color = BAR;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = ACCENT;
    v.hyperlink_color = ACCENT;
    v.widgets.noninteractive.bg_fill = PANEL;
    v.widgets.inactive.bg_fill = Color32::from_rgb(0x3a, 0x3a, 0x3a);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(0x3a, 0x3a, 0x3a);
    v.widgets.hovered.bg_fill = Color32::from_rgb(0x44, 0x44, 0x44);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x44, 0x44, 0x44);
    v.widgets.active.bg_fill = ACCENT;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x55, 0x55, 0x55));
    v.slider_trailing_fill = true;
    ctx.set_visuals(v);
    ctx.all_styles_mut(|s| s.spacing.slider_width = 130.0);
}

/// Procedural sample: a dusk sky, a glowing sun, a shaded sphere and three ridges.
pub fn sample() -> Image {
    let (w, h) = (960usize, 640usize);
    let mut data = vec![255u8; w * h * 4];
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
    let ramp = |t: f32, stops: &[(f32, [f32; 3])]| {
        let t = t.clamp(0.0, 1.0);
        for win in stops.windows(2) {
            if t <= win[1].0 {
                return mix(win[0].1, win[1].1, (t - win[0].0) / (win[1].0 - win[0].0));
            }
        }
        stops[stops.len() - 1].1
    };
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32, y as f32);
            let mut c = ramp(fy / (h - 1) as f32, &[(0.0, [29., 43., 100.]), (0.55, [192., 88., 126.]), (1.0, [248., 178., 106.])]);
            let d = ((fx - 640.0).powi(2) + (fy - 330.0).powi(2)).sqrt() / 170.0;
            let glow = (1.0 - d).clamp(0.0, 1.0);
            c = mix(c, ramp(d, &[(0.0, [255., 247., 214.]), (0.35, [255., 210., 122.]), (1.0, [255., 190., 110.])]), glow);
            for (i, (col, base, amp, freq)) in [([59., 36., 88.], 380.0, 70.0, 0.006f32), ([42., 26., 64.], 440.0, 60.0, 0.011), ([22., 15., 36.], 520.0, 45.0, 0.018)].iter().enumerate() {
                let ridge = base + (fx * freq + i as f32 * 2.0).sin() * amp + (fx * freq * 3.1 + i as f32).sin() * amp * 0.35;
                if fy > ridge {
                    c = *col;
                }
            }
            if ((fx - 240.0).powi(2) + (fy - 250.0).powi(2)).sqrt() <= 110.0 {
                let lt = ((fx - 205.0).powi(2) + (fy - 215.0).powi(2)).sqrt() / 230.0;
                c = ramp(lt, &[(0.0, [255., 255., 255.]), (0.3, [143., 211., 255.]), (1.0, [11., 42., 91.])]);
            }
            let o = (y * w + x) * 4;
            data[o] = c[0] as u8;
            data[o + 1] = c[1] as u8;
            data[o + 2] = c[2] as u8;
        }
    }
    Image { width: w, height: h, data }
}

/// Window icon: the OpenDither dot logo.
pub fn icon() -> egui::IconData {
    let n = 32usize;
    let mut rgba = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let o = (y * n + x) * 4;
            let (cx, cy) = (x / 4, y / 4);
            let dot = (cx + cy) % 2 == 1 && (1..7).contains(&cx) && (1..7).contains(&cy);
            let c = if dot { [0x9c, 0xc5, 0xff] } else { [0x13, 0x30, 0x5e] };
            rgba[o..o + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    egui::IconData { rgba, width: n as u32, height: n as u32 }
}

#[cfg(test)]
mod tests {
    //! Drives the real app headless: clicks widgets by their visible labels and checks the renders.
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    /// Steps the UI until the background render for the current settings has arrived.
    fn rendered<'h>(h: &'h mut Harness<'_, App>) -> &'h DitherResult {
        for _ in 0..500 {
            h.step();
            let app = h.state();
            if !app.busy && app.result.is_some() && app.rendered_key == app.recipe().to_string() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        h.state().result.as_ref().expect("a render arrived")
    }

    #[test]
    fn looks_modes_and_ascii_work_through_the_ui() {
        // tall enough that the Color section is on screen without scrolling
        let mut h = Harness::builder().with_size(Vec2::new(1500.0, 1600.0)).build_eframe(|cc| App::new(cc, None));
        let ctx = h.ctx.clone();
        h.state_mut().apply_recipe(&Value::Null);
        h.state_mut().load_image(&ctx, sample(), "sample.png".into());
        assert_eq!(rendered(&mut h).palette, ["#000000", "#ffffff"]);

        h.get_by_label("ASCII Terminal").click();
        let r = rendered(&mut h);
        assert!(r.text.as_deref().map_or(false, |t| t.lines().count() == 80), "ASCII text for 640/8 rows");
        assert_eq!(r.palette, ["#001a00", "#33ff33"]);

        h.get_by_label("Original").click();
        assert!(rendered(&mut h).palette.is_empty(), "original colors use no palette");

        h.get_by_label("Halftone Mosaic").click();
        let r = rendered(&mut h);
        assert_eq!(r.settings.then.len(), 1, "layered look keeps its extra pass");
        assert_eq!(r.palette, ["#1b1b1b", "#f2ecd9"], "the last pass decides the palette");

        // the render matches the engine called directly, so the UI adds nothing of its own
        let direct = engine::dither(&sample(), &json!({"look": "halftone-mosaic"})).unwrap();
        assert!(h.state().result.as_ref().unwrap().image.data == direct.image.data);
    }

    #[test]
    fn first_launch_offers_the_sample_and_explains_ffmpeg() {
        let mut h = Harness::builder().with_size(Vec2::new(1500.0, 1000.0)).build_eframe(|cc| App::new(cc, None));
        h.step();
        h.get_by_label("Try the Sample").click();
        rendered(&mut h);
        assert_eq!(h.state().name, "sample.png");

        // without FFmpeg, video explains how to install it instead of failing
        h.state_mut().ffmpeg_found = false;
        h.state_mut().show_ffmpeg = true;
        h.step();
        h.step();
        h.get_by_label("Copy Command");
        h.get_by_label("Download Page");
        assert!(media::ffmpeg_help().contains(media::ffmpeg_install_command()));
    }

    #[test]
    fn detected_layers_and_pulse_render() {
        // tall enough that the Layers section is on screen without scrolling
        let mut h = Harness::builder().with_size(Vec2::new(1500.0, 2400.0)).build_eframe(|cc| App::new(cc, None));
        let ctx = h.ctx.clone();
        h.state_mut().apply_recipe(&Value::Null);
        h.state_mut().load_image(&ctx, sample(), "sample.png".into());
        rendered(&mut h);
        h.get_by_label("Colors").click();
        let r = rendered(&mut h);
        assert_eq!(r.settings.layers.len(), 4, "one layer per detected color group");
        assert!(r.settings.layers.iter().all(|l| l.select == Select::Group));
        let direct = engine::dither(&sample(), &h.state().recipe()).unwrap();
        assert!(h.state().result.as_ref().unwrap().image.data == direct.image.data, "same as the engine");

        // a pulse keeps rendering new frames
        h.state_mut().set_driver(Driver::Pulse);
        let f0 = h.state().frame;
        for _ in 0..200 {
            h.step();
            if h.state().frame > f0 + 2 { break; }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(h.state().frame > f0 + 2, "animation renders continuously");
    }

    #[test]
    fn stacked_algorithms_undo_keyframes_sound_and_gallery() {
        // tall enough that every section is on screen without scrolling
        let mut h = Harness::builder().with_size(Vec2::new(1500.0, 3400.0)).build_eframe(|cc| App::new(cc, None));
        let ctx = h.ctx.clone();
        h.state_mut().apply_recipe(&Value::Null);
        h.state_mut().load_image(&ctx, sample(), "sample.png".into());
        rendered(&mut h);
        for _ in 0..2 {
            h.step();
            h.get_by_label("+ Add Algorithm").click();
            h.step();
            h.step();
        }
        let r = rendered(&mut h);
        let ids: Vec<&str> = r.settings.then.iter().map(|p| p.algorithm.as_str()).collect();
        assert_eq!(ids, ["lines-h", "floyd-steinberg"]);
        assert_eq!(r.settings.then[0].scale, 2);
        h.state_mut().undo(true);
        assert_eq!(h.state().settings.then.len(), 1);
        h.state_mut().undo(false);
        assert_eq!(h.state().settings.then.len(), 2);

        // a surprise keeps the sound and the keyframes
        // no card is wider than the dock: that would widen it on every frame
        let x = |h: &Harness<App>| h.get_by_label("+ Add Algorithm").rect().min.x;
        let x0 = x(&h);
        h.state_mut().apply_recipe(&json!({"audio": {"echo": 40}, "then": [{}, {}], "layers": [{}, {"select": "group"}],
            "keyframes": [{"time": 1, "set": {"scale": 4, "algorithm": "jarvis-judice-ninke", "chars": "ab", "invert": true}}]}));
        for _ in 0..10 { h.step(); }
        assert_eq!(x(&h), x0, "the dock keeps its width");
        h.state_mut().settings.keyframes.clear();
        h.step();
        h.get_by_label("+ Add Keyframe").click();
        h.step();
        h.step();
        assert_eq!(h.state().settings.keyframes.len(), 1);
        assert!(h.state().moving() && h.state().anim_time() < 2.0);
        h.get_by_label("Surprise Me").click();
        h.step();
        h.step();
        assert_eq!(h.state().settings.audio, [("echo".to_string(), 40.0)]);
        assert_eq!(h.state().settings.keyframes.len(), 1);

        h.state_mut().settings.keyframes.clear();
        h.get_by_label("Browse Algorithms…").click();
        for _ in 0..200 { h.step(); }
        h.get_by_label("Use Atkinson").click();
        h.step();
        h.step();
        assert_eq!(h.state().settings.algorithm, "atkinson");
        assert!(h.state().gallery.is_none());
    }

    #[test]
    fn the_divider_moves_with_the_hand_tool_and_the_wheel() {
        let mut h = Harness::builder().with_size(Vec2::new(1500.0, 1000.0)).build_eframe(|cc| App::new(cc, None));
        let ctx = h.ctx.clone();
        h.state_mut().apply_recipe(&Value::Null);
        h.state_mut().load_image(&ctx, sample(), "sample.png".into());
        rendered(&mut h);
        h.state_mut().compare = true;
        h.step();
        // the canvas sits between the tools (44 wide) and the dock
        let (zoom, pan) = (h.state().zoom, h.state().pan);
        let x = 44.0 + pan.x + 960.0 * zoom * 0.5;
        let at = Pos2::new(x, 500.0);
        h.input_mut().events.push(egui::Event::PointerMoved(at));
        h.step();
        let button = |pressed, pos| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        h.input_mut().events.push(button(true, at));
        h.step();
        let to = at + Vec2::new(96.0 * zoom, 0.0);
        h.input_mut().events.push(egui::Event::PointerMoved(to));
        h.step();
        h.step();
        h.input_mut().events.push(button(false, to));
        h.step();
        assert!((h.state().split - 0.6).abs() < 0.01, "split {}", h.state().split);
        assert_eq!(h.state().pan, pan, "the picture stays in place");
    }

    #[test]
    fn a_video_keeps_playing_under_an_animation() {
        if !media::has_ffmpeg() {
            eprintln!("skipped: needs ffmpeg");
            return;
        }
        let clip = std::env::temp_dir().join(format!("opendither-play-{}.mp4", std::process::id()));
        let ok = std::process::Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc2=size=96x64:rate=20:duration=2",
            "-c:v", "libx264", "-pix_fmt", "yuv420p"]).arg(&clip).status().map_or(false, |s| s.success());
        assert!(ok);
        let mut h = Harness::builder().with_size(Vec2::new(1500.0, 1000.0)).build_eframe(|cc| App::new(cc, Some(clip.clone())));
        h.state_mut().apply_recipe(&Value::Null);
        h.state_mut().set_driver(Driver::Pulse);
        let mut seen = std::collections::HashSet::new();
        let t = Instant::now();
        while seen.len() < 10 && t.elapsed().as_secs() < 10 {
            h.step();
            if let Some(s) = &h.state().src { seen.insert(s.data.clone()); }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        h.state_mut().close();
        let _ = std::fs::remove_file(&clip);
        assert!(seen.len() >= 10, "only {} frames of the video were shown", seen.len());
    }
}
