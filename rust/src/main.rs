//! OpenDither desktop app for Windows (egui). Pass an image or recipe path to open it.
#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() -> eframe::Result {
    let open = std::env::args_os().nth(1).map(std::path::PathBuf::from);
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("OpenDither")
            .with_inner_size([1180.0, 740.0])
            .with_maximized(true)
            .with_min_inner_size([800.0, 500.0])
            .with_icon(opendither::gui::icon()),
        persist_window: false, // only the recipe is remembered; a saved oversized window would not fit
        ..Default::default()
    };
    eframe::run_native("OpenDither", options, Box::new(|cc| Ok(Box::new(opendither::gui::App::new(cc, open)))))
}
