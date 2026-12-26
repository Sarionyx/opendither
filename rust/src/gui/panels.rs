//! Panels and dialogs of the desktop app: stacked algorithms, sound, keyframes, galleries, undo.
use super::*;
use crate::engine::Keyframe;

const EASE_NAMES: [&str; 5] = ["Linear", "Ease in", "Ease out", "Ease in-out", "Step (jump)"];
const KEY_NAMES: [(&str, &str); 16] = [
    ("scale", "Pixel size"), ("strength", "Diffusion"), ("brightness", "Brightness"), ("contrast", "Contrast"),
    ("saturation", "Saturation"), ("gamma", "Gamma"), ("sharpen", "Sharpen"), ("lowpoly", "Low-poly"), ("seed", "Seed"),
    ("algorithm", "Algorithm"), ("palette", "Palette"), ("colorMode", "Color mode"), ("invert", "Invert"), ("ascii", "ASCII"),
    ("chars", "Characters"), ("serpentine", "Serpentine"),
];
const MODES: [(ColorMode, &str, &str); 3] =
    [(ColorMode::Luminance, "luminance", "Luminance"), (ColorMode::Rgb, "rgb", "RGB"), (ColorMode::Original, "original", "Original")];
const THUMB: (u32, u32) = (120, 90);

/// What a style menu picked.
pub(super) enum Style {
    Look(&'static Value),
    Algo(&'static str),
}

pub(super) fn algo_name(id: &str) -> &'static str {
    engine::ALGORITHMS.iter().find(|a| a.id == id).map_or("", |a| a.name)
}

/// A menu of looks and algorithms for a layer or a pass.
pub(super) fn style_combo(ui: &mut egui::Ui, id: (&str, usize), width: f32, algorithm: &str) -> (egui::Response, Option<Style>) {
    let mut picked = None;
    let r = egui::ComboBox::from_id_salt(id).width(width).selected_text(algo_name(algorithm)).height(500.0).show_ui(ui, |ui| {
        ui.label(egui::RichText::new("LOOKS").small().strong().color(DIM));
        for look in engine::looks() {
            if ui.selectable_label(false, format!("  {}", look.name)).clicked() {
                picked = Some(Style::Look(&look.recipe));
            }
        }
        let mut group = "";
        for a in engine::ALGORITHMS {
            if a.group != group {
                group = a.group;
                ui.label(egui::RichText::new(group.to_uppercase()).small().strong().color(DIM));
            }
            if ui.selectable_label(a.id == algorithm, format!("  {}", a.name)).clicked() {
                picked = Some(Style::Algo(a.id));
            }
        }
    });
    (r.response, picked)
}

/// A menu whose choice is returned when it changes.
fn choice(ui: &mut egui::Ui, id: (&str, usize), width: f32, shown: &str, items: impl Iterator<Item = (String, String)>) -> Option<String> {
    let mut picked = None;
    egui::ComboBox::from_id_salt(id).width(width).truncate().selected_text(shown).height(400.0).show_ui(ui, |ui| {
        for (value, name) in items {
            if ui.selectable_label(name == shown, &name).clicked() {
                picked = Some(value);
            }
        }
    });
    picked
}

fn palette_name(p: &Value) -> String {
    p.as_str().and_then(engine::find_palette).map_or("Custom".into(), |p| p.name.clone())
}

fn hint(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).small().color(DIM));
}

/// A dialog of small previews made from the open image.
pub(super) struct Gallery {
    looks: bool,
    search: String,
    thumb: Image,
    previews: Vec<TextureHandle>,
}

impl App {
    // ------------------------------------------------------------ stacked algorithms (spec §11)
    pub(super) fn passes_panel(&mut self, ui: &mut egui::Ui) {
        let n = self.settings.then.len();
        if n == 0 {
            hint(ui, "Add algorithms that run one after the other, each on the result of the one before.");
        }
        let base = self.recipe()["palette"].clone();
        let (mut remove, mut swap, mut restyle) = (None, None, None);
        for i in 0..n {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                let p = &mut self.settings.then[i];
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("{}", i + 2)).color(DIM));
                    // right to left, so the menu takes the room the buttons leave
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("×").on_hover_text("Remove").clicked() {
                            remove = Some(i);
                        }
                        if ui.add_enabled(i + 1 < n, egui::Button::new("Down").small()).on_hover_text("Run later").clicked() {
                            swap = Some(i);
                        }
                        if ui.add_enabled(i > 0, egui::Button::new("Up").small()).on_hover_text("Run earlier").clicked() {
                            swap = Some(i - 1);
                        }
                        if let Some(s) = style_combo(ui, ("pass", i), ui.available_width(), &p.algorithm).1 {
                            restyle = Some((i, s));
                        }
                    });
                });
                row(ui, "Pixel Size", |ui, label| {
                    ui.add(egui::DragValue::new(&mut p.scale).range(1..=64).speed(0.1)).labelled_by(label);
                    let mut pct = p.strength * 100.0;
                    if ui.add(egui::DragValue::new(&mut pct).range(0.0..=200.0).max_decimals(0).prefix("Strength ").suffix(" %")).changed() {
                        p.strength = pct / 100.0;
                    }
                });
                row(ui, "Color Mode", |ui, _label| {
                    let shown = MODES.iter().find(|m| m.0 == p.color_mode).map_or("", |m| m.2);
                    let w = ui.available_width() / 2.0 - 6.0;
                    if let Some(m) = choice(ui, ("pass-mode", i), w, shown, MODES.iter().map(|m| (m.1.into(), m.2.into()))) {
                        p.color_mode = MODES.iter().find(|x| x.1 == m).map_or(p.color_mode, |x| x.0);
                    }
                    ui.add_enabled_ui(p.color_mode != ColorMode::Original, |ui| {
                        let items = engine::palettes().iter().map(|q| (q.id.clone(), q.name.clone()))
                            .chain([(String::new(), "Same as the Color section".to_string())]);
                        if let Some(id) = choice(ui, ("pass-palette", i), w, &palette_name(&p.palette), items) {
                            p.palette = if id.is_empty() { base.clone() } else { json!(id) };
                            p.adaptive = 0;
                        }
                    });
                });
            });
        }
        if let Some((i, s)) = restyle {
            let scale = self.settings.then[i].scale;
            self.settings.then[i] = self.styled(s, scale);
        }
        if let Some(i) = swap {
            self.settings.then.swap(i, i + 1);
        }
        if let Some(i) = remove {
            self.settings.then.remove(i);
        }
        if ui.add_enabled(n < engine::MAX_PASSES, egui::Button::new("+ Add Algorithm").small()).on_hover_text("Run another algorithm on top of the result").clicked() {
            // the same dots on top of dots would change nothing: start with a larger pixel size
            let mut p = self.base_style(DETECT_STYLES[n + 2]);
            p.scale = (self.settings.scale * 2).min(64);
            self.settings.then.push(p);
        }
    }

    /// The settings of a layer or a pass after a style menu.
    pub(super) fn styled(&self, style: Style, scale: usize) -> Settings {
        let mut r = match style {
            Style::Look(recipe) => engine::normalize(recipe),
            Style::Algo(id) => Settings { scale, ..self.base_style(id) },
        };
        r.layers.clear();
        r.then.clear();
        r.keyframes.clear();
        r.audio.clear();
        r
    }

    // ------------------------------------------------------------ sound (spec §16)
    pub(super) fn sound_panel(&mut self, ui: &mut egui::Ui) {
        let video = self.live.as_ref().is_some_and(|l| !l.camera);
        hint(ui, match &self.live {
            Some(l) if video && !l.sound => "This video has no sound.",
            _ if video => "Effects on the sound of the video, heard here and saved in the export.",
            _ => "Open a video to change its sound.",
        });
        ui.add_enabled_ui(video || !self.settings.audio.is_empty(), |ui| {
            for e in engine::audio_effects() {
                let mut v = self.settings.audio.iter().find(|a| a.0 == e.id).map_or(0.0, |a| a.1);
                let r = ui.scope(|ui| slider(ui, &e.name, &mut v, 0.0..=100.0, 1.0));
                r.response.on_hover_text(&e.hint);
                if r.inner {
                    let mut audio = self.settings.to_json()["audio"].clone();
                    audio[&e.id] = json!(v);
                    self.settings.audio = engine::normalize(&json!({ "audio": audio })).audio; // in the order they apply
                }
            }
            if ui.small_button("Reset Sound").clicked() {
                self.settings.audio.clear();
            }
        });
    }

    /// Keeps the sound being played in step with the sliders.
    pub(super) fn sound_tick(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.pointer.any_down()) {
            return; // still dragging
        }
        let audio = self.settings.to_json()["audio"].clone();
        let Some(l) = &mut self.live else { return };
        match l.set_effects(&audio, self.settings.seed) {
            Ok(true) => ctx.request_repaint_after(std::time::Duration::from_millis(50)),
            Ok(false) => {}
            Err(e) => self.status = e,
        }
    }

    // ------------------------------------------------------------ keyframes (spec §14.1)
    pub(super) fn keyframes_panel(&mut self, ui: &mut egui::Ui) {
        let moving = !self.settings.keyframes.is_empty();
        row(ui, "", |ui, _label| {
            ui.checkbox(&mut self.settings.looped, "Loop").on_hover_text("Repeat the keyframes: after the last one, start again from the first");
            if moving {
                ui.label(egui::RichText::new(format!("{:.1} s", self.anim_time())).color(DIM));
            } else {
                self.t0 = Instant::now(); // the first keyframe starts the clock
            }
        });
        if !moving {
            hint(ui, "No keyframes. Add one to move a setting over time: a still image then plays as an animation, and Export can save it as a GIF or a video.");
        }
        let recipe = self.recipe();
        // one row per value
        let mut rows: Vec<(f64, String, String, Value)> = self.settings.keyframes.iter()
            .flat_map(|k| k.set.iter().map(|(key, v)| (k.time, k.ease.clone(), key.clone(), v.clone()))).collect();
        let (mut changed, mut remove) = (false, None);
        for (i, (time, ease, key, value)) in rows.iter_mut().enumerate() {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    changed |= ui.add(egui::DragValue::new(time).range(0.0..=3600.0).speed(0.02).max_decimals(2).suffix(" s").update_while_editing(false))
                        .on_hover_text("Time of this keyframe").changed();
                    let shown = KEY_NAMES.iter().find(|k| k.0 == key.as_str()).map_or("", |k| k.1);
                    if let Some(k) = choice(ui, ("key", i), ui.available_width() - 34.0, shown, KEY_NAMES.iter().map(|k| (k.0.into(), k.1.into()))) {
                        *value = recipe[&k].clone();
                        *key = k;
                        changed = true;
                    }
                    if ui.small_button("×").on_hover_text("Remove keyframe").clicked() {
                        remove = Some(i);
                    }
                });
                ui.horizontal(|ui| {
                    let at = engine::EASES.iter().position(|e| e == ease).unwrap_or(0);
                    let eases = engine::EASES.iter().zip(EASE_NAMES).map(|(e, n)| (e.to_string(), n.to_string()));
                    if let Some(e) = choice(ui, ("ease", i), 96.0, EASE_NAMES[at], eases) {
                        *ease = e;
                        changed = true;
                    }
                    changed |= key_value(ui, i, key, value);
                });
            });
        }
        if let Some(i) = remove {
            rows.remove(i);
            changed = true;
        }
        if ui.add_enabled(rows.len() < engine::MAX_KEYFRAMES, egui::Button::new("+ Add Keyframe").small())
            .on_hover_text("Set a value at a time; values glide or switch between keyframes").clicked()
        {
            let t = rows.last().map_or(1.0, |r| (r.0 + 1.0).min(3600.0));
            rows.push((t, "linear".into(), "scale".into(), recipe["scale"].clone()));
            changed = true;
        }
        if changed {
            self.settings.keyframes = rows.into_iter().take(engine::MAX_KEYFRAMES)
                .map(|(time, ease, key, v)| Keyframe { time, ease, set: [(key, v)].into_iter().collect() }).collect();
        }
        // rows keep their place while one is dragged past another
        if !ui.input(|i| i.pointer.any_down()) {
            self.settings.keyframes.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
    }

    /// Whether the picture changes by itself.
    pub(super) fn moving(&self) -> bool {
        self.anim.active() || !self.settings.keyframes.is_empty()
    }

    /// Seconds into the animation: the video's position, else the time since it started.
    pub(super) fn anim_time(&self) -> f64 {
        if let Some(l) = self.live.as_ref().filter(|l| !l.camera) {
            return l.position();
        }
        let t = self.t0.elapsed().as_secs_f64();
        let d = self.settings.keyframes.last().map_or(0.0, |k| k.time);
        // ponytail: the preview replays, holding the last keyframe for a second
        if d > 0.0 && !self.settings.looped { t % (d + 1.0) } else { t }
    }

    // ------------------------------------------------------------ palette files (spec §15.2)
    pub(super) fn import_palette(&mut self) {
        let Some(p) = rfd::FileDialog::new().add_filter("Palette files", &["gpl", "hex", "txt"]).pick_file() else { return };
        let read = std::fs::read(&p).map_err(|e| e.to_string()).and_then(|b| engine::read_palette_file(&String::from_utf8_lossy(&b)));
        match read.and_then(|hex| engine::resolve_palette(&json!(hex))) {
            Ok(c) => {
                self.status = format!("Imported {} colors", c.len());
                self.colors = c;
                self.colors_changed();
            }
            Err(e) => self.status = format!("Could not read the palette: {e}"),
        }
    }

    pub(super) fn save_palette(&mut self) {
        let Some(p) = rfd::FileDialog::new().set_file_name("palette.gpl").add_filter("GIMP palette", &["gpl"])
            .add_filter("Lospec hex", &["hex"]).save_file() else { return };
        let format = if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("hex")) { "hex" } else { "gpl" };
        self.status = match std::fs::write(&p, engine::palette_file(&self.shown_colors(), format)) {
            Ok(()) => "Palette saved".into(),
            Err(e) => format!("Could not save: {e}"),
        };
    }

    /// The palette in use: the extracted colors when it is adaptive.
    pub(super) fn shown_colors(&self) -> Vec<[u8; 3]> {
        match &self.result {
            Some(r) if self.settings.adaptive > 0 => r.palette.iter().filter_map(|h| engine::parse_hex(h).ok()).collect(),
            _ => self.colors.clone(),
        }
    }

    // ------------------------------------------------------------ undo, surprise
    /// Remembers the recipe once a gesture is over.
    pub(super) fn remember(&mut self) {
        let now = self.recipe().to_string();
        if self.past.get(self.past_at) != Some(&now) {
            self.past.truncate(self.past_at + 1);
            self.past.push(now);
            if self.past.len() > 100 {
                self.past.remove(0);
            }
            self.past_at = self.past.len() - 1;
        }
    }

    pub(super) fn undo(&mut self, back: bool) {
        self.remember();
        let to = if back { self.past_at.checked_sub(1) } else { Some(self.past_at + 1).filter(|i| *i < self.past.len()) };
        let Some(i) = to else {
            self.status = if back { "Nothing to undo" } else { "Nothing to redo" }.into();
            return;
        };
        self.past_at = i;
        let v: Value = serde_json::from_str(&self.past[i]).unwrap_or_default();
        self.apply_recipe(&v);
        self.past[i] = self.recipe().to_string(); // the same state, not a new step
    }

    pub(super) fn surprise(&mut self) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u32);
        let mut state = now;
        let mut pick = |n: usize| {
            state = engine::lowbias32(state.wrapping_add(0x9e37_79b9));
            state as usize % n
        };
        let algorithm = engine::ALGORITHMS[pick(engine::ALGORITHMS.len())].id;
        let mut r = json!({
            "algorithm": algorithm, "scale": ([1, 1, 2, 2, 3, 4, 6][pick(7)]), "seed": pick(1_000_000),
            "palette": engine::palettes()[pick(engine::palettes().len())].id,
            "colorMode": (["luminance", "luminance", "rgb"][pick(3)]), "contrast": ([0, 0, 10, 25][pick(4)]),
        });
        if pick(4) == 0 {
            let mut p = r.clone();
            p["algorithm"] = json!(engine::ALGORITHMS[pick(engine::ALGORITHMS.len())].id);
            p["scale"] = json!(r["scale"].as_i64().unwrap_or(1) * 2);
            r["then"] = json!([p]);
        }
        // the sound and the animation stay as they are
        let old = self.recipe();
        for k in ["audio", "keyframes", "loop"] {
            r[k] = old[k].clone();
        }
        self.apply_recipe(&r);
        self.status = algo_name(algorithm).into();
    }

    // ------------------------------------------------------------ galleries
    pub(super) fn open_gallery(&mut self, looks: bool) {
        let sample = if self.src.is_none() { Some(Arc::new(sample())) } else { None };
        let Some(src) = self.src.clone().or(sample) else { return };
        // the middle of the picture, in the shape of a preview
        let (w, h) = (src.width as f64, src.height as f64);
        let k = (THUMB.0 as f64 / w).max(THUMB.1 as f64 / h);
        let (cw, ch) = ((THUMB.0 as f64 / k).min(w), (THUMB.1 as f64 / k).min(h));
        let Some(buf) = image::RgbaImage::from_raw(src.width as u32, src.height as u32, src.data.clone()) else { return };
        let crop = image::imageops::crop_imm(&buf, ((w - cw) / 2.0) as u32, ((h - ch) / 2.0) as u32, (cw as u32).max(1), (ch as u32).max(1)).to_image();
        let small = image::imageops::thumbnail(&crop, THUMB.0, THUMB.1);
        let thumb = Image { width: THUMB.0 as usize, height: THUMB.1 as usize, data: small.into_raw() };
        self.gallery = Some(Gallery { looks, search: String::new(), thumb, previews: Vec::new() });
    }

    pub(super) fn gallery_window(&mut self, ctx: &egui::Context) {
        let Some(mut g) = self.gallery.take() else { return };
        let (palette, mode) = (self.recipe()["palette"].clone(), self.settings.color_mode.as_str());
        let items: Vec<(&str, &str, Value)> = if g.looks {
            engine::looks().iter().map(|l| (l.name.as_str(), "", l.recipe.clone())).collect()
        } else {
            engine::ALGORITHMS.iter().map(|a| (a.name, a.group, json!({ "algorithm": a.id, "palette": palette, "colorMode": mode }))).collect()
        };
        // a few previews per frame, so the dialog opens at once
        let start = Instant::now();
        while g.previews.len() < items.len() && start.elapsed().as_millis() < 16 {
            let img = engine::dither(&g.thumb, &items[g.previews.len()].2).map_or_else(|_| g.thumb.clone(), |r| r.image);
            g.previews.push(texture(ctx, "preview", &img));
        }
        if g.previews.len() < items.len() {
            ctx.request_repaint();
        }
        let (mut open, mut picked) = (!ctx.input(|i| i.key_pressed(egui::Key::Escape)), None);
        egui::Window::new(if g.looks { "Looks" } else { "Algorithms" }).id(egui::Id::unique("gallery")).open(&mut open).collapsible(false)
            .default_size([860.0, 560.0]).show(ctx, |ui| {
                let search = ui.add(egui::TextEdit::singleline(&mut g.search).hint_text("Search…").desired_width(f32::INFINITY));
                if g.previews.len() < 12 {
                    search.request_focus();
                }
                let find = g.search.to_lowercase();
                let shown: Vec<usize> = (0..items.len()).filter(|&i| format!("{} {}", items[i].0, items[i].1).to_lowercase().contains(&find)).collect();
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    let cell = Vec2::new(THUMB.0 as f32, THUMB.1 as f32 + 20.0);
                    let cols = ((ui.available_width() / (cell.x + ui.spacing().item_spacing.x)) as usize).max(1);
                    for line in shown.chunks(cols) {
                        ui.horizontal(|ui| {
                            for &i in line {
                                let (r, resp) = ui.allocate_exact_size(cell, Sense::click());
                                let name = items[i].0;
                                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Use {name}")));
                                let pic = Rect::from_min_size(r.min, Vec2::new(THUMB.0 as f32, THUMB.1 as f32));
                                if let Some(t) = g.previews.get(i) {
                                    ui.painter().image(t.id(), pic, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                                }
                                if resp.hovered() || resp.has_focus() {
                                    ui.painter().rect_stroke(pic, 0.0, Stroke::new(2.0, ACCENT), egui::StrokeKind::Outside);
                                }
                                ui.painter().text(Pos2::new(r.center().x, r.max.y - 9.0), egui::Align2::CENTER_CENTER, name, egui::FontId::proportional(11.0), TEXT);
                                if resp.on_hover_text(items[i].1).clicked() {
                                    picked = Some(i);
                                }
                            }
                        });
                    }
                });
            });
        match picked {
            Some(i) if g.looks => { self.apply_recipe(&items[i].2); }
            Some(i) => self.settings.algorithm = engine::ALGORITHMS[i].id.into(),
            None if open => self.gallery = Some(g),
            None => {}
        }
    }
}

/// The widget of a keyframe's value. Returns true when it changed.
fn key_value(ui: &mut egui::Ui, i: usize, key: &str, value: &mut Value) -> bool {
    let w = ui.available_width() - 8.0;
    let picked = match key {
        "invert" | "ascii" | "serpentine" => {
            let mut on = value.as_bool().unwrap_or(false);
            let r = ui.checkbox(&mut on, "on");
            *value = json!(on);
            return r.changed();
        }
        "chars" => {
            let mut s = value.as_str().unwrap_or("").to_string();
            let r = ui.add(egui::TextEdit::singleline(&mut s).char_limit(64).desired_width(w));
            *value = json!(s);
            return r.changed();
        }
        "algorithm" => choice(ui, ("value", i), w, algo_name(value.as_str().unwrap_or("")), engine::ALGORITHMS.iter().map(|a| (a.id.into(), a.name.into()))),
        "palette" => choice(ui, ("value", i), w, &palette_name(value), engine::palettes().iter().map(|p| (p.id.clone(), p.name.clone()))),
        "colorMode" => {
            let shown = MODES.iter().find(|m| Some(m.1) == value.as_str()).map_or("", |m| m.2);
            choice(ui, ("value", i), w, shown, MODES.iter().map(|m| (m.1.into(), m.2.into())))
        }
        _ => {
            let (lo, hi) = engine::range_of(key).unwrap_or((0.0, 1.0));
            let whole = matches!(key, "seed" | "scale" | "lowpoly");
            let mut v = value.as_f64().unwrap_or(lo);
            let speed = if whole { 0.1 } else { ((hi - lo) / 200.0).min(1.0) };
            let r = ui.add(egui::DragValue::new(&mut v).range(lo..=hi).speed(speed).max_decimals(if whole { 0 } else { 2 }));
            if r.changed() {
                *value = if v.fract() == 0.0 { json!(v as i64) } else { json!(v) };
            }
            return r.changed();
        }
    };
    if let Some(p) = &picked {
        *value = json!(p);
    }
    picked.is_some()
}
