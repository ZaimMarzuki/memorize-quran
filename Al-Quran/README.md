# Al-Quran — taruh video murottalmu di sini

Folder ini adalah tempat video Al-Quran per surah (**Bring Your Own Video**). File video
**tidak disertakan di repo ini** — semua isi folder ini diabaikan git kecuali README ini.

Cara pakai:

1. Letakkan satu file `.mp4` per surah di folder ini.
2. Nama file diawali **3 digit nomor surah** (001–114), diikuti nama apa saja, ekstensi
   `.mp4`. Contoh: `001 Surah Al Fatiha ... .mp4`, `002 Surah Al Baqara ... .mp4`.
3. Jalankan `quran-player.exe` (dari folder `dist\` hasil build, atau letakkan
   `quran-player.exe` + `libmpv-2.dll` + folder ini dalam satu folder).

Catatan:

- Aplikasi mencari folder `Al-Quran/` di folder yang sama dengan `quran-player.exe`, lalu
  folder induknya, lalu folder induk-induknya; atau tentukan manual dengan
  `quran-player.exe --data <folder-yang-berisi-Al-Quran>` / env `QURAN_DATA_DIR`.
- Format video: MP4 (H.264 + AAC). File tidak diubah aplikasi.
- File selain `.mp4` diabaikan; surah yang filenya tidak ada tampil abu-abu di daftar
  surah aplikasi.
- Tag (`tags/`) dan pengaturan (`settings.json`) dibuat otomatis di folder data root
  (folder induk yang berisi `Al-Quran/`), tidak ikut git.
