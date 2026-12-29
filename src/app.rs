use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use eframe::egui;
use eframe::egui_glow;

use crate::i18n::{self, Strings, fill1, fill2, fill3, fill4};
use crate::looping::{
    LoopDecision, LoopError, LoopInterval, LoopMode, Repeat, RepeatTracker, ToPoint,
    VIDEO_END_MARGIN, decide_after_seek, loop_interval,
};
use crate::mpv::{Mpv, load_lib};
use crate::paths;
use crate::player::{self, SharedState, spawn_event_thread};
use crate::render::VideoRender;
use crate::settings::{self, Settings};
use crate::surahs::{self, SurahInfo, VideoLibrary};
use crate::tags::{
    MAX_NOTE_LEN, Tag, TagBook, TagLoadWarning, round_ms, scan_tag_counts, validate_tag_fields,
};
use crate::theme::ThemeChoice;
use crate::timefmt::{format_tag_time, format_time};
use crate::translation::{self, Language, Translation};

const TOAST_DURATION: Duration = Duration::from_secs(3);

/// Product name shown on the placeholder and error screens; kept in the
/// original language in every UI language (same as the window title).
const BRAND: &str = "Memorize Quran";

/// Playback speeds offered by the speed ComboBox and the `[` / `]` hotkeys.
const SPEED_OPTIONS: [f64; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];

fn speed_label(speed: f64) -> String {
    format!("{speed}x")
}

/// Pointer distance (logical points) within which pressing on the seek bar
/// grabs a tag marker for dragging (slightly larger than the hover radius so
/// grabbing is easy).
const MARKER_HIT_RADIUS: f32 = 8.0;
/// Pointer distance within which hovering shows a tag marker's tooltip and
/// clicking a marker jumps to (and selects) its tag.
const MARKER_HOVER_RADIUS: f32 = 6.0;

/// State of an in-progress drag of a tag marker on the seek bar.
#[derive(Clone, Copy)]
struct TagDrag {
    /// Id of the tag being moved.
    id: u64,
    /// Tag start when the drag began (for the `Δ` in the tooltip and toast).
    orig_start: f64,
    /// `marker_x - press_x` in logical points: added to the pointer position
    /// so the marker stays under the point where it was grabbed (it does not
    /// jump when the drag starts).
    grab_dx: f32,
    /// Pointer x (logical points) of the last applied update; `None` until
    /// the first `dragged()` frame has been applied.
    last_x: Option<f32>,
    /// Whether that last applied update used fine (Shift) motion.
    fine: bool,
}

/// Whether a `dragged()` frame should recompute the dragged tag's start:
/// when the pointer moved, or when Shift still matches the mode of the last
/// applied update (a no-op refresh). A Shift change while the pointer rests
/// is skipped, so releasing Shift just before the mouse button cannot snap
/// the tag from the previewed fine position to the raw pointer time.
fn drag_update_needed(last_x: Option<f32>, last_fine: bool, pointer_x: f32, fine: bool) -> bool {
    last_x != Some(pointer_x) || fine == last_fine
}

/// Start time for a tag marker dragged to `raw_time`: `raw_time` normally, or
/// 0.1× the travel around `orig_start` when `fine` (Shift held); clamped to
/// `[0, duration]`.
fn dragged_tag_start(orig_start: f64, raw_time: f64, duration: f64, fine: bool) -> f64 {
    let target = if fine {
        orig_start + (raw_time - orig_start) * 0.1
    } else {
        raw_time
    };
    target.clamp(0.0, duration.max(0.0))
}

/// Id of the marker nearest to `x` within `max_dist` (inclusive) from
/// `markers` (`(marker_x, tag_id)`); ties keep the earlier marker.
fn nearest_marker(x: f32, markers: &[(f32, u64)], max_dist: f32) -> Option<u64> {
    let mut nearest: Option<(f32, u64)> = None;
    for &(marker_x, id) in markers {
        let distance = (x - marker_x).abs();
        if distance <= max_dist && nearest.is_none_or(|(best, _)| distance < best) {
            nearest = Some((distance, id));
        }
    }
    nearest.map(|(_, id)| id)
}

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
    /// Quran translations of every language in `data/terjemahan/`, parsed once
    /// at startup from the embedded `data/terjemahan/<kode>/NNN.json` files.
    translation: Translation,
    /// Code of the language shown in the translation panel; always names a
    /// language in `translation` (resolved at startup against the embedded
    /// list) and persisted as `settings.translation_lang`.
    translation_lang: String,
    /// Code of the UI language (`i18n::LANGUAGES`); always names a registered
    /// language (resolved at startup) and persisted as `settings.ui_lang`.
    ui_lang: String,
    /// `(surah, ayah)` whose footnote is currently shown under the active
    /// verse's translation; `None` when collapsed.
    footnote_open: Option<(u16, u16)>,
    /// Persistent warning shown in the tag panel when the open surah's tag
    /// file was corrupt or unreadable (localized when drawn, so it follows UI
    /// language switches); cleared by the first successful save (which moves
    /// a corrupt file to `.bak`).
    tag_warning: Option<TagLoadWarning>,
    /// Tag count per surah for the surah-list indicator; scanned from disk at
    /// startup and refreshed after every successful book save.
    tag_counts: HashMap<u16, usize>,
    current: Option<u16>,
    /// Surah whose file mpv has actually finished loading (updated when
    /// `file_loaded_count` advances), so mpv's state can be attributed to it.
    /// Reset to `None` whenever `open_surah` starts a new load.
    loaded_surah: Option<u16>,
    search: String,
    /// Seek position for the paused startup restore, applied once the new
    /// file's duration is known.
    pending_seek: Option<f64>,
    /// Resume position passed to mpv's `start` for the current autoplay load
    /// (`0.0` = none); checked against the loaded duration once known so a
    /// position at/near EOF restarts from 0.
    autoplay_resume: f64,
    last_loaded_count: u32,
    selected_tag: Option<u64>,
    form: Option<TagForm>,
    confirm_delete: Option<u64>,
    toast: Option<(String, Instant)>,
    loop_mode: LoopMode,
    repeat: Repeat,
    applied_interval: Option<LoopInterval>,
    range_from: Option<u64>,
    range_to: ToPoint,
    tracker: RepeatTracker,
    /// Tag id whose segment is looped while `loop_mode` is `Segment`.
    loop_anchor: Option<u64>,
    /// Seek target previewed while the seek bar is being dragged.
    dragging_seek: Option<f64>,
    /// Tag marker being dragged on the seek bar (fine-adjusts its start).
    drag_tag: Option<TagDrag>,
    fullscreen: bool,
    /// Window geometry saved while emulated (borderless) fullscreen is active.
    fullscreen_restore: Option<FullscreenRestore>,
    show_help: bool,
    /// Whether the global settings dialog (UI language, theme) is open.
    show_settings: bool,
    /// Whether a widget (a TextEdit or a DragValue in edit mode) had keyboard
    /// focus on the previous frame. egui drops that focus on the Escape frame
    /// itself, before `App::ui` runs, so the hotkey handler needs the previous
    /// frame's value to know Escape was pressed while typing.
    text_focused_last_frame: bool,
    /// `state.paused` on the previous frame, to detect the pause transition
    /// that persists `last_position`.
    paused_last_frame: bool,
    /// Last `state.failed` value already shown as a toast.
    last_failed_shown: Option<String>,
}

/// Window state saved when entering borderless fullscreen on the current
/// monitor, restored when leaving it.
struct FullscreenRestore {
    /// Outer (window) position in egui points, before fullscreen.
    outer_pos: Option<egui::Pos2>,
    /// Inner (content) size in egui points, before fullscreen.
    inner_size: Option<egui::Vec2>,
    /// Whether the window was maximized before fullscreen.
    maximized: bool,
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

/// Resolve the data root. On failure the error lists every `Al-Quran`
/// candidate folder that was checked, in the order `paths::resolve` tries them
/// (in `strings`' language).
fn resolve_paths(strings: &Strings) -> Result<paths::DataPaths, String> {
    let args: Vec<String> = std::env::args().collect();
    let cli = paths::parse_data_arg(&args);
    let env = std::env::var("QURAN_DATA_DIR")
        .ok()
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf));
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));

    let resolved = exe_dir.as_deref().and_then(|exe_dir| {
        paths::resolve(cli.as_deref(), env.as_deref(), exe_dir, Some(&manifest_dir))
    });
    if let Some(found) = resolved {
        return Ok(found);
    }

    let mut candidates: Vec<PathBuf> = Vec::new();
    let mut push = |dir: PathBuf| {
        if !candidates.contains(&dir) {
            candidates.push(dir);
        }
    };
    if let Some(cli) = cli {
        push(cli);
    }
    if let Some(env) = env {
        push(env);
    }
    if let Some(exe_dir) = exe_dir {
        let parent = exe_dir.parent().map(Path::to_path_buf);
        let grandparent = parent
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf);
        push(exe_dir);
        if let Some(parent) = parent {
            push(parent);
        }
        if let Some(grandparent) = grandparent {
            push(grandparent);
        }
    }
    push(manifest_dir);

    let mut message = String::from(strings.startup_no_data_root);
    for dir in candidates {
        message.push_str("\n  - ");
        message.push_str(&dir.join("Al-Quran").display().to_string());
    }
    Err(message)
}

/// Case-insensitive match against the surah name or its decimal number.
fn matches_search(surah: &SurahInfo, query: &str) -> bool {
    surah.name.to_ascii_lowercase().contains(query) || surah.number.to_string().contains(query)
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let translation = translation::load();
        let translation_lang = translation.default_language().code().to_string();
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
            translation,
            translation_lang,
            ui_lang: i18n::default_language().code.to_string(),
            footnote_open: None,
            tag_warning: None,
            tag_counts: HashMap::new(),
            current: None,
            loaded_surah: None,
            search: String::new(),
            pending_seek: None,
            autoplay_resume: 0.0,
            last_loaded_count: 0,
            selected_tag: None,
            form: None,
            confirm_delete: None,
            toast: None,
            loop_mode: LoopMode::Off,
            repeat: Repeat::Inf,
            applied_interval: None,
            range_from: None,
            range_to: ToPoint::VideoEnd,
            tracker: RepeatTracker::new(),
            loop_anchor: None,
            dragging_seek: None,
            drag_tag: None,
            fullscreen: false,
            fullscreen_restore: None,
            show_help: false,
            show_settings: false,
            text_focused_last_frame: false,
            paused_last_frame: false,
            last_failed_shown: None,
        };
        // Apply the default theme first so even a startup error screen (when
        // the data root cannot be resolved, before settings are read) is
        // themed; `start` re-applies the saved theme once settings are loaded.
        crate::theme::apply(&cc.egui_ctx, app.settings.theme);
        if let Err(message) = app.start(cc) {
            app.teardown(cc.gl.as_deref());
            app.startup_error = Some(message);
        }
        app
    }

    fn start(&mut self, cc: &eframe::CreationContext<'_>) -> Result<(), String> {
        // Before settings are read the default UI language applies.
        let paths = resolve_paths(i18n::default_language().strings)?;
        self.settings = settings::load(&paths.settings_file);
        // Theme and UI language before any mpv work, so a video-scan,
        // libmpv or OpenGL startup error screen still uses the saved ones.
        crate::theme::apply(&cc.egui_ctx, self.settings.theme);
        self.paths = Some(paths.clone());
        self.resolve_ui_lang();
        self.resolve_translation_lang();
        let strings = self.strings();
        let library = VideoLibrary::scan(&paths.video_dir).map_err(|err| {
            fill2(
                strings.startup_scan_video_dir,
                paths.video_dir.display(),
                err,
            )
        })?;
        self.tag_counts = scan_tag_counts(&paths.tags_dir);
        self.library = library;

        let lib = load_lib().map_err(|err| err.message(strings))?;
        let mpv = Arc::new(Mpv::new(lib).map_err(|err| err.message(strings))?);
        // Apply the saved playback settings before any file is loaded, so the
        // volume slider, mute toggle and speed selector show what mpv uses.
        let _ = mpv.set_property_f64("volume", self.settings.volume);
        let _ = mpv.set_property_flag("mute", self.settings.mute);
        let _ = mpv.set_property_f64("speed", self.settings.speed);
        self.mpv = Some(Arc::clone(&mpv));

        let get_proc = cc
            .get_proc_address
            .clone()
            .ok_or_else(|| strings.startup_no_gl_proc.to_string())?;
        let render =
            VideoRender::new(Arc::clone(&mpv), get_proc).map_err(|err| err.message(strings))?;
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

    /// Active UI language entry (unknown codes fall back to the default).
    fn current_ui_language(&self) -> &'static i18n::UiLanguage {
        i18n::language(&self.ui_lang).unwrap_or_else(i18n::default_language)
    }

    /// Strings of the active UI language; every user-visible text is looked
    /// up here so switching the language redraws the whole UI immediately.
    fn strings(&self) -> &'static Strings {
        self.current_ui_language().strings
    }

    /// `(time_pos, duration)` from the shared mpv state.
    fn time_state(&self) -> (f64, f64) {
        let state = self
            .shared
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        (state.time_pos, state.duration)
    }

    /// Whether mpv's per-file state (`time_pos`, `duration`, `eof`) belongs to
    /// the surah currently shown. Right after `open_surah` sends `loadfile` —
    /// and for as long as a failed load leaves the previous file's values in
    /// place — the shared state still describes the previous surah, so none
    /// of it may be attributed to the current one.
    fn state_valid(&self) -> bool {
        self.current.is_some() && self.loaded_surah == self.current
    }

    /// `(time_pos, duration)` from mpv, only while they belong to the current
    /// surah's loaded file.
    fn current_time_state(&self) -> Option<(f64, f64)> {
        if !self.state_valid() {
            return None;
        }
        Some(self.time_state())
    }

    /// Duration of the current surah's loaded file, once known (`> 0.0`).
    fn current_duration(&self) -> Option<f64> {
        self.current_time_state()
            .map(|(_, duration)| duration)
            .filter(|duration| *duration > 0.0)
    }

    /// Toggle pause (Space / video click / Play button). At EOF the video is
    /// replayed from 0 instead, matching the "Putar ulang" button.
    fn toggle_pause(&self) {
        if self.current.is_none() {
            return;
        }
        let Some(mpv) = self.mpv.as_ref() else {
            return;
        };
        let (paused, eof) = {
            let state = self
                .shared
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            (state.paused, state.eof)
        };
        // `eof` from the previous file must not turn a click into a replay
        // while the next surah is still loading.
        let eof = eof && self.state_valid();
        if eof {
            let _ = player::seek_exact(mpv, 0.0);
            let _ = mpv.set_property_flag("pause", false);
            return;
        }
        let _ = mpv.set_property_flag("pause", !paused);
    }

    /// Toggle fullscreen (F / F11 / button / Esc).
    ///
    /// Emulated as a borderless, always-on-top window covering the current
    /// monitor instead of `ViewportCommand::Fullscreen`, which stops presenting
    /// frames on the target Windows machine (eframe/winit 0.38.1). The window
    /// geometry and maximize state are saved on entry and restored on exit.
    fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        // The seek bar lives in another panel in each mode, so a drag that is
        // in progress cannot continue across the switch (its `drag_stopped`
        // would never reach the new widget): persist a tag drag at its
        // current position and drop the seek preview.
        if let Some(drag) = self.drag_tag.take() {
            self.finish_tag_drag(drag);
        }
        self.dragging_seek = None;
        if !self.fullscreen {
            let (outer_pos, inner_size, monitor_size, maximized) = ctx.input(|input| {
                let viewport = input.viewport();
                (
                    viewport.outer_rect.map(|rect| rect.min),
                    viewport.inner_rect.map(|rect| rect.size()),
                    viewport.monitor_size,
                    viewport.maximized.unwrap_or(false),
                )
            });
            self.fullscreen_restore = Some(FullscreenRestore {
                outer_pos,
                inner_size,
                maximized,
            });
            if maximized {
                // A maximized window ignores the position/size commands below.
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(false));
            // Always-on-top lets the window cover the taskbar too.
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                egui::WindowLevel::AlwaysOnTop,
            ));
            if let Some(monitor_size) = monitor_size {
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(0.0, 0.0)));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(monitor_size));
            }
            self.fullscreen = true;
        } else {
            let restore = self.fullscreen_restore.take();
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                egui::WindowLevel::Normal,
            ));
            ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(true));
            if let Some(restore) = restore {
                if restore.maximized {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
                } else {
                    if let Some(pos) = restore.outer_pos {
                        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
                    }
                    if let Some(size) = restore.inner_size {
                        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
                    }
                }
            }
            self.fullscreen = false;
        }
    }

    /// Persist settings; on failure show an error toast (in the active UI
    /// language).
    fn save_settings(&mut self) {
        let Some(paths) = self.paths.as_ref() else {
            return;
        };
        if let Err(err) = settings::save(&paths.settings_file, &self.settings, self.strings()) {
            let message = fill1(self.strings().toast_settings_save_failed, err);
            self.show_toast(message);
        }
    }

    /// Pick the UI language from `settings.ui_lang`, falling back to the
    /// default language when the saved code names no registered language. The
    /// corrected code is stored back in the settings so the fallback persists.
    fn resolve_ui_lang(&mut self) {
        if i18n::language(&self.settings.ui_lang).is_none() {
            self.settings.ui_lang = i18n::default_language().code.to_string();
            self.save_settings();
        }
        self.ui_lang = self.settings.ui_lang.clone();
    }

    /// Switch the UI language (settings dialog): update the active strings,
    /// store the choice and persist it; a failed save shows its toast.
    fn set_ui_lang(&mut self, code: &str) {
        let Some(language) = i18n::language(code) else {
            return;
        };
        self.ui_lang = language.code.to_string();
        self.settings.ui_lang = language.code.to_string();
        self.save_settings();
    }

    /// Pick the translation panel's language from `settings.translation_lang`,
    /// falling back to the default language (first in `languages.json`) when
    /// the saved code names no embedded language. The corrected code is
    /// stored back in the settings so the fallback persists.
    fn resolve_translation_lang(&mut self) {
        if self
            .translation
            .language(&self.settings.translation_lang)
            .is_none()
        {
            self.settings.translation_lang = self.translation.default_language().code().to_string();
            self.save_settings();
        }
        self.translation_lang = self.settings.translation_lang.clone();
    }

    fn set_speed(&mut self, speed: f64) {
        if let Some(mpv) = self.mpv.as_ref() {
            let _ = mpv.set_property_f64("speed", speed);
        }
        self.settings.speed = speed;
        self.save_settings();
    }

    /// `[` / `]`: step `settings.speed` to the previous/next option; clamps
    /// at both ends of `SPEED_OPTIONS`.
    fn step_speed(&mut self, up: bool) {
        let current = self.settings.speed;
        let next = if up {
            SPEED_OPTIONS.iter().copied().find(|&v| v > current + 1e-6)
        } else {
            SPEED_OPTIONS
                .iter()
                .rev()
                .copied()
                .find(|&v| v < current - 1e-6)
        };
        if let Some(speed) = next {
            self.set_speed(speed);
        }
    }

    fn set_volume(&mut self, volume: f64) {
        if let Some(mpv) = self.mpv.as_ref() {
            let _ = mpv.set_property_f64("volume", volume);
        }
        self.settings.volume = volume;
        self.save_settings();
    }

    /// Toggle mpv mute (button and `M` hotkey) from `state.mute`.
    fn toggle_mute(&mut self) {
        let mute = self
            .shared
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .mute;
        let new_mute = !mute;
        if let Some(mpv) = self.mpv.as_ref() {
            let _ = mpv.set_property_flag("mute", new_mute);
        }
        self.settings.mute = new_mute;
        self.save_settings();
    }

    /// `,` / `.`: pause and step one frame backward/forward.
    fn frame_step(&mut self, forward: bool) {
        if self.current.is_none() {
            return;
        }
        let Some(mpv) = self.mpv.as_ref() else {
            return;
        };
        let _ = mpv.set_property_flag("pause", true);
        let _ = mpv.command(&[if forward {
            "frame-step"
        } else {
            "frame-back-step"
        }]);
    }

    /// Standard play/pause symbol button: a play triangle while paused or at
    /// EOF (restart), two pause bars while playing. The symbols are painted as
    /// shapes because the bundled fonts lack the ▶/⏸ glyphs.
    fn play_pause_button(
        ui: &mut egui::Ui,
        paused: bool,
        eof: bool,
        enabled: bool,
    ) -> egui::Response {
        let size = egui::Vec2::new(56.0, 30.0);
        let sense = if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(size, sense);
        let response = if enabled {
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            response
        };
        if ui.is_rect_visible(rect) {
            let visuals = ui.style().interact(&response);
            let painter = ui.painter();
            painter.rect(
                rect,
                visuals.corner_radius,
                visuals.weak_bg_fill,
                visuals.bg_stroke,
                egui::StrokeKind::Inside,
            );
            let color = if enabled {
                visuals.fg_stroke.color
            } else {
                ui.visuals().weak_text_color()
            };
            let c = rect.center();
            let s = 7.0;
            if paused || eof || !enabled {
                // Play triangle.
                let points = vec![
                    c + egui::vec2(-s * 0.62, -s),
                    c + egui::vec2(-s * 0.62, s),
                    c + egui::vec2(s * 1.05, 0.0),
                ];
                painter.add(egui::Shape::convex_polygon(
                    points,
                    color,
                    egui::Stroke::NONE,
                ));
            } else {
                // Two pause bars.
                let bar_w = s * 0.5;
                let gap = s * 0.5;
                let bar_h = s * 1.9;
                for dx in [-(gap * 0.5 + bar_w * 0.5), gap * 0.5 + bar_w * 0.5] {
                    let bar = egui::Rect::from_center_size(
                        c + egui::vec2(dx, 0.0),
                        egui::vec2(bar_w, bar_h),
                    );
                    painter.rect_filled(bar, egui::CornerRadius::same(2), color);
                }
            }
        }
        response
    }

    /// Gear icon button that opens the settings dialog, drawn from shapes
    /// because the bundled fonts have no gear glyph (⚙).
    fn settings_icon_button(ui: &mut egui::Ui) -> egui::Response {
        let size = egui::Vec2::splat(28.0);
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        if ui.is_rect_visible(rect) {
            let visuals = ui.style().interact(&response);
            let painter = ui.painter();
            painter.rect(
                rect,
                visuals.corner_radius,
                visuals.weak_bg_fill,
                visuals.bg_stroke,
                egui::StrokeKind::Inside,
            );
            let color = visuals.fg_stroke.color;
            let c = rect.center();
            // Eight teeth as convex trapezoids around a circular body.
            for k in 0..8 {
                let angle = k as f32 * std::f32::consts::TAU / 8.0;
                let (sa, ca) = angle.sin_cos();
                let local = |x: f32, y: f32| c + egui::vec2(x * ca - y * sa, x * sa + y * ca);
                let tooth = vec![
                    local(5.0, -2.0),
                    local(9.0, -1.5),
                    local(9.0, 1.5),
                    local(5.0, 2.0),
                ];
                painter.add(egui::Shape::convex_polygon(
                    tooth,
                    color,
                    egui::Stroke::NONE,
                ));
            }
            painter.circle_filled(c, 6.4, color);
            // The centre hole shows the button background through.
            painter.circle_filled(c, 2.7, visuals.weak_bg_fill);
        }
        response
    }

    /// Play/Pause click; at EOF the button restarts the video from 0.
    fn play_pause_clicked(&mut self, eof: bool) {
        if self.current.is_none() {
            return;
        }
        if !eof {
            self.toggle_pause();
            return;
        }
        let Some(mpv) = self.mpv.as_ref() else {
            return;
        };
        let _ = player::seek_exact(mpv, 0.0);
        let _ = mpv.set_property_flag("pause", false);
    }

    /// Persist the current surah's playback position into its tag book.
    ///
    /// Only saves when mpv's state actually belongs to the current surah's
    /// file: right after `loadfile`, `shared` still holds the older video's
    /// time_pos/duration until the new file's property changes arrive, so
    /// saving then would overwrite the intermediate surah's position with
    /// another video's timestamp (or zero the startup-restore position).
    /// At EOF the position is stored as 0 so the next open starts over
    /// instead of resuming at the very end. Returns a localized error message
    /// when writing fails.
    fn save_last_position(&mut self) -> Result<(), String> {
        let strings = self.strings();
        let Some(paths) = self.paths.as_ref() else {
            return Ok(());
        };
        let Some(number) = self.current else {
            return Ok(());
        };
        let (time_pos, duration, eof) = {
            let state = self
                .shared
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            (state.time_pos, state.duration, state.eof)
        };
        if !self.state_valid() || duration <= 0.0 {
            return Ok(());
        }
        let Some(book) = self.book.as_mut() else {
            return Ok(());
        };
        let position = if eof {
            0.0
        } else {
            time_pos.clamp(0.0, duration)
        };
        book.set_last_position(position);
        let count = book.tags().len();
        let video_file = self
            .library
            .get(number)
            .map(|video| video.file_name.clone());
        book.save(&paths.tags_dir, video_file.as_deref(), strings)
            .map_err(|err| {
                fill2(
                    strings.toast_tag_save_last_position_failed,
                    format!("{number:03}"),
                    format!("{err:#}"),
                )
            })?;
        self.tag_counts.insert(number, count);
        self.tag_warning = None;
        Ok(())
    }

    /// Once-per-frame reaction to changes in the shared mpv state: persist
    /// `last_position` on the pause transition (not on every paused frame) and
    /// toast each playback failure once.
    fn sync_player_state(&mut self) {
        let (paused, failed) = {
            let state = self
                .shared
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            (state.paused, state.failed.clone())
        };
        let was_paused = std::mem::replace(&mut self.paused_last_frame, paused);
        if paused
            && !was_paused
            && let Err(message) = self.save_last_position()
        {
            self.show_toast(message);
        }
        // A new FileLoaded clears `failed`, which re-arms the toast for the
        // same error text occurring again later.
        if failed != self.last_failed_shown {
            if let Some(err) = &failed {
                let message = fill1(self.strings().toast_play_failed, err);
                self.show_toast(message);
            }
            self.last_failed_shown = failed;
        }
    }

    /// Surface the first video render error since the last successful frame
    /// as a toast (release builds have no console where `eprintln!` would be
    /// seen).
    fn sync_render_error(&mut self) {
        let Some(render) = self.render.as_ref() else {
            return;
        };
        let error = render
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take_new_error();
        if let Some(detail) = error {
            let strings = self.strings();
            self.show_toast(fill1(strings.toast_render_failed, detail.message(strings)));
        }
    }

    /// Persist the current surah's tag book; on failure show an error toast.
    ///
    /// Returns `true` only when the book was written to disk, so callers can
    /// gate their success toast on it (and not overwrite the error toast).
    fn save_book(&mut self) -> bool {
        let strings = self.strings();
        let Some(paths) = self.paths.clone() else {
            return false;
        };
        let Some(number) = self.current else {
            return false;
        };
        let Some(video_file) = self
            .library
            .get(number)
            .map(|video| video.file_name.clone())
        else {
            return false;
        };
        let Some(book) = self.book.as_mut() else {
            return false;
        };
        let count = book.tags().len();
        let result = book.save(&paths.tags_dir, Some(&video_file), strings);
        match result {
            Ok(()) => {
                self.tag_counts.insert(number, count);
                self.tag_warning = None;
                true
            }
            Err(err) => {
                self.show_toast(fill1(strings.toast_tag_save_failed, format!("{err:#}")));
                false
            }
        }
    }

    /// Stamp a tag at the current playback position: `T` uses the next ayah,
    /// `Shift+T` keeps the ayah of the active tag (mid-ayah markers).
    fn stamp_tag(&mut self, same_ayah: bool) {
        if self.book.is_none() {
            return;
        }
        let strings = self.strings();
        // Stamping needs the current surah's own playback position; using the
        // previous surah's stale `time_pos` would corrupt the new tag book.
        let Some((t, duration)) = self.current_time_state() else {
            self.show_toast(strings.toast_position_unavailable);
            return;
        };
        let duration = (duration > 0.0).then_some(duration);
        let Some(book) = self.book.as_mut() else {
            return;
        };
        let ayah = if same_ayah {
            book.same_ayah_for_stamp(t)
        } else {
            book.next_ayah_for_stamp(t)
        };
        if !same_ayah && ayah > book.ayah_count() {
            self.show_toast(strings.toast_last_ayah);
            return;
        }
        let result = book.add_tag(ayah, t, None, duration);
        match result {
            Ok(id) => {
                self.selected_tag = Some(id);
                if self.save_book() {
                    self.show_toast(fill1(strings.toast_tag_added, ayah));
                    self.refresh_loop_after_tag_change();
                }
            }
            Err(err) => self.show_toast(err.message(strings)),
        }
    }

    /// Jump to a tag's start (pause state untouched) and select it.
    ///
    /// Single jump path for row clicks, arrow hotkeys and the controls; goes
    /// through `handle_seek` so an active loop follows or turns off.
    fn jump_to_tag(&mut self, id: u64) {
        let Some(start) = self
            .book
            .as_ref()
            .and_then(|book| book.get(id))
            .map(|tag| tag.start)
        else {
            return;
        };
        self.handle_seek(start);
        self.selected_tag = Some(id);
    }

    fn jump_relative(&mut self, next: bool) {
        let strings = self.strings();
        let Some((t, _)) = self.current_time_state() else {
            if self.current.is_some() {
                self.show_toast(strings.toast_position_unavailable);
            }
            return;
        };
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
                strings.toast_no_next_tag
            } else {
                strings.toast_no_prev_tag
            }),
        }
    }

    /// Turn the loop off and disarm mpv's A-B loop.
    fn stop_loop(&mut self, silent: bool) {
        self.loop_mode = LoopMode::Off;
        self.applied_interval = None;
        self.loop_anchor = None;
        self.tracker.reset();
        if let Some(mpv) = self.mpv.as_ref() {
            let _ = player::clear_ab_loop(mpv);
        }
        if !silent {
            self.show_toast(self.strings().toast_loop_off);
        }
    }

    /// Activate `mode`: resolve its interval, arm mpv's A-B loop, seek to the
    /// loop start and (when `play`) start playback.
    fn activate_loop(&mut self, mode: LoopMode, play: bool) {
        let strings = self.strings();
        let Some(mpv) = self.mpv.clone() else {
            return;
        };
        // Loop bounds depend on the current video's duration; a stale value
        // from the previous surah would arm wrong bounds.
        let Some((t, duration)) = self.current_time_state().filter(|(_, d)| *d > 0.0) else {
            self.stop_loop(true);
            self.show_toast(strings.toast_duration_unknown);
            return;
        };
        let (computed, active_id) = {
            let Some(book) = self.book.as_ref() else {
                return;
            };
            let active_id = book.active_tag(t).map(|tag| tag.id);
            (loop_interval(mode, book, active_id, duration), active_id)
        };
        match computed {
            Ok(iv) => {
                self.loop_mode = mode;
                self.applied_interval = Some(iv);
                self.loop_anchor = if matches!(mode, LoopMode::Segment) {
                    active_id
                } else {
                    None
                };
                self.tracker.reset();
                let _ = player::set_ab_loop(&mpv, &iv, self.repeat);
                let _ = player::seek_exact(&mpv, iv.start);
                if play {
                    let _ = mpv.set_property_flag("pause", false);
                }
                // ASCII arrow: the bundled fonts have no "→" glyph (renders as tofu).
                self.show_toast(fill3(
                    strings.toast_loop_active,
                    format_time(iv.start),
                    format_time(iv.end),
                    self.repeat.label(),
                ));
            }
            Err(err) => {
                self.show_toast(err.message(strings));
                self.loop_mode = LoopMode::Off;
                self.applied_interval = None;
                self.loop_anchor = None;
                self.tracker.reset();
                let _ = player::clear_ab_loop(&mpv);
            }
        }
    }

    /// Single door for every seek/jump: keeps, retargets or turns off an
    /// active loop depending on where `target_t` lands.
    fn handle_seek(&mut self, target_t: f64) {
        let Some(mpv) = self.mpv.clone() else {
            return;
        };
        if self.loop_mode == LoopMode::Off {
            let _ = player::seek_exact(&mpv, target_t);
            return;
        }
        let duration = self.current_duration().unwrap_or(0.0);
        let decision = match self.book.as_ref() {
            Some(book) => decide_after_seek(
                self.loop_mode,
                self.applied_interval,
                book,
                duration,
                target_t,
            ),
            None => LoopDecision::Off,
        };
        match decision {
            LoopDecision::Keep => {
                let _ = player::seek_exact(&mpv, target_t);
            }
            LoopDecision::Retarget(iv) => {
                self.applied_interval = Some(iv);
                if matches!(self.loop_mode, LoopMode::Segment) {
                    self.loop_anchor = self
                        .book
                        .as_ref()
                        .and_then(|book| book.active_tag(target_t))
                        .map(|tag| tag.id);
                }
                self.tracker.reset();
                let _ = player::set_ab_loop(&mpv, &iv, self.repeat);
                let _ = player::seek_exact(&mpv, iv.start);
            }
            LoopDecision::Off => {
                self.stop_loop(true);
                self.show_toast(self.strings().toast_loop_off_outside_range);
                let _ = player::seek_exact(&mpv, target_t);
            }
        }
    }

    /// `L`: turn an active loop off, or loop the active tag's segment.
    fn toggle_loop(&mut self) {
        if self.loop_mode != LoopMode::Off {
            self.stop_loop(false);
            return;
        }
        let strings = self.strings();
        let t = match self.current_time_state() {
            Some((t, _)) => t,
            None if self.current.is_none() => 0.0,
            None => {
                self.show_toast(strings.toast_duration_unknown);
                return;
            }
        };
        let has_active = self
            .book
            .as_ref()
            .is_some_and(|book| book.active_tag(t).is_some());
        if has_active {
            self.activate_loop(LoopMode::Segment, true);
        } else {
            self.show_toast(strings.no_tag_at_position);
        }
    }

    /// Recompute the applied loop after the tag book changed (add/edit/delete).
    /// Turns the loop off when its boundaries are no longer valid.
    fn refresh_loop_after_tag_change(&mut self) {
        if self.loop_mode == LoopMode::Off {
            return;
        }
        let duration = self.current_duration().unwrap_or(0.0);
        let anchor = if matches!(self.loop_mode, LoopMode::Segment) {
            self.loop_anchor
        } else {
            None
        };
        let computed = match self.book.as_ref() {
            Some(book) => loop_interval(self.loop_mode, book, anchor, duration),
            None => Err(LoopError::Inactive),
        };
        match computed {
            Ok(iv) => {
                self.applied_interval = Some(iv);
                self.tracker.reset();
                if let Some(mpv) = self.mpv.as_ref() {
                    let _ = player::set_ab_loop(mpv, &iv, self.repeat);
                }
            }
            Err(err) => {
                self.stop_loop(true);
                let strings = self.strings();
                self.show_toast(fill1(strings.toast_loop_off_reason, err.message(strings)));
            }
        }
    }

    /// Detect the end of a fixed repeat (`×N`): after the last repetition mpv
    /// continues past the loop end, and the loop switches off with a toast.
    fn check_repeat_exhausted(&mut self) {
        if self.loop_mode == LoopMode::Off || !matches!(self.repeat, Repeat::N(_)) {
            return;
        }
        let Some(iv) = self.applied_interval else {
            return;
        };
        // Ignore stale samples from the previous file while a new one loads.
        let Some((t, duration)) = self.current_time_state() else {
            return;
        };
        // A loop that runs to the video end has `end = duration - VIDEO_END_MARGIN`
        // and mpv's `time-pos` tops out at exactly `duration` (EOF), which is not
        // `> end + 0.05` (the tracker's completion threshold). Track a slightly
        // earlier end so the final pass still completes at the end of the video.
        let tracked = if duration > 0.0 && iv.end >= duration - VIDEO_END_MARGIN - 1e-3 {
            LoopInterval {
                start: iv.start,
                end: iv.end - 0.01,
            }
        } else {
            iv
        };
        if self.tracker.on_time(t, &tracked, self.repeat) {
            self.loop_mode = LoopMode::Off;
            self.applied_interval = None;
            self.loop_anchor = None;
            self.tracker.reset();
            if let Some(mpv) = self.mpv.as_ref() {
                let _ = player::clear_ab_loop(mpv);
            }
            let strings = self.strings();
            self.show_toast(fill1(strings.toast_loop_finished, self.repeat.label()));
        }
    }

    /// Fill `range_from`/`range_to` with defaults when they are missing,
    /// point at tags that no longer exist, or do not form a valid interval
    /// (end not after start): from = active tag (or first tag), to = the tag
    /// after `from` (or the end of the video).
    fn ensure_range_defaults(&mut self) {
        let t = self.current_time_state().map(|(t, _)| t);
        let Some(book) = self.book.as_ref() else {
            self.range_from = None;
            self.range_to = ToPoint::VideoEnd;
            return;
        };
        let Some(from) = self.range_from.filter(|id| book.get(*id).is_some()) else {
            let from = t
                .and_then(|t| book.active_tag(t))
                .map(|tag| tag.id)
                .or_else(|| book.first_tag_id());
            let to = from
                .and_then(|id| book.next_tag_id(id))
                .map_or(ToPoint::VideoEnd, ToPoint::Tag);
            self.range_from = from;
            self.range_to = to;
            return;
        };
        // `from` exists; reset `to` if it is missing or not after `from`.
        let from_start = book.get(from).map_or(f64::NAN, |tag| tag.start);
        let to_ok = match self.range_to {
            ToPoint::Tag(to_id) => book
                .get(to_id)
                .is_some_and(|to_tag| to_tag.start > from_start),
            ToPoint::VideoEnd => true,
        };
        if !to_ok {
            let to = book
                .next_tag_id(from)
                .map_or(ToPoint::VideoEnd, ToPoint::Tag);
            self.range_to = to;
        }
    }

    /// `Rentang` button: make sure the range points at valid tags, then
    /// activate (or restart) the range loop.
    fn start_range_loop(&mut self) {
        self.ensure_range_defaults();
        match self.range_from {
            Some(from) => self.activate_loop(
                LoopMode::Range {
                    from,
                    to: self.range_to,
                },
                true,
            ),
            None => self.show_toast(self.strings().no_tag_at_position),
        }
    }

    /// Change the repeat count; while a loop is active only `ab-loop-count`
    /// is updated (no re-seek, no restart).
    fn set_repeat(&mut self, repeat: Repeat) {
        self.repeat = repeat;
        if self.loop_mode == LoopMode::Off {
            return;
        }
        if let (Some(iv), Some(mpv)) = (&self.applied_interval, self.mpv.as_ref()) {
            let _ = player::set_ab_loop(mpv, iv, repeat);
        }
    }

    /// Summary shown while a loop is active, e.g. `Loop: #2 -> #3 ×3`.
    fn loop_indicator_text(&self) -> Option<String> {
        let strings = self.strings();
        let book = self.book.as_ref()?;
        let (from, to) = match self.loop_mode {
            LoopMode::Off => return None,
            LoopMode::Segment => {
                let id = self.loop_anchor?;
                let to = book.next_tag_id(id).map_or(ToPoint::VideoEnd, ToPoint::Tag);
                (id, to)
            }
            LoopMode::Range { from, to } => (from, to),
        };
        let row = |id: u64| {
            book.tags()
                .iter()
                .position(|tag| tag.id == id)
                .map(|index| format!("#{}", index + 1))
        };
        let from_label = row(from)?;
        let to_label = match to {
            ToPoint::Tag(id) => row(id)?,
            ToPoint::VideoEnd => strings.loop_indicator_end.to_string(),
        };
        Some(fill3(
            strings.loop_indicator,
            from_label,
            to_label,
            self.repeat.label(),
        ))
    }

    /// Move the dragged tag to the time under the pointer (`pointer_x` in
    /// screen points) and return the tag's stored (ms-rounded) start, if the
    /// tag still exists.
    #[allow(clippy::too_many_arguments)]
    fn drag_tag_to(
        &mut self,
        drag: TagDrag,
        pointer_x: f32,
        x0: f32,
        width: f32,
        duration: f64,
        fine: bool,
    ) -> Option<f64> {
        let raw = (((pointer_x + drag.grab_dx - x0) / width).clamp(0.0, 1.0) as f64) * duration;
        let new_start = dragged_tag_start(drag.orig_start, raw, duration, fine);
        let book = self.book.as_mut()?;
        let tag = book.get(drag.id)?;
        let (ayah, note) = (tag.ayah, tag.note.clone());
        book.update_tag(drag.id, ayah, new_start, note, Some(duration))
            .ok()?;
        book.get(drag.id).map(|tag| tag.start)
    }

    /// End a marker drag: when the tag actually moved, save the book and
    /// toast the new start, then refresh an active loop for the new bounds. A
    /// failed save shows its own error toast from `save_book`.
    fn finish_tag_drag(&mut self, drag: TagDrag) {
        let Some((ayah, final_start)) = self
            .book
            .as_ref()
            .and_then(|book| book.get(drag.id))
            .map(|tag| (tag.ayah, tag.start))
        else {
            return;
        };
        let delta = final_start - drag.orig_start;
        // Stored starts are rounded to milliseconds, so any real change is at
        // least 0.001 s; everything below half that is "not moved".
        if delta.abs() < 0.0005 {
            return;
        }
        if self.save_book() {
            let strings = self.strings();
            self.show_toast(fill3(
                strings.tag_drag_toast,
                ayah,
                format_tag_time(final_start),
                format!("{delta:+.3}"),
            ));
        }
        // After the success toast: when the new bounds invalidate the loop,
        // its "Loop dimatikan: ..." toast is the one left on screen.
        self.refresh_loop_after_tag_change();
    }

    /// `Alt+←/→` (∓50 ms) and `Alt+Shift+←/→` (∓10 ms): nudge the selected
    /// tag's start by `delta` seconds, save and refresh the loop.
    fn nudge_selected_tag(&mut self, delta: f64) {
        let Some(id) = self.selected_tag else {
            return;
        };
        // Only the current surah's own loaded duration may bound the tag.
        let Some(duration) = self.current_duration() else {
            return;
        };
        let Some(book) = self.book.as_mut() else {
            return;
        };
        let Some(tag) = book.get(id) else {
            return;
        };
        let (ayah, old_start, note) = (tag.ayah, tag.start, tag.note.clone());
        let new_start = round_ms((old_start + delta).clamp(0.0, duration));
        // Already at the bound (clamped, unchanged): no-op.
        if (new_start - old_start).abs() < 0.0005 {
            return;
        }
        if book
            .update_tag(id, ayah, new_start, note, Some(duration))
            .is_err()
        {
            return;
        }
        let final_start = book.get(id).map_or(new_start, |tag| tag.start);
        self.selected_tag = Some(id);
        if self.save_book() {
            // ASCII arrow: the proportional font has no "→" glyph.
            let strings = self.strings();
            self.show_toast(fill3(
                strings.tag_nudge_toast,
                ayah,
                format_tag_time(final_start),
                format!("{:+.3}", final_start - old_start),
            ));
        }
        // After the success toast: when the new bounds invalidate the loop,
        // its "Loop dimatikan: ..." toast is the one left on screen.
        self.refresh_loop_after_tag_change();
    }

    /// Custom seek bar: track, progress fill up to the displayed time, tag
    /// markers with hover tooltips, and a drag handle. Click or drag seeking
    /// goes through `handle_seek` so active loop rules apply; while dragging,
    /// `dragging_seek` overrides the displayed time until the pointer is
    /// released. A drag that starts on a tag marker moves that tag's start
    /// instead (with Shift held: 0.1× fine motion) and never seeks; clicking
    /// a marker jumps to and selects its tag.
    fn seek_bar(&mut self, ui: &mut egui::Ui, time_pos: f64, duration: f64) {
        let strings = self.strings();
        let interactive = duration > 0.0;
        let sense = if interactive {
            egui::Sense::click_and_drag()
        } else {
            egui::Sense::hover()
        };
        let (bar_rect, bar_resp) =
            ui.allocate_exact_size(egui::Vec2::new(ui.available_width(), 28.0), sense);
        let x0 = bar_rect.left();
        let width = bar_rect.width().max(1.0);
        let pos_from_x = |x: f32| (((x - x0) / width).clamp(0.0, 1.0) as f64) * duration;

        // Tag marker positions before this frame's interaction: `(x, tag id)`
        // in tag-list order, for hit-testing a press / click.
        let markers: Vec<(f32, u64)> = if interactive {
            self.book
                .as_ref()
                .map(|book| {
                    book.tags()
                        .iter()
                        .map(|tag| {
                            let x = x0 + (tag.start / duration).clamp(0.0, 1.0) as f32 * width;
                            (x, tag.id)
                        })
                        .collect()
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        // Without a duration there are no markers on the bar (file still
        // loading, or the load failed), so a drag in progress cannot continue:
        // commit what was already applied and drop it.
        if !interactive && let Some(drag) = self.drag_tag.take() {
            self.finish_tag_drag(drag);
        }

        if interactive {
            if bar_resp.dragged() {
                // Grab a marker on the first dragged frame (`dragged()` is
                // also true on the `drag_started()` frame); the
                // `drag_tag.is_none()` check doubles as the fallback grab.
                // While the add/edit form is open the drag falls back to the
                // normal seek drag, so a tag being edited cannot be moved
                // under the form's stale snapshot (Simpan would revert it).
                if self.drag_tag.is_none() && self.form.is_none() {
                    let press_x = ui
                        .input(|i| i.pointer.press_origin())
                        .or_else(|| bar_resp.interact_pointer_pos())
                        .map(|pos| pos.x);
                    if let Some(press_x) = press_x
                        && let Some(id) = nearest_marker(press_x, &markers, MARKER_HIT_RADIUS)
                        && let Some(&(marker_x, _)) =
                            markers.iter().find(|(_, marker_id)| *marker_id == id)
                        && let Some(orig_start) = self
                            .book
                            .as_ref()
                            .and_then(|book| book.get(id))
                            .map(|tag| tag.start)
                    {
                        self.drag_tag = Some(TagDrag {
                            id,
                            orig_start,
                            grab_dx: marker_x - press_x,
                            last_x: None,
                            fine: false,
                        });
                        self.selected_tag = Some(id);
                        self.dragging_seek = None;
                    }
                }
                let fine = ui.input(|i| i.modifiers.shift);
                if let Some(drag) = self.drag_tag {
                    if let Some(pos) = bar_resp.interact_pointer_pos()
                        && drag_update_needed(drag.last_x, drag.fine, pos.x, fine)
                    {
                        self.drag_tag_to(drag, pos.x, x0, width, duration, fine);
                        if let Some(updated) = self.drag_tag.as_mut() {
                            updated.last_x = Some(pos.x);
                            updated.fine = fine;
                        }
                    }
                } else if let Some(pos) = bar_resp.interact_pointer_pos() {
                    self.dragging_seek = Some(pos_from_x(pos.x));
                }
            } else if bar_resp.drag_stopped() {
                if let Some(drag) = self.drag_tag.take() {
                    // Commit the value already applied by the last `dragged()`
                    // frame instead of re-sampling here: on the release frame
                    // Shift may already be up (released in the same input
                    // batch as the mouse button), which would snap the tag
                    // from the previewed fine value to the raw pointer time.
                    self.finish_tag_drag(drag);
                } else if let Some(val) = bar_resp
                    .interact_pointer_pos()
                    .map(|pos| pos_from_x(pos.x))
                    .or(self.dragging_seek)
                {
                    self.dragging_seek = None;
                    self.handle_seek(val);
                }
            } else if bar_resp.clicked()
                && let Some(pos) = bar_resp.interact_pointer_pos()
            {
                self.dragging_seek = None;
                // A click on a marker jumps to that tag (through
                // `handle_seek`, so loop rules apply) and selects it; any
                // other click seeks to the clicked position as before.
                match nearest_marker(pos.x, &markers, MARKER_HOVER_RADIUS) {
                    Some(id) => self.jump_to_tag(id),
                    None => self.handle_seek(pos_from_x(pos.x)),
                }
            }
        }

        let display_t = self.dragging_seek.unwrap_or(time_pos);
        let frac = if interactive {
            (display_t / duration).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let handle_x = x0 + frac * width;

        // Colors come from the active theme: the track matches egui's
        // inactive widget fill (dark grey 60 in the default dark theme, light
        // grey in the light theme, tinted in the green/blue themes), the
        // progress fill uses the selection color, and the handle uses the
        // strong text color (white on dark themes, black on the light theme).
        // Tag markers stay amber, darkened on light backgrounds for contrast.
        let visuals = ui.visuals();
        let track_color = visuals.widgets.inactive.bg_fill;
        let fill_color = visuals.selection.bg_fill;
        let handle_color = visuals.strong_text_color();
        let marker_color = if visuals.dark_mode {
            egui::Color32::from_rgb(255, 196, 64)
        } else {
            egui::Color32::from_rgb(190, 115, 0)
        };

        let painter = ui.painter_at(bar_rect);
        let track_rect =
            egui::Rect::from_center_size(bar_rect.center(), egui::Vec2::new(width, 6.0));
        painter.rect_filled(track_rect, 3.0, track_color);
        if interactive {
            let fill_rect =
                egui::Rect::from_min_max(track_rect.min, egui::pos2(handle_x, track_rect.max.y));
            painter.rect_filled(fill_rect, 3.0, fill_color);
        }

        // Tag markers and the tooltip of the nearest marker under the pointer.
        // While a marker is dragged, the live readout below replaces the
        // hover tooltip.
        let dragging_tag = self.drag_tag.is_some();
        let tooltip_layer = bar_resp.layer_id;
        let mut hovered_marker = None;
        let mut hover_near_marker = false;
        if interactive && let Some(book) = self.book.as_ref() {
            let hover_x = if dragging_tag {
                None
            } else {
                bar_resp.hover_pos().map(|pos| pos.x)
            };
            let mut nearest: Option<(f32, usize, &Tag)> = None;
            for (index, tag) in book.tags().iter().enumerate() {
                let x = x0 + (tag.start / duration).clamp(0.0, 1.0) as f32 * width;
                painter.line_segment(
                    [
                        egui::pos2(x, bar_rect.top() + 5.0),
                        egui::pos2(x, bar_rect.bottom() - 5.0),
                    ],
                    egui::Stroke::new(2.0, marker_color),
                );
                if let Some(hx) = hover_x {
                    let distance = (hx - x).abs();
                    if distance <= MARKER_HIT_RADIUS {
                        hover_near_marker = true;
                    }
                    if distance <= MARKER_HOVER_RADIUS
                        && nearest.is_none_or(|(best, _, _)| distance < best)
                    {
                        nearest = Some((distance, index, tag));
                    }
                }
            }
            if let Some((_, index, tag)) = nearest {
                hovered_marker = Some(fill3(
                    strings.seek_marker_tooltip,
                    index + 1,
                    tag.ayah,
                    format_tag_time(tag.start),
                ));
            }
        }
        // Resize cursor while hovering a grabbable marker and while dragging it.
        if dragging_tag || hover_near_marker {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }

        painter.circle_filled(egui::pos2(handle_x, bar_rect.center().y), 7.0, handle_color);

        if let Some(text) = hovered_marker {
            bar_resp.on_hover_ui_at_pointer(|ui| {
                ui.label(text);
                ui.label(egui::RichText::new(strings.seek_marker_hint).weak().small());
            });
        }

        // Live readout next to the pointer while a tag marker is dragged.
        if let Some(drag) = self.drag_tag
            && let Some(book) = self.book.as_ref()
            && let Some(index) = book.tags().iter().position(|tag| tag.id == drag.id)
        {
            let tag = &book.tags()[index];
            let mut text = fill4(
                strings.drag_readout,
                index + 1,
                tag.ayah,
                format_tag_time(tag.start),
                format!("{:+.3}", tag.start - drag.orig_start),
            );
            if ui.input(|i| i.modifiers.shift) {
                text.push_str(strings.drag_fine_suffix);
            }
            let _ = egui::Tooltip::always_open(
                ui.ctx().clone(),
                tooltip_layer,
                egui::Id::unique("tag_drag_tip"),
                egui::PopupAnchor::Pointer,
            )
            .gap(12.0)
            .show(|ui| {
                ui.label(text);
            });
        }
    }

    /// Controls under the video area: seek bar, play/pause, tag jumps, speed,
    /// volume, mute, fullscreen, settings, help and the time label.
    #[allow(clippy::too_many_arguments)]
    fn controls_bar(
        &mut self,
        ui: &mut egui::Ui,
        time_pos: f64,
        duration: f64,
        paused: bool,
        eof: bool,
        volume: f64,
        mute: bool,
    ) {
        let strings = self.strings();
        let can_play = self.current.is_some();
        let display_t = self.dragging_seek.unwrap_or(time_pos);

        // Row above the seek bar: a centered transport cluster
        // [Tag <] [play/pause symbol] [Tag >]. The nav buttons get an exact
        // width and the same height as the play/pause button (`add_sized`): a
        // shorter item placed before the tallest one sits higher than one
        // placed after it in egui's horizontal row, so equal heights keep all
        // three on one line. The gap is fixed, so the cluster's total width is
        // known and the play/pause button always sits at the column's center.
        const NAV_W: f32 = 76.0;
        const NAV_H: f32 = 30.0; // same as `play_pause_button`'s height
        const PLAY_W: f32 = 56.0;
        const GAP: f32 = 8.0;
        const CLUSTER_W: f32 = NAV_W + GAP + PLAY_W + GAP + NAV_W;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            let pad = ((ui.available_width() - CLUSTER_W) * 0.5).max(0.0);
            ui.add_space(pad);
            let prev = ui
                .add_enabled_ui(can_play, |ui| {
                    ui.add_sized(egui::Vec2::new(NAV_W, NAV_H), egui::Button::new("Tag <"))
                })
                .inner
                .on_hover_text(strings.nav_prev_tooltip);
            if prev.clicked() {
                self.jump_relative(false);
            }
            if Self::play_pause_button(ui, paused, eof, can_play).clicked() {
                self.play_pause_clicked(eof);
            }
            let next = ui
                .add_enabled_ui(can_play, |ui| {
                    ui.add_sized(egui::Vec2::new(NAV_W, NAV_H), egui::Button::new("Tag >"))
                })
                .inner
                .on_hover_text(strings.nav_next_tooltip);
            if next.clicked() {
                self.jump_relative(true);
            }
        });

        self.seek_bar(ui, time_pos, duration);
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(strings.controls_speed);
            let mut speed = self.settings.speed;
            egui::ComboBox::from_id_salt("speed_combo")
                .selected_text(speed_label(speed))
                .show_ui(ui, |ui| {
                    for option in SPEED_OPTIONS {
                        ui.selectable_value(&mut speed, option, speed_label(option));
                    }
                });
            if (speed - self.settings.speed).abs() > 1e-9 {
                self.set_speed(speed);
            }
            ui.separator();

            ui.label(strings.controls_volume);
            let mut vol = volume;
            if ui.add(egui::Slider::new(&mut vol, 0.0..=150.0)).changed() {
                self.set_volume(vol);
            }
            let mute_label = if mute {
                strings.controls_muted
            } else {
                strings.controls_sound
            };
            if ui.selectable_label(mute, mute_label).clicked() {
                self.toggle_mute();
            }
            ui.separator();
            if ui.button(strings.controls_fullscreen).clicked() {
                self.toggle_fullscreen(ui.ctx());
            }
            if ui
                .button("?")
                .on_hover_text(strings.controls_help_tooltip)
                .clicked()
            {
                self.show_help = !self.show_help;
                self.show_settings = false;
            }
            ui.separator();
            // Time label, right-aligned on the row when the remaining space
            // fits it, otherwise wrapped onto its own line first: a plain
            // right-to-left layout would let a too-wide label spill left over
            // the buttons instead of wrapping.
            let time_text = format!("{} / {}", format_time(display_t), format_time(duration));
            let time_width = ui
                .painter()
                .layout_no_wrap(
                    time_text.clone(),
                    egui::TextStyle::Body.resolve(ui.style()),
                    ui.visuals().text_color(),
                )
                .size()
                .x;
            if ui.available_size_before_wrap().x < time_width + ui.spacing().item_spacing.x {
                ui.end_row();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(time_text);
            });
        });
    }

    /// Thin fullscreen control bar: time label (left), play/pause symbol
    /// (center) and the active-loop indicator (right), all above the seek bar.
    fn fullscreen_controls(
        &mut self,
        ui: &mut egui::Ui,
        time_pos: f64,
        duration: f64,
        paused: bool,
        eof: bool,
    ) {
        let strings = self.strings();
        let can_play = self.current.is_some();
        let display_t = self.dragging_seek.unwrap_or(time_pos);
        let row_size = egui::Vec2::new(ui.available_width(), 30.0);
        let (row_rect, _) = ui.allocate_exact_size(row_size, egui::Sense::hover());
        let left_rect = egui::Rect::from_min_max(
            row_rect.min,
            egui::pos2(row_rect.center().x - 36.0, row_rect.max.y),
        );
        let right_rect = egui::Rect::from_min_max(
            egui::pos2(row_rect.center().x + 36.0, row_rect.min.y),
            row_rect.max,
        );
        let center_rect =
            egui::Rect::from_center_size(row_rect.center(), egui::Vec2::new(56.0, 30.0));
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(left_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                ui.label(format!(
                    "{} / {}",
                    format_time(display_t),
                    format_time(duration)
                ));
            },
        );
        let clicked = ui
            .scope_builder(
                egui::UiBuilder::new()
                    .max_rect(center_rect)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| Self::play_pause_button(ui, paused, eof, can_play).clicked(),
            )
            .inner;
        if clicked {
            self.play_pause_clicked(eof);
        }
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(right_rect)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
            |ui| {
                if ui
                    .button("?")
                    .on_hover_text(strings.controls_help_tooltip)
                    .clicked()
                {
                    self.show_help = !self.show_help;
                    self.show_settings = false;
                }
                if let Some(text) = self.loop_indicator_text() {
                    ui.label(egui::RichText::new(text).strong());
                }
            },
        );
        self.seek_bar(ui, time_pos, duration);
    }

    /// Loop controls under the video area: mode buttons, repeat count, range
    /// pickers (in `Rentang` mode) and the active-loop summary.
    fn loop_bar(&mut self, ui: &mut egui::Ui) {
        let strings = self.strings();
        // Loops need the current surah's duration (segment end / video end) and
        // its book; while a new file loads, mpv's state is the old surah's.
        let can_loop = self.current_duration().is_some() && self.book.is_some();
        let tag_choices: Vec<(u64, String)> = self
            .book
            .as_ref()
            .map(|book| {
                book.tags()
                    .iter()
                    .enumerate()
                    .map(|(index, tag)| {
                        (
                            tag.id,
                            fill3(
                                strings.loop_choice,
                                index + 1,
                                tag.ayah,
                                format_tag_time(tag.start),
                            ),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();

        ui.horizontal_wrapped(|ui| {
            ui.label(strings.loop_label);
            ui.add_enabled_ui(can_loop, |ui| {
                if ui
                    .selectable_label(self.loop_mode == LoopMode::Off, strings.loop_off)
                    .clicked()
                {
                    self.stop_loop(false);
                }
                if ui
                    .selectable_label(
                        matches!(self.loop_mode, LoopMode::Segment),
                        strings.loop_segment,
                    )
                    .clicked()
                {
                    self.activate_loop(LoopMode::Segment, true);
                }
                if ui
                    .selectable_label(
                        matches!(self.loop_mode, LoopMode::Range { .. }),
                        strings.loop_range,
                    )
                    .clicked()
                {
                    self.start_range_loop();
                }

                let mut repeat = self.repeat;
                egui::ComboBox::from_id_salt("loop_repeat")
                    .selected_text(self.repeat.label())
                    .show_ui(ui, |ui| {
                        for option in Repeat::OPTIONS {
                            ui.selectable_value(&mut repeat, option, option.label());
                        }
                    });
                if repeat != self.repeat {
                    self.set_repeat(repeat);
                }
            });
        });

        if matches!(self.loop_mode, LoopMode::Range { .. }) {
            let selected_from = self
                .range_from
                .and_then(|id| tag_choices.iter().find(|(tag_id, _)| *tag_id == id))
                .map(|(_, label)| label.clone())
                .unwrap_or_else(|| "–".to_string());
            let selected_to = match self.range_to {
                ToPoint::Tag(id) => tag_choices
                    .iter()
                    .find(|(tag_id, _)| *tag_id == id)
                    .map(|(_, label)| label.clone())
                    .unwrap_or_else(|| "–".to_string()),
                ToPoint::VideoEnd => strings.loop_video_end.to_string(),
            };
            let mut from = self.range_from;
            let mut to = self.range_to;
            ui.horizontal_wrapped(|ui| {
                ui.label(strings.loop_from);
                egui::ComboBox::from_id_salt("range_from")
                    .selected_text(selected_from)
                    .show_ui(ui, |ui| {
                        for (id, label) in &tag_choices {
                            ui.selectable_value(&mut from, Some(*id), label.as_str());
                        }
                    });
                ui.label(strings.loop_to);
                egui::ComboBox::from_id_salt("range_to")
                    .selected_text(selected_to)
                    .show_ui(ui, |ui| {
                        for (id, label) in &tag_choices {
                            ui.selectable_value(&mut to, ToPoint::Tag(*id), label.as_str());
                        }
                        ui.selectable_value(&mut to, ToPoint::VideoEnd, strings.loop_video_end);
                    });
            });
            if from != self.range_from || to != self.range_to {
                self.range_from = from;
                self.range_to = to;
                if let Some(from) = from {
                    self.activate_loop(LoopMode::Range { from, to }, true);
                }
            }
        }

        if let Some(text) = self.loop_indicator_text() {
            ui.label(egui::RichText::new(text).strong());
        }
    }

    /// Language shown in the translation panel: the selected one, or the
    /// default language from `languages.json` when the code is unknown.
    fn active_language(&self) -> &Language {
        self.translation
            .language(&self.translation_lang)
            .unwrap_or_else(|| self.translation.default_language())
    }

    /// Panel directly above the transport controls and below the video: the
    /// translation of the currently active tagged ayah in the chosen language.
    /// The header row (always shown) holds the heading, the language switcher
    /// and that language's attribution; clicking a verse that has a footnote
    /// toggles it underneath. Colors come from `ui.visuals()` only, so the
    /// panel follows all four themes.
    fn translation_panel(&mut self, ui: &mut egui::Ui) {
        let strings = self.strings();
        // The active ayah needs the current surah's own playback position and
        // tag book; `current_time_state` is `None` while a file loads (or no
        // surah is open).
        let active_ayah = self
            .current
            .zip(self.current_time_state().and_then(|(t, _)| {
                self.book
                    .as_ref()
                    .and_then(|book| book.active_tag(t))
                    .map(|tag| tag.ayah)
            }));

        // The header row is drawn even without an active ayah, so the language
        // can always be changed from the panel.
        let mut chosen_lang: Option<String> = None;
        ui.horizontal_wrapped(|ui| {
            let heading = match active_ayah {
                Some((_, ayah)) => fill1(strings.translation_title_with_ayah, ayah),
                None => strings.translation_title.to_string(),
            };
            ui.label(egui::RichText::new(heading).small().strong());
            let language = self.active_language();
            let attribution = language.attribution();
            // Right side: the language combo at the far right, then the active
            // language's attribution to its left. The whole right side moves
            // onto its own line first when it does not fit next to the
            // heading: a plain right-to-left layout would let a too-wide label
            // spill left over the heading (same guard as the time label in
            // `controls_bar`).
            let attribution_width = ui
                .painter()
                .layout_no_wrap(
                    attribution.to_string(),
                    egui::FontId::proportional(11.0),
                    ui.visuals().weak_text_color(),
                )
                .size()
                .x;
            let combo_text_width = ui
                .painter()
                .layout_no_wrap(
                    language.label().to_string(),
                    egui::TextStyle::Button.resolve(ui.style()),
                    ui.visuals().text_color(),
                )
                .size()
                .x;
            // Outer width of the closed combo button: the larger of
            // `combo_width` and its natural content (label + arrow icon +
            // padding). `.width()` below makes the button exactly this wide so
            // the fit check uses its real width.
            let combo_width = ui.spacing().combo_width.max(
                combo_text_width
                    + ui.spacing().icon_spacing
                    + ui.spacing().icon_width
                    + 2.0 * ui.spacing().button_padding.x,
            );
            let spacing = ui.spacing().item_spacing.x;
            let right_width = combo_width + spacing + attribution_width;
            if ui.available_size_before_wrap().x < right_width + spacing {
                ui.end_row();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut code = self.translation_lang.clone();
                egui::ComboBox::from_id_salt("translation_lang")
                    .width(combo_width)
                    .selected_text(language.label())
                    .show_ui(ui, |ui| {
                        for option in self.translation.languages() {
                            ui.selectable_value(
                                &mut code,
                                option.code().to_string(),
                                option.label(),
                            );
                        }
                    });
                if code != self.translation_lang {
                    chosen_lang = Some(code);
                }
                // `.wrap()` so on a very narrow row the attribution wraps in
                // the space left of the combo instead of pushing the combo out.
                ui.add(egui::Label::new(egui::RichText::new(attribution).weak().size(11.0)).wrap());
            });
        });
        if let Some(code) = chosen_lang {
            self.translation_lang = code.clone();
            self.settings.translation_lang = code;
            self.footnote_open = None;
            self.save_settings();
        }

        // Verse of the active tagged ayah in the (possibly just changed)
        // selected language. Without an active tag, or when that language's
        // surah file failed validation, the normal hint is shown instead.
        let Some((surah, ayah, verse)) = active_ayah.and_then(|(surah, ayah)| {
            let verse = self.active_language().verse(surah, ayah)?.clone();
            Some((surah, ayah, verse))
        }) else {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(strings.translation_hint)
                        .weak()
                        .italics(),
                )
                .wrap(),
            );
            return;
        };

        let footnote_open = self.footnote_open == Some((surah, ayah));
        let mut toggle_footnote = false;
        egui::ScrollArea::vertical()
            .id_salt("terjemahan_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let text = egui::RichText::new(verse.text.as_str())
                    .size(15.5)
                    .color(ui.visuals().text_color());
                if verse.footnote.is_some() {
                    let hover = if footnote_open {
                        strings.footnote_hide_tooltip
                    } else {
                        strings.footnote_show_tooltip
                    };
                    let response = ui
                        .add(egui::Label::new(text).sense(egui::Sense::click()).wrap())
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(hover);
                    if response.clicked() {
                        toggle_footnote = true;
                    }
                } else {
                    // Without a footnote there is nothing to toggle.
                    ui.add(egui::Label::new(text).wrap());
                }
                if footnote_open && let Some(footnote) = verse.footnote.as_deref() {
                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(fill1(strings.footnote_prefix, footnote))
                                .weak()
                                .italics()
                                .size(12.5),
                        )
                        .wrap(),
                    );
                }
            });
        if toggle_footnote {
            self.footnote_open = if footnote_open {
                None
            } else {
                Some((surah, ayah))
            };
        }
    }

    fn open_add_form(&mut self) {
        // Defaults come from the current surah's own playback position only;
        // while a new file loads the shared state still holds the previous one.
        let position = self.current_time_state().map(|(t, _)| t);
        let Some(book) = self.book.as_ref() else {
            return;
        };
        let ayah = position.map_or(1, |t| book.next_ayah_for_stamp(t).min(book.ayah_count()));
        self.form = Some(TagForm::Add {
            ayah,
            note: String::new(),
            start: position.map_or(0.0, round_ms),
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
        let strings = self.strings();
        let Some(mut form) = self.form.take() else {
            return;
        };
        // Only the current surah's own state may bound or prefill the form.
        // While a new file loads (or after a failed load) both are `None`, so
        // existing values are neither clamped to nor validated against the
        // previous surah's duration.
        let state = self.current_time_state();
        let time_pos = state.map(|(t, _)| t);
        let duration = state.map(|(_, d)| d).filter(|duration| *duration > 0.0);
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
                        strings,
                        strings.form_title_add,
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
                        ui,
                        strings,
                        strings.form_title_edit,
                        ayah,
                        note,
                        start,
                        error,
                        ayah_count,
                        time_pos,
                        duration,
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

    fn save_form(&mut self, form: TagForm, duration: Option<f64>) {
        let strings = self.strings();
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
                .add_tag(ayah, start, Some(note), duration)
                .map(|new_id| (new_id, fill1(strings.toast_tag_saved, ayah))),
            Some(id) => book
                .update_tag(id, ayah, start, Some(note), duration)
                .map(|()| (id, strings.toast_tag_updated.to_string())),
        };
        match result {
            Ok((saved_id, message)) => {
                self.selected_tag = Some(saved_id);
                if self.save_book() {
                    self.show_toast(message);
                    self.refresh_loop_after_tag_change();
                }
            }
            Err(err) => {
                let mut form = form;
                match &mut form {
                    TagForm::Add { error, .. } | TagForm::Edit { error, .. } => {
                        *error = Some(err.message(strings));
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
        let strings = self.strings();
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

        // (1) Remember where the previous surah was left. `save_last_position`
        // only persists when mpv's state actually belongs to the previous
        // surah's file: right after `loadfile`, `shared` still holds the older
        // video's time_pos/duration until the new file's property changes
        // arrive, so saving then would overwrite the intermediate surah's
        // position with another video's timestamp (or zero the
        // startup-restore position).
        if let Err(message) = self.save_last_position() {
            self.show_toast(message);
        }

        // (2) Load the tags and the resume position of the new surah.
        let (book, warn) = TagBook::load(&paths.tags_dir, number, info.ayah_count);
        let resume = if book.last_position() >= 1.0 {
            book.last_position()
        } else {
            0.0
        };
        // The corrupt/unreadable warning stays in the tag panel until the
        // first successful save (which moves a corrupt file to `.bak`).
        if let Some(warning) = warn {
            self.show_toast(warning.message(strings));
            self.tag_warning = Some(warning);
        } else {
            self.tag_warning = None;
        }
        self.book = Some(book);
        // Tag UI state belongs to the previous surah's book.
        self.selected_tag = None;
        self.form = None;
        self.confirm_delete = None;
        self.dragging_seek = None;
        self.drag_tag = None;
        // An open footnote belongs to the previous surah's verse.
        self.footnote_open = None;
        // Loop state belongs to the previous surah's tags and video.
        self.stop_loop(true);
        self.range_from = None;
        self.range_to = ToPoint::VideoEnd;
        self.loop_anchor = None;

        // (3) Start playback, or load paused and seek once the file is ready.
        // Until this file's `FileLoaded`, mpv's state still describes the
        // previous surah's file, so it counts as invalid for the new surah.
        self.loaded_surah = None;
        if autoplay {
            if let Err(err) = player::open_file(&mpv, &video.path, resume) {
                self.show_toast(fill2(
                    strings.toast_play_surah_failed,
                    format!("{number:03}"),
                    err.message(strings),
                ));
            }
            let _ = mpv.set_property_flag("pause", false);
            self.pending_seek = None;
            // Checked against the loaded duration once the file is ready: a
            // resume point in the last second restarts from 0 instead of EOF.
            self.autoplay_resume = resume;
        } else {
            if let Err(err) = player::open_file(&mpv, &video.path, 0.0) {
                self.show_toast(fill2(
                    strings.toast_load_surah_failed,
                    format!("{number:03}"),
                    err.message(strings),
                ));
            }
            let _ = mpv.set_property_flag("pause", true);
            self.pending_seek = Some(resume);
            self.autoplay_resume = 0.0;
        }

        // (4) Track the current surah.
        self.current = Some(number);

        // (5) Remember the last opened surah for the next start.
        self.settings.last_surah = Some(number);
        if let Err(err) = settings::save(&paths.settings_file, &self.settings, strings) {
            self.show_toast(fill1(strings.toast_settings_save_failed, err));
        }
    }

    fn surah_panel(&mut self, ui: &mut egui::Ui) {
        let strings = self.strings();
        // egui 0.38: `Panel::left` is the former `SidePanel::left`.
        egui::Panel::left("surah_panel")
            .resizable(true)
            .default_size(210.0)
            .show(ui, |ui| {
                // Title row: "Surah" heading with the settings gear at the
                // top-left corner of the window. A fixed-height row with
                // `Align::Center` keeps the heading and the gear button on the
                // same vertical centre line.
                let row_width = ui.available_width();
                ui.allocate_ui_with_layout(
                    egui::vec2(row_width, 30.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.heading(strings.surah_heading);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if Self::settings_icon_button(ui)
                                .on_hover_text(strings.settings_button)
                                .clicked()
                            {
                                self.show_settings = !self.show_settings;
                                self.show_help = false;
                            }
                        });
                    },
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .hint_text(strings.surah_search_hint)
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
                        // U+2022 BULLET (not U+25CF, which Ubuntu-Light lacks)
                        // renders in the proportional font.
                        let tag_marker = match self.tag_counts.get(&surah.number) {
                            Some(&count) if count > 0 => {
                                let template = if count == 1 {
                                    strings.tag_count_one
                                } else {
                                    strings.tag_count_many
                                };
                                fill1(template, count)
                            }
                            _ => String::new(),
                        };
                        let label = format!(
                            "{:03}  {}  ·  {}{}",
                            surah.number, surah.name, surah.ayah_count, tag_marker
                        );
                        if self.library.get(surah.number).is_some() {
                            let selected = self.current == Some(surah.number);
                            if ui.selectable_label(selected, label).clicked() {
                                clicked = Some(surah.number);
                            }
                        } else {
                            ui.add_enabled(false, egui::Button::new(label))
                                .on_disabled_hover_text(strings.surah_no_video_tooltip);
                        }
                    }
                });

                if let Some(number) = clicked {
                    self.open_surah(number, true);
                }
            });
    }

    fn tag_panel(&mut self, ui: &mut egui::Ui) {
        let strings = self.strings();
        // egui 0.38: `Panel::right` is the former `SidePanel::right`.
        egui::Panel::right("tag_panel")
            .resizable(true)
            .default_size(250.0)
            .show(ui, |ui| {
                let count = self.book.as_ref().map_or(0, |book| book.tags().len());
                ui.horizontal(|ui| {
                    ui.heading(fill1(strings.tag_panel_heading, count));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                self.book.is_some(),
                                egui::Button::new(strings.tag_add_button),
                            )
                            .on_disabled_hover_text(strings.tag_add_disabled_tooltip)
                            .clicked()
                        {
                            self.open_add_form();
                        }
                    });
                });
                // Persistent warning for a corrupt/unreadable tag file: the
                // toast is brief, but the next save would move the old file to
                // `.bak` and overwrite it, so keep saying so until then.
                if let Some(warning) = self.tag_warning.as_ref() {
                    let text = warning.message(strings);
                    ui.colored_label(ui.visuals().error_fg_color, text);
                    ui.add_space(4.0);
                }
                if self.form.is_some() {
                    self.tag_form_ui(ui);
                }
                let Some(book) = self.book.as_ref() else {
                    ui.label(strings.tag_pick_surah);
                    return;
                };
                if book.tags().is_empty() {
                    ui.label(strings.tag_empty_hint);
                    return;
                }

                // The active-tag highlight follows mpv's position only while
                // that position belongs to this surah's loaded file.
                let active_id = self
                    .current_time_state()
                    .and_then(|(time_pos, _)| book.active_tag(time_pos))
                    .map(|tag| tag.id);
                let mut jump = None;
                let mut edit = None;
                let mut delete = None;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (index, tag) in book.tags().iter().enumerate() {
                        tag_row_ui(
                            ui,
                            strings,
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
        let strings = self.strings();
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
            ui.strong(fill1(strings.confirm_delete_title, ayah));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(strings.confirm_delete_yes).clicked() {
                    delete = true;
                }
                if ui.button(strings.confirm_delete_cancel).clicked() {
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
                self.show_toast(strings.toast_tag_deleted);
                self.refresh_loop_after_tag_change();
            }
        } else if cancel || response.backdrop_response.clicked() {
            self.confirm_delete = None;
        }
    }

    /// Hotkey reference window toggled by `?`.
    fn help_window(&mut self, ctx: &egui::Context) {
        if !self.show_help {
            return;
        }
        let strings = self.strings();
        let mut open = true;
        egui::Window::new(strings.help_title)
            // Stable id: the title follows the UI language ("Hotkey" /
            // "Hotkeys"), and egui's default id is derived from the title, so
            // without this the window would get a new Area on a language
            // switch and lose its position.
            .id(egui::Id::unique("help_window"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                egui::Grid::new("hotkey_grid")
                    .num_columns(2)
                    .spacing([16.0, 4.0])
                    .show(ui, |ui| {
                        for (keys, action) in strings.hotkeys {
                            ui.label(egui::RichText::new(*keys).monospace().strong());
                            ui.label(*action);
                            ui.end_row();
                        }
                    });
            });
        if !open {
            self.show_help = false;
        }
    }

    /// Global settings dialog toggled by the "Pengaturan" / "Settings" button:
    /// UI language and theme. Switching the language re-renders the whole UI
    /// (including this dialog) in the new language immediately and persists
    /// `settings.ui_lang`; switching the theme applies and persists it here.
    fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            return;
        }
        let mut open = true;
        let mut close = false;
        let mut chosen_lang: Option<&'static str> = None;
        egui::Window::new(self.strings().settings_title)
            // Stable id: the title follows the UI language ("Pengaturan" /
            // "Settings") and egui's default id is derived from the title, so
            // without this every language switch would create a new Area that
            // egui places below the previous dialog.
            .id(egui::Id::unique("settings_window"))
            // Centered in the window and immovable, so the dialog stays put
            // across language switches and re-opens in the middle instead of
            // covering the surah panel at the top-left.
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                let strings = self.strings();
                egui::Grid::new("settings_grid")
                    .num_columns(2)
                    .spacing([12.0, 8.0])
                    .show(ui, |ui| {
                        ui.label(strings.settings_ui_language);
                        let current = self.current_ui_language();
                        let mut code = current.code;
                        egui::ComboBox::from_id_salt("ui_lang_combo")
                            .selected_text(current.label)
                            .show_ui(ui, |ui| {
                                for option in i18n::LANGUAGES {
                                    ui.selectable_value(&mut code, option.code, option.label);
                                }
                            });
                        if code != current.code {
                            chosen_lang = Some(code);
                        }
                        ui.end_row();

                        ui.label(strings.settings_theme);
                        let mut theme = self.settings.theme;
                        egui::ComboBox::from_id_salt("theme_combo")
                            .selected_text(theme.label(strings))
                            .show_ui(ui, |ui| {
                                for option in ThemeChoice::ALL {
                                    ui.selectable_value(&mut theme, option, option.label(strings));
                                }
                            });
                        if theme != self.settings.theme {
                            self.settings.theme = theme;
                            crate::theme::apply(ui.ctx(), theme);
                            self.save_settings();
                        }
                        ui.end_row();
                    });
                ui.add_space(8.0);
                if ui.button(strings.settings_close).clicked() {
                    close = true;
                }
            });
        if let Some(code) = chosen_lang {
            self.set_ui_lang(code);
            // Redraw right away so every label (including the window title)
            // shows the newly chosen language on the next frame.
            ctx.request_repaint();
        }
        if !open || close {
            self.show_settings = false;
        }
    }

    /// Keyboard shortcuts handled before any panel is drawn. Esc and `?` also
    /// work while a form or a dialog is open; the other shortcuts only when no
    /// text field is focused and no form, confirmation dialog, help window or
    /// settings dialog is open.
    fn hotkeys(&mut self, ctx: &egui::Context) {
        // egui clears a focused TextEdit's (or DragValue edit's) focus on the
        // Escape frame itself, before `App::ui` runs, so
        // `egui_wants_keyboard_input()` is already false on that frame. Use
        // the previous frame's focus to leave that Escape to egui (TextEdit
        // defocus / DragValue cancel) instead of closing the form while typing.
        let typing = ctx.egui_wants_keyboard_input();
        let was_typing = std::mem::replace(&mut self.text_focused_last_frame, typing);
        if typing {
            return;
        }
        // Esc: exit fullscreen, then close the settings dialog / help window /
        // form / confirmation dialog.
        let esc = !was_typing
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if esc {
            if self.fullscreen {
                self.toggle_fullscreen(ctx);
            } else if self.show_settings {
                self.show_settings = false;
            } else if self.show_help {
                self.show_help = false;
            } else if self.form.is_some() {
                self.form = None;
            } else if self.confirm_delete.is_some() {
                self.confirm_delete = None;
            }
        }
        // `?` toggles the help window, including closing it again (not while
        // the settings dialog is open).
        if self.form.is_none() && self.confirm_delete.is_none() && !self.show_settings {
            let help = ctx.input_mut(|input| {
                input.consume_key(egui::Modifiers::SHIFT, egui::Key::Questionmark)
            });
            if help {
                self.show_help = !self.show_help;
            }
        }
        if self.form.is_some()
            || self.confirm_delete.is_some()
            || self.show_help
            || self.show_settings
        {
            return;
        }
        let (
            space,
            alt_shift_left,
            alt_shift_right,
            alt_left,
            alt_right,
            shift_left,
            shift_right,
            left,
            right,
            comma,
            period,
            up,
            down,
            shift_t,
            stamp,
            delete,
            loop_key,
            f,
            f11,
            m,
            speed_down,
            speed_up,
        ) = ctx.input_mut(|input| {
            let alt_shift = egui::Modifiers::ALT | egui::Modifiers::SHIFT;
            (
                input.consume_key(egui::Modifiers::NONE, egui::Key::Space),
                // Arrows must be consumed from the most specific modifier
                // combination to the least: `consume_key` matches logically
                // (extra Shift/Alt are ignored), so a Shift-less or Alt-less
                // pattern would otherwise swallow Alt+Shift+arrow, Alt+arrow
                // or Shift+arrow. Same for Shift+T before T.
                input.consume_key(alt_shift, egui::Key::ArrowLeft),
                input.consume_key(alt_shift, egui::Key::ArrowRight),
                input.consume_key(egui::Modifiers::ALT, egui::Key::ArrowLeft),
                input.consume_key(egui::Modifiers::ALT, egui::Key::ArrowRight),
                input.consume_key(egui::Modifiers::SHIFT, egui::Key::ArrowLeft),
                input.consume_key(egui::Modifiers::SHIFT, egui::Key::ArrowRight),
                input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft),
                input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight),
                input.consume_key(egui::Modifiers::NONE, egui::Key::Comma),
                input.consume_key(egui::Modifiers::NONE, egui::Key::Period),
                input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                input.consume_key(egui::Modifiers::SHIFT, egui::Key::T),
                input.consume_key(egui::Modifiers::NONE, egui::Key::T),
                input.consume_key(egui::Modifiers::NONE, egui::Key::Delete)
                    | input.consume_key(egui::Modifiers::NONE, egui::Key::Backspace),
                input.consume_key(egui::Modifiers::NONE, egui::Key::L),
                input.consume_key(egui::Modifiers::NONE, egui::Key::F),
                input.consume_key(egui::Modifiers::NONE, egui::Key::F11),
                input.consume_key(egui::Modifiers::NONE, egui::Key::M),
                input.consume_key(egui::Modifiers::NONE, egui::Key::OpenBracket),
                input.consume_key(egui::Modifiers::NONE, egui::Key::CloseBracket),
            )
        });

        // Alt+arrows nudge the selected tag's start (Alt+Shift = fine step)
        // instead of seeking; the specific combinations were consumed above
        // before the seek arrows.
        if alt_shift_left {
            self.nudge_selected_tag(-0.010);
        }
        if alt_shift_right {
            self.nudge_selected_tag(0.010);
        }
        if alt_left {
            self.nudge_selected_tag(-0.050);
        }
        if alt_right {
            self.nudge_selected_tag(0.050);
        }

        if space {
            self.toggle_pause();
        }
        // Arrow seeks are relative to the current surah's own playback
        // position; during a load the shared state is still the old file's.
        if let Some((time_pos, duration)) = self.current_time_state() {
            if shift_left {
                self.handle_seek((time_pos - 1.0).clamp(0.0, duration));
            }
            if shift_right {
                self.handle_seek((time_pos + 1.0).clamp(0.0, duration));
            }
            if left {
                self.handle_seek((time_pos - 5.0).clamp(0.0, duration));
            }
            if right {
                self.handle_seek((time_pos + 5.0).clamp(0.0, duration));
            }
        }
        if comma {
            self.frame_step(false);
        }
        if period {
            self.frame_step(true);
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
        if stamp {
            self.stamp_tag(false);
        }
        if delete && let Some(id) = self.selected_tag {
            self.confirm_delete = Some(id);
        }
        if loop_key {
            self.toggle_loop();
        }
        if f || f11 {
            self.toggle_fullscreen(ctx);
        }
        if m {
            self.toggle_mute();
        }
        if speed_down {
            self.step_speed(false);
        }
        if speed_up {
            self.step_speed(true);
        }
    }

    fn central_panel(&mut self, ui: &mut egui::Ui) {
        let strings = self.strings();
        egui::CentralPanel::default().show(ui, |ui| {
            if let Some(error) = &self.startup_error {
                ui.heading(BRAND);
                ui.add_space(8.0);
                ui.label(error);
                ui.add_space(12.0);
                if ui.button(strings.error_close).clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
                return;
            }
            let Some(render) = self.render.clone() else {
                return;
            };

            let (mut time_pos, mut duration, paused, mut eof, volume, mute, loaded_count) = {
                let state = self
                    .shared
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                (
                    state.time_pos,
                    state.duration,
                    state.paused,
                    state.eof,
                    state.volume,
                    state.mute,
                    state.file_loaded_count,
                )
            };

            // A new `FileLoaded` marks mpv's state as belonging to the surah
            // on screen. The paused startup restore seek and the autoplay
            // resume bound are resolved once the new file's duration is known.
            if loaded_count != self.last_loaded_count {
                self.last_loaded_count = loaded_count;
                self.loaded_surah = self.current;
            }
            if self.state_valid() && duration > 0.0 {
                if let Some(pos) = self.pending_seek.take()
                    && player::can_resume(pos, duration)
                {
                    self.handle_seek(pos);
                }
                if self.autoplay_resume > 0.0 {
                    let resume = std::mem::take(&mut self.autoplay_resume);
                    // A resume point in the last second (or beyond the
                    // duration, e.g. a shorter replacement video) restarts
                    // from 0 instead of landing at/near EOF.
                    if !player::can_resume(resume, duration)
                        && let Some(mpv) = self.mpv.as_ref()
                    {
                        let _ = player::seek_exact(mpv, 0.0);
                        let _ = mpv.set_property_flag("pause", false);
                    }
                }
            }
            // While mpv's state belongs to another surah's file (still
            // loading, or a load that failed), never show or act on it as the
            // current surah's.
            if !self.state_valid() {
                time_pos = 0.0;
                duration = 0.0;
                eof = false;
            }

            // Seek bar, player controls and (outside fullscreen) the loop bar
            // sit at the bottom of the center column, directly under the video
            // area. Bottom panels are allocated bottom-up: loop bar first, then
            // the controls above it, then the translation panel so it ends up
            // directly above the transport row and below the video.
            if self.fullscreen {
                egui::Panel::bottom("fs_controls")
                    .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(0, 4)))
                    .show_separator_line(false)
                    .show(ui, |ui| {
                        self.fullscreen_controls(ui, time_pos, duration, paused, eof);
                    });
                egui::Panel::bottom("terjemahan")
                    .resizable(false)
                    .exact_size(96.0)
                    .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 4)))
                    .show_separator_line(false)
                    .show(ui, |ui| self.translation_panel(ui));
            } else {
                egui::Panel::bottom("loop_bar")
                    .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(0, 4)))
                    .show_separator_line(false)
                    .show(ui, |ui| {
                        self.loop_bar(ui);
                    });
                egui::Panel::bottom("controls")
                    .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(0, 4)))
                    .show_separator_line(false)
                    .show(ui, |ui| {
                        self.controls_bar(ui, time_pos, duration, paused, eof, volume, mute);
                    });
                egui::Panel::bottom("terjemahan")
                    .resizable(false)
                    .exact_size(96.0)
                    .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 4)))
                    .show_separator_line(false)
                    .show(ui, |ui| self.translation_panel(ui));
            }

            let current = self
                .current
                .filter(|number| self.library.get(*number).is_some())
                .and_then(|number| surahs::surah_info(number).map(|info| (number, info)));

            let Some((number, info)) = current else {
                if self.fullscreen {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(BRAND).strong());
                    });
                } else {
                    ui.heading(BRAND);
                }
                let avail_rect = ui.available_rect_before_wrap();
                let hint = if self.fullscreen {
                    strings.placeholder_pick_surah_fullscreen
                } else {
                    strings.placeholder_pick_surah
                };
                ui.painter().text(
                    avail_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    hint,
                    egui::FontId::proportional(18.0),
                    ui.visuals().weak_text_color(),
                );
                return;
            };

            let label_tag_aktif = match self
                .current_time_state()
                .and_then(|(t, _)| self.book.as_ref().and_then(|book| book.active_tag(t)))
            {
                Some(tag) => {
                    let verse = fill1(strings.verse_label, tag.ayah);
                    match &tag.note {
                        Some(note) => format!("{verse} ({note})"),
                        None => verse,
                    }
                }
                None => "–".into(),
            };
            let title = format!("{:03}  {}  ·  {label_tag_aktif}", number, info.name);
            if self.fullscreen {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(title).strong());
                });
            } else {
                ui.heading(title);
            }

            // Largest 16:9 rect that fits the remaining space, centered.
            let avail_rect = ui.available_rect_before_wrap();
            let avail = avail_rect.size();
            let w = avail.x.min(avail.y * 16.0 / 9.0).max(1.0);
            let h = (w * 9.0 / 16.0).max(1.0);
            let rect = egui::Rect::from_center_size(avail_rect.center(), egui::Vec2::new(w, h));
            let resp = ui.allocate_rect(rect, egui::Sense::click());

            ui.painter().rect_filled(rect, 0.0, egui::Color32::BLACK);
            let render_for_callback = Arc::clone(&render);
            ui.painter().add(egui::PaintCallback {
                rect,
                callback: Arc::new(egui_glow::CallbackFn::new(move |info, painter| {
                    if let Ok(mut render) = render_for_callback.lock() {
                        render.paint(info, painter);
                    }
                })),
            });

            if resp.clicked() {
                self.toggle_pause();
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
///
/// `time_pos` and `duration` describe the current surah's loaded file; both
/// are `None` while that file's state is unknown (still loading, or the load
/// failed). Then the form places no duration bound, "Pakai posisi sekarang"
/// is disabled and an inline note says the duration is not known yet.
///
/// The start field never clamps its existing value on display
/// (`clamp_existing_to_range(false)`), so opening the edit form cannot
/// silently rewrite a tag's time; invalid values are reported inline and
/// keep "Simpan" disabled.
#[allow(clippy::too_many_arguments)]
fn tag_form_fields(
    ui: &mut egui::Ui,
    strings: &Strings,
    title: &str,
    ayah: &mut u16,
    note: &mut String,
    start: &mut f64,
    error: &mut Option<String>,
    ayah_count: u16,
    time_pos: Option<f64>,
    duration: Option<f64>,
) -> FormAction {
    let mut action = FormAction::None;
    ui.strong(title);
    ui.label(strings.form_ayah_label);
    if ui
        .add(
            egui::DragValue::new(ayah)
                .range(1..=ayah_count)
                // Commit typed values on Enter/blur only, so Escape cancels
                // the edit and leaves the previous value (egui's default
                // applies every keystroke, leaving nothing to cancel).
                .update_while_editing(false),
        )
        .changed()
    {
        *error = None;
    }
    ui.label(strings.form_note_label);
    // `char_limit` truncates typed/pasted text to 40 chars on a char boundary.
    if ui
        .add(
            egui::TextEdit::singleline(note)
                .hint_text(strings.form_note_hint)
                .char_limit(MAX_NOTE_LEN)
                .desired_width(f32::INFINITY),
        )
        .changed()
    {
        *error = None;
    }
    ui.label(strings.form_start_label);
    ui.horizontal(|ui| {
        let mut start_widget = egui::DragValue::new(start)
            .speed(0.05)
            .fixed_decimals(3)
            // Only user edits are clamped (to the known duration, or not at
            // all when it is unknown); the value on display is left alone.
            .clamp_existing_to_range(false)
            // See "Nomor ayat": Escape cancels a typed value.
            .update_while_editing(false);
        if let Some(duration) = duration {
            start_widget = start_widget.range(0.0..=duration);
        }
        if ui.add(start_widget).changed() {
            *error = None;
        }
        ui.label(egui::RichText::new(format_tag_time(*start)).weak());
    });
    if duration.is_none() {
        ui.label(egui::RichText::new(strings.form_duration_unknown).weak());
    }
    if ui
        .add_enabled(
            time_pos.is_some(),
            egui::Button::new(strings.form_use_current),
        )
        .on_disabled_hover_text(strings.toast_position_unavailable)
        .clicked()
        && let Some(time_pos) = time_pos
    {
        *start = round_ms(time_pos);
        *error = None;
    }
    // Live validity against the current surah's known duration: the error is
    // shown immediately and "Simpan" stays disabled while the input is bad.
    let validation_error = validate_tag_fields(ayah_count, *ayah, *start, note, duration)
        .err()
        .map(|err| err.message(strings));
    let shown_error = validation_error.clone().or_else(|| error.clone());
    if let Some(message) = shown_error.as_deref() {
        let color = ui.visuals().error_fg_color;
        ui.colored_label(color, message);
    }
    let valid = validation_error.is_none();
    ui.horizontal(|ui| {
        if ui
            .add_enabled(valid, egui::Button::new(strings.form_save))
            .clicked()
        {
            action = FormAction::Save;
        }
        if ui.button(strings.form_cancel).clicked() {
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
    strings: &Strings,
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
        let title = fill3(
            strings.tag_row_title,
            index + 1,
            fill1(strings.verse_label, tag.ayah),
            note,
        );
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
                    .small_button(strings.tag_delete_button)
                    .on_hover_text(strings.tag_delete_tooltip)
                    .clicked()
                {
                    *delete = Some(tag.id);
                }
                if ui
                    .small_button(strings.tag_edit_button)
                    .on_hover_text(strings.tag_edit_tooltip)
                    .clicked()
                {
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
            self.sync_player_state();
            self.sync_render_error();
            self.check_repeat_exhausted();
            self.hotkeys(ui.ctx());
            if !self.fullscreen {
                self.surah_panel(ui);
                self.tag_panel(ui);
            }
        }
        self.central_panel(ui);
        self.confirm_delete_modal(ui.ctx());
        self.help_window(ui.ctx());
        self.settings_window(ui.ctx());
        self.toast_ui(ui.ctx());
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        // Order matters: persist state first, then `teardown` frees the mpv
        // render context before quitting, joining and destroying the core.
        if self.startup_error.is_none() {
            if let Err(message) = self.save_last_position() {
                eprintln!("{message}");
            }
            if let Some(paths) = self.paths.as_ref()
                && let Err(err) =
                    settings::save(&paths.settings_file, &self.settings, self.strings())
            {
                eprintln!(
                    "{}",
                    fill1(
                        self.strings().toast_settings_save_failed,
                        format!("{err:#}")
                    )
                );
            }
        }
        self.teardown(gl);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragged_tag_start_normal_follows_pointer() {
        assert_eq!(dragged_tag_start(10.0, 12.5, 60.0, false), 12.5);
        assert_eq!(dragged_tag_start(10.0, 4.25, 60.0, false), 4.25);
    }

    #[test]
    fn dragged_tag_start_fine_is_one_tenth_of_travel() {
        assert_eq!(dragged_tag_start(10.0, 12.5, 60.0, true), 10.25);
        assert_eq!(dragged_tag_start(10.0, 5.0, 60.0, true), 9.5);
        // Fine motion keeps the original start when the pointer sits on it.
        assert_eq!(dragged_tag_start(10.0, 10.0, 60.0, true), 10.0);
    }

    #[test]
    fn dragged_tag_start_clamps_to_bounds() {
        assert_eq!(dragged_tag_start(10.0, -5.0, 60.0, false), 0.0);
        assert_eq!(dragged_tag_start(10.0, 75.0, 60.0, false), 60.0);
        // Fine mode can hit the bounds too (0.1× travel is still unbounded).
        assert_eq!(dragged_tag_start(1.0, -100.0, 60.0, true), 0.0);
        assert_eq!(dragged_tag_start(59.9, 500.0, 60.0, true), 60.0);
        // A zero (or negative) duration collapses the range to 0.
        assert_eq!(dragged_tag_start(10.0, 20.0, 0.0, false), 0.0);
        assert_eq!(dragged_tag_start(10.0, 20.0, -3.0, false), 0.0);
    }

    #[test]
    fn drag_update_skips_modifier_change_without_pointer_move() {
        // Nothing applied yet: always compute on the first dragged frame.
        assert!(drag_update_needed(None, false, 100.0, false));
        assert!(drag_update_needed(None, false, 100.0, true));
        // Pointer moved: recompute with the current Shift mode, even if the
        // mode differs from the last update.
        assert!(drag_update_needed(Some(100.0), false, 101.0, false));
        assert!(drag_update_needed(Some(100.0), true, 101.0, false));
        assert!(drag_update_needed(Some(100.0), false, 99.5, true));
        // Pointer rests: same mode re-applies (same value), a Shift change
        // alone is skipped (no snap on Shift release before mouse-up).
        assert!(drag_update_needed(Some(100.0), true, 100.0, true));
        assert!(drag_update_needed(Some(100.0), false, 100.0, false));
        assert!(!drag_update_needed(Some(100.0), true, 100.0, false));
        assert!(!drag_update_needed(Some(100.0), false, 100.0, true));
    }

    #[test]
    fn nearest_marker_hit_inside_and_outside_radius() {
        let markers = [(100.0, 1), (200.0, 2)];
        assert_eq!(nearest_marker(100.0, &markers, 8.0), Some(1));
        assert_eq!(nearest_marker(107.5, &markers, 8.0), Some(1));
        assert_eq!(nearest_marker(92.0, &markers, 8.0), Some(1)); // exactly 8: inclusive
        assert_eq!(nearest_marker(108.5, &markers, 8.0), None); // 8.5 > 8
        assert_eq!(nearest_marker(193.0, &markers, 8.0), Some(2));
        assert_eq!(nearest_marker(191.0, &markers, 8.0), None); // 9 > 8

        assert_eq!(nearest_marker(150.0, &markers, 8.0), None);
        assert_eq!(nearest_marker(100.0, &[], 8.0), None);
    }

    #[test]
    fn nearest_marker_picks_closest_of_overlapping() {
        let markers = [(100.0, 1), (104.0, 2)];
        assert_eq!(nearest_marker(101.0, &markers, 8.0), Some(1));
        assert_eq!(nearest_marker(103.5, &markers, 8.0), Some(2));
        assert_eq!(nearest_marker(109.0, &markers, 8.0), Some(2)); // only 2 is in range
        // Equal distance: the earlier marker wins (same as the hover tooltip).
        assert_eq!(nearest_marker(102.0, &markers, 8.0), Some(1));
    }
}
