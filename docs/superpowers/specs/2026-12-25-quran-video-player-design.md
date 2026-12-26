# Desain: Pemutar Video Al-Quran untuk Hafalan (Rust + egui + libmpv)

Tanggal: 2026-12-25
Status: menunggu persetujuan (revisi: tag bebas di tengah ayat)

## 1. Maksud dan alasan

Membuat aplikasi desktop Windows untuk menghafal Al-Quran: memutar video murottal
per surah (folder `Al-Quran/`, 114 file mp4), menandai (tag) momen tertentu sambil
menonton, menyimpan tag otomatis, memuatnya otomatis saat surah dibuka lagi, lalu melompat
ke tag atau mengulang bagian tertentu dengan mulus.

Tag adalah **penanda bebas di detik mana pun**, tidak harus di awal ayat. Beberapa tag boleh
berada dalam satu ayat yang sama (mis. awal ayat dan tengah ayat yang panjang), sehingga
pengguna bisa mengulang setengah ayat, seperempat ayat, atau rentang antar dua penanda.
Setiap tag diberi nomor ayat (label) dan opsional catatan pendek.

Prinsip: cepat dan ringan. Tag dibuat manual sambil memutar video (tidak ada deteksi
otomatis), lalu dipakai untuk lompat dan loop.

## 2. Tujuan (goals)

- Buka surah dari daftar 114 surah → video diputar, tag surah itu termuat otomatis.
- Tag manual saat video berjalan: tiap tag = nomor ayat + waktu mulai (detik) + catatan
  opsional. Tambah, edit, hapus. Tersimpan otomatis setiap perubahan. Beberapa tag boleh
  memakai nomor ayat yang sama.
- Lompat ke tag/ayat: klik tag, atau tombol/hotkey tag sebelumnya/berikutnya. Seek harus
  akurat (ke detik yang ditandai, bukan ke keyframe terdekat).
- Loop yang luwes, mulus (tanpa jeda), dengan jumlah ulangan ∞/1/3/5/10:
  - **Loop segmen** — dari satu tag sampai tag berikutnya (mis. setengah ayat). Mode ini
    mengikuti tag aktif saat melompat.
  - **Loop rentang** — dari tag A sampai sebelum tag B (B boleh "Akhir video"). Mencakup
    loop 1 ayat penuh, beberapa ayat (x–y), setengah ayat, atau rentang antar dua tag.
- Tampilkan ayat/tag yang sedang diputar (berdasarkan tag aktif) di judul area video.
- Kontrol pendukung: play/pause, seek bar dengan penanda tag, kecepatan putar,
  volume/mute, layar penuh, lanjut dari posisi terakhir saat surah dibuka lagi.

## 3. Non-goals

- Bukan pemutar media umum (playlist, format lain, subtitle, dsb. tidak dirancang).
- Tidak ada teks mushaf, terjemahan, pencarian teks ayat, atau audio-only.
- Tidak ada sinkronisasi cloud / multi-perangkat.
- Tidak ada deteksi batas ayat otomatis.
- Tidak menyasar Linux/macOS (kode egui lintas platform, tetapi pemuatan DLL dan build
  difokuskan ke Windows x64).

## 4. Batasan (constraints)

- Windows 11 x64; Rust 1.99 MSVC; eframe/egui/egui_glow 0.38.1, glow 0.18, libloading 0.9,
  serde/serde_json 1.0, anyhow 1.
- Video: 114 file di `D:\Projects\Memorize Quran\Al-Quran\`, total 8,8 GB, 1280x720,
  H.264 Main (yuv420p) + AAC-LC 44.1 kHz stereo, 29,97 fps. Durasi 1 menit s.d. 2 jam 5 menit
  (Al-Baqara 7550,66 detik). Keyframe tiap ~5,34 detik, atom `moov` di awal file.
- Nama file: `NNN Surah <Nama> with Tajweed by Mishary Al Afasy (iRecite).mp4`; nomor 3 digit
  di awal adalah kunci surah.
- Mesin punya RTX 5070 Ti + Intel Graphics, OpenGL 3.3+ tersedia untuk eframe glow (WGL).
- libmpv-2.dll diambil dari build `shinchiro/mpv-winbuild-cmake` release 20261210,
  asset `mpv-dev-x86_64-20261210-git-afd386480c.7z` (arsip 7z; di mesin ini diekstrak
  dengan `C:\Program Files\7-Zip\7z.exe` — `tar` bawaan Windows gagal untuk 7z). Isi arsip:
  `libmpv-2.dll` (123 MB), `include/mpv/*.h`, `libmpv.dll.a`. Hanya `libmpv-2.dll` yang
  dipakai saat runtime; header dipakai sebagai rujukan saat menulis binding FFI sendiri.
- Metadata surah statis di dalam kode: nomor, nama latin, jumlah ayat (total 6236).
  Tidak ada teks Arab di UI, jadi tidak perlu bundel font Arab.

## 5. Pendekatan yang dipertimbangkan

1. **UI Rust (egui/eframe glow) + mesin putar libmpv** — DIPILIH.
   Playback kelas mpv: seek exact cepat, loop A–B mulus, hardware decode, audio beres.
   UI native Rust, satu window. Biaya: membawa `libmpv-2.dll` (~123 MB) dan integrasi
   render OpenGL lewat paint callback egui (dikerjakan sekali, diuji paling awal).
2. UI Rust + decode FFmpeg sendiri (ffmpeg-next / pipe ffmpeg + wgpu) — ditolak.
   Harus membangun sendiri sinkronisasi audio-video, seek, dan loop; paling banyak kode
   dan paling rawan (loop patah-patah). Effort tidak sebanding.
3. Tauri (backend Rust) + WebView2 `<video>` — ditolak. Mesin playback bukan Rust, loop
   A–B kurang presisi (ada jeda), lebih berat.

## 6. Arsitektur

### 6.1 Struktur proyek

```
D:\Projects\Memorize Quran\
├─ Al-Quran\                  video (sudah ada, tidak disentuh)
├─ tags\                      data tag per surah: 001.json … 114.json (dibuat otomatis)
├─ settings.json              volume, mute, speed, last_surah (dibuat otomatis)
├─ libmpv-2.dll               DLL hasil unduhan (build.rs menyalinnya ke folder exe)
├─ Cargo.toml
├─ build.rs                   salin libmpv-2.dll ke folder output exe bila ada
├─ docs\superpowers\specs\    dokumen ini
└─ src\
   ├─ main.rs        eframe setup (renderer Glow), resolusi folder data, layar error DLL
   ├─ app.rs         state aplikasi, UI egui, hotkey, toast/status
   ├─ surahs.rs      metadata statis 114 surah + scan folder video
   ├─ tags.rs        model Tag, load/save JSON atomik, validasi, segmen & tag aktif
   ├─ looping.rs     LoopMode, Repeat, loop_interval, ab_loop_count, RepeatTracker
   ├─ player.rs      MpvState bersama + event thread + perintah mpv tingkat tinggi
   ├─ render.rs      FBO offscreen + blit video di dalam paint callback egui
   ├─ paths.rs       resolusi folder data root + argumen --data
   ├─ settings.rs    settings.json (volume, mute, speed, last_surah)
   └─ mpv.rs         FFI tipis libmpv via libloading + render context OpenGL
```

Nama paket/binary: `quran-player`. Judul window: "Pemutar Al-Quran".

### 6.2 Lokasi data (folder video dan tags)

Folder data root dicari berurutan: (1) argumen CLI `--data <dir>`, (2) env `QURAN_DATA_DIR`,
(3) folder exe bila berisi `Al-Quran`, (4) `exe_dir/../..` (dev: `target/debug` → root
proyek), (5) `env!("CARGO_MANIFEST_DIR")` saat dev. Video = `<root>/Al-Quran`, tag =
`<root>/tags` (folder dibuat saat simpan pertama), pengaturan = `<root>/settings.json`.
Bila folder video tidak ditemukan, tampilkan layar error berisi daftar path yang dicoba.

### 6.3 Daftar surah

- `surahs.rs` memuat tabel statis 114 entri: `(nomor, nama_latin, jumlah_ayat)`.
  Total jumlah ayat = 6236 (diuji). Contoh nama: "Al-Fatihah", "Al-Baqarah", "Ali 'Imran", …
- Scan `<root>/Al-Quran/*.mp4`: ambil 3 digit awal nama file → nomor surah → cocokkan file.
  File yang tidak cocok pola diabaikan. Surah tanpa file tampil abu-abu dan tidak bisa dipilih
  (tooltip "file video tidak ada"). Nama tampilan memakai metadata statis, bukan nama file.

### 6.4 Model data tag dan penyimpanan

File: `tags/NNN.json` (NNN = nomor surah 3 digit, mis. `002.json`).

```json
{
  "version": 1,
  "surah": 2,
  "video_file": "002 Surah Al Baqara with Tajweed by Mishary Al Afasy (iRecite).mp4",
  "last_position": 123.4,
  "next_id": 4,
  "tags": [
    { "id": 1, "ayah": 1, "start": 12.345, "note": null },
    { "id": 2, "ayah": 2, "start": 64.800, "note": null },
    { "id": 3, "ayah": 2, "start": 85.100, "note": "tengah" }
  ]
}
```

Aturan:
- **Tag = penanda bebas**: `ayah` (label nomor ayat), `start` (detik, f64, dibulatkan 3
  desimal), `note` (opsional, teks satu baris ≤ 40 karakter, mis. "tengah", "1/2"), `id`.
- `ayah` harus `1..=jumlah_ayat[surah]`, **boleh sama** dengan tag lain (beberapa tag dalam
  satu ayat). Tidak ada urutan wajib antara nomor ayat dan waktu.
- `id` unik per file, bilangan naik mulai 1 (`next_id` = id berikutnya yang belum dipakai;
  saat dimuat, bila `next_id` tidak ada dihitung `max(id) + 1`). Dipakai untuk referensi
  loop dan edit.
- **Tidak ada field `end`.** Batas akhir segmen sebuah tag = waktu mulai tag berikutnya
  (menurut urutan waktu); untuk tag terakhir = durasi video.
- **Urutan**: tag diurutkan berdasarkan `(start, id)` saat ditampilkan dan disimpan.
- **Tag aktif** pada waktu t = tag terakhir dengan `start ≤ t + EPS` (EPS = 0,05 detik
  ≈ 1,5 frame); bila ada beberapa dengan `start` sama persis, pilih `id` terbesar. Bila
  tidak ada → tidak ada tag aktif. Toleransi EPS menutup kasus posisi frame setelah seek
  exact / lompatan ab-loop yang jatuh sedikit sebelum `start` (frame menampilkan waktu
  ≤ target), sehingga highlight, judul, dan mode `Segment` tidak salah menunjuk tag
  sebelumnya. EPS hanya dipakai untuk tag aktif; batas loop (`mulai`, `akhir`) tetap
  memakai `start` persis.
- **Segmen tag X** = `[start(X), start(tag berikutnya))`, atau `[start(X), durasi)` bila X
  tag terakhir.
- **Tampilan tag aktif**: "Ayat <ayah>" + catatan bila ada, mis. "Ayat 2 (tengah)".
- **Akhir ayat tidak diturunkan dari nomor ayat** — tidak ada lagi konsep "akhir ayat N";
  semuanya berbasis segmen antar tag.
- **Simpan otomatis**: setiap tambah/edit/hapus langsung disimpan. Penulisan atomik: tulis
  `NNN.json.tmp` lalu rename menimpa `NNN.json`.
- **last_position**: disimpan saat pause, ganti surah, dan saat aplikasi ditutup. Saat surah
  dibuka, video mulai dari `last_position` (bila ≥ 1 detik dan < durasi − 1, selain itu 0).
- **File rusak** (JSON gagal di-parse / tidak valid): jangan crash. Panel tag menampilkan
  peringatan (bertahan di panel sampai penyimpanan pertama berhasil; toast singkat tetap
  muncul saat file dimuat); daftar mulai kosong. Saat penyimpanan pertama setelah itu, file
  lama di-backup ke `NNN.json.bak` lalu ditimpa.
- **Validasi form**: `ayah` `1..=jumlah_ayat`; `start ≥ 0` dan `≤ durasi` (bila durasi
  diketahui); `note` ≤ 40 karakter. Input tidak valid → pesan error inline, tombol Simpan
  nonaktif. Selama durasi surah yang sedang dibuka belum diketahui (file belum selesai
  dimuat atau gagal dimuat), batas atas tidak dicek, nilai `start` yang ada tidak
  di-clamp, dan form menampilkan catatan "Durasi video belum diketahui".
- Semua logika di atas adalah fungsi murni di `tags.rs` dan diuji unit (roundtrip JSON,
  beberapa tag satu ayat, segmen, tag aktif, tie-break, validasi, file rusak, simpan atomik,
  `next_id`).

### 6.5 Mesin pemutar (libmpv)

- `mpv.rs` memuat `libmpv-2.dll` saat runtime dengan `libloading` (urutan cari: folder exe,
  folder kerja, root proyek saat dev, PATH). Binding FFI `#[repr(C)]` ditulis sendiri hanya
  untuk fungsi yang dipakai: `mpv_create`, `mpv_set_option_string`, `mpv_set_property`,
  `mpv_set_property_string`, `mpv_get_property`, `mpv_command`, `mpv_command_string`,
  `mpv_observe_property`, `mpv_initialize`, `mpv_wait_event`, `mpv_terminate_destroy`,
  `mpv_error_string`, `mpv_render_context_create`, `mpv_render_context_set_update_callback`,
  `mpv_render_context_render`, `mpv_render_context_report_swap`, `mpv_render_context_free`.
- Opsi saat inisialisasi: `vo=libmpv`, `hwdec=auto-safe`, `keep-open=yes`, `osc=no`,
  `input-default-bindings=no`, `input-vo-keyboard=no`, `osd-level=0`, `terminal=no`,
  `idle=yes`, `hr-seek=yes`, `volume-max=150` (slider volume 0–150; nilai bawaan mpv 130).
- **Render ke window**: mpv selalu menggambar ke seluruh FBO target dengan viewport
  miliknya sendiri (tidak menghormati `glViewport` pemanggil), jadi video dirender ke
  **FBO offscreen milik aplikasi** lalu di-blit ke rect area video. Video ditempatkan
  lewat `egui::PaintCallback` + `egui_glow::CallbackFn` di rect area video. Di dalam
  callback (GL context aktif; egui_glow sudah menyetel viewport ke rect callback):
  1. Ambil `gl = painter.gl()` dan ukuran piksel rect dari `info.viewport_in_pixels()`
     (`left_px`, `from_bottom_px`, `width_px`, `height_px`).
  2. Pastikan FBO + tekstur RGBA8 berukuran `width_px × height_px` ada (dibuat ulang bila
     ukuran berubah).
  3. `gl.disable(SCISSOR_TEST)`, bind FBO kita, lalu `mpv_render_context_render` dengan
     `MPV_RENDER_PARAM_API_TYPE = "opengl"`,
     `MPV_RENDER_PARAM_OPENGL_FBO = { fbo: id_fbo, w: width_px, h: height_px }`,
     `MPV_RENDER_PARAM_FLIP_Y = 1`, lalu `mpv_render_context_report_swap`.
     (`FLIP_Y = 1` wajib: output FBO mpv menaruh baris atas gambar di baris 0; dengan
     `FLIP_Y = 0` video tampil terbalik — sudah diverifikasi saat integrasi render.)
  4. `glBlitFramebuffer` dari FBO kita `(0, 0, w, h)` ke framebuffer default di
     `(left_px, from_bottom_px, left_px + w, from_bottom_px + h)` dengan filter LINEAR,
     bind framebuffer default lagi, lalu `gl.enable(SCISSOR_TEST)` (egui_glow memulihkan
     state-nya sendiri setelah callback).
  Render context dibuat saat aplikasi mulai (GL context aktif di thread utama) dengan
  `MPV_RENDER_PARAM_OPENGL_INIT_PARAMS` yang memakai `CreationContext::get_proc_address`
  milik eframe (`mpv_opengl_init_params` hanya punya 2 field: `get_proc_address`,
  `get_proc_address_ctx`). Tanpa advanced control (mode dasar). mpv menjaga rasio aspek
  di dalam FBO (letterbox hitam).
- **Update callback** mpv → `egui::Context::request_repaint()` (disimpan sebagai pointer
  `Box<egui::Context>` di userdata callback). Ini yang memicu repaint tiap frame baru.
- **Event thread** (`std::thread`): loop `mpv_wait_event` (timeout ~0.1 s) memproses
  `MPV_EVENT_PROPERTY_CHANGE`, `MPV_EVENT_FILE_LOADED`, `MPV_EVENT_END_FILE`,
  `MPV_EVENT_SHUTDOWN`, menulis ke `Arc<Mutex<MpvState>>`, lalu `request_repaint()`.
  Properti yang di-observe: `time-pos`, `duration`, `pause`, `eof-reached`, `speed`,
  `volume`, `mute`. UI membaca state ini tiap frame.
- **Validitas state**: `time_pos`, `duration`, dan `eof` milik mpv hanya dianggap milik
  surah yang sedang dibuka setelah `MPV_EVENT_FILE_LOADED` untuk file surah itu tiba
  (`loaded_surah == current`; `open_surah` mereset `loaded_surah` saat memulai muat).
  Selama file baru belum selesai dimuat — atau bila pemuatannya gagal — state masih berisi
  nilai surah sebelumnya, jadi app tidak memakainya untuk form tag (clamp/validasi/default
  "Pakai posisi sekarang"/default "+ Tambah"), label tag aktif di judul, sorotan tag aktif
  di daftar tag, aktivasi loop (`activate_loop`/`ensure_range_defaults`, tombol loop
  nonaktif), stamping `T`/`Shift+T`, lompat relatif, seek panah, seek bar/waktu, maupun
  pemutaran ulang saat EOF: judul menampilkan "–", waktu/seek bar 0, dan form berjalan
  tanpa batas durasi.
- **Kesalahan render**: error pertama `create_target`/`mpv_render_context_render` dalam
  satu rentang gagal dicatat ke stderr sekali dan ditampilkan sebagai toast
  "Gagal merender video: …" (dengan repaint agar toast pasti muncul); error diabaikan
  sampai ada frame yang berhasil dirender lagi.
- **Perintah**: `loadfile <path> replace`; seek akurat: `["seek", detik, "absolute", "exact"]`;
  play/pause via properti `pause`; speed via `speed`; volume via `volume` / `mute`.
- **Mulai dari posisi**: sebelum `loadfile`, set properti `start` = posisi resume (0 bila
  tidak ada) **sebagai string waktu** (mis. `"12.500"`; libmpv menolak format double untuk
  `start`), lalu `loadfile`. mpv menangani seek awal sendiri sehingga tidak ada balapan
  antara loadfile dan seek. Posisi resume hanya dipakai bila `last_position ≥ 1` dan
  `< durasi − 1` (lihat 6.4): pada auto-play, setelah `FileLoaded` durasi diperiksa dan
  bila posisi itu ada di 1 detik terakhir (atau melebihi durasi, mis. video lebih pendek)
  video di-seek ke 0 lalu tetap diputar; pada pemuatan pause (restore saat aplikasi
  dibuka), seek ke posisi resume dilakukan setelah durasi diketahui dengan syarat sama.
- **Akhir video** (`keep-open=yes`): frame terakhir tetap tampil, `eof-reached` true; tombol
  play berubah jadi "Putar ulang" → `seek 0 absolute exact` lalu play.
- **Ganti surah** (klik surah di daftar): simpan `last_position` surah lama, muat file tag
  surah baru, set `start` = posisi resume surah baru, `loadfile`, lalu **auto-play**
  (`pause=no`). Mode loop selalu di-reset ke `Off` saat ganti surah, karena `id` tag hanya
  unik per file `NNN.json` (id yang sama di surah lain menunjuk ayat berbeda).
  Pengecualian: pemuatan surah terakhir saat aplikasi pertama dibuka memakai `pause=yes`
  (lihat 7.1).
- **Gagal putar** (`MPV_EVENT_END_FILE` dengan alasan error): tampilkan status
  "Gagal memutar: <file>".
- **DLL tidak ditemukan / gagal dimuat**: jendela egui menampilkan pesan dan daftar lokasi
  yang dicari, bukan panic.

### 6.6 Loop

Semua loop adalah interval `[mulai, akhir)` dengan `mulai < akhir`.

- `LoopMode`:
  - `Off`.
  - `Segment` — mengikuti tag aktif: loop = segmen tag aktif = `[start(X), start(tag
    berikutnya X))` atau `[start(X), durasi)` bila X tag terakhir. Tidak bisa aktif bila
    tidak ada tag aktif (pesan "Belum ada tag di posisi ini").
  - `Range { from: TagId, to: ToPoint }` dengan `ToPoint = Tag(TagId) | VideoEnd`.
    Loop = `[start(from), start(to))` atau `[start(from), durasi)` untuk `VideoEnd`.
    Tidak valid bila tag tidak ditemukan, `start(from) ≥ akhir`, atau `from == to`
    (loop tidak diaktifkan, tampil pesan error).
- `repeat: RepeatCount` = `Inf | N(u32)` (pilihan UI: `∞`, `1×`, `3×`, `5×`, `10×`).
- **Pemetaan ke permintaan pengguna**:
  - loop 1 ayat penuh: Range `from` = tag awal ayat N, `to` = tag awal ayat N+1 (atau
    `VideoEnd` bila N ayat terakhir).
  - loop setengah ayat: Range `from` = tag awal ayat, `to` = tag tengah (bagian pertama);
    atau `from` = tag tengah, `to` = tag awal ayat berikutnya (bagian kedua). Bisa juga
    lewat `Segment` + hotkey L.
  - loop beberapa ayat x–y: Range `from` = tag awal x, `to` = tag awal y+1 (atau `VideoEnd`).
  - loop antar dua tag: Range `from` = tag A, `to` = tag B.
- **Pelaksanaan**: properti mpv `ab-loop-a` = mulai, `ab-loop-b` = akhir (string detik),
  `ab-loop-count` = `inf` atau angka. Untuk `VideoEnd`, `ab-loop-b = durasi − 0,05`.
  mpv melakukan loop A–B akurat per frame dan mulus. Arti `×N` yang dilihat pengguna:
  bagian itu **diputar penuh N kali** lalu putaran lanjut normal melewati B ("3×" = dengar
  3 kali, lalu lanjut) — builder menyesuaikan nilai `ab-loop-count` (kemungkinan `N − 1`)
  agar perilaku itu tercapai dan memverifikasinya dengan video 001. Matikan loop:
  `ab-loop-a = no`, `ab-loop-b = no`, `ab-loop-count = inf`. Bila di pengujian properti ini
  tidak bisa diubah saat runtime, fallback: watchdog di event thread (bila
  `time-pos ≥ akhir` → `seek mulai absolute exact`).
- **Mengaktifkan loop** (tombol `Segmen ini`/`Rentang` atau hotkey `L`): hitung interval,
  terapkan ab-loop, seek ke `mulai` lalu **play**.
- **Lompat/seek saat loop aktif**:
  - `Segment`: lompat/seek ke posisi yang punya tag aktif → loop pindah ke segmen tag itu;
    ke posisi tanpa tag aktif → loop `Off`. (Lompat saat pause tetap pause.)
  - `Range`: lompat/seek di dalam `[mulai, akhir)` → loop tetap. Di luar itu → loop `Off`
    (status "Loop dimatikan (di luar rentang)").
  - `Single`-like follow tidak ada lagi; perilaku "ikuti" diwakili `Segment`.
- Mengubah `repeat` saat loop aktif langsung memperbarui `ab-loop-count`.
- **Habisnya ulangan `×N`**: setelah bagian diputar penuh N kali dan putaran berlanjut
  normal melewati `akhir`, mode loop otomatis kembali ke `Off` dan muncul toast
  "Loop selesai (N×)" (mis. "Loop selesai (3×)"). Untuk mengulang lagi, aktifkan loop
  kembali (tombol/`L`); penghitung mulai dari N lagi. Event thread mendeteksinya dari
  transisi `time-pos` (lompatan kembali ke dekat `mulai` sebanyak N − 1 kali, lalu
  melewati `akhir`).

### 6.7 UI (egui)

Tata letak tiga kolom:

```
┌────────────────┬──────────────────────────────────────────────┬──────────────────────────┐
│ Surah  [cari]  │ 002 Al-Baqarah · Ayat 2 (tengah)  [Layar penuh]│ Pananda (3)   [+ Tambah] │
│ 001 Al-Fatihah │                                              │ #1 Ayat 1 · 00:12.345 ✎🗑│
│ 002 Al-Baqarah●│                                              │ #2 Ayat 2 · 01:04.800 ✎🗑│
│ …              │            VIDEO (16:9, letterbox)           │ #3 Ayat 2 · tengah       │
│                │                                              │    01:25.100       ✎🗑  │
│                ├──────────────────────────────────────────────┤                          │
│                │ ▶ ⏮ ⏭ ━━━━━●━━━━━━━ 01:30.2 / 2:05:00  🔊   │                          │
│                │ Loop: [Mati][Segmen ini][Rentang #2–#4] ×[∞▾]│                          │
└────────────────┴──────────────────────────────────────────────┴──────────────────────────┘
```

- **Panel kiri**: kotak cari (filter nama/nomor), daftar 114 surah (nomor, nama latin,
  jumlah ayat, penanda `● N tag` bila punya tag). Surah aktif disorot; surah tanpa file
  abu-abu. Klik → buka surah, mulai dari `last_position`-nya, dan langsung play (simpan
  `last_position` surah lama dulu; loop di-reset Off).
- **Area video**: rect 16:9 yang muat di ruang tersedia; latar hitam; placeholder
  "Pilih surah di kiri" bila belum ada video. Klik video = play/pause. Bilah atas:
  "<nomor> <nama> · <tag aktif>" (mis. "Ayat 2 (tengah)", "–" bila belum ada tag aktif)
  dan tombol layar penuh.
- **Bilah kontrol**:
  - Play/Pause (atau "Putar ulang" saat selesai), ⏮ tag sebelumnya, ⏭ tag berikutnya.
  - Seek bar kustom: track, isian progres, penanda tag (garis kecil di posisi `start`,
    hover menampilkan "#2 · Ayat 2 · 01:25.100"), drag untuk seek (label waktu muncul saat
    menyeret; seek exact saat dilepas), label `mm:ss.d / h:mm:ss` (atau `mm:ss / mm:ss`).
  - Kecepatan: pilihan 0.5x, 0.75x, 1x, 1.25x, 1.5x, 2x.
  - Volume slider + mute.
  - **Loop**: tombol bersegmen `Mati` | `Segmen ini` | `Rentang`; pemilih ulangan `∞` /
    `1×` / `3×` / `5×` / `10×`.
    - `Segmen ini`: tampil ringkasan "Loop: #2 -> #3" (diperbarui mengikuti tag aktif;
      panah ASCII karena font bawaan tidak punya "→").
    - `Rentang`: pemilih `dari [#2 · Ayat 2 · 01:04.8 ▾] sampai [#3 · Ayat 3 · 01:40.0 ▾]`;
      opsi `to` = semua tag + "Akhir video"; default `from` = tag aktif (atau tag pertama),
      `to` = tag setelah `from` (atau Akhir video). Bila tidak valid → pesan error dan loop
      tidak aktif.
  - Indikator di dekat timeline saat loop aktif: "Loop: #2 -> #3 3×".
- **Panel kanan (Tag)**:
  - Daftar tag urut waktu; nomor baris `#1, #2, …` (urutan tampilan). Tiap baris:
    `#2  Ayat 2 · tengah   01:25.100  ✎ 🗑` (catatan ditampilkan bila ada). Klik baris =
    jadikan tag **terpilih** (`selected_tag_id`) sekaligus lompat ke tag. Ada dua sorotan:
    **tag aktif** (mengikuti waktu putar, latar lembut) dan **tag terpilih** (bingkai aksen,
    bertahan sampai baris lain diklik / lompat dengan ⏮⏭ / ↑↓). Tombol ✎ edit, 🗑 hapus
    dengan dialog konfirmasi; hapus memakai tag terpilih.
  - "+ Tambah": form inline: Nomor ayat (default = ayat tag aktif + 1, atau 1; dibatasi
    `1..=jumlah_ayat`), Catatan (opsional, ≤ 40 karakter), Mulai (default = posisi sekarang,
    tombol "Pakai posisi sekarang"), tombol Simpan/Batal. Nomor ayat yang sudah dipakai
    **boleh** (tidak ada tawaran ganti).
  - Edit: form inline yang sama, terisi data tag, plus tombol "Pakai posisi sekarang".
  - Bila tag kosong: petunjuk "Belum ada tag. Tekan T saat awal ayat dimulai; Shift+T untuk
    menandai bagian lain di ayat yang sama."
- **Layar penuh** (F / F11, Esc keluar): emulasi borderless, bukan
  `ViewportCommand::Fullscreen` (mode fullscreen OS pada Windows 11 + eframe/winit 0.38.1
  berhenti menampilkan frame setelah frame pertama di mesin target — direproduksi juga di
  aplikasi eframe minimal tanpa kode proyek). Saat masuk, app menyimpan posisi/ukuran
  jendela dan status maximize, lalu mengirim `Decorations(false)`,
  `WindowLevel(AlwaysOnTop)`, `OuterPosition(0,0)`, dan `InnerSize(monitor_size)` sehingga
  jendela menutupi monitor utama termasuk taskbar (F dan F11 sama). Panel kiri dan kanan
  disembunyikan; video mengisi window; tetap ada bilah atas tipis (nama surah · tag aktif)
  dan bilah kontrol tipis. Keluar fullscreen mengirim `WindowLevel(Normal)`,
  `Decorations(true)`, lalu memulihkan posisi, ukuran, dan status maximize semula; panel
  kembali.
- **Baris status/toast** di bawah: pesan terakhir ("Tag ayat 2 ditambahkan",
  "Loop #2 → #3 aktif", error). Hilang sendiri setelah ~3 detik.

### 6.8 Hotkey (global, nonaktif saat fokus di input teks / `ctx.wants_keyboard_input()`)

| Tombol | Aksi |
|---|---|
| Space | play / pause |
| ← / → | mundur / maju 5 detik |
| Shift+← / Shift+→ | mundur / maju 1 detik |
| , / . | frame mundur / maju (pause dulu) |
| ↑ / ↓ | tag sebelumnya / berikutnya (lompat) |
| T | tandai tag baru di posisi sekarang dengan nomor ayat = (ayat tag aktif + 1; 1 bila tidak ada tag aktif). Bila melebihi jumlah ayat → pesan, tidak membuat tag. |
| Shift+T | tandai tag baru di posisi sekarang dengan nomor ayat = ayat tag aktif (1 bila tidak ada) — untuk menandai tengah/bagian lain ayat yang sama |
| L | toggle loop `Segment` (loop segmen tag aktif ↔ Off) |
| Delete / Backspace | hapus tag terpilih `selected_tag_id` (dialog konfirmasi); tidak ada efek bila belum ada yang terpilih |
| F / F11, Esc | layar penuh, keluar |
| M | mute |
| [ / ] | kecepatan turun / naik satu langkah |
| ? | popup daftar hotkey |

Catatan: `T` dan `Shift+T` langsung menyimpan tag (note kosong); nomor ayat, catatan, dan
waktu bisa diubah lewat form edit. Klik baris tag dan lompat dengan ↑/↓ atau ⏮/⏭
menetapkan tag terpilih (`selected_tag_id`) ke tag tujuan.

## 7. Keputusan yang diambil desain (bisa dikoreksi)

- Tag = penanda bebas: nomor ayat + waktu mulai + catatan opsional; beberapa tag boleh
  satu ayat; tidak ada field akhir manual — batas segmen selalu tag berikutnya / akhir video.
- Disimpan di `tags/NNN.json` di root proyek (sebelah folder `Al-Quran`), satu file per
  surah, JSON mudah dibaca/diedit manual.
- Loop adalah rentang A–B antar titik: `[tag A, tag B)` atau `[tag A, akhir video)`; mode
  `Segmen ini` mengikuti tag aktif saat lompat; mode `Rentang` tetap dan mati bila
  lompat/seek keluar rentang.
- Jumlah ulangan ∞/1/3/5/10; setelah N kali mpv lanjut normal.
- UI berbahasa Indonesia, tanpa teks Arab (nama latin + angka saja).
- Nama surah & jumlah ayat dari tabel statis di kode (bukan dari nama file), total 6236 ayat.
- Hotkey mengikuti kebiasaan mpv (Space, ←/→, ,/., M, F) ditambah hotkey khusus (T, Shift+T,
  L, ↑/↓).

### 7.1 Keputusan kecil

- **Arti `×N`**: diputar penuh N kali lalu lanjut normal (lihat 6.6).
- **Lompat saat pause**: klik tag, ⏮/⏭, dan ↑/↓ hanya melakukan seek dan **mempertahankan**
  status pause/play. Mengaktifkan mode loop (tombol `Segmen ini`/`Rentang` atau hotkey `L`)
  selalu seek ke awal loop lalu **play**.
- **Seek bar manual saat loop aktif**: mengikuti aturan lompat 6.6.
- **Persistensi lain**: `<root>/settings.json` menyimpan `volume`, `mute`, `speed`, dan
  `last_surah`. Saat aplikasi dibuka, surah terakhir dimuat dalam keadaan **pause** di
  `last_position`-nya (tidak auto-play). Ukuran window tidak dipersistensi.
- **Tie-break**: tag diurutkan `(start, id)`; tag aktif saat seri = `id` terbesar.
- **Habis `×N`**: mode loop otomatis jadi `Off` + toast; diaktifkan lagi → hitungan mulai
  dari N.
- **Ganti surah**: loop selalu `Off`; klik surah di daftar → load lalu auto-play. Hanya
  pemuatan surah terakhir saat aplikasi dibuka yang pause.
- **Toleransi tag aktif**: EPS = 0,05 detik untuk lookup tag aktif (batas loop tetap
  memakai `start` persis).
- **Layar penuh**: emulasi borderless jendela penuh monitor utama (lihat 6.7) sebagai
  pengganti `ViewportCommand::Fullscreen` yang macet menampilkan frame di mesin target;
  F/F11 toggle, Esc keluar; dekorasi, posisi, ukuran, dan panel kembali setelah keluar.
- **Tag terpilih**: state `selected_tag_id` terpisah dari tag aktif; Delete/Backspace
  menghapus tag terpilih dengan konfirmasi.

## 8. Target kualitas dan verifikasi

- Unit test (`cargo test`) untuk `tags.rs` (roundtrip JSON, beberapa tag satu ayat, segmen
  tag berikutnya/terakhir, tag aktif, tie-break, validasi, file rusak, simpan atomik,
  backup .bak, `next_id`), `surahs.rs` (parse nama file, scan, metadata total 6236 ayat),
  dan fungsi batas loop (`loop_bounds`: Segment, Range ke tag, Range ke VideoEnd, tidak
  valid, `from == to`).
- Integrasi GL/mpv diuji paling awal dengan video 001 (paling berisiko): video tampil benar,
  panel egui tidak rusak, resize/letterbox benar, seek exact terasa akurat, ab-loop mulus.
- Verifikasi manual aplikasi berjalan: buka 001 dan 002, tandai awal ayat dan tengah ayat
  (Shift+T), tutup, buka lagi (tag termuat), lompat, edit catatan/nomor, hapus, loop segmen
  setengah ayat, loop rentang dua tag, loop sampai akhir video, ganti surah, layar penuh.
- Sasaran kasar: mulai dingin < 2 detik; ganti surah sampai frame pertama < 1 detik;
  seek exact ke tag < 0,5 detik (keyframe ~5,3 detik); simpan tag < 10 ms.

## 9. Build dan pemaketan

- `build.rs` menyalin `libmpv-2.dll` dari root proyek ke folder output exe bila ada.
- Dev: `cargo run` (data root terdeteksi lewat `exe_dir/../..` atau `CARGO_MANIFEST_DIR`).
- Rilis: `cargo build --release`, hasil `target/release/quran-player.exe` + `libmpv-2.dll`.
  Untuk distribusi, salin keduanya ke folder `dist/` bersama `Al-Quran/` (atau jalankan
  dengan `--data <root>`). Tidak perlu installer.

## 10. Yang diserahkan ke builder

- Detail FFI (struct `mpv_event`, `mpv_event_property`, `mpv_render_param`, konstanta enum
  format/event/render param) mengikuti header `client.h` dan `render.h` dari arsip mpv-dev.
- Tata letak persis dan gaya visual widget egui (tema gelap, aksen warna).
- Penanganan detail drag seek bar, fokus keyboard egui, dan pencegahan scroll saat hotkey.
- Pemilihan fallback watchdog untuk loop bila properti ab-loop bermasalah saat runtime.
- Urutan pengerjaan dan pemecahan tugas ada di rencana implementasi (bukan di dokumen ini).
