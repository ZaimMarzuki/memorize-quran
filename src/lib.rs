pub mod app;
pub mod i18n;
pub mod looping;
pub mod mpv;
pub mod paths;
pub mod player;
pub mod render;
pub mod settings;
pub mod surahs;
pub mod tags;
pub mod theme;
pub mod timefmt;
pub mod translation;

use eframe::egui;

/// Window/taskbar icon: `assets/icon-128.rgba`, the logo rendered to raw
/// straight-alpha RGBA pixels (128×128).
fn app_icon() -> egui::IconData {
    egui::IconData {
        rgba: include_bytes!("../assets/icon-128.rgba").to_vec(),
        width: 128,
        height: 128,
    }
}

pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 760.0])
            .with_min_inner_size([900.0, 560.0])
            .with_icon(std::sync::Arc::new(app_icon())),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "Memorize Quran",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
