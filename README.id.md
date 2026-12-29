<p align="center">
  <img src="docs/brand/logo.svg" width="144" height="144" alt="Logo Memorize Quran: mushaf terbuka dengan tombol play dan panah loop">
</p>

<h1 align="center">Memorize Quran</h1>

<p align="center">
  <a href="README.md">English</a> · <b>Bahasa Indonesia</b>
</p>

<p align="center">
  <b>Pemutar video Al-Quran untuk menghafal — ditulis dari nol dengan Rust di sisi aplikasi (egui + OpenGL) dan libmpv sebagai mesin putar.</b><br>
  Tandai ayat di detik mana pun sambil menonton, lompat, loop setengah ayat atau rentang antar tag,<br>
  baca terjemahan Indonesia dan Inggris, pilih bahasa antarmuka serta tema — native, offline, dan cepat. Tanpa Electron, tanpa web view.
</p>

<p align="center">
  <img alt="Rust 1.99+" src="https://img.shields.io/badge/Rust-1.99%2B-b7410e?style=flat-square&logo=rust">
  <img alt="Windows 10/11 x64" src="https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-2f7bf5?style=flat-square&logo=windows">
  <img alt="UI: egui 0.38" src="https://img.shields.io/badge/UI-egui%200.38-16a34a?style=flat-square">
  <img alt="Playback: libmpv" src="https://img.shields.io/badge/playback-libmpv-6913d6?style=flat-square">
  <img alt="Tes: 121 lulus" src="https://img.shields.io/badge/tes-121%20lulus-2ea44f?style=flat-square">
</p>

<p align="center">
  <a href="#fitur">Fitur</a> ·
  <a href="#terjemahan">Terjemahan</a> ·
  <a href="#tema">Tema</a> ·
  <a href="#cara-pakai">Cara pakai</a> ·
  <a href="#hotkey">Hotkey</a> ·
  <a href="#loop">Loop</a> ·
  <a href="#layar-penuh">Layar penuh</a> ·
  <a href="#tag--data">Tag &amp; data</a> ·
  <a href="#menjalankan-dari-sumber">Menjalankan</a> ·
  <a href="#kredit--lisensi">Kredit</a>
</p>

<br>

<p align="center">
  <img src="docs/images/screenshot.jpg" alt="Memorize Quran memutar surah Al-Fatihah ayat 2: empat tag di seek bar, daftar tag di panel kanan, dan panel terjemahan di bawah video" width="100%">
  <br>
  <sub>Al-Fatihah ayat 2 — empat tag di seek bar, daftar tag di kanan, terjemahan di bawah video.</sub>
</p>

> [!NOTE]
> **Bring Your Own Videos.** Repo ini tidak menyertakan file video maupun `libmpv-2.dll`.
> Pakai koleksi murottalmu sendiri: taruh video di folder `Al-Quran/` di sebelah `.exe`
> (lihat [Bring Your Own Videos](#bring-your-own-videos)).

<table>
  <tr>
    <td width="25%" valign="top">
      <h3>🏷️ Tag di detik mana pun</h3>
      Pasang penanda di awal ayat atau di tengah ayat yang panjang, lengkap dengan catatan opsional. Geser penanda di timeline untuk fine-tuning per milidetik.
    </td>
    <td width="25%" valign="top">
      <h3>🔁 Loop yang paham tag</h3>
      Ulangi satu segmen (satu ayat penuh atau setengah ayat) atau rentang antar dua tag. Mulus, tanpa jeda, dengan hitungan ∞ / 1× / 3× / 5× / 10×.
    </td>
    <td width="25%" valign="top">
      <h3>📖 Terjemahan Indonesia &amp; Inggris</h3>
      Terjemahan ayat yang sedang aktif tampil tepat di bawah video — pilih bahasa Indonesia atau Inggris lewat daftar di panel. Ayat bercatatan kaki bisa diklik untuk membuka catatannya.
    </td>
    <td width="25%" valign="top">
      <h3>⚡ Native dan cepat</h3>
      Rust + egui + OpenGL, video lewat libmpv dengan decode hardware. Offline sepenuhnya; semua tag dan pengaturan tersimpan lokal.
    </td>
  </tr>
</table>

<br>

## Fitur

- **Video per surah** — daftar 114 surah dengan pencarian, jumlah ayat, dan penanda `• N tag` untuk surah yang sudah punya tag. Surah tanpa file tampil abu-abu.
- **Tag bebas** — satu tag = nomor ayat + waktu mulai + catatan opsional (maks. 40 karakter). Beberapa tag boleh memakai nomor ayat yang sama (mis. awal dan tengah ayat panjang). Tersimpan otomatis ke `tags/NNN.json` setiap perubahan.
- **Lompat akurat** — klik baris tag, tombol `Tag <` / `Tag >`, atau `↑`/`↓`. Seek selalu ke waktu yang ditandai (exact), bukan ke keyframe terdekat.
- **Geser penanda di seek bar** — atur waktu mulai tag dengan menggeser penandanya; tahan `Shift` untuk gerakan halus 0,1×, atau pakai `Alt+←`/`Alt+→` per 50 ms (`Alt+Shift` per 10 ms).
- **Loop** — `Segmen ini` (mengikuti tag aktif), `Rentang` antar dua tag atau sampai `Akhir video`, jumlah ulangan ∞/1×/3×/5×/10×, hotkey `L`.
- **Terjemahan** — Indonesia (Kemenag RI, QuranEnc v1.0.1) dan Inggris (Noor International Center, QuranEnc v1.1.2); pilih bahasa lewat daftar di panel, pilihan tersimpan di `settings.json`. Tertanam per surah di dalam exe.
- **4 tema** — Gelap, Terang, Hijau (hijau muda), Biru (biru muda); dipilih di dialog **Pengaturan** dan tersimpan di `settings.json`.
- **Bahasa antarmuka** — Indonesia (bawaan) dan English; diganti kapan saja lewat dialog **Pengaturan** dan langsung berlaku tanpa restart. Seluruh teks UI — panel, tombol, tooltip, jendela hotkey, toast, hingga pesan kesalahan/validasi — mengikuti bahasa antarmuka; pilihan tersimpan di `settings.json` (`ui_lang`).
- **Kontrol lengkap** — play/pause, seek bar dengan penanda tag, kecepatan 0,5×–2×, volume, bisu, layar penuh tanpa bingkai, replay saat video selesai, lanjut dari posisi terakhir.
- **Tahan banting** — penyimpanan atomik, pemulihan file tag rusak (`.bak`), dan layar error yang jelas bila `libmpv-2.dll` atau folder video tidak ditemukan.

## Terjemahan

Terjemahan Al-Quran berbahasa **Indonesia** dan **English** tertanam di dalam aplikasi dan tampil di panel tepat di bawah video, di atas baris tombol putar (`Tag <` / `Tag >`), untuk ayat dari tag yang sedang aktif.

- **Indonesia** — Kementerian Agama RI melalui QuranEnc, edisi `indonesian_affairs` v1.0.1 ("Indonesian Translation - Ministry of Religious Affairs"); data diambil dari quran-json (<https://quran-json.risanb.com/>, terjemahan `id-affairs`). Baris kredit: `Terjemahan: Kemenag RI · QuranEnc v1.0.1`.
- **English** — Noor International Center melalui QuranEnc, edisi `english_saheeh` v1.1.2 ("English Translation - Noor International Center"). Teks ditampilkan apa adanya dari sumbernya, termasuk nomor ayat di awal (`(n)`) dan penanda catatan kaki seperti `[2]`. Baris kredit: `Translation: Noor International Center · QuranEnc v1.1.2`.

Pilihan bahasa ada di daftar (`ComboBox`) di ujung kanan baris judul panel, dengan baris kredit bahasa yang aktif di sebelah kirinya. Pilihan langsung berlaku dan tersimpan di `settings.json` lewat field `translation_lang` (mis. `"id"` atau `"en"`), jadi bahasa yang terakhir dipilih menjadi bawaan saat aplikasi dibuka lagi. Bila `translation_lang` berisi kode yang tidak dikenal, aplikasi memakai bahasa pertama di `languages.json` dan membetulkan nilai tersimpannya.

Bahasa terjemahan ini terpisah dari bahasa antarmuka aplikasi (lihat [Bahasa antarmuka](#bahasa-antarmuka)): mengganti bahasa antarmuka tidak mengubah bahasa terjemahan di panel, dan sebaliknya.

### Format data

- `data/terjemahan/languages.json` — daftar bahasa yang tersedia, berurutan sesuai urutan di daftar pilihan; entri pertama adalah bahasa bawaan. Tiap entri berisi `code`, `label`, dan `attribution`:

```json
[
  {
    "code": "id",
    "label": "Indonesia",
    "attribution": "Terjemahan: Kemenag RI · QuranEnc v1.0.1"
  },
  {
    "code": "en",
    "label": "English",
    "attribution": "Translation: Noor International Center · QuranEnc v1.1.2"
  }
]
```

- `data/terjemahan/<kode>/NNN.json` — satu file per surah per bahasa: nama file = nomor surah, satu objek bab (`{"id":N,"verses":[...]}`) per file, apa adanya dari sumbernya.
- Saat build, `build.rs` membaca `languages.json` lalu membuat tabel `EMBEDDED_LANGUAGES` di folder `OUT_DIR` yang memasangkan tiap bahasa (kode, label, attribution) dengan nomor surah (diambil dari nama file) dan isi `data/terjemahan/<kode>/NNN.json` lewat `include_bytes!`; tabel itu di-`include!` oleh `src/translation.rs`. Terjemahan ikut masuk ke exe, jadi tidak perlu disalin ke folder data.
- Setiap surah divalidasi saat dimuat untuk setiap bahasa: `id` bab harus sama dengan nomor surah (nama file), id ayat harus berurutan `1..=n`, dan jumlah ayat harus sama dengan tabel surah. Surah yang gagal validasi tidak ditampilkan sama sekali untuk bahasa itu saja (panel menampilkan petunjuk biasa), sehingga isi file tidak bisa tertukar dengan surah atau bahasa lain.
- Panel menampilkan `Terjemahan · Ayat N`, teks terjemahan ayat aktif dalam bahasa terpilih, daftar pilihan bahasa, dan baris kredit bahasa itu di baris judul. Teks terjemahan tidak diubah; ayat panjang bisa digulir di dalam panel.
- Ayat yang punya catatan kaki ditandai penanda angka di teksnya (mis. `1)`); klik teks terjemahan untuk membuka/menutup `Catatan kaki: …` di bawahnya. Mengganti bahasa menutup catatan kaki yang sedang terbuka.
- Lisensi: QuranEnc mengizinkan penyebaran ulang terjemahan apa adanya selama sumber dan versinya dicantumkan; karena itu teks terjemahan tidak boleh diubah dan baris kredit di panel harus tetap tampil.

### Menambah bahasa

1. Buat folder `data/terjemahan/<kode>/` lalu isi `001.json` … `114.json` (satu objek bab per surah, format sama seperti di atas).
2. Tambahkan entri `{"code": "<kode>", "label": "<nama bahasa>", "attribution": "<baris kredit>"}` ke `data/terjemahan/languages.json`. Urutan entri = urutan di daftar pilihan; entri pertama = bahasa bawaan.
3. Build ulang. Build gagal dengan pesan yang jelas bila `languages.json` kosong atau tidak valid, ada `code` ganda, atau ada file surah yang hilang; validasi per surah tetap berlaku untuk bahasa baru.

## Tema

Tema dipilih di dialog **Pengaturan**, yang dibuka lewat tombol `Pengaturan` di baris kontrol (di bawah seek bar, di antara `Layar penuh` dan `?`). Dialog ini berisi **Bahasa antarmuka** dan **Tema**. Tema langsung berganti saat dipilih dan tersimpan di `settings.json` lewat field `theme`:

- **Gelap** (`"dark"`, bawaan) — tampilan gelap standar.
- **Terang** (`"light"`) — tampilan terang standar.
- **Hijau** (`"green"`) — tampilan terang bernuansa hijau muda.
- **Biru** (`"blue"`) — tampilan terang bernuansa biru muda.

File `settings.json` lama yang belum punya `"theme"` tetap dimuat dan memakai tema Gelap.

<p align="center">
  <img src="docs/images/theme-dark.jpg" width="49%" alt="Tema Gelap">
  <img src="docs/images/theme-light.jpg" width="49%" alt="Tema Terang">
  <br>
  <img src="docs/images/theme-green.jpg" width="49%" alt="Tema Hijau">
  <img src="docs/images/theme-blue.jpg" width="49%" alt="Tema Biru">
</p>

### Bahasa antarmuka

Dialog **Pengaturan** juga berisi pilihan bahasa antarmuka: **Indonesia** (bawaan) dan **English**. Begitu bahasa diganti, seluruh teks antarmuka langsung berganti tanpa restart — label panel, tombol, tooltip, jendela bantuan hotkey, dialog, toast, dan pesan kesalahan/validasi (termasuk nama tema, mis. Gelap/Terang ↔ Dark/Light). Pilihan tersimpan di `settings.json` lewat field `ui_lang` (`"id"` atau `"en"`); file lama tanpa field itu dimuat sebagai `"id"`. Kode yang tidak dikenal jatuh kembali ke Indonesia dan nilai tersimpannya dibetulkan.

Yang tidak ikut diterjemahkan: nama surah, isi terjemahan beserta baris kreditnya, nama asli bahasa di daftar pilihan (`Indonesia`, `English`), dan merek `Pemutar Al-Quran` (judul jendela serta layar error/petunjuk).

<p align="center">
  <img src="docs/images/ui-english.jpg" width="88%" alt="Antarmuka bahasa Inggris dengan dialog Settings: Interface language English dan Theme Dark; panel terjemahan di bawah tetap memakai bahasa terjemahan yang dipilih (Indonesia)">
  <br>
  <sub>Antarmuka bahasa Inggris dengan dialog <b>Settings</b> — bahasa terjemahan di panel bawah tetap terpisah (di sini masih Indonesia).</sub>
</p>

Menambah bahasa antarmuka baru cukup dengan satu `const Strings` baru di `src/i18n.rs` (kompilator memastikan semua field teks terisi) lalu satu entri di `LANGUAGES` (`code`, nama asli, `&Strings`); entri pertama adalah bahasa bawaan. Semua teks UI diambil dari `Strings` bahasa aktif, jadi tidak ada teks UI yang perlu diubah di tempat lain.

## Cara pakai

- Klik surah di panel kiri untuk membuka dan memutar (mulai dari `last_position`). Surah yang punya tag menampilkan penanda `• N tag`.
- Tekan `T` saat awal ayat dimulai; tekan `Shift+T` untuk menandai bagian lain di ayat yang sama (mis. tengah ayat). Tag langsung tersimpan.
- Klik baris tag, tombol `Tag <`/`Tag >`, atau `↑`/`↓` untuk lompat.
- Penanda tag di seek bar bisa diklik-lalu-digeser ke kiri/kanan untuk mengatur waktu mulainya (tahan `Shift` saat menggeser untuk gerakan halus 0,1×). Klik penanda tanpa menggeser = lompat ke tag itu sekaligus memilihnya. Tag terpilih juga bisa digeser dengan `Alt+←`/`Alt+→` per 50 ms (`Alt+Shift+←`/`Alt+Shift+→` per 10 ms). Perubahan langsung disimpan; loop yang aktif ikut menyesuaikan.
- Tombol `Edit` / `Hapus` di baris tag untuk mengubah catatan, nomor ayat, waktu mulai, atau menghapus tag (dengan konfirmasi).
- Tombol `Pengaturan` di baris kontrol membuka dialog pengaturan untuk mengganti bahasa antarmuka (Indonesia/English) dan tema; `Esc` atau tombol `Tutup`/`Close` menutupnya, dan selama dialog terbuka hotkey lain tidak aktif.
- Tombol `?` di baris kontrol membuka daftar hotkey; mengetik di kolom teks (cari, catatan, form) tidak memicu hotkey.

### Hotkey

| Tombol | Aksi |
|---|---|
| Space | putar / jeda (saat video selesai: putar ulang dari awal) |
| ← / → | mundur / maju 5 detik |
| Shift+← / Shift+→ | mundur / maju 1 detik |
| Alt+← / Alt+→ | geser waktu mulai tag terpilih 50 ms ke kiri / kanan |
| Alt+Shift+← / Alt+Shift+→ | geser halus waktu mulai tag terpilih 10 ms ke kiri / kanan |
| , / . | frame mundur / maju (jeda dulu) |
| ↑ / ↓ | tag sebelumnya / berikutnya |
| T | tandai ayat berikutnya di posisi sekarang |
| Shift+T | tandai bagian lain ayat ini (nomor ayat sama) |
| L | loop segmen tag aktif (nyala / mati) |
| Delete / Backspace | hapus tag terpilih (dengan konfirmasi) |
| F / F11 | layar penuh |
| Esc | keluar layar penuh / tutup dialog |
| M | bisu / suara |
| [ / ] | kecepatan turun / naik |
| ? | daftar hotkey (bisa juga lewat tombol `?` di baris kontrol) |

### Loop

Panel `Loop:` di bawah kontrol:

- **Mati** — loop nonaktif.
- **Segmen ini** — mengulang dari tag aktif sampai tag berikutnya (atau akhir video). Saat lompat ke tag lain, loop mengikuti tag itu. Hotkey `L` menyalakan/mematikan mode ini.
- **Rentang** — mengulang dari tag `dari` sampai sebelum tag `sampai`, atau sampai `Akhir video` (mis. satu ayat penuh, beberapa ayat, setengah ayat, atau antar dua tag). Seek/lompat ke luar rentang mematikan loop.
- Pilihan ulangan `∞`, `1×`, `3×`, `5×`, `10×`: **`N×` berarti bagian itu diputar penuh N kali, lalu putaran lanjut normal melewati batas akhir**; mode loop otomatis kembali ke `Mati` dengan pesan `Loop selesai (N×)`, mis. `Loop selesai (3×)`. Indikator di dekat timeline memakai bentuk yang sama, mis. `Loop: #2 -> #3 3×`.

### Layar penuh

`F`, `F11`, atau tombol `Layar penuh` membuat jendela tanpa bingkai selebar monitor utama (menutupi taskbar) dan menyembunyikan panel kiri/kanan; `Esc` mengembalikan bingkai, posisi, ukuran, dan panel seperti sebelumnya. Ini emulasi borderless (`Decorations(false)` + `AlwaysOnTop` + ukuran monitor), bukan mode fullscreen OS, karena `ViewportCommand::Fullscreen` pada eframe/winit 0.38.1 berhenti menampilkan frame di mesin target. Pada susunan banyak monitor, layar penuh mengisi monitor utama.

## Tag & data

Struktur data di folder data root:

```
<root>/
├─ Al-Quran/        video per surah (tidak diubah aplikasi)
├─ tags/NNN.json    tag + posisi terakhir per surah (dibuat otomatis)
└─ settings.json    volume, mute, speed, last_surah, theme, translation_lang, ui_lang (dibuat otomatis)
```

Contoh `tags/002.json`:

```json
{
  "version": 1,
  "surah": 2,
  "video_file": "002 Surah Al Baqara with Tajweed by Mishary Al Afasy (iRecite).mp4",
  "last_position": 123.4,
  "next_id": 4,
  "tags": [
    { "id": 1, "ayah": 1, "start": 12.345, "note": null },
    { "id": 2, "ayah": 2, "start": 64.8, "note": null },
    { "id": 3, "ayah": 2, "start": 85.1, "note": "tengah" }
  ]
}
```

- `start` dalam detik (dibulatkan 3 desimal); `ayah` hanya label — beberapa tag boleh memakai nomor ayat yang sama (mis. awal dan tengah ayat); `note` opsional, maks. 40 karakter.
- Batas akhir segmen sebuah tag = waktu mulai tag berikutnya; tag terakhir sampai akhir video.
- `last_position` disimpan saat jeda, ganti surah, dan saat aplikasi ditutup. Saat surah dibuka, video mulai dari `last_position` bila nilainya ≥ 1 detik dan < durasi − 1; selain itu (termasuk posisi di detik terakhir atau melebihi durasi video) mulai dari 0.
- File tag yang rusak tidak membuat aplikasi crash: panel tag menampilkan peringatan dan daftar mulai kosong; saat penyimpanan pertama berhasil, file lama dicadangkan ke `NNN.json.bak` lalu ditimpa, dan peringatan hilang.

Contoh `settings.json`:

```json
{
  "volume": 100.0,
  "mute": false,
  "speed": 1.0,
  "last_surah": 1,
  "theme": "dark",
  "translation_lang": "id",
  "ui_lang": "id"
}
```

Saat aplikasi dibuka, surah terakhir (`last_surah`) dimuat dalam keadaan jeda di `last_position`-nya.

## Menjalankan dari sumber

### Kebutuhan

- Windows 10/11 x64.
- Rust (toolchain MSVC) 1.99+ (hanya bila ingin build dari sumber).
- Video murottal milikmu sendiri di folder `Al-Quran/` — **tidak disertakan di repo**, lihat [Bring Your Own Videos](#bring-your-own-videos).
- `libmpv-2.dll` (lihat di bawah; juga tidak disertakan di repo).

### Bring Your Own Videos

Repo ini hanya berisi kode aplikasi dan terjemahan; **file video tidak ikut**. Pakai video
murottal pilihanmu sendiri: siapkan satu folder, taruh `quran-player.exe`, `libmpv-2.dll`,
dan folder `Al-Quran/` berisi video di dalamnya:

```
D:\Quran\
├─ quran-player.exe        ← dari dist\ (atau hasil cargo build --release)
├─ libmpv-2.dll            ← disalin ke sini juga
├─ Al-Quran\               ← taruh videomu di sini (tidak diubah aplikasi)
│  ├─ 001 Surah Al Fatiha ... .mp4
│  ├─ 002 Surah Al Baqara ... .mp4
│  └─ …
└─ tags\ , settings.json   ← dibuat otomatis di folder ini
```

- **Penamaan file**: diawali 3 digit nomor surah (001–114), diikuti nama apa saja, ekstensi
  `.mp4` — mis. `001 Surah Al Fatiha with Tajweed by Mishary Al Afasy (iRecite).mp4`.
  File lain di folder diabaikan; surah yang filenya tidak ada tampil abu-abu di daftar surah.
- **Format**: MP4 (H.264 + AAC). File tidak diubah aplikasi.
- **Pencarian folder data**: `quran-player.exe` mencari folder `Al-Quran/` di folder
  dirinya sendiri, lalu folder induknya, lalu folder induk-induknya; yang pertama
  ditemukan menjadi data root (tempat `tags/` dan `settings.json` dibuat). Bisa juga
  ditentukan manual lewat `--data <folder>` atau env `QURAN_DATA_DIR`.
- Semua isi `Al-Quran/` diabaikan git; hanya `Al-Quran/README.md` yang dilacak.

### Menyiapkan libmpv-2.dll

1. Unduh rilis `shinchiro/mpv-winbuild-cmake` tanggal **20261210**, asset `mpv-dev-x86_64-20261210-git-afd386480c.7z`.
2. Ekstrak dengan 7-Zip (arsip 7z; `tar` bawaan Windows tidak bisa).
3. Salin `libmpv-2.dll` ke root proyek (sebelah `Cargo.toml`). File ini tidak masuk git. Saat build, `build.rs` menyalinnya ke folder exe; `scripts/make-dist.ps1` menyalinnya ke `dist/`.

### Menjalankan

```
cargo run
cargo run -- --data D:\folder\data
set QURAN_DATA_DIR=D:\folder\data && cargo run
```

Folder data root dicari berurutan: argumen `--data <folder>`, env `QURAN_DATA_DIR`, folder exe, folder induk exe, folder induk-induk exe (dev: `target/debug` → root proyek), lalu folder proyek. Root harus berisi folder `Al-Quran/`.

### Build rilis dan paket distribusi

```
cargo build --release
```

Hasil: `target/release/quran-player.exe` (plus `libmpv-2.dll` yang disalin `build.rs`).

Untuk paket distribusi:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\make-dist.ps1
```

Skrip menjalankan `cargo build --release`, membuat `dist/`, lalu menyalin `quran-player.exe` dan `libmpv-2.dll` ke dalamnya. Letakkan `dist/` di root proyek (sebelah `Al-Quran/`) agar `dist/quran-player.exe` menemukan data lewat folder induknya; atau jalankan dengan `--data <root>`.

## Struktur repositori

```
<repo>/
├─ src/                     kode aplikasi (Rust, egui + libmpv)
├─ data/terjemahan/         languages.json + <kode>/NNN.json (terjemahan per bahasa & surah)
├─ Al-Quran/README.md       petunjuk Bring Your Own Videos (isinya tidak dilacak git)
├─ tests/                   tes integrasi libmpv
├─ scripts/make-dist.ps1    pembuat paket dist/
├─ docs/                    desain, rencana, ikon, gambar README
├─ build.rs                 menyalin libmpv-2.dll + membuat tabel embed terjemahan
└─ Cargo.toml
```

## Tes

```
cargo test
```

121 tes otomatis: 113 unit test (tags, surahs, paths, settings, theme, looping, timefmt, translation, render, player, i18n, app) dan 8 tes integrasi libmpv (butuh `libmpv-2.dll` dan video 001 di `Al-Quran/`).

## Kredit & lisensi

- **Terjemahan Indonesia**: Kementerian Agama RI melalui QuranEnc, edisi `indonesian_affairs` v1.0.1; data diambil dari quran-json (<https://quran-json.risanb.com/>). Disebarkan ulang apa adanya sesuai ketentuan QuranEnc (tanpa mengubah teks, dengan kredit dan versi).
- **Terjemahan Inggris**: Noor International Center melalui QuranEnc, edisi `english_saheeh` v1.1.2. Disebarkan ulang apa adanya sesuai ketentuan QuranEnc (tanpa mengubah teks, dengan kredit dan versi).
- **Mesin putar**: [mpv/libmpv](https://mpv.io/). `libmpv-2.dll` tidak disertakan di repo; unduh sendiri sesuai bagian di atas.
- **UI & render**: [egui/eframe](https://github.com/emilk/egui) (MIT/Apache-2.0) dan [glow](https://github.com/grovesNL/glow).
- **Video murottal**: tidak disertakan di repo; letakkan file milikmu sendiri di `Al-Quran/`.
