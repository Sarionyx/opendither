//! OpenDither desktop app (egui). Same layout and features as the Python app: menus, options bar,
//! tools, a Properties/Recipe panel, Navigator, split compare, zoom and pan, background rendering.
use crate::engine::{self, ColorMode, DitherResult, Image, Settings};
use crate::io;
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, TextureHandle, TextureOptions, Vec2};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{mpsc, Arc};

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
    show_original: bool,
    export_scale: usize,
    tab: Tab,
    recipe_text: String,
    hex_text: Option<String>,
    status: String,
    show_about: bool,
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
            show_original: false,
            export_scale: 1,
            tab: Tab::Properties,
            recipe_text: String::new(),
            hex_text: None,
            status: String::new(),
            show_about: false,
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
    }

    fn close(&mut self) {
        self.src = None;
        self.original = None;
        self.result = None;
        self.result_tex = None;
    }

    fn open_dialog(&mut self, ctx: &egui::Context) {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff"])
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
        let mut dlg = rfd::FileDialog::new().set_file_name(format!("{stem}-dithered.png"))
            .add_filter("PNG", &["png"]).add_filter("WebP", &["webp"]).add_filter("JPEG", &["jpg", "jpeg"])
            .add_filter("BMP", &["bmp"]).add_filter("TIFF", &["tif", "tiff"]);
        if res.text.is_some() {
            dlg = dlg.add_filter("ASCII text", &["txt"]);
        }
        if let Some(p) = dlg.save_file() {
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

    // ------------------------------------------------------------ rendering
    fn pump_render(&mut self, ctx: &egui::Context) {
        while let Ok((job, res)) = self.rx.try_recv() {
            if job == self.job {
                self.busy = false;
            }
            match res {
                Ok(r) => {
                    self.result_tex = Some(texture(ctx, "result", &r.image));
                    self.result = Some(r);
                }
                Err(e) => self.status = e,
            }
        }
        let Some(src) = &self.src else { return };
        let key = self.recipe().to_string();
        if self.busy || key == self.rendered_key {
            return;
        }
        self.busy = true;
        self.job += 1;
        self.rendered_key = key;
        let (job, tx, src, recipe, ctx) = (self.job, self.tx.clone(), src.clone(), self.recipe(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send((job, engine::dither(&src, &recipe)));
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

    fn canvas(&mut self, ui: &mut egui::Ui) {
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let ppp = ui.ctx().pixels_per_point();
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, PASTEBOARD);
        let Some(orig) = self.original.clone() else {
            painter.text(rect.center(), egui::Align2::CENTER_CENTER,
                "Drop an image here, paste one (Ctrl+V), or use File > Open", egui::FontId::proportional(14.0), DIM);
            return;
        };
        if self.fit_pending {
            self.fit(rect, ppp);
            self.fit_pending = false;
        }
        // input: wheel zoom, tools, middle-drag or space-drag pan
        let (space, alt) = ui.input(|i| (i.key_down(egui::Key::Space), i.modifiers.alt));
        if let Some(pos) = resp.hover_pos() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.zoom_at(self.zoom * (scroll * 0.0018).exp(), pos - rect.min, ppp);
            }
        }
        let panning = resp.dragged_by(egui::PointerButton::Middle) || (resp.dragged_by(egui::PointerButton::Primary) && (space || self.tool == Tool::Hand));
        if panning {
            self.pan += resp.drag_delta();
        } else if self.tool == Tool::Compare && resp.dragged_by(egui::PointerButton::Primary) || (self.tool == Tool::Compare && resp.clicked()) {
            if let Some(p) = resp.interact_pointer_pos() {
                let w = self.image_size().x * self.zoom / ppp;
                self.split = ((p.x - rect.min.x - self.pan.x) / w).clamp(0.0, 1.0);
            }
        } else if self.tool == Tool::Zoom && resp.clicked() && !space {
            if let Some(p) = resp.interact_pointer_pos() {
                self.step_zoom(if alt { -1 } else { 1 }, p - rect.min, ppp);
            }
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(match (self.tool, space || panning) {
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
            let algo = self.settings.algorithm.clone();
            let diffusion = engine::kernel(&algo).is_some() || algo == "riemersma" || algo == "dot-diffusion" || algo == "knoll-8";
            let mut pct = self.settings.strength * 100.0;
            ui.add_enabled_ui(algo != "threshold", |ui| {
                if slider(ui, if diffusion { "Diffusion %" } else { "Spread %" }, &mut pct, 0.0..=200.0, 1.0) {
                    self.settings.strength = pct / 100.0;
                }
            });
            if engine::kernel(&algo).is_some() {
                row(ui, "", |ui, _label| ui.checkbox(&mut self.settings.serpentine, "Serpentine scan"));
            }
            if matches!(algo.as_str(), "random" | "triangular" | "rgb-noise") {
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

        egui::CollapsingHeader::new("Output").default_open(true).show(ui, |ui| {
            let mut sc = self.settings.scale as f64;
            if slider(ui, if self.settings.ascii { "Cell size" } else { "Pixel Size" }, &mut sc, 1.0..=32.0, 1.0) {
                self.settings.scale = sc as usize;
            }
            row(ui, "", |ui, _label| ui.checkbox(&mut self.settings.ascii, "ASCII art").on_hover_text("Each 8×8 block becomes a character; export .txt for the text"));
            row(ui, "Export Scale", |ui, _label| {
                for k in [1usize, 2, 4, 8] {
                    ui.selectable_value(&mut self.export_scale, k, format!("{k}×"));
                }
            });
            if !self.settings.then.is_empty() {
                row(ui, "Passes", |ui, _label| {
                    ui.label(format!("+{} from the recipe", self.settings.then.len()));
                    if ui.small_button("Remove").on_hover_text("Edit layered passes in the Recipe tab").clicked() {
                        self.settings.then.clear();
                    }
                });
            }
        });
    }

    fn recipe_tab(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("A recipe is every setting as JSON. It works the same in this app, the web app, the Python app, the CLIs and the <open-dither> web component. Add \"then\": [ … ] for layered passes.").color(DIM));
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
        self.pump_render(&ctx);
        let ppp = ctx.pixels_per_point();

        // ---- menu bar
        egui::Panel::top("menu").frame(egui::Frame::new().fill(FRAME).inner_margin(4.0)).show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("Open…   Ctrl+O").clicked() { self.open_dialog(&ctx); ui.close(); }
                    if ui.button("Open Sample Image").clicked() { self.load_image(&ctx, sample(), "sample.png".into()); ui.close(); }
                    ui.separator();
                    if ui.button("Export…   Ctrl+S").clicked() { self.export_dialog(); ui.close(); }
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
                    if self.busy { ui.add(egui::Spinner::new()); }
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
                ui.label(small(format!("{name}{} · {:?}{}", if s.scale > 1 { format!(" · {}px", s.scale) } else { String::new() }, s.color_mode, if s.ascii { " · ASCII" } else { "" })));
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
            let pal = if self.settings.adaptive > 0 { self.result.as_ref().map(|r| r.palette.iter().filter_map(|h| engine::parse_hex(h).ok()).collect()).unwrap_or_default() } else { self.colors.clone() };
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
        if self.show_about {
            egui::Window::new("About OpenDither").open(&mut self.show_about).collapsible(false).resizable(false).show(&ctx, |ui| {
                ui.label(egui::RichText::new(format!("OpenDither {}", env!("CARGO_PKG_VERSION"))).strong());
                ui.label("Free and open-source dithering. This is the Rust app; the same engine spec also ships as a Python app and CLI, a JavaScript library, a web app and the <open-dither> web component. Recipes are portable between all of them.");
                ui.label("MIT licensed.");
            });
        }
        if self.busy {
            ctx.request_repaint();
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string("recipe", self.recipe().to_string());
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
        let mut h = Harness::builder().with_size(Vec2::new(1500.0, 1000.0)).build_eframe(|cc| App::new(cc, None));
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
}
