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
use crate::tags::{MAX_NOTE_LEN, Tag, TagBook, round_ms};
use crate::timefmt::format_tag_time;

const TOAST_DURATION: Duration = Duration::from_secs(3);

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
    selected_tag: Option<u64>,
    form: Option<TagForm>,
    confirm_delete: Option<u64>,
    toast: Option<(String, Instant)>,
}

/// State of the add/edit tag form shown at the top of the tag panel.
enum TagForm {
    Add {
        ayah: u16,
        note: String,
        start: f64,
        error: Option<String>,
    },
    Edit {
        id: u64,
        ayah: u16,
        note: String,
        start: f64,
        error: Option<String>,
    },
}

/// What the user did with the add/edit form in this frame.
enum FormAction {
    None,
    Save,
    Cancel,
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
            selected_tag: None,
            form: None,
            confirm_delete: None,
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

    /// `(time_pos, duration)` from the shared mpv state.
    fn time_state(&self) -> (f64, f64) {
        let state = self
            .shared
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        (state.time_pos, state.duration)
    }

    fn toggle_pause(&self) {
        if self.current.is_none() {
            return;
        }
        let Some(mpv) = self.mpv.as_ref() else {
            return;
        };
        let paused = self
            .shared
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .paused;
        let _ = mpv.set_property_flag("pause", !paused);
    }

    /// Persist the current surah's tag book; on failure show an error toast.
    ///
    /// Returns `true` only when the book was written to disk, so callers can
    /// gate their success toast on it (and not overwrite the error toast).
    fn save_book(&mut self) -> bool {
        let Some(paths) = self.paths.clone() else {
            return false;
        };
        let Some(video_file) = self
            .current
            .and_then(|number| self.library.get(number))
            .map(|video| video.file_name.clone())
        else {
            return false;
        };
        let Some(book) = self.book.as_mut() else {
            return false;
        };
        let result = book.save(&paths.tags_dir, Some(&video_file));
        match result {
            Ok(()) => true,
            Err(err) => {
                self.show_toast(format!("Gagal menyimpan tag: {err:#}"));
                false
            }
        }
    }

    /// Stamp a tag at the current playback position: `T` uses the next ayah,
    /// `Shift+T` keeps the ayah of the active tag (mid-ayah markers).
    fn stamp_tag(&mut self, same_ayah: bool) {
        let (t, duration) = self.time_state();
        let Some(book) = self.book.as_mut() else {
            return;
        };
        let ayah = if same_ayah {
            book.same_ayah_for_stamp(t)
        } else {
            book.next_ayah_for_stamp(t)
        };
        if !same_ayah && ayah > book.ayah_count() {
            self.show_toast("Sudah ayat terakhir. Pakai Shift+T untuk menandai bagian lain.");
            return;
        }
        let result = book.add_tag(ayah, t, None, Some(duration));
        match result {
            Ok(id) => {
                self.selected_tag = Some(id);
                if self.save_book() {
                    self.show_toast(format!("Tag ayat {ayah} ditambahkan"));
                }
            }
            Err(err) => self.show_toast(err.message()),
        }
    }

    /// Seek to a tag's start (pause state untouched) and select it.
    ///
    /// Single jump path for row clicks, arrow hotkeys and the controls.
    fn jump_to_tag(&mut self, id: u64) {
        let Some(start) = self
            .book
            .as_ref()
            .and_then(|book| book.get(id))
            .map(|tag| tag.start)
        else {
            return;
        };
        let Some(mpv) = self.mpv.as_ref() else {
            return;
        };
        let _ = player::seek_exact(mpv, start);
        self.selected_tag = Some(id);
    }

    fn jump_relative(&mut self, next: bool) {
        let (t, _) = self.time_state();
        let target = self.book.as_ref().and_then(|book| {
            if next {
                book.next_tag_from(t)
            } else {
                book.prev_tag_from(t)
            }
            .map(|tag| tag.id)
        });
        match target {
            Some(id) => self.jump_to_tag(id),
            None => self.show_toast(if next {
                "Tidak ada tag setelah ini"
            } else {
                "Tidak ada tag sebelum ini"
            }),
        }
    }

    fn open_add_form(&mut self) {
        let (t, _) = self.time_state();
        let Some(book) = self.book.as_ref() else {
            return;
        };
        let ayah = book.next_ayah_for_stamp(t).min(book.ayah_count());
        self.form = Some(TagForm::Add {
            ayah,
            note: String::new(),
            start: round_ms(t),
            error: None,
        });
    }

    fn open_edit_form(&mut self, id: u64) {
        let Some(tag) = self.book.as_ref().and_then(|book| book.get(id)) else {
            return;
        };
        self.form = Some(TagForm::Edit {
            id,
            ayah: tag.ayah,
            note: tag.note.clone().unwrap_or_default(),
            start: tag.start,
            error: None,
        });
    }

    fn tag_form_ui(&mut self, ui: &mut egui::Ui) {
        let Some(mut form) = self.form.take() else {
            return;
        };
        let (time_pos, duration) = self.time_state();
        let ayah_count = self.book.as_ref().map_or(1, |book| book.ayah_count());
        let outcome = egui::Frame::group(ui.style())
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                match &mut form {
                    TagForm::Add {
                        ayah,
                        note,
                        start,
                        error,
                    } => tag_form_fields(
                        ui,
                        "Tambah tag",
                        ayah,
                        note,
                        start,
                        error,
                        ayah_count,
                        time_pos,
                        duration,
                    ),
                    TagForm::Edit {
                        ayah,
                        note,
                        start,
                        error,
                        ..
                    } => tag_form_fields(
                        ui, "Edit tag", ayah, note, start, error, ayah_count, time_pos, duration,
                    ),
                }
            })
            .inner;
        ui.add_space(4.0);
        match outcome {
            FormAction::None => self.form = Some(form),
            FormAction::Cancel => {}
            FormAction::Save => self.save_form(form, duration),
        }
    }

    fn save_form(&mut self, form: TagForm, duration: f64) {
        let (id, ayah, note, start) = match &form {
            TagForm::Add {
                ayah, note, start, ..
            } => (None, *ayah, note.clone(), *start),
            TagForm::Edit {
                id,
                ayah,
                note,
                start,
                ..
            } => (Some(*id), *ayah, note.clone(), *start),
        };
        let Some(book) = self.book.as_mut() else {
            return;
        };
        let result = match id {
            None => book
                .add_tag(ayah, start, Some(note), Some(duration))
                .map(|new_id| (new_id, format!("Tag ayat {ayah} disimpan"))),
            Some(id) => book
                .update_tag(id, ayah, start, Some(note), Some(duration))
                .map(|()| (id, "Tag diperbarui".to_string())),
        };
        match result {
            Ok((saved_id, message)) => {
                self.selected_tag = Some(saved_id);
                if self.save_book() {
                    self.show_toast(message);
                }
            }
            Err(err) => {
                let mut form = form;
                match &mut form {
                    TagForm::Add { error, .. } | TagForm::Edit { error, .. } => {
                        *error = Some(err.message());
                    }
                }
                self.form = Some(form);
            }
        }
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
        // Tag UI state belongs to the previous surah's book.
        self.selected_tag = None;
        self.form = None;
        self.confirm_delete = None;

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

    fn tag_panel(&mut self, ui: &mut egui::Ui) {
        // egui 0.38: `Panel::right` is the former `SidePanel::right`.
        egui::Panel::right("tag_panel")
            .resizable(true)
            .default_size(250.0)
            .show(ui, |ui| {
                let count = self.book.as_ref().map_or(0, |book| book.tags().len());
                ui.horizontal(|ui| {
                    ui.heading(format!("Tag ({count})"));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_enabled(self.book.is_some(), egui::Button::new("+ Tambah"))
                            .on_disabled_hover_text("Pilih surah dulu")
                            .clicked()
                        {
                            self.open_add_form();
                        }
                    });
                });
                if self.form.is_some() {
                    self.tag_form_ui(ui);
                }
                let Some(book) = self.book.as_ref() else {
                    ui.label("Pilih surah dulu.");
                    return;
                };
                if book.tags().is_empty() {
                    ui.label(
                        "Belum ada tag. Tekan T saat awal ayat dimulai; Shift+T untuk \
                         menandai bagian lain di ayat yang sama.",
                    );
                    return;
                }

                let (time_pos, _) = self.time_state();
                let active_id = book.active_tag(time_pos).map(|tag| tag.id);
                let mut jump = None;
                let mut edit = None;
                let mut delete = None;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (index, tag) in book.tags().iter().enumerate() {
                        tag_row_ui(
                            ui,
                            index,
                            tag,
                            active_id == Some(tag.id),
                            self.selected_tag == Some(tag.id),
                            &mut jump,
                            &mut edit,
                            &mut delete,
                        );
                    }
                });
                if let Some(id) = jump {
                    self.jump_to_tag(id);
                }
                if let Some(id) = edit {
                    self.open_edit_form(id);
                }
                if let Some(id) = delete {
                    self.confirm_delete = Some(id);
                }
            });
    }

    fn confirm_delete_modal(&mut self, ctx: &egui::Context) {
        let Some(id) = self.confirm_delete else {
            return;
        };
        let Some(ayah) = self
            .book
            .as_ref()
            .and_then(|book| book.get(id))
            .map(|tag| tag.ayah)
        else {
            self.confirm_delete = None;
            return;
        };
        let mut delete = false;
        let mut cancel = false;
        let response = egui::Modal::new(egui::Id::unique("confirm_delete")).show(ctx, |ui| {
            ui.set_max_width(260.0);
            ui.strong(format!("Hapus tag ayat {ayah}?"));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Hapus").clicked() {
                    delete = true;
                }
                if ui.button("Batal").clicked() {
                    cancel = true;
                }
            });
        });
        if delete {
            if let Some(book) = self.book.as_mut() {
                book.remove_tag(id);
            }
            if self.selected_tag == Some(id) {
                self.selected_tag = None;
            }
            self.confirm_delete = None;
            if self.save_book() {
                self.show_toast("Tag dihapus");
            }
        } else if cancel || response.backdrop_response.clicked() {
            self.confirm_delete = None;
        }
    }

    /// Keyboard shortcuts handled before any panel is drawn. Only active when
    /// no text field is focused and no form or confirmation dialog is open.
    fn hotkeys(&mut self, ctx: &egui::Context) {
        if self.form.is_some() || self.confirm_delete.is_some() || ctx.egui_wants_keyboard_input() {
            return;
        }
        let (space, up, down, shift_t, t, delete) = ctx.input_mut(|input| {
            // Shift+T must be consumed before Shift-less T: `consume_key`
            // ignores extra Shift for `Modifiers::NONE` patterns.
            (
                input.consume_key(egui::Modifiers::NONE, egui::Key::Space),
                input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                input.consume_key(egui::Modifiers::SHIFT, egui::Key::T),
                input.consume_key(egui::Modifiers::NONE, egui::Key::T),
                input.consume_key(egui::Modifiers::NONE, egui::Key::Delete)
                    | input.consume_key(egui::Modifiers::NONE, egui::Key::Backspace),
            )
        });
        if space {
            self.toggle_pause();
        }
        if up {
            self.jump_relative(false);
        }
        if down {
            self.jump_relative(true);
        }
        if shift_t {
            self.stamp_tag(true);
        }
        if t {
            self.stamp_tag(false);
        }
        if delete && let Some(id) = self.selected_tag {
            self.confirm_delete = Some(id);
        }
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

            let label_tag_aktif = match self
                .book
                .as_ref()
                .and_then(|book| book.active_tag(time_pos))
            {
                Some(tag) => format!(
                    "Ayat {}{}",
                    tag.ayah,
                    tag.note
                        .as_ref()
                        .map(|note| format!(" ({note})"))
                        .unwrap_or_default()
                ),
                None => "–".into(),
            };
            ui.heading(format!(
                "{:03}  {}  ·  {label_tag_aktif}",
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
            // Key the area by message: egui remembers an area's measured size
            // across showings, and reusing one id would wrap a longer toast
            // inside the width of the previous, shorter toast.
            egui::Area::new(egui::Id::unique(("toast", message.as_str())))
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

/// Fields shared by the add and edit tag forms; returns the clicked action.
#[allow(clippy::too_many_arguments)]
fn tag_form_fields(
    ui: &mut egui::Ui,
    title: &str,
    ayah: &mut u16,
    note: &mut String,
    start: &mut f64,
    error: &mut Option<String>,
    ayah_count: u16,
    time_pos: f64,
    duration: f64,
) -> FormAction {
    let mut action = FormAction::None;
    ui.strong(title);
    ui.label("Nomor ayat");
    if ui
        .add(egui::DragValue::new(ayah).range(1..=ayah_count))
        .changed()
    {
        *error = None;
    }
    ui.label("Catatan (opsional)");
    // `char_limit` truncates typed/pasted text to 40 chars on a char boundary.
    if ui
        .add(
            egui::TextEdit::singleline(note)
                .hint_text("mis. tengah ayat")
                .char_limit(MAX_NOTE_LEN)
                .desired_width(f32::INFINITY),
        )
        .changed()
    {
        *error = None;
    }
    ui.label("Mulai (detik)");
    ui.horizontal(|ui| {
        if ui
            .add(
                egui::DragValue::new(start)
                    .speed(0.05)
                    .fixed_decimals(3)
                    .range(0.0..=duration.max(0.001)),
            )
            .changed()
        {
            *error = None;
        }
        ui.label(egui::RichText::new(format_tag_time(*start)).weak());
    });
    if ui.button("Pakai posisi sekarang").clicked() {
        *start = round_ms(time_pos);
        *error = None;
    }
    if let Some(message) = error.as_deref() {
        let color = ui.visuals().error_fg_color;
        ui.colored_label(color, message);
    }
    ui.horizontal(|ui| {
        if ui.button("Simpan").clicked() {
            action = FormAction::Save;
        }
        if ui.button("Batal").clicked() {
            action = FormAction::Cancel;
        }
    });
    action
}

/// One row of the tag list: clickable text (jumps to the tag) and separate
/// edit/delete buttons. `is_active` gets a soft selection fill, `is_selected`
/// a selection-coloured border.
#[allow(clippy::too_many_arguments)]
fn tag_row_ui(
    ui: &mut egui::Ui,
    index: usize,
    tag: &Tag,
    is_active: bool,
    is_selected: bool,
    jump: &mut Option<u64>,
    edit: &mut Option<u64>,
    delete: &mut Option<u64>,
) {
    let mut frame = egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(6, 4))
        .corner_radius(4.0);
    if is_active {
        frame = frame.fill(ui.visuals().selection.bg_fill.gamma_multiply(0.4));
    }
    if is_selected {
        frame = frame.stroke(ui.visuals().selection.stroke);
    }
    frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        let note = tag
            .note
            .as_deref()
            .map(|note| format!(" · {note}"))
            .unwrap_or_default();
        let title = format!("#{}  Ayat {}{}", index + 1, tag.ayah, note);
        let title_resp = ui.add(egui::Label::new(title).sense(egui::Sense::click()).wrap());
        if title_resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            *jump = Some(tag.id);
        }
        ui.horizontal(|ui| {
            let time_resp = ui.add(
                egui::Label::new(egui::RichText::new(format_tag_time(tag.start)).weak())
                    .sense(egui::Sense::click()),
            );
            if time_resp
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                *jump = Some(tag.id);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .small_button("Hapus")
                    .on_hover_text("Hapus tag")
                    .clicked()
                {
                    *delete = Some(tag.id);
                }
                if ui.small_button("Edit").on_hover_text("Edit tag").clicked() {
                    *edit = Some(tag.id);
                }
            });
        });
    });
    ui.add_space(2.0);
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.startup_error.is_none() {
            self.hotkeys(ui.ctx());
            self.surah_panel(ui);
            self.tag_panel(ui);
        }
        self.central_panel(ui);
        self.confirm_delete_modal(ui.ctx());
        self.toast_ui(ui.ctx());
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.teardown(gl);
    }
}
