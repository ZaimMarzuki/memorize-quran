use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use eframe::egui;
use eframe::egui_glow;

use crate::mpv::{Mpv, load_lib};
use crate::paths;
use crate::player::{self, SharedState, spawn_event_thread};
use crate::render::VideoRender;
use crate::surahs::VideoLibrary;

pub struct App {
    mpv: Option<Arc<Mpv>>,
    shared: SharedState,
    render: Option<Arc<Mutex<VideoRender>>>,
    event_thread: Option<JoinHandle<()>>,
    startup_error: Option<String>,
}

fn resolve_paths() -> Option<paths::DataPaths> {
    let args: Vec<String> = std::env::args().collect();
    let cli = paths::parse_data_arg(&args);
    let env = std::env::var("QURAN_DATA_DIR")
        .ok()
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    let exe = std::env::current_exe().ok()?;
    let exe_dir = exe.parent()?;
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    paths::resolve(cli.as_deref(), env.as_deref(), exe_dir, Some(manifest_dir))
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut app = App {
            mpv: None,
            shared: SharedState::default(),
            render: None,
            event_thread: None,
            startup_error: None,
        };
        if let Err(message) = app.start(cc) {
            app.teardown(cc.gl.as_deref());
            app.startup_error = Some(message);
        }
        app
    }

    fn start(&mut self, cc: &eframe::CreationContext<'_>) -> Result<(), String> {
        let paths = resolve_paths().ok_or_else(|| {
            "Folder data tidak ditemukan. Pastikan folder Al-Quran ada di dekat aplikasi \
             atau jalankan dengan --data <folder>."
                .to_string()
        })?;
        let library = VideoLibrary::scan(&paths.video_dir).map_err(|err| {
            format!(
                "Gagal membaca folder video {}: {err}",
                paths.video_dir.display()
            )
        })?;
        let video = library
            .get(1)
            .ok_or_else(|| "Video surah 001 tidak ditemukan di folder Al-Quran.".to_string())?;

        let lib = load_lib().map_err(|err| err.message())?;
        let mpv = Arc::new(Mpv::new(lib).map_err(|err| err.message())?);
        self.mpv = Some(Arc::clone(&mpv));

        let get_proc = cc
            .get_proc_address
            .clone()
            .ok_or_else(|| "Fungsi OpenGL get_proc_address tidak tersedia.".to_string())?;
        let render = VideoRender::new(Arc::clone(&mpv), get_proc).map_err(|err| err.message())?;
        let render = Arc::new(Mutex::new(render));
        render
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .set_repaint(&cc.egui_ctx);
        self.render = Some(render);

        let handle = spawn_event_thread(Arc::clone(&mpv), self.shared.clone(), cc.egui_ctx.clone());
        self.event_thread = Some(handle);

        player::open_file(&mpv, &video.path, 0.0)
            .map_err(|err| format!("Gagal memutar video surah 001: {}", err.message()))?;
        Ok(())
    }

    /// Stop playback and release everything in libmpv's required order:
    /// render context first, then quit/join, then destroy the core.
    fn teardown(&mut self, gl: Option<&eframe::glow::Context>) {
        if let Some(render) = self.render.take() {
            render
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .free(gl);
        }
        if let Some(mpv) = self.mpv.take() {
            let _ = mpv.command(&["quit"]);
            if let Some(handle) = self.event_thread.take() {
                let _ = handle.join();
            }
            mpv.destroy();
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("Pemutar Al-Quran");
            if let Some(error) = &self.startup_error {
                ui.add_space(8.0);
                ui.label(error);
                return;
            }
            let (Some(mpv), Some(render)) = (&self.mpv, &self.render) else {
                return;
            };

            let (time_pos, duration, paused) = {
                let state = self
                    .shared
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                (state.time_pos, state.duration, state.paused)
            };
            ui.label(format!("{time_pos:.1} / {duration:.1} detik"));

            // Largest 16:9 rect that fits the remaining space, centered.
            let avail_rect = ui.available_rect_before_wrap();
            let avail = avail_rect.size();
            let w = avail.x.min(avail.y * 16.0 / 9.0).max(1.0);
            let h = (w * 9.0 / 16.0).max(1.0);
            let rect = egui::Rect::from_center_size(avail_rect.center(), egui::Vec2::new(w, h));
            let resp = ui.allocate_rect(rect, egui::Sense::click());

            ui.painter().rect_filled(rect, 0.0, egui::Color32::BLACK);
            let render_for_callback = Arc::clone(render);
            ui.painter().add(egui::PaintCallback {
                rect,
                callback: Arc::new(egui_glow::CallbackFn::new(move |info, painter| {
                    if let Ok(mut render) = render_for_callback.lock() {
                        render.paint(info, painter);
                    }
                })),
            });

            if resp.clicked() {
                let _ = mpv.set_property_flag("pause", !paused);
            }
        });
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.teardown(gl);
    }
}
