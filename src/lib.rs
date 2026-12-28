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

pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 760.0])
            .with_min_inner_size([900.0, 560.0]),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "Pemutar Al-Quran",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
