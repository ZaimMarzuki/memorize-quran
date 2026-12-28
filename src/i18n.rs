//! UI text in every language the interface can be shown in.
//!
//! One [`Strings`] value holds every user-visible string of one UI language:
//! static labels as `&'static str`, templates with `{}` placeholders (filled
//! with [`fill1`]..[`fill4`]) and the hotkey help table. Adding a language is
//! a new `const` `Strings` (the compiler rejects a missing field) plus one
//! entry in [`LANGUAGES`]; the first entry is the default/fallback language.
//!
//! The `settings.json` field `ui_lang` stores the active language's `code`.

use std::fmt;

/// Every user-visible UI string of one language.
///
/// Fields holding templates use `{}` placeholders, replaced in order by
/// [`fill1`]..[`fill4`] (pre-format numbers/durations before passing them).
pub struct Strings {
    // Startup / error screen
    pub startup_no_data_root: &'static str,
    pub startup_scan_video_dir: &'static str,
    pub startup_no_gl_proc: &'static str,
    pub error_close: &'static str,

    // Settings dialog
    pub settings_title: &'static str,
    pub settings_button: &'static str,
    pub settings_ui_language: &'static str,
    pub settings_theme: &'static str,
    pub settings_close: &'static str,
    pub theme_dark: &'static str,
    pub theme_light: &'static str,
    pub theme_green: &'static str,
    pub theme_blue: &'static str,

    // Surah panel and placeholders
    pub surah_heading: &'static str,
    pub surah_search_hint: &'static str,
    /// Tag-count marker appended to a surah row, for exactly one tag.
    pub tag_count_one: &'static str,
    /// Tag-count marker appended to a surah row, for any other count.
    pub tag_count_many: &'static str,
    pub surah_no_video_tooltip: &'static str,
    pub placeholder_pick_surah: &'static str,
    pub placeholder_pick_surah_fullscreen: &'static str,
    pub verse_label: &'static str,

    // Transport controls
    pub nav_prev_tooltip: &'static str,
    pub nav_next_tooltip: &'static str,
    pub controls_speed: &'static str,
    pub controls_volume: &'static str,
    pub controls_sound: &'static str,
    pub controls_muted: &'static str,
    pub controls_fullscreen: &'static str,
    pub controls_help_tooltip: &'static str,

    // Loop bar, indicator and loop toasts
    pub loop_label: &'static str,
    pub loop_off: &'static str,
    pub loop_segment: &'static str,
    pub loop_range: &'static str,
    pub loop_from: &'static str,
    pub loop_to: &'static str,
    pub loop_video_end: &'static str,
    pub loop_indicator_end: &'static str,
    pub loop_indicator: &'static str,
    pub loop_choice: &'static str,
    pub toast_loop_active: &'static str,
    pub toast_loop_off: &'static str,
    pub toast_loop_off_outside_range: &'static str,
    pub toast_loop_off_reason: &'static str,
    pub toast_loop_finished: &'static str,
    pub no_tag_at_position: &'static str,
    pub toast_duration_unknown: &'static str,
    pub toast_position_unavailable: &'static str,
    pub loop_err_inactive: &'static str,
    pub loop_err_segment_too_short: &'static str,
    pub loop_err_from_not_found: &'static str,
    pub loop_err_to_not_found: &'static str,
    pub loop_err_end_before_start: &'static str,

    // Tag panel and add/edit/delete forms
    pub tag_panel_heading: &'static str,
    pub tag_add_button: &'static str,
    pub tag_add_disabled_tooltip: &'static str,
    pub tag_pick_surah: &'static str,
    pub tag_empty_hint: &'static str,
    pub tag_row_title: &'static str,
    pub tag_edit_button: &'static str,
    pub tag_delete_button: &'static str,
    pub tag_edit_tooltip: &'static str,
    pub tag_delete_tooltip: &'static str,
    pub confirm_delete_title: &'static str,
    pub confirm_delete_yes: &'static str,
    pub confirm_delete_cancel: &'static str,
    pub form_title_add: &'static str,
    pub form_title_edit: &'static str,
    pub form_ayah_label: &'static str,
    pub form_note_label: &'static str,
    pub form_note_hint: &'static str,
    pub form_start_label: &'static str,
    pub form_duration_unknown: &'static str,
    pub form_use_current: &'static str,
    pub form_save: &'static str,
    pub form_cancel: &'static str,

    // Tag toasts, validation and load warnings
    pub toast_tag_added: &'static str,
    pub toast_tag_saved: &'static str,
    pub toast_tag_updated: &'static str,
    pub toast_tag_deleted: &'static str,
    pub toast_tag_save_failed: &'static str,
    pub toast_tag_save_last_position_failed: &'static str,
    pub toast_last_ayah: &'static str,
    pub toast_no_next_tag: &'static str,
    pub toast_no_prev_tag: &'static str,
    pub toast_play_failed: &'static str,
    pub toast_play_surah_failed: &'static str,
    pub toast_load_surah_failed: &'static str,
    pub toast_settings_save_failed: &'static str,
    pub toast_render_failed: &'static str,
    pub tag_err_ayah_range: &'static str,
    pub tag_err_start_invalid: &'static str,
    pub tag_err_start_after_duration: &'static str,
    pub tag_err_note_too_long: &'static str,
    pub tag_warning_unreadable: &'static str,
    pub tag_warning_corrupt: &'static str,
    pub tag_corrupt_reason_json: &'static str,
    pub tag_corrupt_reason_content: &'static str,
    pub tag_drag_toast: &'static str,
    pub tag_nudge_toast: &'static str,

    // Save error details (anyhow context)
    pub tag_save_err_create_dir: &'static str,
    pub tag_save_err_serialize: &'static str,
    pub tag_save_err_write: &'static str,
    pub tag_save_err_remove_backup: &'static str,
    pub tag_save_err_backup: &'static str,
    pub tag_save_err_rename: &'static str,
    pub settings_save_err_create_dir: &'static str,
    pub settings_save_err_serialize: &'static str,
    pub settings_save_err_write: &'static str,
    pub settings_save_err_rename: &'static str,

    // Seek bar marker tooltips
    pub seek_marker_tooltip: &'static str,
    pub seek_marker_hint: &'static str,
    pub drag_readout: &'static str,
    pub drag_fine_suffix: &'static str,

    // Translation panel
    pub translation_title_with_ayah: &'static str,
    pub translation_title: &'static str,
    pub translation_hint: &'static str,
    pub footnote_show_tooltip: &'static str,
    pub footnote_hide_tooltip: &'static str,
    pub footnote_prefix: &'static str,

    // Hotkey help window
    pub help_title: &'static str,
    pub hotkeys: &'static [(&'static str, &'static str)],

    // libmpv errors
    pub mpv_dll_not_found: &'static str,
    pub mpv_load_failed: &'static str,
    pub mpv_symbol_failed: &'static str,
    pub mpv_create_failed: &'static str,
    pub mpv_empty_command: &'static str,
    pub mpv_nul_text: &'static str,
    pub mpv_error: &'static str,

    // Video render errors
    pub render_target_failed: &'static str,
}

/// Fill the first `{}` placeholder in `template` with `a`.
pub fn fill1(template: &str, a: impl fmt::Display) -> String {
    template.replacen("{}", &a.to_string(), 1)
}

/// Fill the first two `{}` placeholders in `template` with `a`, `b`.
pub fn fill2(template: &str, a: impl fmt::Display, b: impl fmt::Display) -> String {
    fill1(&fill1(template, a), b)
}

/// Fill the first three `{}` placeholders in `template` with `a`, `b`, `c`.
pub fn fill3(
    template: &str,
    a: impl fmt::Display,
    b: impl fmt::Display,
    c: impl fmt::Display,
) -> String {
    fill1(&fill2(template, a, b), c)
}

/// Fill the first four `{}` placeholders in `template` with `a`, `b`, `c`, `d`.
pub fn fill4(
    template: &str,
    a: impl fmt::Display,
    b: impl fmt::Display,
    c: impl fmt::Display,
    d: impl fmt::Display,
) -> String {
    fill1(&fill3(template, a, b, c), d)
}

const ID_HOTKEYS: &[(&str, &str)] = &[
    ("Space", "Putar / jeda"),
    // `±` (not `∓`): the proportional font has no U+2213 glyph.
    ("← / →", "±5 detik"),
    ("Shift+← / Shift+→", "±1 detik"),
    ("Alt+← / Alt+→", "geser waktu tag terpilih ±50 ms"),
    ("Alt+Shift+← / Alt+Shift+→", "geser halus ±10 ms"),
    (", / .", "Frame mundur / maju"),
    ("↑ / ↓", "Tag sebelumnya / berikutnya"),
    ("T", "Tandai ayat berikutnya"),
    ("Shift+T", "Tandai bagian lain ayat ini"),
    ("L", "Loop segmen tag aktif"),
    ("Delete / Backspace", "Hapus tag terpilih"),
    ("F / F11", "Layar penuh"),
    ("Esc", "Keluar layar penuh / tutup dialog"),
    ("M", "Bisu / suara"),
    ("[ / ]", "Kecepatan turun / naik"),
    ("?", "Bantuan ini"),
];

const EN_HOTKEYS: &[(&str, &str)] = &[
    ("Space", "play / pause"),
    ("← / →", "seek back / forward 5 s"),
    ("Shift+← / Shift+→", "seek back / forward 1 s"),
    ("Alt+← / Alt+→", "nudge selected tag ±50 ms"),
    ("Alt+Shift+← / Alt+Shift+→", "nudge selected tag ±10 ms"),
    (", / .", "frame back / forward"),
    ("↑ / ↓", "previous / next tag"),
    ("T", "tag next verse at current position"),
    ("Shift+T", "tag another part of this verse"),
    ("L", "loop active tag segment"),
    ("Delete / Backspace", "delete selected tag"),
    ("F / F11", "fullscreen"),
    ("Esc", "exit fullscreen / close dialog"),
    ("M", "mute / unmute"),
    ("[ / ]", "speed down / up"),
    ("?", "this help"),
];

/// Indonesian UI strings (default language).
pub const ID: Strings = Strings {
    startup_no_data_root: "Folder data tidak ditemukan. Pastikan folder Al-Quran ada di dekat aplikasi, atau jalankan dengan --data <folder> / atur QURAN_DATA_DIR. Lokasi yang dicoba:",
    startup_scan_video_dir: "Gagal membaca folder video {}: {}",
    startup_no_gl_proc: "Fungsi OpenGL get_proc_address tidak tersedia.",
    error_close: "Tutup",

    settings_title: "Pengaturan",
    settings_button: "Pengaturan",
    settings_ui_language: "Bahasa antarmuka",
    settings_theme: "Tema",
    settings_close: "Tutup",
    theme_dark: "Gelap",
    theme_light: "Terang",
    theme_green: "Hijau",
    theme_blue: "Biru",

    surah_heading: "Surah",
    surah_search_hint: "Cari surah…",
    tag_count_one: " • {} tag",
    tag_count_many: " • {} tag",
    surah_no_video_tooltip: "file video tidak ada",
    placeholder_pick_surah: "Pilih surah di kiri",
    placeholder_pick_surah_fullscreen: "Pilih surah (Esc untuk keluar layar penuh)",
    verse_label: "Ayat {}",

    nav_prev_tooltip: "Tag sebelumnya",
    nav_next_tooltip: "Tag berikutnya",
    controls_speed: "Kecepatan",
    controls_volume: "Volume",
    controls_sound: "Suara",
    controls_muted: "Bisu",
    controls_fullscreen: "Layar penuh",
    controls_help_tooltip: "Bantuan hotkey (?)",

    loop_label: "Loop:",
    loop_off: "Mati",
    loop_segment: "Segmen ini",
    loop_range: "Rentang",
    loop_from: "dari",
    loop_to: "sampai",
    loop_video_end: "Akhir video",
    loop_indicator_end: "Akhir",
    loop_indicator: "Loop: {} -> {} {}",
    loop_choice: "#{} Ayat {} · {}",
    toast_loop_active: "Loop aktif: {} -> {} {}",
    toast_loop_off: "Loop dimatikan",
    toast_loop_off_outside_range: "Loop dimatikan (di luar rentang)",
    toast_loop_off_reason: "Loop dimatikan: {}",
    toast_loop_finished: "Loop selesai ({})",
    no_tag_at_position: "Belum ada tag di posisi ini",
    toast_duration_unknown: "Durasi video belum diketahui",
    toast_position_unavailable: "Posisi video belum tersedia",
    loop_err_inactive: "Loop tidak aktif",
    loop_err_segment_too_short: "Segmen tag terlalu pendek untuk di-loop",
    loop_err_from_not_found: "Tag awal loop tidak ditemukan",
    loop_err_to_not_found: "Tag akhir loop tidak ditemukan",
    loop_err_end_before_start: "Akhir loop harus setelah awal loop",

    tag_panel_heading: "Tag ({})",
    tag_add_button: "+ Tambah",
    tag_add_disabled_tooltip: "Pilih surah dulu",
    tag_pick_surah: "Pilih surah dulu.",
    tag_empty_hint: "Belum ada tag. Tekan T saat awal ayat dimulai; Shift+T untuk menandai bagian lain di ayat yang sama.",
    tag_row_title: "#{}  {}{}",
    tag_edit_button: "Edit",
    tag_delete_button: "Hapus",
    tag_edit_tooltip: "Edit tag",
    tag_delete_tooltip: "Hapus tag",
    confirm_delete_title: "Hapus tag ayat {}?",
    confirm_delete_yes: "Hapus",
    confirm_delete_cancel: "Batal",
    form_title_add: "Tambah tag",
    form_title_edit: "Edit tag",
    form_ayah_label: "Nomor ayat",
    form_note_label: "Catatan (opsional)",
    form_note_hint: "mis. tengah ayat",
    form_start_label: "Mulai (detik)",
    form_duration_unknown: "Durasi video belum diketahui; waktu mulai tidak dibatasi durasi.",
    form_use_current: "Pakai posisi sekarang",
    form_save: "Simpan",
    form_cancel: "Batal",

    toast_tag_added: "Tag ayat {} ditambahkan",
    toast_tag_saved: "Tag ayat {} disimpan",
    toast_tag_updated: "Tag diperbarui",
    toast_tag_deleted: "Tag dihapus",
    toast_tag_save_failed: "Gagal menyimpan tag: {}",
    toast_tag_save_last_position_failed: "Gagal menyimpan tag surah {}: {}",
    toast_last_ayah: "Sudah ayat terakhir. Pakai Shift+T untuk menandai bagian lain.",
    toast_no_next_tag: "Tidak ada tag setelah ini",
    toast_no_prev_tag: "Tidak ada tag sebelum ini",
    toast_play_failed: "Gagal memutar: {}",
    toast_play_surah_failed: "Gagal memutar surah {}: {}",
    toast_load_surah_failed: "Gagal memuat surah {}: {}",
    toast_settings_save_failed: "Gagal menyimpan pengaturan: {}",
    toast_render_failed: "Gagal merender video: {}",
    tag_err_ayah_range: "Nomor ayat harus antara 1 dan {}",
    tag_err_start_invalid: "Waktu mulai tidak valid",
    tag_err_start_after_duration: "Waktu mulai melebihi durasi video ({} detik)",
    tag_err_note_too_long: "Catatan maksimal {} karakter",
    tag_warning_unreadable: "File tag surah {} tidak dapat dibaca ({}); tag dimulai kosong.",
    tag_warning_corrupt: "File tag surah {} rusak ({}); tag dimulai kosong. File lama akan dicadangkan ke .bak saat disimpan.",
    tag_corrupt_reason_json: "format JSON tidak valid",
    tag_corrupt_reason_content: "isi tidak valid",
    tag_drag_toast: "Tag ayat {} digeser ke {} ({} dtk)",
    tag_nudge_toast: "Tag ayat {} -> {} ({} dtk)",

    tag_save_err_create_dir: "gagal membuat folder tag {}",
    tag_save_err_serialize: "gagal membuat JSON tag",
    tag_save_err_write: "gagal menulis {}",
    tag_save_err_remove_backup: "gagal menghapus {}",
    tag_save_err_backup: "gagal mencadangkan {} ke {}",
    tag_save_err_rename: "gagal memindahkan {} ke {}",
    settings_save_err_create_dir: "gagal membuat folder {}",
    settings_save_err_serialize: "gagal membuat JSON pengaturan",
    settings_save_err_write: "gagal menulis {}",
    settings_save_err_rename: "gagal memindahkan {} ke {}",

    seek_marker_tooltip: "#{} · Ayat {} · {}",
    seek_marker_hint: "Klik: lompat · Geser: atur waktu (Shift = halus)",
    drag_readout: "#{} Ayat {} · {} (Δ {} dtk)",
    drag_fine_suffix: " · halus",

    translation_title_with_ayah: "Terjemahan · Ayat {}",
    translation_title: "Terjemahan",
    translation_hint: "Terjemahan ayat yang sedang diputar akan tampil di sini setelah ayat ditandai.",
    footnote_show_tooltip: "Klik untuk melihat catatan kaki",
    footnote_hide_tooltip: "Klik untuk menyembunyikan catatan kaki",
    footnote_prefix: "Catatan kaki: {}",

    help_title: "Hotkey",
    hotkeys: ID_HOTKEYS,

    mpv_dll_not_found: "Library libmpv-2.dll tidak ditemukan. Lokasi yang dicari:",
    mpv_load_failed: "Gagal memuat libmpv-2.dll: {}",
    mpv_symbol_failed: "Simbol {} tidak dapat dimuat dari {}: {}",
    mpv_create_failed: "Gagal membuat instance mpv",
    mpv_empty_command: "Perintah mpv kosong",
    mpv_nul_text: "Teks mengandung karakter NUL: {}",
    mpv_error: "Kesalahan mpv ({}): {}",

    render_target_failed: "gagal membuat target render video: {}",
};

/// English UI strings.
pub const EN: Strings = Strings {
    startup_no_data_root: "Data folder not found. Make sure the Al-Quran folder is next to the application, or run with --data <folder> / set QURAN_DATA_DIR. Locations tried:",
    startup_scan_video_dir: "Failed to read the video folder {}: {}",
    startup_no_gl_proc: "The OpenGL get_proc_address function is not available.",
    error_close: "Close",

    settings_title: "Settings",
    settings_button: "Settings",
    settings_ui_language: "Interface language",
    settings_theme: "Theme",
    settings_close: "Close",
    theme_dark: "Dark",
    theme_light: "Light",
    theme_green: "Green",
    theme_blue: "Blue",

    surah_heading: "Surah",
    surah_search_hint: "Search surah…",
    tag_count_one: " • {} tag",
    tag_count_many: " • {} tags",
    surah_no_video_tooltip: "video file missing",
    placeholder_pick_surah: "Pick a surah on the left",
    placeholder_pick_surah_fullscreen: "Pick a surah (Esc to exit fullscreen)",
    verse_label: "Verse {}",

    nav_prev_tooltip: "Previous tag",
    nav_next_tooltip: "Next tag",
    controls_speed: "Speed",
    controls_volume: "Volume",
    controls_sound: "Sound",
    controls_muted: "Muted",
    controls_fullscreen: "Fullscreen",
    controls_help_tooltip: "Hotkey help (?)",

    loop_label: "Loop:",
    loop_off: "Off",
    loop_segment: "This segment",
    loop_range: "Range",
    loop_from: "from",
    loop_to: "to",
    loop_video_end: "End of video",
    loop_indicator_end: "End",
    loop_indicator: "Loop: {} -> {} {}",
    loop_choice: "#{} Verse {} · {}",
    toast_loop_active: "Loop active: {} -> {} {}",
    toast_loop_off: "Loop off",
    toast_loop_off_outside_range: "Loop off (outside range)",
    toast_loop_off_reason: "Loop off: {}",
    toast_loop_finished: "Loop finished ({})",
    no_tag_at_position: "No tag at this position yet",
    toast_duration_unknown: "Video duration not known yet",
    toast_position_unavailable: "Video position not available yet",
    loop_err_inactive: "Loop is not active",
    loop_err_segment_too_short: "Tag segment is too short to loop",
    loop_err_from_not_found: "Loop start tag not found",
    loop_err_to_not_found: "Loop end tag not found",
    loop_err_end_before_start: "Loop end must be after loop start",

    tag_panel_heading: "Tags ({})",
    tag_add_button: "+ Add",
    tag_add_disabled_tooltip: "Pick a surah first",
    tag_pick_surah: "Pick a surah first.",
    tag_empty_hint: "No tags yet. Press T at the start of a verse; Shift+T to tag another part of the same verse.",
    tag_row_title: "#{}  {}{}",
    tag_edit_button: "Edit",
    tag_delete_button: "Delete",
    tag_edit_tooltip: "Edit tag",
    tag_delete_tooltip: "Delete tag",
    confirm_delete_title: "Delete tag for verse {}?",
    confirm_delete_yes: "Delete",
    confirm_delete_cancel: "Cancel",
    form_title_add: "Add tag",
    form_title_edit: "Edit tag",
    form_ayah_label: "Verse number",
    form_note_label: "Note (optional)",
    form_note_hint: "e.g. mid-verse",
    form_start_label: "Start (seconds)",
    form_duration_unknown: "Video duration not known yet; start time is not limited by the duration.",
    form_use_current: "Use current position",
    form_save: "Save",
    form_cancel: "Cancel",

    toast_tag_added: "Tag for verse {} added",
    toast_tag_saved: "Tag for verse {} saved",
    toast_tag_updated: "Tag updated",
    toast_tag_deleted: "Tag deleted",
    toast_tag_save_failed: "Failed to save tags: {}",
    toast_tag_save_last_position_failed: "Failed to save tags for surah {}: {}",
    toast_last_ayah: "Already at the last verse. Use Shift+T to tag another part.",
    toast_no_next_tag: "No tag after this one",
    toast_no_prev_tag: "No tag before this one",
    toast_play_failed: "Playback failed: {}",
    toast_play_surah_failed: "Failed to play surah {}: {}",
    toast_load_surah_failed: "Failed to load surah {}: {}",
    toast_settings_save_failed: "Failed to save settings: {}",
    toast_render_failed: "Failed to render video: {}",
    tag_err_ayah_range: "Verse number must be between 1 and {}",
    tag_err_start_invalid: "Invalid start time",
    tag_err_start_after_duration: "Start time exceeds the video duration ({} seconds)",
    tag_err_note_too_long: "Note can be at most {} characters",
    tag_warning_unreadable: "Tag file for surah {} could not be read ({}); starting with no tags.",
    tag_warning_corrupt: "Tag file for surah {} is corrupt ({}); starting with no tags. The old file will be backed up to .bak when saved.",
    tag_corrupt_reason_json: "invalid JSON",
    tag_corrupt_reason_content: "invalid content",
    tag_drag_toast: "Verse {} tag moved to {} ({} s)",
    tag_nudge_toast: "Verse {} tag -> {} ({} s)",

    tag_save_err_create_dir: "failed to create tags folder {}",
    tag_save_err_serialize: "failed to serialize tag JSON",
    tag_save_err_write: "failed to write {}",
    tag_save_err_remove_backup: "failed to remove {}",
    tag_save_err_backup: "failed to back up {} to {}",
    tag_save_err_rename: "failed to move {} to {}",
    settings_save_err_create_dir: "failed to create folder {}",
    settings_save_err_serialize: "failed to serialize settings JSON",
    settings_save_err_write: "failed to write {}",
    settings_save_err_rename: "failed to move {} to {}",

    seek_marker_tooltip: "#{} · Verse {} · {}",
    seek_marker_hint: "Click: jump · Drag: set time (Shift = fine)",
    drag_readout: "#{} Verse {} · {} (Δ {} s)",
    drag_fine_suffix: " · fine",

    translation_title_with_ayah: "Translation · Verse {}",
    translation_title: "Translation",
    translation_hint: "The translation of the verse being played will appear here once a verse is tagged.",
    footnote_show_tooltip: "Click to show the footnote",
    footnote_hide_tooltip: "Click to hide the footnote",
    footnote_prefix: "Footnote: {}",

    help_title: "Hotkeys",
    hotkeys: EN_HOTKEYS,

    mpv_dll_not_found: "libmpv-2.dll library not found. Locations searched:",
    mpv_load_failed: "Failed to load libmpv-2.dll: {}",
    mpv_symbol_failed: "Could not load symbol {} from {}: {}",
    mpv_create_failed: "Failed to create the mpv instance",
    mpv_empty_command: "Empty mpv command",
    mpv_nul_text: "Text contains a NUL character: {}",
    mpv_error: "mpv error ({}): {}",

    render_target_failed: "failed to create the video render target: {}",
};

/// One selectable UI language: its `settings.json` code, its native name
/// (shown untranslated in the language picker) and its strings.
pub struct UiLanguage {
    pub code: &'static str,
    pub label: &'static str,
    pub strings: &'static Strings,
}

/// Every UI language, in picker order; the first entry is the default and
/// the fallback for unknown codes.
pub const LANGUAGES: &[UiLanguage] = &[
    UiLanguage {
        code: "id",
        label: "Indonesia",
        strings: &ID,
    },
    UiLanguage {
        code: "en",
        label: "English",
        strings: &EN,
    },
];

/// The UI language with `code`, if any.
pub fn language(code: &str) -> Option<&'static UiLanguage> {
    LANGUAGES.iter().find(|language| language.code == code)
}

/// Default UI language (first in [`LANGUAGES`], Indonesian).
pub fn default_language() -> &'static UiLanguage {
    LANGUAGES
        .first()
        .expect("LANGUAGES lists at least one language")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id() -> &'static Strings {
        language("id").unwrap().strings
    }

    fn en() -> &'static Strings {
        language("en").unwrap().strings
    }

    #[test]
    fn registry_order_codes_and_labels() {
        assert_eq!(LANGUAGES.len(), 2);
        let codes: Vec<&str> = LANGUAGES.iter().map(|l| l.code).collect();
        assert_eq!(codes, ["id", "en"]);
        let labels: Vec<&str> = LANGUAGES.iter().map(|l| l.label).collect();
        assert_eq!(labels, ["Indonesia", "English"]);
        for l in LANGUAGES {
            assert!(!l.code.is_empty());
            assert!(!l.label.is_empty());
        }
        assert_eq!(LANGUAGES[0].strings.settings_title, ID.settings_title);
        assert_eq!(LANGUAGES[1].strings.settings_title, EN.settings_title);
        assert_ne!(ID.settings_title, EN.settings_title);
    }

    #[test]
    fn lookup_and_default_language() {
        assert_eq!(language("id").map(|l| l.code), Some("id"));
        assert_eq!(language("en").map(|l| l.code), Some("en"));
        assert_eq!(language("id").map(|l| l.label), Some("Indonesia"));
        assert_eq!(language("en").map(|l| l.label), Some("English"));
        assert!(language("xx").is_none());
        assert!(language("").is_none());
        assert!(language("ID").is_none());
        assert_eq!(default_language().code, "id");
        assert_eq!(default_language().strings.settings_title, "Pengaturan");
    }

    #[test]
    fn languages_have_distinct_string_sets() {
        assert_eq!(id().settings_title, "Pengaturan");
        assert_eq!(en().settings_title, "Settings");
        assert_eq!(id().help_title, "Hotkey");
        assert_eq!(en().help_title, "Hotkeys");
        assert_ne!(id().theme_dark, en().theme_dark);
        assert_ne!(id().verse_label, en().verse_label);
    }

    /// Every `&'static str` field of `Strings`, with its name.
    macro_rules! text_fields {
        ($s:expr) => {
            [
                ("startup_no_data_root", $s.startup_no_data_root),
                ("startup_scan_video_dir", $s.startup_scan_video_dir),
                ("startup_no_gl_proc", $s.startup_no_gl_proc),
                ("error_close", $s.error_close),
                ("settings_title", $s.settings_title),
                ("settings_button", $s.settings_button),
                ("settings_ui_language", $s.settings_ui_language),
                ("settings_theme", $s.settings_theme),
                ("settings_close", $s.settings_close),
                ("theme_dark", $s.theme_dark),
                ("theme_light", $s.theme_light),
                ("theme_green", $s.theme_green),
                ("theme_blue", $s.theme_blue),
                ("surah_heading", $s.surah_heading),
                ("surah_search_hint", $s.surah_search_hint),
                ("tag_count_one", $s.tag_count_one),
                ("tag_count_many", $s.tag_count_many),
                ("surah_no_video_tooltip", $s.surah_no_video_tooltip),
                ("placeholder_pick_surah", $s.placeholder_pick_surah),
                (
                    "placeholder_pick_surah_fullscreen",
                    $s.placeholder_pick_surah_fullscreen,
                ),
                ("verse_label", $s.verse_label),
                ("nav_prev_tooltip", $s.nav_prev_tooltip),
                ("nav_next_tooltip", $s.nav_next_tooltip),
                ("controls_speed", $s.controls_speed),
                ("controls_volume", $s.controls_volume),
                ("controls_sound", $s.controls_sound),
                ("controls_muted", $s.controls_muted),
                ("controls_fullscreen", $s.controls_fullscreen),
                ("controls_help_tooltip", $s.controls_help_tooltip),
                ("loop_label", $s.loop_label),
                ("loop_off", $s.loop_off),
                ("loop_segment", $s.loop_segment),
                ("loop_range", $s.loop_range),
                ("loop_from", $s.loop_from),
                ("loop_to", $s.loop_to),
                ("loop_video_end", $s.loop_video_end),
                ("loop_indicator_end", $s.loop_indicator_end),
                ("loop_indicator", $s.loop_indicator),
                ("loop_choice", $s.loop_choice),
                ("toast_loop_active", $s.toast_loop_active),
                ("toast_loop_off", $s.toast_loop_off),
                (
                    "toast_loop_off_outside_range",
                    $s.toast_loop_off_outside_range,
                ),
                ("toast_loop_off_reason", $s.toast_loop_off_reason),
                ("toast_loop_finished", $s.toast_loop_finished),
                ("no_tag_at_position", $s.no_tag_at_position),
                ("toast_duration_unknown", $s.toast_duration_unknown),
                ("toast_position_unavailable", $s.toast_position_unavailable),
                ("loop_err_inactive", $s.loop_err_inactive),
                ("loop_err_segment_too_short", $s.loop_err_segment_too_short),
                ("loop_err_from_not_found", $s.loop_err_from_not_found),
                ("loop_err_to_not_found", $s.loop_err_to_not_found),
                ("loop_err_end_before_start", $s.loop_err_end_before_start),
                ("tag_panel_heading", $s.tag_panel_heading),
                ("tag_add_button", $s.tag_add_button),
                ("tag_add_disabled_tooltip", $s.tag_add_disabled_tooltip),
                ("tag_pick_surah", $s.tag_pick_surah),
                ("tag_empty_hint", $s.tag_empty_hint),
                ("tag_row_title", $s.tag_row_title),
                ("tag_edit_button", $s.tag_edit_button),
                ("tag_delete_button", $s.tag_delete_button),
                ("tag_edit_tooltip", $s.tag_edit_tooltip),
                ("tag_delete_tooltip", $s.tag_delete_tooltip),
                ("confirm_delete_title", $s.confirm_delete_title),
                ("confirm_delete_yes", $s.confirm_delete_yes),
                ("confirm_delete_cancel", $s.confirm_delete_cancel),
                ("form_title_add", $s.form_title_add),
                ("form_title_edit", $s.form_title_edit),
                ("form_ayah_label", $s.form_ayah_label),
                ("form_note_label", $s.form_note_label),
                ("form_note_hint", $s.form_note_hint),
                ("form_start_label", $s.form_start_label),
                ("form_duration_unknown", $s.form_duration_unknown),
                ("form_use_current", $s.form_use_current),
                ("form_save", $s.form_save),
                ("form_cancel", $s.form_cancel),
                ("toast_tag_added", $s.toast_tag_added),
                ("toast_tag_saved", $s.toast_tag_saved),
                ("toast_tag_updated", $s.toast_tag_updated),
                ("toast_tag_deleted", $s.toast_tag_deleted),
                ("toast_tag_save_failed", $s.toast_tag_save_failed),
                (
                    "toast_tag_save_last_position_failed",
                    $s.toast_tag_save_last_position_failed,
                ),
                ("toast_last_ayah", $s.toast_last_ayah),
                ("toast_no_next_tag", $s.toast_no_next_tag),
                ("toast_no_prev_tag", $s.toast_no_prev_tag),
                ("toast_play_failed", $s.toast_play_failed),
                ("toast_play_surah_failed", $s.toast_play_surah_failed),
                ("toast_load_surah_failed", $s.toast_load_surah_failed),
                ("toast_settings_save_failed", $s.toast_settings_save_failed),
                ("toast_render_failed", $s.toast_render_failed),
                ("tag_err_ayah_range", $s.tag_err_ayah_range),
                ("tag_err_start_invalid", $s.tag_err_start_invalid),
                (
                    "tag_err_start_after_duration",
                    $s.tag_err_start_after_duration,
                ),
                ("tag_err_note_too_long", $s.tag_err_note_too_long),
                ("tag_warning_unreadable", $s.tag_warning_unreadable),
                ("tag_warning_corrupt", $s.tag_warning_corrupt),
                ("tag_corrupt_reason_json", $s.tag_corrupt_reason_json),
                ("tag_corrupt_reason_content", $s.tag_corrupt_reason_content),
                ("tag_drag_toast", $s.tag_drag_toast),
                ("tag_nudge_toast", $s.tag_nudge_toast),
                ("tag_save_err_create_dir", $s.tag_save_err_create_dir),
                ("tag_save_err_serialize", $s.tag_save_err_serialize),
                ("tag_save_err_write", $s.tag_save_err_write),
                ("tag_save_err_remove_backup", $s.tag_save_err_remove_backup),
                ("tag_save_err_backup", $s.tag_save_err_backup),
                ("tag_save_err_rename", $s.tag_save_err_rename),
                (
                    "settings_save_err_create_dir",
                    $s.settings_save_err_create_dir,
                ),
                (
                    "settings_save_err_serialize",
                    $s.settings_save_err_serialize,
                ),
                ("settings_save_err_write", $s.settings_save_err_write),
                ("settings_save_err_rename", $s.settings_save_err_rename),
                ("seek_marker_tooltip", $s.seek_marker_tooltip),
                ("seek_marker_hint", $s.seek_marker_hint),
                ("drag_readout", $s.drag_readout),
                ("drag_fine_suffix", $s.drag_fine_suffix),
                (
                    "translation_title_with_ayah",
                    $s.translation_title_with_ayah,
                ),
                ("translation_title", $s.translation_title),
                ("translation_hint", $s.translation_hint),
                ("footnote_show_tooltip", $s.footnote_show_tooltip),
                ("footnote_hide_tooltip", $s.footnote_hide_tooltip),
                ("footnote_prefix", $s.footnote_prefix),
                ("help_title", $s.help_title),
                ("mpv_dll_not_found", $s.mpv_dll_not_found),
                ("mpv_load_failed", $s.mpv_load_failed),
                ("mpv_symbol_failed", $s.mpv_symbol_failed),
                ("mpv_create_failed", $s.mpv_create_failed),
                ("mpv_empty_command", $s.mpv_empty_command),
                ("mpv_nul_text", $s.mpv_nul_text),
                ("mpv_error", $s.mpv_error),
                ("render_target_failed", $s.render_target_failed),
            ]
        };
    }

    #[test]
    fn every_text_field_is_filled_in_both_languages() {
        for (lang, fields) in [("id", text_fields!(ID)), ("en", text_fields!(EN))] {
            for (name, value) in fields {
                assert!(!value.trim().is_empty(), "{lang}: field `{name}` is empty");
            }
        }
    }

    /// `(name, template, expected placeholder count)` for every template field.
    fn template_fields(s: &'static Strings) -> Vec<(&'static str, &'static str, usize)> {
        vec![
            ("startup_scan_video_dir", s.startup_scan_video_dir, 2),
            ("tag_count_one", s.tag_count_one, 1),
            ("tag_count_many", s.tag_count_many, 1),
            ("verse_label", s.verse_label, 1),
            ("loop_indicator", s.loop_indicator, 3),
            ("loop_choice", s.loop_choice, 3),
            ("toast_loop_active", s.toast_loop_active, 3),
            ("toast_loop_off_reason", s.toast_loop_off_reason, 1),
            ("toast_loop_finished", s.toast_loop_finished, 1),
            ("tag_panel_heading", s.tag_panel_heading, 1),
            ("tag_row_title", s.tag_row_title, 3),
            ("confirm_delete_title", s.confirm_delete_title, 1),
            ("toast_tag_added", s.toast_tag_added, 1),
            ("toast_tag_saved", s.toast_tag_saved, 1),
            ("toast_tag_save_failed", s.toast_tag_save_failed, 1),
            (
                "toast_tag_save_last_position_failed",
                s.toast_tag_save_last_position_failed,
                2,
            ),
            ("toast_play_failed", s.toast_play_failed, 1),
            ("toast_play_surah_failed", s.toast_play_surah_failed, 2),
            ("toast_load_surah_failed", s.toast_load_surah_failed, 2),
            (
                "toast_settings_save_failed",
                s.toast_settings_save_failed,
                1,
            ),
            ("toast_render_failed", s.toast_render_failed, 1),
            ("tag_err_ayah_range", s.tag_err_ayah_range, 1),
            (
                "tag_err_start_after_duration",
                s.tag_err_start_after_duration,
                1,
            ),
            ("tag_err_note_too_long", s.tag_err_note_too_long, 1),
            ("tag_warning_unreadable", s.tag_warning_unreadable, 2),
            ("tag_warning_corrupt", s.tag_warning_corrupt, 2),
            ("tag_drag_toast", s.tag_drag_toast, 3),
            ("tag_nudge_toast", s.tag_nudge_toast, 3),
            ("tag_save_err_create_dir", s.tag_save_err_create_dir, 1),
            ("tag_save_err_write", s.tag_save_err_write, 1),
            (
                "tag_save_err_remove_backup",
                s.tag_save_err_remove_backup,
                1,
            ),
            ("tag_save_err_backup", s.tag_save_err_backup, 2),
            ("tag_save_err_rename", s.tag_save_err_rename, 2),
            (
                "settings_save_err_create_dir",
                s.settings_save_err_create_dir,
                1,
            ),
            ("settings_save_err_write", s.settings_save_err_write, 1),
            ("settings_save_err_rename", s.settings_save_err_rename, 2),
            ("seek_marker_tooltip", s.seek_marker_tooltip, 3),
            ("drag_readout", s.drag_readout, 4),
            (
                "translation_title_with_ayah",
                s.translation_title_with_ayah,
                1,
            ),
            ("footnote_prefix", s.footnote_prefix, 1),
            ("mpv_load_failed", s.mpv_load_failed, 1),
            ("mpv_symbol_failed", s.mpv_symbol_failed, 3),
            ("mpv_nul_text", s.mpv_nul_text, 1),
            ("mpv_error", s.mpv_error, 2),
            ("render_target_failed", s.render_target_failed, 1),
        ]
    }

    #[test]
    fn templates_have_the_expected_placeholders_in_both_languages() {
        let id_templates = template_fields(id());
        let en_templates = template_fields(en());
        assert_eq!(id_templates.len(), en_templates.len());
        for ((name, id_t, expected), (en_name, en_t, _)) in id_templates.iter().zip(&en_templates) {
            assert_eq!(name, en_name);
            assert!(
                *expected > 0,
                "{name}: a template must have at least one placeholder"
            );
            assert_eq!(
                id_t.matches("{}").count(),
                *expected,
                "id: `{name}` placeholder count"
            );
            assert_eq!(
                en_t.matches("{}").count(),
                *expected,
                "en: `{name}` placeholder count"
            );
            // Templates must not contain other format-like braces.
            for template in [id_t, en_t] {
                let rest = template.replace("{}", "");
                assert!(
                    !rest.contains('{') && !rest.contains('}'),
                    "{name}: stray brace in {template:?}"
                );
            }
        }
    }

    #[test]
    fn every_field_with_a_placeholder_is_listed_in_template_fields() {
        let listed: Vec<&str> = template_fields(id())
            .iter()
            .map(|(name, _, _)| *name)
            .collect();
        for (lang, fields) in [("id", text_fields!(ID)), ("en", text_fields!(EN))] {
            for (name, value) in fields {
                if value.contains("{}") {
                    assert!(
                        listed.contains(&name),
                        "{lang}: field `{name}` has a `{{}}` placeholder but is missing \
                         from template_fields()"
                    );
                }
            }
        }
        // Every listed template must really contain a placeholder in both
        // languages (and must be a known field of `text_fields!`).
        let id_fields = text_fields!(ID);
        let en_fields = text_fields!(EN);
        for name in &listed {
            let id_value = id_fields
                .iter()
                .find(|(field, _)| field == name)
                .unwrap_or_else(|| panic!("template `{name}` is not in text_fields!"))
                .1;
            let en_value = en_fields
                .iter()
                .find(|(field, _)| field == name)
                .unwrap_or_else(|| panic!("template `{name}` is not in text_fields!"))
                .1;
            assert!(
                id_value.contains("{}"),
                "id: `{name}` is listed in template_fields() but has no placeholder"
            );
            assert!(
                en_value.contains("{}"),
                "en: `{name}` is listed in template_fields() but has no placeholder"
            );
        }
    }

    #[test]
    fn hotkeys_cover_the_same_keys_in_both_languages() {
        let id_keys: Vec<&str> = id().hotkeys.iter().map(|(keys, _)| *keys).collect();
        let en_keys: Vec<&str> = en().hotkeys.iter().map(|(keys, _)| *keys).collect();
        assert_eq!(id_keys, en_keys);
        assert_eq!(id_keys.len(), 16);
        for (lang, table) in [("id", id().hotkeys), ("en", en().hotkeys)] {
            for (keys, action) in table {
                assert!(!keys.trim().is_empty(), "{lang}: empty hotkey");
                assert!(!action.trim().is_empty(), "{lang}: empty action for {keys}");
            }
        }
        assert_eq!(id().hotkeys[0].0, "Space");
        assert_eq!(id().hotkeys[0].1, "Putar / jeda");
        assert_eq!(en().hotkeys[0].1, "play / pause");
        assert_eq!(en().hotkeys[15].1, "this help");
    }

    #[test]
    fn fill_helpers_replace_placeholders_in_order() {
        assert_eq!(fill1("Ayat {}", 2), "Ayat 2");
        assert_eq!(fill1("tanpa placeholder", 2), "tanpa placeholder");
        // Only the first placeholder is replaced by fill1.
        assert_eq!(fill1("{} / {}", "1"), "1 / {}");
        assert_eq!(fill2("{} -> {}", 1, "Akhir"), "1 -> Akhir");
        assert_eq!(
            fill3("#{} Ayat {} · {}", 1, 2, "00:10.000"),
            "#1 Ayat 2 · 00:10.000"
        );
        assert_eq!(
            fill4("#{} Ayat {} · {} (Δ {})", 3, 4, "00:35.000", "+0.050"),
            "#3 Ayat 4 · 00:35.000 (Δ +0.050)"
        );
        // Missing placeholders are left alone; extra values are ignored.
        assert_eq!(fill2("{} hanya satu", 1, 2), "1 hanya satu");
        assert_eq!(fill3("{} {}", "a", "b", "c"), "a b");
        // Values are formatted through `Display`; pre-format numbers with
        // format specs before passing them.
        assert_eq!(fill2("({}) {}", format!("{:.2}", 1.5), 3), "(1.50) 3");
        // Filling a real template from each language.
        assert_eq!(fill1(id().verse_label, 2), "Ayat 2");
        assert_eq!(fill1(en().verse_label, 2), "Verse 2");
        assert_eq!(fill1(id().confirm_delete_title, 4), "Hapus tag ayat 4?");
        assert_eq!(
            fill1(en().confirm_delete_title, 4),
            "Delete tag for verse 4?"
        );
    }
}
