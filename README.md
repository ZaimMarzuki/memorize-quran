# Pemutar Al-Quran

Pemutar video desktop untuk menghafal Al-Quran. Video murottal per surah diputar dari
folder `Al-Quran/`, lalu penanda (tag) bisa dipasang di detik mana pun sambil menonton —
di awal ayat maupun di tengah ayat yang panjang. Tag tersimpan otomatis per surah dan
dipakai untuk lompat ke ayat/bagian atau mengulangnya dengan mulus.

Dibuat dengan Rust (egui/eframe + OpenGL) dan libmpv.

## Kebutuhan

- Windows 10/11 x64.
- Video di folder `Al-Quran/`, satu file per surah, nama diawali nomor surah 3 digit
  (mis. `001 Surah Al Fatiha ... .mp4`). Surah tanpa file tampil abu-abu.
- `libmpv-2.dll` (lihat di bawah).

## Menyiapkan libmpv-2.dll

1. Unduh rilis `shinchiro/mpv-winbuild-cmake` tanggal **20261210**, asset
   `mpv-dev-x86_64-20261210-git-afd386480c.7z`.
2. Ekstrak dengan 7-Zip (arsip 7z; `tar` bawaan Windows tidak bisa).
3. Salin `libmpv-2.dll` ke root proyek (sebelah `Cargo.toml`). File ini tidak masuk git.
   Saat build, `build.rs` menyalinnya ke folder exe; `scripts/make-dist.ps1` menyalinnya
   ke `dist/`.

## Menjalankan dari sumber

Butuh Rust (toolchain MSVC) 1.99+.

```
cargo run
cargo run -- --data D:\folder\data
set QURAN_DATA_DIR=D:\folder\data && cargo run
```

Folder data root dicari berurutan: argumen `--data <folder>`, env `QURAN_DATA_DIR`,
folder exe, folder induk exe, folder induk-induk exe (dev: `target/debug` → root proyek),
lalu folder proyek. Root harus berisi folder `Al-Quran/`.

## Build rilis dan paket distribusi

```
cargo build --release
```

Hasil: `target/release/quran-player.exe` (plus `libmpv-2.dll` yang disalin `build.rs`).

Untuk paket distribusi:

```
powershell -ExecutionPolicy Bypass -File scripts/make-dist.ps1
```

Skrip menjalankan `cargo build --release`, membuat `dist/`, lalu menyalin
`quran-player.exe` dan `libmpv-2.dll` ke dalamnya. Letakkan `dist/` di root proyek
(sebelah `Al-Quran/`) agar `dist/quran-player.exe` menemukan data lewat folder induknya;
atau jalankan dengan `--data <root>`.

## Struktur repositori

```
<repo>/
├─ src/                     kode aplikasi (Rust, egui + libmpv)
├─ data/terjemahan/         terjemahan Kemenag per surah: NNN.json (nama file = nomor surah)
├─ tests/                   tes integrasi libmpv
├─ scripts/make-dist.ps1    pembuat paket dist/
├─ build.rs                 menyalin libmpv-2.dll + membuat tabel embed terjemahan
└─ Cargo.toml
```

## Struktur data

```
<root>/
├─ Al-Quran/        video per surah (tidak diubah aplikasi)
├─ tags/NNN.json    tag + posisi terakhir per surah (dibuat otomatis)
└─ settings.json    volume, mute, speed, last_surah, theme (dibuat otomatis)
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

- `start` dalam detik (dibulatkan 3 desimal); `ayah` hanya label — beberapa tag boleh
  memakai nomor ayat yang sama (mis. awal dan tengah ayat); `note` opsional, maks. 40
  karakter.
- Batas akhir segmen sebuah tag = waktu mulai tag berikutnya; tag terakhir sampai akhir
  video.
- `last_position` disimpan saat jeda, ganti surah, dan saat aplikasi ditutup. Saat surah
  dibuka, video mulai dari `last_position` bila nilainya ≥ 1 detik dan < durasi − 1;
  selain itu (termasuk posisi di detik terakhir atau melebihi durasi video) mulai dari 0.
- File tag yang rusak tidak membuat aplikasi crash: panel tag menampilkan peringatan dan
  daftar mulai kosong; saat penyimpanan pertama berhasil, file lama dicadangkan ke
  `NNN.json.bak` lalu ditimpa, dan peringatan hilang.

Contoh `settings.json`:

```json
{
  "volume": 100.0,
  "mute": false,
  "speed": 1.0,
  "last_surah": 1,
  "theme": "dark"
}
```

Saat aplikasi dibuka, surah terakhir (`last_surah`) dimuat dalam keadaan jeda di
`last_position`-nya.

### Tema

Pilihan tema ada di daftar `Tema` pada baris kontrol (di bawah seek bar, setelah tombol
`?`). Tema langsung berganti saat dipilih dan tersimpan di `settings.json` lewat field
`theme`:

- **Gelap** (`"dark"`, bawaan) — tampilan gelap standar.
- **Terang** (`"light"`) — tampilan terang standar.
- **Hijau** (`"green"`) — tampilan terang bernuansa hijau muda.
- **Biru** (`"blue"`) — tampilan terang bernuansa biru muda.

File `settings.json` lama yang belum punya `"theme"` tetap dimuat dan memakai tema
Gelap.

### Terjemahan

Terjemahan Al-Quran berbahasa Indonesia (Kementerian Agama RI) tertanam di dalam
aplikasi dan tampil di panel tepat di bawah video, di atas baris tombol putar (`Tag <` /
`Tag >`), untuk ayat dari tag yang sedang aktif.

- Sumber: Kementerian Agama RI melalui QuranEnc, edisi `indonesian_affairs` v1.0.1
  ("Indonesian Translation - Ministry of Religious Affairs").
- Data diambil dari quran-json (<https://quran-json.risanb.com/>, terjemahan `id-affairs`)
  dan disimpan per surah di `data/terjemahan/NNN.json`: nama file = nomor surah, satu
  objek bab (`{"id":N,"verses":[...]}`) per file, apa adanya dari sumbernya.
- Saat build, `build.rs` membuat tabel `CHAPTER_FILES` di folder `OUT_DIR` yang
  memasangkan nomor surah (diambil dari nama file) dengan isi `data/terjemahan/NNN.json`
  lewat `include_bytes!`; tabel itu di-`include!` oleh `src/translation.rs`. Build gagal
  bila ada file yang hilang. Terjemahan ikut masuk ke exe, jadi tidak perlu disalin ke
  folder data.
- Setiap surah divalidasi saat dimuat: `id` bab harus sama dengan nomor surah (nama file),
  id ayat harus berurutan `1..=n`, dan jumlah ayat harus sama dengan tabel surah. Surah
  yang gagal validasi tidak ditampilkan sama sekali (panel menampilkan petunjuk biasa),
  sehingga isi file tidak bisa tertukar dengan surah lain.
- Panel menampilkan `Terjemahan · Ayat N`, teks terjemahan ayat aktif, dan baris kredit
  `Terjemahan: Kemenag RI · QuranEnc v1.0.1` di kanan judul. Teks terjemahan tidak
  diubah; ayat panjang bisa digulir di dalam panel.
- Ayat yang punya catatan kaki ditandai penanda angka di teksnya (mis. `1)`); klik teks
  terjemahan untuk membuka/menutup `Catatan kaki: …` di bawahnya.
- Lisensi: QuranEnc mengizinkan penyebaran ulang terjemahan apa adanya selama sumber dan
  versinya dicantumkan; karena itu teks terjemahan tidak boleh diubah dan baris kredit di
  panel harus tetap tampil.

## Cara pakai

- Klik surah di panel kiri untuk membuka dan memutar (mulai dari `last_position`). Surah
  yang punya tag menampilkan penanda `• N tag`.
- Tekan `T` saat awal ayat dimulai; tekan `Shift+T` untuk menandai bagian lain di ayat
  yang sama (mis. tengah ayat). Tag langsung tersimpan.
- Klik baris tag, tombol `Tag <`/`Tag >`, atau `↑`/`↓` untuk lompat.
- Penanda tag di seek bar bisa diklik-lalu-digeser ke kiri/kanan untuk mengatur waktu
  mulainya (tahan `Shift` saat menggeser untuk gerakan halus 0,1×). Klik penanda tanpa
  menggeser = lompat ke tag itu sekaligus memilihnya. Tag terpilih juga bisa digeser
  dengan `Alt+←`/`Alt+→` per 50 ms (`Alt+Shift+←`/`Alt+Shift+→` per 10 ms). Perubahan
  langsung disimpan; loop yang aktif ikut menyesuaikan.
- Tombol `Edit` / `Hapus` di baris tag untuk mengubah catatan, nomor ayat, waktu mulai,
  atau menghapus tag (dengan konfirmasi).
- Ketik di kolom teks (cari, catatan, form) tidak memicu hotkey.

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
- **Segmen ini** — mengulang dari tag aktif sampai tag berikutnya (atau akhir video).
  Saat lompat ke tag lain, loop mengikuti tag itu. Hotkey `L` menyalakan/mematikan mode
  ini.
- **Rentang** — mengulang dari tag `dari` sampai sebelum tag `sampai`, atau sampai
  `Akhir video` (mis. satu ayat penuh, beberapa ayat, setengah ayat, atau antar dua tag).
  Seek/lompat ke luar rentang mematikan loop.
- Pilihan ulangan `∞`, `1×`, `3×`, `5×`, `10×`: **`N×` berarti bagian itu diputar penuh
  N kali, lalu putaran lanjut normal melewati batas akhir**; mode loop otomatis kembali
  ke `Mati` dengan pesan `Loop selesai (N×)`, mis. `Loop selesai (3×)`. Indikator di
  dekat timeline memakai bentuk yang sama, mis. `Loop: #2 -> #3 3×`.

### Layar penuh

`F`, `F11`, atau tombol `Layar penuh` membuat jendela tanpa bingkai selebar monitor
utama (menutupi taskbar) dan menyembunyikan panel kiri/kanan; `Esc` mengembalikan
bingkai, posisi, ukuran, dan panel seperti sebelumnya. Ini emulasi borderless
(`Decorations(false)` + `AlwaysOnTop` + ukuran monitor), bukan mode fullscreen OS,
karena `ViewportCommand::Fullscreen` pada eframe/winit 0.38.1 berhenti menampilkan
frame di mesin target. Pada susunan banyak monitor, layar penuh mengisi monitor utama.

## Tes

```
cargo test
```

Unit test untuk tags, surahs, paths, settings, theme, looping, timefmt, translation, dan
tes integrasi libmpv (butuh `libmpv-2.dll` dan video 001 di `Al-Quran/`).
