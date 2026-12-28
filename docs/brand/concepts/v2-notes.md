# Konsep Logo v2 — "Ayah Rosette" (Mawar Ayat)

Status: konsep primer untuk *Memorize Quran*. Menggantikan logo lama (`docs/brand/logo.*`), yang tetap dibiarkan utuh sebagai arsip.

## Ide & makna

**Satu ide: rosette penanda ayat (Rub el Hizb ۞) yang di tengahnya menjadi tombol Play.**

- **Rosette 8 kelopak** = bentuk penanda akhir ayat pada mushaf (Rub el Hizb, ۞). Di aplikasi ini, penanda itu adalah *tag* yang kamu jatuhkan di tiap ayat / pertengahan ayat.
- **Dua persegi tumpang tindih** (satu diputar 45°) yang membentuk rosette = dua **loop** yang saling mengunci — fitur loop segmen/rentang untuk mengulang hafalan.
- **Rongga lingkaran** di tengah = loop tanpa ujung; **segitiga play** ivory di dalamnya = video murottal yang diputar. Jadi artinya: *"setiap ayat adalah titik; tekan play dan ulangi."*
- Sudut kelopak dibulatkan (r 26) dan lembah antar-kelopak difillet halus (r 6) supaya tetap terasa seperti segel/rosette mushaf, bukan bintang geometris kaku.
- Tile & plaque memakai **superellipse (squircle)** hijau zamrud dengan glow radial di kiri-atas — tenang, premium, modern.

## Palet (4 warna inti + stop gradien)

| Peran | Hex |
|---|---|
| Emerald glow (pusat gradien tile/plaque) | `#1F6E52` |
| Emerald mid (stop 55%) | `#104B3A` |
| Emerald deep (tepi / sudut) | `#093228` |
| Gold mark (highlight → base) | `#F9D98A` → `#D99F3F` |
| Gold kicker ("MEMORIZE") | `#EBB755` |
| Ivory (play + "QURAN") | `#F6EFDC` |

Kontras: ivory `#F6EFDC` di atas emerald 5.4–12.2:1; gold kicker `#EBB755` di atas area plaque yang ditempatinya ±3.9–7.6:1 (aman untuk teks besar dengan tracking lebar).

## Tipografi

- **QURAN** — *Segoe UI Black*, 150 pt, tracking +45/1000 em, ivory `#F6EFDC`.
- **MEMORIZE** — *Segoe UI Semibold*, 56 pt, tracking +680/1000 em, gold `#EBB755` (kicker lebar yang rata kiri-kanan dengan QURAN, lebar blok ±592 px).
- Di SVG semua teks sudah di-outline (`outlineText: true`), tanpa ketergantungan font.

## Proporsi

- **Mark (ikon)** 512×512: tile squircle 480 (margin 16), ujung kelopak r 164, lubang r 70, play 86×96 (radius 6, pusat optis +5 ke kanan).
- **Lockup** 1040×360: plaque superellipse, mark di `(202,180)` skala 0.72, margin kiri/kanan ±92/82 px, blok teks mulai x=362.

## Cara pakai

- Lockup primer sudah membawa **plaque emerald sendiri** → tampil sama baik di GitHub light maupun dark, tanpa perlu varian warna terpisah. Sudut squircle transparan di PNG.
- Ikon mark juga mandiri (tile emerald + glow), jadi aman di avatar/favicon/app icon di latar apa pun. Untuk favicon pakai 32/64 px; lockup jangan lebih kecil dari ±260 px lebar.
- Mark dan lockup memakai proporsi & gradien yang sama (skala 0.72), jadi terasa satu brand.

## File yang diekspor

- `v2-ayah-rosette.svg` — lockup primer 1040×360 (teks outlined, semua vektor).
- `v2-ayah-rosette-512.png` — render lockup 512×177.
- `v2-ayah-rosette-mark.svg` — ikon mark-only 512×512.
- `v2-ayah-rosette-mark-256.png`, `-64.png`, `-32.png` — cek keterbacaan ukuran kecil (32 px masih terbaca: segel emas + play putih).
- `v2-ayah-rosette.vectorcraft` — sumber editable (2 artboard: "Mark", "Lockup").
- `v2-alt-ayah-bloom.svg`, `v2-alt-ayah-bloom-512.png` — konsep alternatif (lihat bawah).
- `v2-notes.md` — catatan ini.

## Konsep alternatif — "Ayah Bloom" (`v2-alt-*`)

Rosette 8 kelopak bundar klasik (4 kelopak kardinal + 4 diagonal, digabung dari 8 lingkaran) dengan rongga play di tengah; lebih lembut dan literal seperti penanda ayat di mushaf. Diekspor hanya sebagai ikon 512×512 (tanpa lockup). Kalah dari konsep primer karena siluetnya lebih mudah tertukar dengan ikon "bunga/gear", sedangkan rosette Rub el Hizb lebih tegas, geometris, dan menyimpan makna "dua loop".

## Eksplorasi lain (tidak diekspor)

- **Mihrab Play** — lengkung mihrab dengan play + titik lampu: enak dilihat tapi terasa generik "aplikasi Islami".
- **Rosette dua warna** — persegi diagonal ivory di atas persegi emas: terbaca seperti dua kartu bertumpuk, bukan satu segel; ditolak.
- Arah loop-panah / pin-tag timeline tidak dilanjutkan karena detailnya hilang di 32 px.

## Catatan penyempurnaan lanjutan

- Bila nanti butuh lockup **transparan tanpa plaque** (mis. di atas foto): pakai QURAN `#F6EFDC` (latar gelap) atau `#0E4636` (latar terang) + kicker gold yang digelapkan sedikit (`#B8852C`) — belum diekspor.
- Ekspor `.ico` multi-ukuran (16–256) dari PNG mark bila diperlukan untuk build Windows.
