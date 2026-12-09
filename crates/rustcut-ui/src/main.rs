#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use rustcut_ui::RustCutApp;

fn main() -> eframe::Result {
    env_logger::init();
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("RustCut — Native Rust Nonlinear Video Editor")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1024.0, 680.0]),
        ..Default::default()
    };

    eframe::run_native(
        "RustCut",
        native_options,
        Box::new(|cc| Ok(Box::new(RustCutApp::new(cc)))),
    )
}
