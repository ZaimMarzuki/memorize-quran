# Pemutar Video Al-Quran (Rust + egui + libmpv) — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Aplikasi desktop Windows untuk memutar 114 video murottal per surah, menandai tag bebas di detik mana pun (nomor ayat + catatan opsional), menyimpan/memuat tag otomatis, lompat ke tag, dan loop segmen/rentang antar tag dengan mulus.

**Architecture:** Satu binary Rust (`quran-player`) + lib (`src/lib.rs` agar bisa di-integration-test). UI egui/eframe 0.38 (renderer Glow) dengan tiga panel; mesin putar libmpv dimuat runtime via `libloading`, video dirender ke FBO offscreen lalu di-blit di dalam `egui_glow::CallbackFn`; event thread `mpv_wait_event` menulis `MpvState` bersama. Logika murni (folder data, daftar surah, tag, loop, settings, format waktu) ada di modul terpisah dan diuji unit.

**Tech Stack:** Rust 1.99 (edition 2024, x86_64-pc-windows-msvc), eframe/egui/egui_glow 0.38.1 (fitur `glow`, `default_fonts`; tanpa wgpu), glow 0.18 (via re-export eframe), libloading 0.9, serde 1.0 + serde_json 1.0, anyhow 1.0, tempfile 3 (dev), libmpv dari `libmpv-2.dll` shinchiro 20261210.

**Spec:** `docs/superpowers/specs/2026-12-25-quran-video-player-design.md` — baca bersama rencana ini.

## Global Constraints

- Windows 11 x64, Rust 1.99 MSVC, edition 2024. Kode UI memakai `eframe::egui`, `eframe::glow`, `eframe::egui_glow` (hindari versi ganda).
- eframe 0.38.1: trait `eframe::App` method wajibnya `fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame)` (bukan `update`); panel egui 0.38 memakai `SidePanel::left(id).show(ui, ..)` / `CentralPanel::default().show(ui, ..)` dengan `&mut Ui` root. `CreationContext { egui_ctx, gl: Option<Arc<glow::Context>>, get_proc_address: Option<Arc<dyn Fn(&CStr) -> *const c_void + Send + Sync>>, .. }`. Fullscreen: `ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(bool))`. `egui_glow::CallbackFn::new<F: Fn(PaintCallbackInfo, &Painter) + Sync + Send + 'static>`.
- `egui::PaintCallback { rect, callback: Arc::new(egui_glow::CallbackFn::new(..)) }`; di dalam callback `painter.gl()` → `&Arc<glow::Context>`, `info.viewport_in_pixels()` → `ViewportInPixels { left_px, top_px, from_bottom_px, width_px, height_px }` (i32, piksel fisik). egui_glow sudah menyetel `glViewport` ke rect callback sebelum memanggil closure dan memulihkan state setelahnya.
- glow 0.18 native: `NativeTexture(NonZeroU32)`, `NativeFramebuffer(NonZeroU32)`; id mentah `fbo.0.get() as i32`; `blit_framebuffer(src_x0, src_y0, src_x1, src_y1, dst_x0, dst_y0, dst_x1, dst_y1, mask, filter)`; `framebuffer_texture_2d(target, attachment, texture_target, Option<Texture>, level)`; `tex_image_2d(target, level, internal_format, w, h, border, format, ty, PixelUnpackData)`.
- libmpv (dari header asli 20261210): `mpv_render_param { type_: c_int, data: *mut c_void }` diakhiri `{0, null}`; param: `API_TYPE=1` (string `"opengl"`), `OPENGL_INIT_PARAMS=2` (`mpv_opengl_init_params { get_proc_address, get_proc_address_ctx }` — 2 field), `OPENGL_FBO=3` (`mpv_opengl_fbo { fbo, w, h, internal_format }`), `FLIP_Y=4` (int*), `ADVANCED_CONTROL=10` (tidak dipakai). `mpv_format`: NONE=0, STRING=1, FLAG=3, INT64=4, DOUBLE=5. Event id: SHUTDOWN=1, END_FILE=7, FILE_LOADED=8, PROPERTY_CHANGE=22. `mpv_event { event_id: c_int, error: c_int, reply_userdata: u64, data: *mut c_void }`; `mpv_event_property { name: *const c_char, format: c_int, data: *mut c_void }`; `mpv_event_end_file { reason: c_int, error: c_int, playlist_entry_id: i64, playlist_insert_id: i64, playlist_insert_num_entries: c_int }`.
- mpv selalu menggambar ke seluruh FBO target dengan viewport sendiri → video dirender ke FBO offscreen (RGBA8, ukuran = rect callback dalam piksel), `FLIP_Y=0`, lalu `glBlitFramebuffer` ke framebuffer default di rect callback; `gl.disable(SCISSOR_TEST)` sebelum, `gl.enable(SCISSOR_TEST)` sesudah.
- `libmpv-2.dll` (123 MB) berada di root proyek; `build.rs` menyalinnya ke `target/<profile>/`. Pencarian DLL saat runtime: folder exe → `CARGO_MANIFEST_DIR` → folder kerja → PATH.
- Data: `<root>/Al-Quran/*.mp4`, `<root>/tags/NNN.json`, `<root>/settings.json`. `root` dicari: `--data` → env `QURAN_DATA_DIR` → folde exe → `exe_dir/..` → `exe_dir/../..` → `CARGO_MANIFEST_DIR` (kandidat valid bila `<kandidat>/Al-Quran` ada).
- UI berbahasa Indonesia; tidak ada teks Arab; nama surah latin dari tabel statis (total ayat 6236).
- Save tag atomik (`NNN.json.tmp` → rename), langsung setelah setiap perubahan. `ACTIVE_EPS = 0.05` s untuk lookup tag aktif; batas loop memakai `start` persis; `VIDEO_END_MARGIN = 0.05` s.
- Semua pesan error/UX yang dilihat pengguna berbahasa Indonesia.
- Setiap commit diakhiri trailer `Co-Authored-By: Claude Code <noreply@anthropic.com>`.

## Review Focus

1. **File tag rusak/aneh saat dibuka** (JSON invalid, field hilang, ayah di luar rentang) → aplikasi tidak crash: mulai kosong + peringatan, file lama dibackup ke `NNN.json.bak` saat simpan pertama. Test: `corrupt_file_loads_empty_with_warning_and_backup`, `invalid_content_treated_as_corrupt` (Task 5).
2. **Nama file video tidak standar / surah tidak lengkap** (file lain di folder, nomor 000/115/abc) → diabaikan; surah tanpa file tampil abu-abu dan tidak bisa diklik. Test: `filename_parsing`, `scan_picks_valid_mp4_and_ignores_others` (Task 3); cek UI Task 7.
3. **Dua tag berwaktu sama/nyaris sama dan tag dekat akhir video** → urutan stabil (tie-break id), segmen nol-panjang/terlalu dekat ujung menjadi error loop berpesan, bukan loop aneh. Test: `tie_break_same_start_higher_id`, `segment_zero_length_is_err`, `segment_last_tag_too_close_to_end_is_err` (Task 5).
4. **Video gagal diputar / file hilang setelah scan** → status "Gagal memutar: …", aplikasi tetap jalan. Test: `loading_missing_file_reports_error_event` (Task 4), `event_thread_sets_failed_on_load_error` (Task 6).
5. **Mengetik di kolom teks (cari surah, catatan) sambil menekan T/L/Space** → hotkey tidak boleh terpicu saat fokus di input teks. Verifikasi manual Task 8/10 (`ctx.wants_keyboard_input()`).

---

### Task 1: Scaffold proyek, libmpv, jendela egui kosong

**Files:**
- Create: `.gitignore`, `Cargo.toml`, `build.rs`, `src/lib.rs`, `src/main.rs`, `src/app.rs`

**Interfaces:**
- Consumes: —
- Produces: paket `quran-player` (lib crate `quran_player`), `pub fn run() -> eframe::Result` di `src/lib.rs`, `pub struct App` (`impl eframe::App`) di `src/app.rs` dengan `pub fn new(cc: &eframe::CreationContext<'_>) -> Self`.

- [ ] **Step 1: Siapkan repo & .gitignore**

`git init` di `D:\Projects\Memorize Quran`. `.gitignore`:
```
/target
/tags
/settings.json
/libmpv-2.dll
/third_party
/dist
```

- [ ] **Step 2: Unduh & ekstrak libmpv**

```bash
cd "D:/Projects/Memorize Quran"
mkdir -p third_party
curl -sL -o third_party/mpv-dev.7z "https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/20261210/mpv-dev-x86_64-20261210-git-afd386480c.7z"
"/c/Program Files/7-Zip/7z.exe" x -y -othird_party/mpv-dev third_party/mpv-dev.7z > /dev/null
cp third_party/mpv-dev/libmpv-2.dll ./libmpv-2.dll
ls -la libmpv-2.dll third_party/mpv-dev/include/mpv/
```
Expected: `libmpv-2.dll` ada (~123 MB), header `client.h`, `render.h`, `render_gl.h` ada di `third_party/mpv-dev/include/mpv/` (rujukan FFI).

- [ ] **Step 3: Cargo.toml + build.rs**

```toml
[package]
name = "quran-player"
version = "0.1.0"
edition = "2024"

[dependencies]
eframe = { version = "0.38.1", default-features = false, features = ["glow", "default_fonts"] }
libloading = "0.9"
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
anyhow = "1.0"

[dev-dependencies]
tempfile = "3"
```
`build.rs`: salin `libmpv-2.dll` dari `CARGO_MANIFEST_DIR` ke `target/<PROFILE>/` bila ada (`println!("cargo:rerun-if-changed=libmpv-2.dll")`).

- [ ] **Step 4: Kerangka lib/main/app**

`src/lib.rs`: `pub mod app;` + `pub fn run() -> eframe::Result` yang memanggil `eframe::run_native("Pemutar Al-Quran", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))` dengan `NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1280.0, 760.0]).with_min_inner_size([900.0, 560.0]), renderer: eframe::Renderer::Glow, ..Default::default() }`.
`src/main.rs`: `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` + `fn main() -> eframe::Result { quran_player::run() }`.
`src/app.rs`: `pub struct App;` `impl App { pub fn new(_cc: &eframe::CreationContext<'_>) -> Self { App } }`; `impl eframe::App for App { fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) { egui::CentralPanel::default().show(ui, |ui| { ui.heading("Pemutar Al-Quran"); ui.label("Pilih surah di kiri"); }); } }`.

- [ ] **Step 5: Build & jalankan**

Run: `cargo build` → Expected: sukses. Bila eframe gagal kompilasi karena fitur winit, tambahkan fitur eframe yang kurang (mis. `"clipboard"`, `"links"`) — jangan aktifkan `wgpu`.
Run: `cargo run` (manual) → Expected: window "Pemutar Al-Quran" 1280×760 terbuka dengan teks placeholder, bisa ditutup.

- [ ] **Step 6: Commit**

```bash
git add .gitignore Cargo.toml Cargo.lock build.rs src/
git commit -m "chore: scaffold quran-player (egui glow + libmpv dll)" -m "Co-Authored-By: Claude Code <noreply@anthropic.com>"
```

---

### Task 2: `src/paths.rs` — resolusi folder data

**Files:**
- Create: `src/paths.rs`; Modify: `src/lib.rs` (tambah `pub mod paths;`)

**Interfaces:**
- Consumes: —
- Produces:
```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataPaths { pub root: PathBuf, pub video_dir: PathBuf, pub tags_dir: PathBuf, pub settings_file: PathBuf }
pub fn parse_data_arg(args: &[String]) -> Option<PathBuf>;
pub fn resolve(cli: Option<&Path>, env: Option<&Path>, exe_dir: &Path, manifest_dir: Option<&Path>) -> Option<DataPaths>;
impl DataPaths { pub fn from_root(root: impl Into<PathBuf>) -> Self; }
```

- [ ] **Step 1: Tulis test gagal** (`#[cfg(test)] mod tests` di `src/paths.rs`, pakai `tempfile::tempdir()`)

```rust
#[test] fn cli_wins_over_everything()            // cli & env & exe semua valid → root == cli
#[test] fn env_used_when_no_cli()                 // env valid, exe valid → root == env
#[test] fn exe_dir_with_al_quran_found()          // exe/Al-Quran ada → root == exe
#[test] fn exe_parent_dir_found()                 // root/Al-Quran + exe = root/dist → root == root (exe_dir/..)
#[test] fn exe_grandparent_dir_found()            // root/Al-Quran + exe = root/target/debug → root == root
#[test] fn manifest_dir_found()                   // hanya manifest/Al-Quran ada → root == manifest
#[test] fn none_when_nothing_exists()             // semua kosong → None
#[test] fn candidate_without_al_quran_rejected()  // cli menunjuk folder tanpa Al-Quran → None
#[test] fn parse_data_arg_reads_value()           // ["--data","D:\\x"] → Some("D:\\x"); ["x"] → None; ["--data"] → None
#[test] fn from_root_builds_children()            // video_dir == root/Al-Quran, tags_dir == root/tags, settings_file == root/settings.json
```
Bantuan test: buat `dir/Al-Quran` dengan `fs::create_dir_all` di dalam `tempdir`.

- [ ] **Step 2: Jalankan test, pastikan gagal** — `cargo test --lib paths` → FAIL (belum ada implementasi).

- [ ] **Step 3: Implementasi** — `resolve` mencoba kandidat berurutan `[cli, env, exe_dir, exe_dir.parent(), exe_dir.parent().and_then(|p| p.parent()), manifest_dir]` (indeks 0–5 sesuai urutan test); kandidat diterima bila `candidate.join("Al-Quran").is_dir()`. `parse_data_arg`: cari `"--data"` di `args` dan ambil elemen berikutnya.

- [ ] **Step 4: Jalankan test, pastikan lulus** — `cargo test --lib paths` → PASS.

- [ ] **Step 5: Commit** — `git add src/paths.rs src/lib.rs && git commit -m "feat: resolve data root paths" -m "Co-Authored-By: Claude Code <noreply@anthropic.com>"`

---

### Task 3: `src/surahs.rs` — metadata 114 surah + scan video

**Files:**
- Create: `src/surahs.rs`; Modify: `src/lib.rs` (`pub mod surahs;`)

**Interfaces:**
- Consumes: —
- Produces:
```rust
#[derive(Debug, Clone, Copy)]
pub struct SurahInfo { pub number: u16, pub name: &'static str, pub ayah_count: u16 }
pub const SURAHS: [SurahInfo; 114];
pub fn surah_info(number: u16) -> Option<&'static SurahInfo>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFile { pub surah: u16, pub path: PathBuf, pub file_name: String }
#[derive(Debug, Default)]
pub struct VideoLibrary { pub by_surah: BTreeMap<u16, VideoFile> }
impl VideoLibrary {
    pub fn scan(video_dir: &Path) -> std::io::Result<Self>;
    pub fn get(&self, surah: u16) -> Option<&VideoFile>;
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;
}
pub fn surah_number_from_filename(name: &str) -> Option<u16>;
```

- [ ] **Step 1: Tulis test gagal**

```rust
#[test] fn table_has_114_surahs_numbered_1_to_114()   // len 114; SURAHS[i].number == i+1
#[test] fn total_ayahs_is_6236()                      // sum ayah_count == 6236
#[test] fn sample_names_and_counts()                  // 1 "Al-Fatihah" 7; 2 "Al-Baqarah" 286; 36 "Ya-Sin" 83; 112 "Al-Ikhlas" 4; 114 "An-Nas" 6
#[test] fn filename_parsing()                         // "001 Surah Al Fatiha ... (iRecite).mp4"→Some(1); "114 ..."→Some(114); "000 x.mp4"→None; "115 x.mp4"→None; "12 x.mp4"→None; "abc.mp4"→None; "002x.mp4"→None
#[test] fn scan_picks_valid_mp4_and_ignores_others()  // tempdir: "001 a.mp4","002 b.mp4","abc.mp4","note.txt","200 c.mp4" → len 2, get(1) & get(2) Some, get(3) None
#[test] fn scan_real_folder_finds_all_114()           // manifest/Al-Quran: bila ada, len == 114 dan get(1)/get(2)/get(114) Some
```
Ayah counts (nomor 1..=114, verbatim): `7 286 200 176 120 165 206 75 129 109 123 111 43 52 99 128 111 110 98 135 112 78 118 64 77 227 93 88 69 60 34 30 73 54 45 83 182 88 75 85 54 53 89 59 37 35 38 29 18 45 60 49 62 55 78 96 29 22 24 13 14 11 11 18 12 12 30 52 52 44 28 28 20 56 40 31 50 40 46 42 29 19 36 25 22 17 19 26 30 20 15 21 11 8 8 19 5 8 8 11 11 8 3 9 5 4 7 3 6 3 5 4 5 6`.

- [ ] **Step 2: Jalankan test, pastikan gagal** — `cargo test --lib surahs` → FAIL.

- [ ] **Step 3: Implementasi** — tabel 114 nama latin standar (Al-Fatihah, Al-Baqarah, Ali 'Imran, An-Nisa, …, An-Nas) dengan counts di atas. `surah_number_from_filename`: minimal 4 byte; 3 byte pertama digit ASCII; byte ke-4 bukan digit; nilai 1..=114 → `Some`. `scan`: baca dir, filter `extension` = `mp4` (case-insensitive), ambil nomor dari `file_name().to_string_lossy()`, nomor duplikat → yang pertama menang (urut nama file), kumpulkan ke `BTreeMap`. `surah_info`: `SURAHS.get((number as usize).checked_sub(1)?)`.

- [ ] **Step 4: Jalankan test, pastikan lulus** — `cargo test --lib surahs` → PASS.

- [ ] **Step 5: Commit** — `git commit -m "feat: surah metadata and video folder scan" -m "Co-Authored-By: Claude Code <noreply@anthropic.com>"`

---

### Task 4: `src/mpv.rs` — FFI libmpv via libloading

**Files:**
- Create: `src/mpv.rs`, `tests/mpv_integration.rs`; Modify: `src/lib.rs` (`pub mod mpv;`)

**Interfaces:**
- Consumes: —
- Produces:
```rust
pub struct Lib;                                   // Library + fn pointers (private)
pub fn load_lib() -> Result<Arc<Lib>, MpvError>;  // cari libmpv-2.dll: exe dir → CARGO_MANIFEST_DIR → cwd → PATH

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format { Double, Flag, String }          // → 5, 3, 1
#[derive(Debug, Clone, PartialEq)]
pub enum PropValue { Double(f64), Flag(bool), String(String), None }
#[derive(Debug, Clone, PartialEq)]
pub enum MpvEvent {
    None, Shutdown, FileLoaded,
    EndFile { reason: i32, error: String },       // error = "" bila error_code >= 0
    PropertyChange { id: u64, name: String, value: PropValue },
    Other(i32),
}
pub type GetProcAddress = Arc<dyn Fn(&std::ffi::CStr) -> *const std::ffi::c_void + Send + Sync>;

pub struct Mpv;
impl Mpv {
    pub fn new(lib: Arc<Lib>) -> Result<Mpv, MpvError>;                             // opsi default aplikasi
    pub fn new_with(lib: Arc<Lib>, overrides: &[(&str, &str)]) -> Result<Mpv, MpvError>; // default lalu overrides
    pub fn set_option_string(&self, name: &str, value: &str) -> Result<(), MpvError>;
    pub fn set_property_string(&self, name: &str, value: &str) -> Result<(), MpvError>;
    pub fn set_property_f64(&self, name: &str, value: f64) -> Result<(), MpvError>;
    pub fn set_property_flag(&self, name: &str, value: bool) -> Result<(), MpvError>;
    pub fn get_property_f64(&self, name: &str) -> Result<f64, MpvError>;
    pub fn get_property_string(&self, name: &str) -> Result<String, MpvError>;
    pub fn command(&self, args: &[&str]) -> Result<(), MpvError>;
    pub fn observe_property(&self, id: u64, name: &str, format: Format) -> Result<(), MpvError>;
    pub fn wait_event(&self, timeout_secs: f64) -> MpvEvent;
    pub fn create_render_context(&self, get_proc: GetProcAddress) -> Result<RenderContext, MpvError>;
    pub fn destroy(&self);                        // mpv_terminate_destroy sekali (idempoten, AtomicBool)
}
// unsafe impl Send + Sync untuk Mpv; Drop memanggil destroy() bila belum.
pub struct RenderContext;                         // + Drop → free bila belum
impl RenderContext {
    pub fn set_update_callback(&self, cb: Box<dyn Fn() + Send + 'static>);   // trampoline extern "C", Box disimpan sampai free
    pub fn render(&self, fbo: i32, w: i32, h: i32, flip_y: bool) -> Result<(), MpvError>;
    pub fn report_swap(&self);
    pub fn free(self);
}
pub enum MpvError { DllNotFound { searched: Vec<PathBuf> }, LoadFailed(String), Mpv { code: i32, msg: String } }
impl MpvError { pub fn message(&self) -> String; }   // pesan Indonesia
```

Opsi default di `Mpv::new`: `vo=libmpv`, `hwdec=auto-safe`, `keep-open=yes`, `osc=no`, `input-default-bindings=no`, `input-vo-keyboard=no`, `osd-level=0`, `terminal=no`, `idle=yes`, `hr-seek=yes` (semua lewat `mpv_set_option_string` sebelum `mpv_initialize`). `new_with` menerapkan default dulu lalu `overrides`.

- [ ] **Step 1: Tulis integration test gagal** (`tests/mpv_integration.rs`; video dari `VideoLibrary::scan(manifest/Al-Quran)` → `get(1)`)

```rust
fn mpv_offline() -> (Arc<Lib>, Mpv)   // load_lib() + Mpv::new_with(lib, &[("vo","null"),("ao","null")])
#[test] fn loads_file_and_reports_duration()      // observe duration (Double, id 1); loadfile video_001; wait_event sampai PropertyChange duration dalam 61.0..=64.0 (timeout total 10 s); command ["quit"]; destroy
#[test] fn seek_exact_lands_on_target_time()      // load 001; tunggu time-pos > 0.5 (poll get_property_f64 tiap 50 ms); command ["seek","30","absolute","exact"]; poll time-pos sampai (29.5..=30.5) dalam 3 s
#[test] fn property_change_events_are_delivered() // observe time-pos; load 001; kumpulkan ≥2 PropertyChange{id:1, Double} dengan nilai naik dalam 3 s
#[test] fn ab_loop_properties_can_be_set_and_cleared() // set_property_string("ab-loop-a","1.000"), ("ab-loop-b","2.000"), ("ab-loop-count","2"); get_property_string("ab-loop-a") parse ≈1.0; lalu "no"/"no"/"inf" ok & get "ab-loop-a" == "no"
#[test] fn loading_missing_file_reports_error_event() // command loadfile "Z:/tidak/ada.mp4" replace; dalam 5 s terima EndFile { error } dengan !error.is_empty()
```
Catatan: `command(&["quit"])` lalu tunggu `Shutdown` sebelum `destroy()`.

- [ ] **Step 2: Jalankan, pastikan gagal** — `cargo test --test mpv_integration` → FAIL (belum ada modul).

- [ ] **Step 3: Implementasi `src/mpv.rs`** — `Lib` menyimpan `Library` + semua pointer fungsi (`mpv_create`, `mpv_initialize`, `mpv_terminate_destroy`, `mpv_set_option_string`, `mpv_set_property`, `mpv_set_property_string`, `mpv_get_property`, `mpv_command`, `mpv_observe_property`, `mpv_wait_event`, `mpv_error_string`, `mpv_render_context_create`, `mpv_render_context_set_update_callback`, `mpv_render_context_render`, `mpv_render_context_report_swap`, `mpv_render_context_free`), dimuat dengan `Library::get::<unsafe extern "C" fn(..)>(b"...\0")`. `wait_event`: salin data event ke enum milik sendiri sebelum event berikutnya (pointer hanya valid sampai `wait_event` berikutnya); untuk PROPERTY_CHANGE baca `mpv_event_property` sesuai format (DOUBLE→`*(data as *const f64)`, FLAG→`*(data as *const c_int) != 0`, STRING→`CStr::from_ptr(*(data as *const *const c_char))`); format NONE/None → `PropValue::None`. `create_render_context`: params `[API_TYPE "opengl", OPENGL_INIT_PARAMS &init, INVALID 0]`; `init.get_proc_address_ctx` = pointer ke `Box<GetProcAddress>` (disimpan di `RenderContext`), trampoline `unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void` memanggil closure; `render`: params `[OPENGL_FBO &fbo, FLIP_Y &int_var, INVALID 0]`. Konstanta enum mengikuti Global Constraints. Error mpv → `MpvError::Mpv { code, msg: mpv_error_string(code) }`.

- [ ] **Step 4: Jalankan, pastikan lulus** — `cargo test --test mpv_integration` → PASS (semua 5).

- [ ] **Step 5: Commit** — `git commit -m "feat: libmpv FFI wrapper with render context" -m "Co-Authored-By: Claude Code <noreply@anthropic.com>"`

---

### Task 5: `src/tags.rs` + `src/looping.rs` — model tag, persistensi, loop murni

**Files:**
- Create: `src/tags.rs`, `src/looping.rs`; Modify: `src/lib.rs` (`pub mod tags; pub mod looping;`)

**Interfaces:**
- Consumes: —
- Produces (`src/tags.rs`):
```rust
pub const ACTIVE_EPS: f64 = 0.05;
pub const MAX_NOTE_LEN: usize = 40;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tag { pub id: u64, pub ayah: u16, pub start: f64, #[serde(default)] pub note: Option<String> }

#[derive(Debug, Clone, PartialEq)]
pub enum TagError { AyahOutOfRange { max: u16 }, StartInvalid, StartAfterDuration { duration: f64 }, NoteTooLong }
impl TagError { pub fn message(&self) -> String; }   // Indonesia; Display = message

pub struct TagBook;   // fields privat
impl TagBook {
    pub fn empty(surah: u16, ayah_count: u16) -> Self;
    pub fn load(tags_dir: &Path, surah: u16, ayah_count: u16) -> (TagBook, Option<String>);  // (buku, peringatan)
    pub fn save(&mut self, tags_dir: &Path, video_file: Option<&str>) -> anyhow::Result<()>;
    pub fn tags(&self) -> &[Tag];                       // urut (start, id)
    pub fn get(&self, id: u64) -> Option<&Tag>;
    pub fn active_tag(&self, t: f64) -> Option<&Tag>;   // start <= t + ACTIVE_EPS; seri → id terbesar
    pub fn segment_bounds(&self, id: u64, duration: f64) -> Option<(f64, f64)>; // [start, next start | duration); None bila id hilang / end <= start
    pub fn next_tag_id(&self, id: u64) -> Option<u64>;
    pub fn prev_tag_id(&self, id: u64) -> Option<u64>;
    pub fn first_tag_id(&self) -> Option<u64>;
    pub fn last_tag_id(&self) -> Option<u64>;
    pub fn next_tag_from(&self, t: f64) -> Option<&Tag>; // active ada → tag sesudah active; else tag pertama dengan start > t
    pub fn prev_tag_from(&self, t: f64) -> Option<&Tag>; // active ada → tag sebelum active; else tag terakhir dengan start < t
    pub fn add_tag(&mut self, ayah: u16, start: f64, note: Option<String>, duration: Option<f64>) -> Result<u64, TagError>;
    pub fn update_tag(&mut self, id: u64, ayah: u16, start: f64, note: Option<String>, duration: Option<f64>) -> Result<(), TagError>;
    pub fn remove_tag(&mut self, id: u64) -> bool;
    pub fn last_position(&self) -> f64;
    pub fn set_last_position(&mut self, t: f64);
    pub fn ayah_count(&self) -> u16;
    pub fn next_ayah_for_stamp(&self, t: f64) -> u16;   // active.ayah + 1, atau 1 (boleh > ayah_count; pemanggil cek)
    pub fn same_ayah_for_stamp(&self, t: f64) -> u16;   // active.ayah, atau 1
}
pub fn round_ms(t: f64) -> f64;                          // (t * 1000.0).round() / 1000.0
pub fn scan_tag_counts(tags_dir: &Path) -> std::collections::HashMap<u16, usize>; // file NNN.json valid → jumlah tags; rusak dilewati
```
JSON file `NNN.json` (`version: 1`, `surah`, `video_file: Option<String>`, `last_position`, `next_id`, `tags`). `load`: file tidak ada → `(empty, None)`; parse/validasi gagal (version != 1, surah != diminta, ayah di luar `1..=ayah_count`, `start` tidak finite/negatif, note > 40, id 0/duplikat) → `(empty dengan corrupt_backup=Some(path), Some(peringatan))`. `save`: urutkan tags, buat `tags_dir` bila perlu, tulis pretty JSON ke `NNN.json.tmp`, bila `corrupt_backup` ada rename ke `NNN.json.bak`, rename tmp → `NNN.json`. `add_tag`/`update_tag`: validasi (`ayah 1..=ayah_count`; `start` finite & ≥ 0; bila `duration` Some dan `start > duration` → `StartAfterDuration`; note di-trim, kosong → None, > 40 char → `NoteTooLong`), bulatkan `start` dengan `round_ms`, sisipkan urut `(start, id)`.

- Produces (`src/looping.rs`):
```rust
pub const VIDEO_END_MARGIN: f64 = 0.05;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToPoint { Tag(u64), VideoEnd }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopMode { Off, Segment, Range { from: u64, to: ToPoint } }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repeat { Inf, N(u32) }
impl Repeat { pub const OPTIONS: [Repeat; 5]; pub fn label(&self) -> String; }   // [Inf, N(1), N(3), N(5), N(10)]; label "∞" / "1×" / "3×" ...
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoopInterval { pub start: f64, pub end: f64 }
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LoopDecision { Keep, Retarget(LoopInterval), Off }

/// Interval loop untuk mode aktif. `active_id` = id tag aktif (untuk Segment). Err berisi pesan Indonesia.
pub fn loop_interval(mode: LoopMode, book: &TagBook, active_id: Option<u64>, duration: f64) -> Result<LoopInterval, String>;
/// Nilai properti mpv `ab-loop-count`: "inf" atau angka; angka = total pemutaran penuh N (diverifikasi test Task 9).
pub fn ab_loop_count(repeat: Repeat) -> String;
/// Keputusan setelah lompat/seek ke `target_t` (dipanggil hanya saat loop aktif).
pub fn decide_after_seek(mode: LoopMode, applied: Option<LoopInterval>, book: &TagBook, duration: f64, target_t: f64) -> LoopDecision;
/// Deteksi habisnya ×N dari deret time-pos.
pub struct RepeatTracker { /* wraps, prev_t */ }
impl RepeatTracker {
    pub fn new() -> Self;
    pub fn reset(&mut self);
    pub fn on_time(&mut self, t: f64, interval: &LoopInterval, repeat: Repeat) -> bool; // true saat N kali selesai & t melewati end
}
```
Semantik: `loop_interval` — `Off` → `Err("Loop tidak aktif")`; `Segment` → tag `active_id` wajib ada (`Err("Belum ada tag di posisi ini")`), `start = tag.start`, `end = next_tag.start` atau `duration − VIDEO_END_MARGIN` untuk tag terakhir, `end <= start` → `Err("Segmen tag terlalu pendek untuk di-loop")`; `Range { from, to }` → `from`/`to` wajib ada (`"Tag awal loop tidak ditemukan"` / `"Tag akhir loop tidak ditemukan"`), `VideoEnd` → `duration − VIDEO_END_MARGIN`, `end <= start` → `Err("Akhir loop harus setelah awal loop")`. `decide_after_seek`: `Off` → `Keep`; `Segment` → `active_tag(target_t)` ada → `Retarget(loop_interval(Segment, ..))` (Err → `Off`), tidak ada → `Off`; `Range` → `applied` ada dan `target_t >= applied.start − ACTIVE_EPS && target_t < applied.end` → `Keep`, selain itu `Off`. `RepeatTracker::on_time`: catat wrap bila `prev >= end − 0.25 && t <= start + 0.5 && t < prev`; `Inf` → selalu `false`; `N(1)` → `t > end + 0.05`; `N(n)` → `wraps >= n − 1 && t > end + 0.05`.

- [ ] **Step 1: Tulis test gagal — `tags.rs`**

```rust
// helper: fn book(surah: u16) -> TagBook (Surah 2 → ayah_count 286), fn tmp() -> tempfile::TempDir
#[test] fn roundtrip_save_and_load()                // add 2 tag, save(tmp, Some("f.mp4")), baca tmp/002.json: version==1, surah==2, next_id==3; load → tags sama, video_file Some
#[test] fn multiple_tags_same_ayah_allowed()        // ayah 2 @ 10.0 dan ayah 2 @ 20.0 → dua tag, urut
#[test] fn add_rounds_start_to_ms()                 // add(1, 12.3456789, ..) → start == 12.346
#[test] fn add_rejects_ayah_out_of_range()          // ayah 0 & 287 Err(AyahOutOfRange{max:286}); ayah 286 Ok; ayah 1 Ok
#[test] fn add_rejects_invalid_start()              // -1.0, f64::NAN → Err(StartInvalid); start 70.0 dgn duration Some(62.27) → Err(StartAfterDuration); duration None → Ok
#[test] fn note_trimmed_and_limited()               // "  tengah  "→Some("tengah"); ""→None; "x".repeat(41) → Err(NoteTooLong); 40 char Ok
#[test] fn active_tag_lookup_and_eps()              // tags @10,20,30: active(9.9)→None; active(9.96)→10; active(19.97)→20; active(20.0)→20; active(30.1)→30
#[test] fn tie_break_same_start_higher_id()         // dua tag start 15.0 (id 1,2) → tags()[0].id==1; active(15.0).id==2
#[test] fn segment_bounds_next_tag_or_duration()    // tags @10,20: segment_bounds(id@10, 100) == Some((10.0,20.0)); id@20 → Some((20.0,100.0)); id tak ada → None
#[test] fn segment_bounds_none_when_zero_length()   // tags @10 (id1), @10 (id2): segment_bounds(1, 100) == None
#[test] fn next_prev_ids_follow_time_order()        // tags @10,20,30: next(1)=Some(2), prev(1)=None, next(3)=None, first=Some(1), last=Some(3)
#[test] fn next_prev_tag_from_position()            // tags @10,20,30: next_tag_from(25)→30, prev_tag_from(25)→20, next_tag_from(5)→10, prev_tag_from(5)→None, next_tag_from(35)→None, prev_tag_from(35)→20, next_tag_from(20)→30, prev_tag_from(20)→10
#[test] fn stamp_ayah_defaults()                    // tags ayah 1@10, ayah 2@20: next_ayah_for_stamp(25)==3, (5)==1, (20)==3; same_ayah_for_stamp(25)==2, (5)==1
#[test] fn update_tag_and_reject_invalid()          // update ubah ayah/start/note berhasil; update dgn ayah 999 → Err dan tag lama tak berubah
#[test] fn remove_tag_works()                       // remove ada → true, hilang; remove lagi → false
#[test] fn save_atomic_no_tmp_left()                // setelah save: 002.json.tmp tidak ada, 002.json valid
#[test] fn corrupt_file_loads_empty_with_warning_and_backup() // tulis "bukan json" ke 002.json → load: tags kosong, warning Some; add tag + save → 002.json.bak berisi "bukan json", 002.json valid
#[test] fn invalid_content_treated_as_corrupt()     // JSON valid tapi ayah 999 → warning Some, kosong
#[test] fn next_id_recomputed_when_missing()        // tulis file tanpa next_id berisi id 5 & 9 → load → add baru dapat id 10
#[test] fn last_position_roundtrip()                // set_last_position(42.5), save, load → 42.5
#[test] fn scan_tag_counts_counts_valid_files()     // dir: 001.json (2 tag valid), 002.json (rusak) → {1: 2}
#[test] fn error_messages_are_indonesian()          // TagError::StartAfterDuration{..}.message() mengandung "durasi"; AyahOutOfRange mengandung "ayat"
```

- [ ] **Step 2: Tulis test gagal — `looping.rs`**

```rust
// helper: fn book_with(tags: &[(u16 /*ayah*/, f64)]) -> TagBook  (surah 2; id = 1,2,3.. urut waktu); duration 100.0
#[test] fn segment_middle_and_last()                // tags @10,@20: Segment active Some(1) → Ok({10,20}); Some(2) → Ok({20,99.95})
#[test] fn segment_without_active_is_err()          // active None → Err
#[test] fn segment_zero_length_is_err()             // tags @10 (id1), @10 (id2): active Some(1) → Err
#[test] fn segment_last_tag_too_close_to_end_is_err() // tag @99.96, duration 100 → end 99.95 <= start → Err
#[test] fn range_tag_to_tag()                       // tags @10,@20,@30: Range{from:1,to:Tag(3)} → Ok({10,30})
#[test] fn range_to_video_end()                     // Range{from:3,to:VideoEnd} → Ok({30,99.95})
#[test] fn range_invalid_cases()                    // from==to → Err; to sebelum from → Err; tag hilang → Err
#[test] fn ab_loop_count_values()                   // Inf→"inf"; N(1)→"1"; N(3)→"3"; N(10)→"10"
#[test] fn repeat_labels_and_options()              // options = [Inf,N(1),N(3),N(5),N(10)]; label Inf=="∞", N(3)=="3×"
#[test] fn decide_segment_retargets_to_active_tag() // tags @10,@20,@30: Segment applied {10,20}: target 20.0 → Retarget({20,30}); target 25.0 → Retarget({20,30}); target 5.0 → Off; target 35.0 (tag terakhir) → Retarget({30,99.95})
#[test] fn decide_range_keeps_inside_turns_off_outside() // Range applied {10,30}: 10.0→Keep; 15→Keep; 29.99→Keep; 30.0→Off; 9.9→Off; 40→Off
#[test] fn decide_off_is_keep()                     // Off → Keep
#[test] fn tracker_n2_finishes_after_two_plays()    // interval {10,12}, Repeat::N(2): umpan [10.0,10.5,11.0,11.9,10.05,10.5,11.0,11.9] semua false; lalu 12.1 → true
#[test] fn tracker_n1_finishes_after_one_play()     // Repeat::N(1): [10.0,11.0,11.9] false; 12.1 → true
#[test] fn tracker_inf_never_finishes()             // Repeat::Inf: [10.0,11.9,10.05,11.9,12.5] semua false
#[test] fn tracker_reset_clears_wraps()             // setelah wrap lalu reset(), N(2) butuh wrap lagi sebelum true
```

- [ ] **Step 3: Jalankan, pastikan gagal** — `cargo test --lib tags looping` → FAIL.

- [ ] **Step 4: Implementasi `src/tags.rs` dan `src/looping.rs`** sesuai Interfaces.

- [ ] **Step 5: Jalankan, pastikan lulus** — `cargo test --lib tags` dan `cargo test --lib looping` → PASS.

- [ ] **Step 6: Commit** — `git commit -m "feat: tag book persistence and pure loop logic" -m "Co-Authored-By: Claude Code <noreply@anthropic.com>"`

---

### Task 6: `src/player.rs` + `src/render.rs` — event thread & video tampil di window

**Files:**
- Create: `src/player.rs`, `src/render.rs`; Modify: `src/lib.rs`, `src/app.rs`, `tests/mpv_integration.rs`

**Interfaces:**
- Consumes: `mpv::{Mpv, Lib, load_lib, Format, PropValue, MpvEvent, MpvError, GetProcAddress, RenderContext}` (Task 4), `looping::{LoopInterval, Repeat, ab_loop_count}` (Task 5), `surahs::VideoLibrary` (Task 3), `paths` (Task 2).
- Produces (`src/player.rs`):
```rust
pub const OBS_TIME_POS: u64 = 1; pub const OBS_DURATION: u64 = 2; pub const OBS_PAUSE: u64 = 3;
pub const OBS_EOF: u64 = 4; pub const OBS_SPEED: u64 = 5; pub const OBS_VOLUME: u64 = 6; pub const OBS_MUTE: u64 = 7;

#[derive(Debug, Clone)]
pub struct MpvState {
    pub time_pos: f64, pub duration: f64, pub paused: bool, pub eof: bool,
    pub speed: f64, pub volume: f64, pub mute: bool,
    pub file_loaded_count: u32,   // naik tiap FILE_LOADED
    pub failed: Option<String>,   // pesan error load terakhir (diisi dari END_FILE error)
}
impl Default for MpvState;         // speed 1.0, volume 100.0, lainnya nol/false/None
pub type SharedState = Arc<Mutex<MpvState>>;
pub fn spawn_event_thread(mpv: Arc<Mpv>, state: SharedState, ctx: egui::Context) -> std::thread::JoinHandle<()>;

pub fn open_file(mpv: &Mpv, path: &Path, start_sec: f64) -> Result<(), MpvError>;  // set "start", command ["loadfile", path, "replace"]
pub fn seek_exact(mpv: &Mpv, secs: f64) -> Result<(), MpvError>;                    // ["seek", "{:.3}", "absolute", "exact"]
pub fn set_ab_loop(mpv: &Mpv, iv: &LoopInterval, repeat: Repeat) -> Result<(), MpvError>; // ab-loop-a, ab-loop-b ("{:.3}"), ab-loop-count
pub fn clear_ab_loop(mpv: &Mpv) -> Result<(), MpvError>;                           // ab-loop-a "no", ab-loop-b "no", ab-loop-count "inf"
```
  Event thread: `observe_property` untuk 7 properti di atas (TIME_POS/DURATION/SPEED/VOLUME → Double; PAUSE/EOF/MUTE → Flag) lalu loop `wait_event(0.1)`: `PropertyChange` → update field (abaikan `PropValue::None`; `time_pos` hanya bila finite, clamp ≥ 0); `FileLoaded` → `file_loaded_count += 1; failed = None`; `EndFile { error, .. }` → bila `!error.is_empty()` set `failed = Some(error)`; `Shutdown` → break; lalu `ctx.request_repaint()` tiap ada perubahan.
- Produces (`src/render.rs`):
```rust
pub struct VideoRender;      // { mpv: Arc<Mpv>, rc: Option<RenderContext>, target: Option<Target>, pending_error: Option<MpvError> }
struct Target { fbo: glow::Framebuffer, tex: glow::Texture, w: i32, h: i32 }
impl VideoRender {
    pub fn new(mpv: Arc<Mpv>, get_proc: GetProcAddress) -> Result<Self, MpvError>;
    pub fn set_repaint(&self, ctx: &egui::Context);   // rc.set_update_callback(Box::new(move || ctx.request_repaint()))
    pub fn paint(&mut self, info: egui::PaintCallbackInfo, painter: &eframe::egui_glow::Painter);
    pub fn free(&mut self, gl: Option<&eframe::glow::Context>);  // rc.take() → free(); delete framebuffer/texture bila gl ada; idempoten
}
```
  `paint`: lihat Global Constraints (FBO RGBA8 ukuran rect callback; `rc.render(fbo_id, w, h, false)`; `rc.report_swap()`; blit `(0,0,w,h)` → `(left_px, from_bottom_px, left_px+w, from_bottom_px+h)` filter `LINEAR`, mask `COLOR_BUFFER_BIT`; `disable(SCISSOR_TEST)` sebelum / `enable(SCISSOR_TEST)` sesudah; bind balik `FRAMEBUFFER` ke `None`). Bila ukuran rect berubah → hapus & buat ulang target. Bila `vp.width_px <= 0 || vp.height_px <= 0` → return.

- [ ] **Step 1: Tulis test gagal** (tambahkan ke `tests/mpv_integration.rs`)

```rust
#[test] fn event_thread_updates_state_and_handles_load()
// Mpv offline (vo=null, ao=null); SharedState::default; spawn_event_thread(mpv.clone(), state.clone(), egui::Context::default());
// open_file(&mpv, video_001, 0.0); tunggu ≤ 10 s sampai { duration dalam 61.0..=64.0 && file_loaded_count == 1 && time_pos > 0.5 };
// command ["quit"]; join thread (≤ 3 s setelah shutdown); mpv.destroy();
#[test] fn event_thread_sets_failed_on_load_error()
// open_file(&mpv, Path::new("Z:/tidak/ada.mp4"), 0.0); tunggu ≤ 5 s sampai state.failed.is_some() && file_loaded_count == 0
```
`egui` tersedia lewat `eframe::egui`. Tambahkan `use std::time::{Duration, Instant}` untuk loop tunggu.

- [ ] **Step 2: Jalankan, pastikan gagal** — `cargo test --test mpv_integration event_thread` → FAIL.

- [ ] **Step 3: Implementasi `player.rs` + `render.rs`** sesuai Interfaces.

- [ ] **Step 4: Jalankan test** — `cargo test --test mpv_integration event_thread` → PASS.

- [ ] **Step 5: Sambungkan ke `App` (sementara: auto-buka surah 001)**

`App::new(cc)`: tentukan `DataPaths` via `paths::resolve` (`std::env::args().collect::<Vec<_>>()` → `parse_data_arg`, env `QURAN_DATA_DIR`, exe dir via `std::env::current_exe().parent()`); scan `VideoLibrary`; `load_lib()` → `Mpv::new(lib)` → `Arc<Mpv>`; `VideoRender::new(mpv.clone(), cc.get_proc_address.clone().expect("glow get_proc_address"))` → `Arc<Mutex<VideoRender>>` → `set_repaint(&cc.egui_ctx)`; `spawn_event_thread(mpv.clone(), shared.clone(), cc.egui_ctx.clone())`; buka surah 001 (`open_file(mpv, &video.path, 0.0)`). Bila langkah mana pun gagal → simpan pesan di `startup_error: Option<String>` dan tampilkan layar error berisi pesan (bukan panic).
`App::ui`: `CentralPanel` → judul "Pemutar Al-Quran"; hitung rect video 16:9 yang muat (mis. `let avail = ui.available_size(); let w = avail.x.min(avail.y * 16.0 / 9.0); let h = w * 9.0 / 16.0; let (rect, resp) = ui.allocate_exact_size(egui::Vec2::new(w, h), egui::Sense::click());`); gambar latar hitam `painter.rect_filled(rect, 0.0, Color32::BLACK)`; `ui.painter().add(egui::PaintCallback { rect, callback: Arc::new(eframe::egui_glow::CallbackFn::new(move |info, painter| { if let Ok(mut r) = render.lock() { r.paint(info, painter); } })) })` (clone `Arc` sebelum move); klik video → toggle `pause` (`mpv.set_property_flag("pause", !state.paused)`); tampilkan `time_pos`/`duration` dari `shared`.
`App::on_exit(&mut self, gl)`: `if let Some(r) = self.render.take() { r.lock().unwrap().free(gl) }` → `let _ = mpv.command(&["quit"]);` → join event thread → `mpv.destroy()`.

- [ ] **Step 6: Verifikasi visual** — `cargo run` → Expected: video surah 001 tampil di window, orientasi benar (tidak terbalik), pas 16:9 tanpa distorsi, panel teks egui tetap tampil di luar video; klik video pause/lanjut; resize window → video tetap tampil dan proporsional; tutup window → proses berhenti bersih.

- [ ] **Step 7: Commit** — `git commit -m "feat: mpv event thread and offscreen-FBO video rendering in egui" -m "Co-Authored-By: Claude Code <noreply@anthropic.com>"`

---

### Task 7: `src/settings.rs` + panel surah + buka/ganti surah

**Files:**
- Create: `src/settings.rs`; Modify: `src/lib.rs` (`pub mod settings;`), `src/app.rs`

**Interfaces:**
- Consumes: `paths::DataPaths`, `surahs::VideoLibrary`, `player::{open_file, SharedState, MpvState}`, `mpv::Mpv`.
- Produces (`src/settings.rs`):
```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings { pub volume: f64, pub mute: bool, pub speed: f64, pub last_surah: Option<u16> }
impl Default for Settings;   // volume 100.0, mute false, speed 1.0, last_surah None
pub fn load(path: &Path) -> Settings;              // file hilang/rusak → default
pub fn save(path: &Path, s: &Settings) -> anyhow::Result<()>;  // tulis atomik (tmp → rename)
```

- [ ] **Step 1: Tulis test gagal** (`src/settings.rs`)

```rust
#[test] fn default_when_missing()        // load(path tak ada) == Settings::default()
#[test] fn roundtrip()                   // save lalu load == nilai semula (last_surah Some(2))
#[test] fn corrupt_falls_back_to_default() // tulis "{{{" → load == default
```

- [ ] **Step 2: Jalankan, pastikan gagal** — `cargo test --lib settings` → FAIL. Lanjut implementasi → `cargo test --lib settings` → PASS.

- [ ] **Step 3: UI panel kiri + buka surah** (di `app.rs`)

- `SidePanel::left("surah_panel").resizable(true).default_width(210.0)` di dalam `App::ui`: judul "Surah", `TextEdit::singleline(&mut self.search).hint_text("Cari surah…")`, lalu `ScrollArea::vertical()` berisi 114 surah dari `SURAH`/`surahs::SURAHS` yang cocok dengan `search` (case-insensitive: cocokkan `name` atau nomor desimal). Baris memakai `ui.selectable_label(is_current, format!("{:03}  {}  ·  {}", number, name, ayah_count))`; surah tanpa video (`library.get(number).is_none()`) → tampil `ui.add_enabled(false, egui::Button::new(...))` + tooltip "file video tidak ada".
- Klik surah → `open_surah(number, autoplay: true)`.
- `open_surah(number, autoplay)`: (1) bila ada surah lama dan `self.book` ada: `book.set_last_position(state.time_pos.clamp(0.0, state.duration))`, `book.save(&paths.tags_dir, Some(&video_lama.file_name))` (abaikan error); (2) `let (book, warn) = TagBook::load(&paths.tags_dir, number, ayah_count)`; `warn` → toast; simpan ke `self.book`; (3) `resume = if book.last_position() >= 1.0 { book.last_position() } else { 0.0 }`; bila `autoplay` → `open_file(&mpv, &video.path, resume)`, `pause=false`, `pending_seek = None`; bila `!autoplay` (startup restore) → `open_file(&mpv, &video.path, 0.0)`, `pause=true`, `pending_seek = Some(resume)`; (4) `current = Some(number)`; (5) `settings.last_surah = Some(number)`, `settings::save` (abaikan error).
- Mekanisme `pending_seek` (field `pending_seek: Option<f64>`, `last_loaded_count: u32`): di `App::ui` tiap frame, bila `state.file_loaded_count != self.last_loaded_count` → `self.last_loaded_count = state.file_loaded_count`; bila ada `pos = pending_seek.take()` → `if pos >= 1.0 && pos < state.duration - 1.0 { seek_exact(mpv, pos) }` (status pause tidak diubah).
- Startup: di `App::new`, bila `settings.last_surah` ada dan punya video → `open_surah(number, false)`.
- Area video tengah: bilah atas berisi `format!("{:03}  {}  ·  {}", number, name, tag_aktif_label)` di mana `tag_aktif_label` = "–" sampai Task 8; lalu area video (`CentralPanel`), plus placeholder "Pilih surah di kiri" bila tidak ada video.

- [ ] **Step 4: Verifikasi manual** — `cargo run` → Expected: daftar 114 surah tampil, cari "baq" menyaring ke Al-Baqarah dkk; klik 001 → video diputar dari awal (auto-play); klik 114 saat 001 berjalan → 114 diputar; `settings.json` muncul dengan `last_surah`; buka ulang aplikasi → surah terakhir termuat dalam keadaan pause. Surah yang filenya tidak ada (uji dengan `--data` ke folder sementara berisi sebagian video) tampil abu-abu.

- [ ] **Step 5: Commit** — `git commit -m "feat: settings, surah list panel and surah switching" -m "Co-Authored-By: Claude Code <noreply@anthropic.com>"`

---

### Task 8: `src/timefmt.rs` + panel tag, hotkey T/Shift+T, lompat, edit/hapus

**Files:**
- Create: `src/timefmt.rs`; Modify: `src/lib.rs` (`pub mod timefmt;`), `src/app.rs`

**Interfaces:**
- Consumes: `tags::{TagBook, Tag, TagError, round_ms}`, `player::seek_exact`, `mpv::Mpv`.
- Produces (`src/timefmt.rs`):
```rust
pub fn format_time(t: f64) -> String;      // < 1 jam: "MM:SS.d" mis. "01:02.3"; >= 1 jam: "H:MM:SS" mis. "2:05:50"
pub fn format_tag_time(t: f64) -> String;  // < 1 jam: "MM:SS.mmm" "01:04.800"; >= 1 jam: "H:MM:SS.mmm" "2:05:50.660"
```

- [ ] **Step 1: Tulis test gagal** (`src/timefmt.rs`)

```rust
#[test] fn format_time_below_hour()   // 0.0→"00:00.0"; 62.275→"01:02.3"; 65.0→"01:05.0"; 3599.9→"59:59.9"
#[test] fn format_time_with_hour()    // 3600.0→"1:00:00"; 7550.66→"2:05:50"
#[test] fn format_tag_time()          // 0.0→"00:00.000"; 64.8→"01:04.800"; 85.1234→"01:25.123"; 7550.66→"2:05:50.660"
```
Implementasi: `format_time`: `let s = t.max(0.0); if s >= 3600.0 { format!("{}:{:02}:{:02}", (s/3600.0) as u64, ((s%3600.0)/60.0) as u64, (s%60.0) as u64) } else { format!("{:02}:{:04.1}", (s/60.0) as u64, s % 60.0) }` (cek pembulatan 59.96 → "00:60.0" boleh tidak terjadi di test; aman). `format_tag_time`: pakai `round_ms(t)` lalu format mirip dengan 3 desimal.

- [ ] **Step 2: Jalankan** — `cargo test --lib timefmt` → FAIL → implementasi → PASS.

- [ ] **Step 3: State & aksi tag di `app.rs`**

Field baru: `book: Option<TagBook>`, `selected_tag: Option<u64>`, `form: Option<TagForm>`, `confirm_delete: Option<u64>`, `toast: Option<(String, std::time::Instant)>`.
```rust
enum TagForm { Add { ayah: u16, note: String, start: f64, error: Option<String> }, Edit { id: u64, ayah: u16, note: String, start: f64, error: Option<String> } }
```
Aksi (helper di `App`; semua yang mengubah tag memanggil `save_book()` = `book.save(&paths.tags_dir, Some(&video.file_name))`, gagal → toast error):
- `stamp_tag(same_ayah: bool)`: `t = state.time_pos`; `book` wajib ada; ayah = `if same_ayah { book.same_ayah_for_stamp(t) } else { book.next_ayah_for_stamp(t) }`; bila `!same_ayah && ayah > book.ayah_count()` → toast "Sudah ayat terakhir. Pakai Shift+T untuk menandai bagian lain."; `book.add_tag(ayah, t, None, Some(state.duration))` → Ok(id) → `selected_tag = Some(id)`, save, toast `format!("Tag ayat {ayah} ditambahkan")`.
- `jump_to_tag(id)`: `let Some(tag) = book.get(id) else return;` `seek_exact(&mpv, tag.start)`; `selected_tag = Some(id)`; **pertahankan status pause** (tidak menyentuh `pause`). (Task 9 menambahkan logika loop di sini lewat `decide_after_seek`.)
- `jump_relative(next: bool)`: target = `if next { book.next_tag_from(t) } else { book.prev_tag_from(t) }` (`t = state.time_pos`); None → toast "Tidak ada tag setelah ini"/"sebelum ini"; Some → `jump_to_tag(tag.id)`.
- Hapus: `confirm_delete = Some(id)` → modal konfirmasi "Hapus tag ayat N?" [Hapus]/[Batal]; Hapus → `book.remove_tag(id)`, `if selected_tag == Some(id) { selected_tag = None }`, save, toast "Tag dihapus".
- Form Tambah: tombol "+ Tambah" → `TagForm::Add` dengan `ayah = min(book.next_ayah_for_stamp(t), ayah_count)`, `start = round_ms(t)`, `note = ""`. Form Edit (tombol ✎) → `TagForm::Edit` berisi data tag. Field: "Nomor ayat" `egui::DragValue::new(&mut ayah).range(1..=ayah_count)`, "Catatan (opsional)" `TextEdit::singleline` (potong ke 40 karakter: `note.truncate(40)` di batas char), "Mulai (detik)" `egui::DragValue::new(&mut start).speed(0.05).fixed_decimals(3).range(0.0..=(duration.max(0.001)))`, tombol "Pakai posisi sekarang" (set `start = round_ms(time_pos)`), tombol "Simpan" (panggil `add_tag`/`update_tag`, Err → `error = Some(e.message())`, Ok → tutup form, `selected_tag = Some(id)`, save, toast) dan "Batal". Tampilkan juga `format_tag_time(start)` di samping input.

- [ ] **Step 4: Panel kanan (Tag) di `App::ui`**

`SidePanel::right("tag_panel").resizable(true).default_width(250.0)`: judul `format!("Tag ({})", book.tags().len())` + tombol "+ Tambah" (nonaktif bila belum ada surah). Bila `book` belum ada → label "Pilih surah dulu."; bila kosong → "Belum ada tag. Tekan T saat awal ayat dimulai; Shift+T untuk menandai bagian lain di ayat yang sama." Daftar dalam `ScrollArea::vertical()`: tiap baris indeks `#1..` (urutan tampilan = `book.tags()`): `format!("#{}  Ayat {}{}  {}", idx+1, tag.ayah, if note ada { format!(" · {}", note) } else { "" }, format_tag_time(tag.start))`; klik baris → `jump_to_tag(tag.id)`; sorotan: aktif (`book.active_tag(time_pos)` id == tag.id) → `ui.visuals().selection.bg_fill` lembut; terpilih (`selected_tag == Some(tag.id)`) → bingkai `ui.visuals().selection.stroke` di baris (`egui::Frame::new().stroke(..).show(ui, ..)`). Tombol ✎ → form Edit, 🗑 → `confirm_delete`. Form (Add/Edit) tampil di atas daftar dalam `egui::Frame::group`. Modal konfirmasi hapus dan toast (`egui::Area` di bawah-tengah; hilang sendiri setelah 3 detik; simpan `Instant`, panggil `ctx.request_repaint_after(..)`).

- [ ] **Step 5: Bilah judul + hotkey**

Bilah atas area video: `format!("{:03}  {}  ·  {}", num, name, label_tag_aktif)` dengan `label_tag_aktif = match book.active_tag(t) { Some(tag) => format!("Ayat {}{}", tag.ayah, tag.note.as_ref().map(|n| format!(" ({n})")).unwrap_or_default()), None => "–".into() }`.
Hotkey di awal `App::ui` **hanya bila `!ui.ctx().wants_keyboard_input()` dan `form.is_none()` dan `confirm_delete.is_none()`**: `let (space, shift_arrow, ...) = ui.ctx().input_mut(|i| (...consume_key...))`: Space → toggle pause; ↑ → `jump_relative(false)`; ↓ → `jump_relative(true)`; T (`Modifiers::NONE, Key::T`) → `stamp_tag(false)`; Shift+T (`Modifiers::SHIFT, Key::T`) → `stamp_tag(true)`; Delete/Backspace → bila `selected_tag` ada → `confirm_delete = Some(id)`.

- [ ] **Step 6: Verifikasi manual (jalankan dengan `cargo run`, buka 001)**

Checklist: putar → tekan T di awal ayat → baris tag muncul + toast + `tags/001.json` terisi (`ayah: 1`); tekan T lagi saat ayat 2 dimulai → ayah 2; Shift+T di tengah ayat 2 → tag kedua berlabel Ayat 2; tanpa tag terpilih; klik baris tag → video lompat exact ke waktu tag (paused tetap paused bila sedang pause); ↑/↓ melompat antar tag; ✎ ubah nomor ayat & catatan & "Pakai posisi sekarang" → tersimpan; 🗑 → modal konfirmasi → terhapus; judul atas menunjukkan "Ayat 2 (tengah)" mengikuti posisi; tutup & buka lagi surah → tag termuat; ketik "t" di kolom cari surah → tidak menambah tag.

- [ ] **Step 7: Commit** — `git commit -m "feat: tag panel, stamp hotkeys, jump and edit/delete" -m "Co-Authored-By: Claude Code <noreply@anthropic.com>"`

---

### Task 9: Loop — Segment/Range/Repeat di `app.rs` + test ab-loop

**Files:**
- Modify: `src/app.rs`, `tests/mpv_integration.rs`

**Interfaces:**
- Consumes: `looping::{LoopMode, ToPoint, Repeat, LoopInterval, LoopDecision, loop_interval, ab_loop_count, decide_after_seek, RepeatTracker}`, `player::{set_ab_loop, clear_ab_loop, seek_exact}`.
- Produces: state loop di `App` + perilaku UI/hotkey.

- [ ] **Step 1: Tulis integration test gagal** (`tests/mpv_integration.rs`)

```rust
#[test] fn ab_loop_count_matches_total_plays()
// Mpv offline (vo=null, ao=null); load 001; tunggu time-pos > 0.3;
// set ab-loop-a "1.000", ab-loop-b "2.500", ab-loop-count = ab_loop_count(Repeat::N(2));
// poll get_property_f64("time-pos") tiap 30 ms ≤ 10 s: hitung wrap (prev >= 2.40 && t <= 1.9 && t < prev);
// setelah t > 2.65 → berhenti; assert wraps == 1 (2 kali putar penuh → 1 lompatan balik) dan t akhir > 2.65 (lanjut melewati B).
// Bila hasil mpv menunjukkan angka lain, perbaiki ab_loop_count sampai test ini lulus (pemetaan hanya di fungsi itu).
```

- [ ] **Step 2: Jalankan, pastikan gagal/terverifikasi** — `cargo test --test mpv_integration ab_loop_count` → FAIL (fungsi belum pas) atau PASS bila `ab_loop_count` sudah benar.

- [ ] **Step 3: State loop di `App`**

Field: `loop_mode: LoopMode` (default `Off`), `repeat: Repeat` (default `Inf`), `applied_interval: Option<LoopInterval>`, `range_from: Option<u64>`, `range_to: ToPoint` (default `VideoEnd`), `tracker: RepeatTracker`.

Aksi:
- `stop_loop(silent: bool)`: `loop_mode = LoopMode::Off; applied_interval = None; tracker.reset(); clear_ab_loop(&mpv)`; toast "Loop dimatikan" bila `!silent`.
- `activate_loop(mode: LoopMode, play: bool)`: hitung `iv = loop_interval(mode, book, active_id, duration)` (`active_id = book.active_tag(t).map(|t| t.id)`); Err → toast pesan, `loop_mode = Off`, `clear_ab_loop`; Ok → `loop_mode = mode; applied_interval = Some(iv); tracker.reset(); set_ab_loop(&mpv, &iv, repeat)`; `seek_exact(&mpv, iv.start)`; bila `play` → `set_property_flag("pause", false)`; toast `format!("Loop aktif: {} → {} {}", fmt(start), fmt(end), repeat.label())` (pakai `format_time`).
- `handle_seek(target_t: f64)` — **satu pintu** untuk semua seek/jompat (klik tag, baris tag, ⏮⏭, ↑↓, seek bar, ±5 s, ±1 s): bila `loop_mode == Off` → `seek_exact(mpv, target_t)` saja. Bila aktif → `match decide_after_seek(loop_mode, applied_interval, book, duration, target_t)`: `Keep` → `seek_exact(target_t)`; `Retarget(iv)` → `applied_interval = Some(iv); tracker.reset(); set_ab_loop(mpv, &iv, repeat); seek_exact(iv.start)`; `Off` → `stop_loop(true)` + toast "Loop dimatikan (di luar rentang)" lalu `seek_exact(target_t)`. `jump_to_tag` memanggil `handle_seek(tag.start)` (lalu `selected_tag = Some(id)`), tanpa auto-play.
- Hotkey `L`: bila `loop_mode != Off` → `stop_loop(false)`; else bila ada tag aktif → `activate_loop(LoopMode::Segment, true)`; else toast "Belum ada tag di posisi ini".
- `on_surah_open`: `stop_loop(true)` selalu saat ganti surah (reset juga `range_from`/`range_to`).

- [ ] **Step 4: UI loop bar** (di bawah timeline/area kontrol)

Baris: label "Loop:" + `ui.selectable_value`-gaya tombol `Mati` / `Segmen ini` / `Rentang` (tiga tombol; klik `Mati` → `stop_loop(false)`; klik `Segmen ini` → `activate_loop(Segment, true)`; klik `Rentang`: pastikan `range_from`/`range_to` valid dulu — default `range_from = active_tag.id` (atau tag pertama), `range_to = next_tag_of(range_from)` atau `VideoEnd` — lalu `activate_loop(Range{..}, true)`). ComboBox ulangan `×∞ ▾` berisi `Repeat::OPTIONS` (label `repeat.label()`); ganti → `repeat = baru`; bila loop aktif → `set_ab_loop(mpv, &applied_interval, repeat)` (tanpa seek ulang). Saat mode `Rentang`: dua ComboBox `dari` (semua tag: `format!("#{} Ayat {} · {}", idx+1, ayah, format_tag_time(start))`) dan `sampai` (semua tag + "Akhir video"); mengubah pilihan → `range_from`/`range_to` diperbarui lalu `activate_loop(Range{..}, true)`. Indikator saat aktif: `format!("Loop: #{} → #{} {}", idx_from, idx_to_label, repeat.label())` (pakai nomor baris tampilan; `Akhir` untuk VideoEnd).
- Batasan saat `Rentang` dipilih tapi `range_from`/`range_to` jadi tidak valid (tag dihapus/diedit): `activate_loop` gagal → toast error.

- [ ] **Step 5: Deteksi habisnya ×N**

Di update `App::ui` tiap frame (setelah membaca state): bila `loop_mode != Off`, `applied_interval = Some(iv)`, `repeat = Repeat::N(_)`: `if tracker.on_time(state.time_pos, &iv, repeat) { loop_mode = Off; applied_interval = None; tracker.reset(); let _ = clear_ab_loop(mpv); toast(format!("Loop selesai ({})", repeat.label())); }`. Saat `repeat = Infinite` tracker selalu false. Reset tracker saat `handle_seek` retarget / activate / stop.

- [ ] **Step 6: Verifikasi** — `cargo test --test mpv_integration ab_loop_count` → PASS. Manual (`cargo run`, 001 ber-tag, ±62 s):
  - `Segmen ini` di tag tengah ayat → loop mulus (tanpa jeda) di antara tag itu dan tag berikutnya; lompat ↓ ke tag berikutnya → loop pindah ke segmen berikutnya; lompat ke tag di luar → toast "Loop dimatikan…".
  - `Rentang` pilih dari tag A sampai tag B → loop `[A, B)`; hingga `Akhir video` → loop sampai ujung lalu balik; ganti repeat ke `3×` → diputar 3 kali lalu lanjut normal dan loop otomatis `Mati` + toast "Loop selesai (3×)".
  - `L` toggle; ganti surah → loop `Mati`; seek bar/← → ±5 dtk keluar rentang → loop mati; di dalam rentang → tetap.
  - Loop mode `Segmen ini` saat pause lalu ↑/↓ → target segmen berpindah, status tetap pause.

- [ ] **Step 7: Commit** — `git commit -m "feat: tag-segment and range looping via mpv ab-loop" -m "Co-Authored-By: Claude Code <noreply@anthropic.com>"`

---

### Task 10: Kontrol pemutar lengkap — seek bar, kecepatan, volume, fullscreen, hotkey, layar penuh

**Files:**
- Modify: `src/app.rs`

**Interfaces:**
- Consumes: `handle_seek` (Task 9), `timefmt::{format_time, format_tag_time}`, `mpv::{set_property_f64, set_property_flag, command}`.
- Produces: kontrol UI lengkap; tidak ada API baru untuk task lain selain yang sudah ada.

- [ ] **Step 1: Implementasi bilah kontrol (di bawah area video, dalam panel tengah)**

- Baris 1 (seek bar kustom, tinggi ±28 px; `let (bar_rect, bar_resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click_and_drag())`):
  - Gambar track (`rect_filled` abu gelap), isian progres (`duration > 0` → `time_pos / duration`), tangan bulat.
  - Penanda tag: garis vertikal kecil di `x = x0 + (tag.start / duration) * lebar` untuk tiap tag; hover dekat penanda (radius 6 px, cari jarak terdekat) → tooltip `format!("#{} · Ayat {} · {}", idx+1, ayah, format_tag_time(start))` via `bar_resp.on_hover_ui(...)`/`egui::show_tooltip_at_pointer`.
  - Klik/drag: `pos_from_x = ((x − x0)/lebar).clamp(0.0, 1.0) * duration`; selama drag (`bar_resp.dragged()` atau `clicked()`) simpan `dragging_seek: Option<f64>`; label waktu `format_time(val)` ditampilkan di atas/samping; saat `drag_stopped()` atau `clicked()` → `handle_seek(val)` lalu `dragging_seek = None`. Tampilkan `time_pos` dari state bila tidak sedang drag.
  - Label waktu: `format!("{} / {}", format_time(display_t), format_time(duration))`.
- Baris 2: tombol Play/Pause (`⏸`/`▶`; bila `state.eof && state.paused` label "Putar ulang" → `seek_exact(0.0)` + `pause=false`); ⏮ → `jump_relative(false)`; ⏭ → `jump_relative(true)`; ComboBox kecepatan `[0.5, 0.75, 1.0, 1.25, 1.5, 2.0]` (label "1x" dst.) → `mpv.set_property_f64("speed", v)`, `settings.speed = v`; slider volume 0–150 (`Slider::new(&mut vol, 0.0..=150.0)`) → `set_property_f64("volume", v)`, `settings.volume = v`; tombol mute `🔇`/`🔊` → `set_property_flag("mute", !muted)`, `settings.mute`; tombol layar penuh → `toggle_fullscreen(ctx)`.
- Baris 3: baris loop dari Task 9.
- Layar penuh: field `fullscreen: bool`; `toggle_fullscreen(ctx)`: `fullscreen = !fullscreen; ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(fullscreen))`. Saat `fullscreen == true`: jangan tampilkan SidePanel kiri/kanan dan panel tag; tetap tampilkan bilah atas tipis ("NNN Nama · tag aktif") + area video (mengisi ruang) + bilah kontrol tipis (play/pause, seek bar, indikator loop). Esc → keluar fullscreen. F & F11 memanggil `toggle_fullscreen`.
- Perubahan `speed`/`volume`/`mute` langsung `settings::save` (file kecil, tanpa debounce).

- [ ] **Step 2: Hotkey lengkap** (satu tempat di awal `App::ui`, hanya bila `!ctx.wants_keyboard_input() && form.is_none() && confirm_delete.is_none() && !show_help`; `ctx.input_mut(|i| ...)` dengan `consume_key` supaya tidak bentrok dengan egui):

| Tombol | Aksi |
|---|---|
| Space | toggle `pause` |
| ← / → | `handle_seek((t - 5.0).clamp(0.0, duration))` / `handle_seek((t + 5.0).clamp(0.0, duration))` |
| Shift+← / Shift+→ | sama dengan ±1.0 s |
| , / . | `pause=true` lalu `command(&["frame-back-step"])` / `command(&["frame-step"])` |
| ↑ / ↓ | `jump_relative(false)` / `jump_relative(true)` |
| T / Shift+T | `stamp_tag(false)` / `stamp_tag(true)` |
| L | toggle loop Segment (Task 9) |
| Delete / Backspace | `selected_tag` ada → `confirm_delete = Some(id)` |
| F / F11 | `toggle_fullscreen`; Esc → bila fullscreen keluar, else tutup `show_help`/form |
| M | toggle mute (sama dengan tombol) |
| [ / ] | kecepatan turun/naik satu langkah pada daftar `[0.5, 0.75, 1.0, 1.25, 1.5, 2.0]` |
| ? | tampilkan/sembunyikan popup bantuan (`show_help`) |

Popup bantuan: `egui::Window::new("Hotkey").collapsible(false).open(&mut show_help)` berisi tabel yang sama (ringkas).

- [ ] **Step 3: Verifikasi manual** — `cargo run` → checklist: drag seek bar ke tengah → video lompat exact, label waktu ikut; klik seek bar; penanda tag tampak di posisi benar + hover menampilkan "#N · Ayat X · waktu"; kecepatan 1.5x & 0.75x terdengar berubah, `[`/`]`; slider volume & M mute; `,`/`.` maju-mundur frame (pause dulu); Space, ←/→ ±5 dtk, Shift+←/→ ±1 dtk; F & F11 masuk fullscreen (taskbar tertutup), Esc keluar, panel kembali; saat video selesai → tombol "Putar ulang" mengulang dari awal; `?` menampilkan popup; ketik di kolom cari ("l", "t", spasi) → tidak memicu hotkey.

- [ ] **Step 4: Commit** — `git commit -m "feat: full player controls, seek bar, speed, volume, fullscreen, hotkeys" -m "Co-Authored-By: Claude Code <noreply@anthropic.com>"`

---

### Task 11: Persistensi akhir, indikator tag, layar error, README, paket rilis

**Files:**
- Modify: `src/app.rs`, `src/lib.rs`; Create: `README.md`, `scripts/make-dist.ps1`

**Interfaces:**
- Consumes: semua modul sebelumnya.
- Produces: aplikasi final.

- [ ] **Step 1: Persistensi & startup yang benar**

- `App::new`: setelah `Mpv::new`, terapkan `settings.volume` → `set_property_f64("volume", ..)`, `settings.mute` → `set_property_flag("mute", ..)`, `settings.speed` → `set_property_f64("speed", ..)`. `tag_counts = tags::scan_tag_counts(&paths.tags_dir)`.
- `open_surah` + `pending_seek` + startup restore sudah dibuat di Task 7; di sini jangan diduplikasi — cukup pastikan startup restore memakai `open_surah(number, false)` dan berjalan (pause di posisi terakhir).
- Simpan `last_position`: saat pause berubah jadi `true` (deteksi transisi di UI), saat `open_surah` ganti surah (surah lama), dan di `on_exit` — `book.set_last_position(state.time_pos.clamp(0.0, duration))` lalu `book.save(..)`.
- `on_exit`: simpan posisi, `settings::save`, `render.free(gl)`, `mpv.command(&["quit"])`, join event thread, `mpv.destroy()`. Urutan ini wajib (render context freed sebelum mpv destroy).
- Indikator tag di daftar surah: setelah nama, bila `tag_counts.get(&number) > 0` tampilkan `format!(" ● {} tag", n)`; perbarui `tag_counts.insert(number, book.tags().len())` setiap `save_book()` sukses.
- Status error `state.failed`: tampilkan toast `format!("Gagal memutar: {}", err)` sekali per kegagalan (simpan `last_failed_shown: Option<String>`).

- [ ] **Step 2: Layar error**

Bila `startup_error.is_some()`: `App::ui` hanya menampilkan `CentralPanel` dengan judul "Pemutar Al-Quran", pesan error (mis. `MpvError::DllNotFound { searched }` beserta daftar lokasi yang dicari, atau folder `Al-Quran` tidak ditemukan beserta kandidat path), dan tombol "Tutup" (`ctx.send_viewport_cmd(egui::ViewportCommand::Close)`). Uji: ganti nama sementara `libmpv-2.dll` → `cargo run` → layar error muncul (tidak panic) → kembalikan nama.

- [ ] **Step 3: README.md** (bahasa Indonesia, ringkas): apa ini; kebutuhan (Windows 10/11 x64, video di `Al-Quran/`); cara menjalankan dari sumber (`cargo run`, `cargo run -- --data <root>`, env `QURAN_DATA_DIR`); cara build rilis; `libmpv-2.dll` (shinchiro/mpv-winbuild-cmake release 20261210, `mpv-dev-x86_64-…7z`, ekstrak dengan 7-Zip, salin DLL ke root proyek); struktur data (`tags/NNN.json` dengan contoh, `settings.json`); tabel hotkey lengkap; cara pakai loop (`Segmen ini` / `Rentang` / `×N`); catatan `×N` = diputar penuh N kali lalu lanjut.

- [ ] **Step 4: Paket rilis** — `scripts/make-dist.ps1`: `cargo build --release`; buat `dist/`; salin `target/release/quran-player.exe` dan `libmpv-2.dll` ke `dist/`. Jalankan skrip. Verifikasi `dist/quran-player.exe` (tanpa argumen): data root ditemukan lewat `exe_dir/..` = root proyek yang berisi `Al-Quran/`. Cek juga `target/release/quran-player.exe` (`exe_dir/../..` = root proyek).

- [ ] **Step 5: Verifikasi akhir menyeluruh (checklist spec §8)** — jalankan aplikasi rilis dan lakukan: buka 001 & 002; tandai awal ayat + tengah ayat (T / Shift+T); tutup & buka lagi (tag + posisi termuat, surah terakhir pause); lompat (klik, ↑↓, ⏮⏭); edit catatan/nomor/waktu; hapus; loop segmen setengah ayat; loop rentang dua tag; loop sampai akhir video; ×3 selesai → Mati; ganti surah saat loop → Mati; layar penuh F/F11/Esc; speed/volume/mute; ketik di kolom teks tidak memicu hotkey; `cargo test` semua lulus (unit + integration). Catat hasil di ringkasan akhir.

- [ ] **Step 6: Commit** — `git commit -m "feat: persistence, error screens, README and release packaging" -m "Co-Authored-By: Claude Code <noreply@anthropic.com>"`