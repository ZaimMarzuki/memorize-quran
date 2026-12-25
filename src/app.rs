use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use eframe::egui;
use eframe::egui_glow;

use crate::mpv::{Mpv, load_lib};
use crate::paths;
use crate::player::{self, SharedState, spawn_event_thread};
use crate::render::VideoRender;
use crate::settings::{self, Settings};
use crate::surahs::{self, SurahInfo, VideoLibrary};
use crate::tags::TagBook;

const TOAST_DURATION: Duration = Duration::from_secs(3);
/// Replaced in Task 8 by the active tag label.
const TAG_AKTIF_LABEL: &str = "–";

pub struct App {
    mpv: Option<Arc<Mpv>>,
    shared: SharedState,
    render: Option<Arc<Mutex<VideoRender>>>,
    event_thread: Option<JoinHandle<()>>,
    startup_error: Option<String>,
    paths: Option<paths::DataPaths>,
    library: VideoLibrary,
    settings: Settings,
    book: Option<TagBook>,
    current: Option<u16>,
    /// Surah whose file mpv has actually finished loading (updated when
    /// `file_loaded_count` advances), so mpv's state can be attributed to it.
    loaded_surah: Option<u16>,
    search: String,
    pending_seek: Option<f64>,
    last_loaded_count: u32,
    toast: Option<(String, Instant)>,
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

/// Case-insensitive match against the surah name or its decimal number.
fn matches_search(surah: &SurahInfo, query: &str) -> bool {
    surah.name.to_ascii_lowercase().contains(query) || surah.number.to_string().contains(query)
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut app = App {
            mpv: None,
            shared: SharedState::default(),
            render: None,
            event_thread: None,
            startup_error: None,
            paths: None,
            library: VideoLibrary::default(),
            settings: Settings::default(),
            book: None,
            current: None,
            loaded_surah: None,
            search: String::new(),
            pending_seek: None,
            last_loaded_count: 0,
            toast: None,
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
        self.settings = settings::load(&paths.settings_file);
        self.paths = Some(paths);
        self.library = library;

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

        // Restore the last opened surah paused; with no usable last surah the
        // center shows the placeholder instead.
        if let Some(number) = self.settings.last_surah
            && self.library.get(number).is_some()
        {
            self.open_surah(number, false);
        }
        Ok(())
    }

    fn show_toast(&mut self, message: impl Into<String>) {
        self.toast = Some((message.into(), Instant::now()));
    }

    /// Switch to `number`: persist the previous surah's position, load its tag
    /// book, and start the video (or load it paused at the resume position for
    /// the startup restore).
    fn open_surah(&mut self, number: u16, autoplay: bool) {
        let Some(paths) = self.paths.clone() else {
            return;
        };
        let Some(mpv) = self.mpv.clone() else {
            return;
        };
        let Some(info) = surahs::surah_info(number) else {
            return;
        };
        let Some(video) = self.library.get(number).cloned() else {
            return;
        };

        // (1) Remember where the previous surah was left. Only persist when
        // mpv's state actually belongs to the previous surah's file: right
        // after `loadfile`, `shared` still holds the older video's
        // time_pos/duration until the new file's property changes arrive, so
        // saving then would overwrite the intermediate surah's position with
        // another video's timestamp (or zero the startup-restore position).
        if let Some(previous) = self.current
            && let Some(book) = self.book.as_mut()
        {
            let (time_pos, duration) = {
                let state = self
                    .shared
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                (state.time_pos, state.duration)
            };
            if self.loaded_surah == Some(previous) && duration > 0.0 {
                book.set_last_position(time_pos.clamp(0.0, duration));
                let old_file = self.library.get(previous).map(|v| v.file_name.clone());
                if let Err(err) = book.save(&paths.tags_dir, old_file.as_deref()) {
                    self.show_toast(format!("Gagal menyimpan tag surah {previous:03}: {err}"));
                }
            }
        }

        // (2) Load the tags and the resume position of the new surah.
        let (book, warn) = TagBook::load(&paths.tags_dir, number, info.ayah_count);
        let resume = if book.last_position() >= 1.0 {
            book.last_position()
        } else {
            0.0
        };
        if let Some(message) = warn {
            self.show_toast(message);
        }
        self.book = Some(book);

        // (3) Start playback, or load paused and seek once the file is ready.
        if autoplay {
            if let Err(err) = player::open_file(&mpv, &video.path, resume) {
                self.show_toast(format!(
                    "Gagal memutar surah {number:03}: {}",
                    err.message()
                ));
            }
            let _ = mpv.set_property_flag("pause", false);
            self.pending_seek = None;
        } else {
            if let Err(err) = player::open_file(&mpv, &video.path, 0.0) {
                self.show_toast(format!("Gagal memuat surah {number:03}: {}", err.message()));
            }
            let _ = mpv.set_property_flag("pause", true);
            self.pending_seek = Some(resume);
        }

        // (4) Track the current surah.
        self.current = Some(number);

        // (5) Remember the last opened surah for the next start.
        self.settings.last_surah = Some(number);
        if let Err(err) = settings::save(&paths.settings_file, &self.settings) {
            self.show_toast(format!("Gagal menyimpan pengaturan: {err}"));
        }
    }

    fn surah_panel(&mut self, ui: &mut egui::Ui) {
        // egui 0.38: `Panel::left` is the former `SidePanel::left`.
        egui::Panel::left("surah_panel")
            .resizable(true)
            .default_size(210.0)
            .show(ui, |ui| {
                ui.heading("Surah");
                ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .hint_text("Cari surah…")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(4.0);

                let query = self.search.trim().to_lowercase();
                let mut clicked = None;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for surah in &surahs::SURAHS {
                        if !query.is_empty() && !matches_search(surah, &query) {
                            continue;
                        }
                        let label = format!(
                            "{:03}  {}  ·  {}",
                            surah.number, surah.name, surah.ayah_count
                        );
                        if self.library.get(surah.number).is_some() {
                            let selected = self.current == Some(surah.number);
                            if ui.selectable_label(selected, label).clicked() {
                                clicked = Some(surah.number);
                            }
                        } else {
                            ui.add_enabled(false, egui::Button::new(label))
                                .on_disabled_hover_text("file video tidak ada");
                        }
                    }
                });

                if let Some(number) = clicked {
                    self.open_surah(number, true);
                }
            });
    }

    fn central_panel(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default().show(ui, |ui| {
            if let Some(error) = &self.startup_error {
                ui.heading("Pemutar Al-Quran");
                ui.add_space(8.0);
                ui.label(error);
                return;
            }
            let (Some(mpv), Some(render)) = (&self.mpv, &self.render) else {
                return;
            };

            let (time_pos, duration, paused, loaded_count) = {
                let state = self
                    .shared
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                (
                    state.time_pos,
                    state.duration,
                    state.paused,
                    state.file_loaded_count,
                )
            };

            // The startup restore loads paused at 0 s and seeks to the saved
            // position once mpv reports the file as loaded.
            if loaded_count != self.last_loaded_count {
                self.last_loaded_count = loaded_count;
                self.loaded_surah = self.current;
                if let Some(pos) = self.pending_seek.take()
                    && pos >= 1.0
                    && pos < duration - 1.0
                {
                    let _ = player::seek_exact(mpv, pos);
                }
            }

            let current = self
                .current
                .filter(|number| self.library.get(*number).is_some())
                .and_then(|number| surahs::surah_info(number).map(|info| (number, info)));

            let Some((number, info)) = current else {
                ui.heading("Pemutar Al-Quran");
                let avail_rect = ui.available_rect_before_wrap();
                ui.painter().text(
                    avail_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "Pilih surah di kiri",
                    egui::FontId::proportional(18.0),
                    ui.visuals().weak_text_color(),
                );
                return;
            };

            ui.heading(format!(
                "{:03}  {}  ·  {TAG_AKTIF_LABEL}",
                number, info.name
            ));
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

    fn toast_ui(&mut self, ctx: &egui::Context) {
        let elapsed = match &self.toast {
            Some((_, shown_at)) => shown_at.elapsed(),
            None => return,
        };
        if elapsed >= TOAST_DURATION {
            self.toast = None;
            return;
        }
        if let Some((message, _)) = &self.toast {
            egui::Area::new(egui::Id::unique("toast"))
                .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -24.0))
                .order(egui::Order::Foreground)
                .interactable(false)
                .show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(ui.visuals().window_fill)
                        .stroke(ui.visuals().window_stroke)
                        .corner_radius(6.0)
                        .inner_margin(egui::Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.label(message.as_str());
                        });
                });
        }
        ctx.request_repaint_after(TOAST_DURATION - elapsed);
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
        if self.startup_error.is_none() {
            self.surah_panel(ui);
        }
        self.central_panel(ui);
        self.toast_ui(ui.ctx());
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.teardown(gl);
    }
}
