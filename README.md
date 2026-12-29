<p align="center">
  <img src="docs/brand/logo.svg" width="144" height="144" alt="Memorize Quran logo: an open mushaf with a play button and loop arrows">
</p>

<h1 align="center">Memorize Quran</h1>

<p align="center">
  <a href="README.md"><b>English</b></a> · <a href="README.id.md">Bahasa Indonesia</a>
</p>

<p align="center">
  <b>A fast Quran memorization video player — written from scratch in Rust (egui + OpenGL) with libmpv as the playback engine.</b><br>
  Tag ayahs at any second while you watch, jump straight to them, loop half an ayah or a range between tags,<br>
  read the Indonesian and English translation, pick your UI language and theme — native, offline, and fast. No Electron, no web view.
</p>

<p align="center">
  <img alt="Rust 1.99+" src="https://img.shields.io/badge/Rust-1.99%2B-b7410e?style=flat-square&logo=rust">
  <img alt="Windows 10/11 x64" src="https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-2f7bf5?style=flat-square&logo=windows">
  <img alt="UI: egui 0.38" src="https://img.shields.io/badge/UI-egui%200.38-16a34a?style=flat-square">
  <img alt="Playback: libmpv" src="https://img.shields.io/badge/playback-libmpv-6913d6?style=flat-square">
  <img alt="Tests: 121 passing" src="https://img.shields.io/badge/tests-121%20passing-2ea44f?style=flat-square">
</p>

<p align="center">
  <a href="#features">Features</a> ·
  <a href="#translation">Translation</a> ·
  <a href="#themes">Themes</a> ·
  <a href="#usage">Usage</a> ·
  <a href="#hotkeys">Hotkeys</a> ·
  <a href="#loop">Loop</a> ·
  <a href="#fullscreen">Fullscreen</a> ·
  <a href="#tags--data">Tags &amp; data</a> ·
  <a href="#running-from-source">Run from source</a> ·
  <a href="#credits--licence">Credits</a>
</p>

<br>

<p align="center">
  <img src="docs/images/screenshot.jpg" alt="Memorize Quran playing Surah Al-Fatihah, ayah 2: four tags on the seek bar, the tag list in the right panel, and the translation panel under the video" width="100%">
  <br>
  <sub>Al-Fatihah, ayah 2 — four tags on the seek bar, the tag list on the right, the translation under the video.</sub>
</p>

> [!NOTE]
> **Bring Your Own Videos.** This repo includes neither video files nor `libmpv-2.dll`.
> Use your own recitation collection: put the videos in an `Al-Quran/` folder next to the `.exe`
> (see [Bring Your Own Videos](#bring-your-own-videos)).

<table>
  <tr>
    <td width="25%" valign="top">
      <h3>🏷️ Tag at any second</h3>
      Place markers at the start of an ayah or in the middle of a long one, with an optional note. Drag markers on the timeline for millisecond fine-tuning.
    </td>
    <td width="25%" valign="top">
      <h3>🔁 Loops that understand tags</h3>
      Repeat a segment (a whole ayah or half of one) or a range between two tags. Seamless, with ∞ / 1× / 3× / 5× / 10× counts.
    </td>
    <td width="25%" valign="top">
      <h3>📖 Indonesian &amp; English translation</h3>
      The active ayah's translation sits right under the video — switch languages from the panel dropdown. Verses with footnotes open them on click.
    </td>
    <td width="25%" valign="top">
      <h3>⚡ Native and fast</h3>
      Rust + egui + OpenGL, playback via libmpv with hardware decoding. Fully offline; every tag and setting stays on your machine.
    </td>
  </tr>
</table>

<br>

## Features

- **One video per surah** — a list of all 114 surahs with search, ayah counts, and a `• N tags` marker on surahs that already have tags. Surahs without a video file are shown greyed out.
- **Free-form tags** — a tag is an ayah number + start time + optional note (max. 40 characters). Several tags may share the same ayah number (e.g. the start and the middle of a long ayah). Saved automatically to `tags/NNN.json` on every change.
- **Exact jumps** — click a tag row, the `Tag <` / `Tag >` buttons, or `↑`/`↓`. Seeking always lands on the exact tagged time, not the nearest keyframe.
- **Drag markers on the seek bar** — adjust a tag's start time by dragging its marker; hold `Shift` for 0.1× fine motion, or use `Alt+←`/`Alt+→` for 50 ms steps (`Alt+Shift` for 10 ms).
- **Loop** — `This segment` (follows the active tag), `Range` between two tags or up to `End of video`, repeat counts ∞/1×/3×/5×/10×, hotkey `L`.
- **Translation** — Indonesian (Kemenag RI, QuranEnc v1.0.1) and English (Noor International Center, QuranEnc v1.1.2); pick the language from the panel dropdown, the choice is stored in `settings.json`. Embedded per surah inside the exe.
- **4 themes** — Dark, Light, Green (light green), Blue (light blue); chosen in the **Settings** dialog and stored in `settings.json`.
- **UI language** — Indonesian (default) and English; switch any time from the **Settings** dialog and it applies instantly, no restart. Every UI string — panels, buttons, tooltips, the hotkey window, toasts, even error/validation messages — follows the UI language; stored in `settings.json` (`ui_lang`).
- **Full player controls** — play/pause, seek bar with tag markers, 0.5×–2× speed, volume, mute, borderless fullscreen, replay at the end, resume from the last position.
- **Hardened** — atomic saves, corrupt tag-file recovery (`.bak`), and clear error screens when `libmpv-2.dll` or the video folder is missing.

## Translation

The Quran translation in **Indonesian** and **English** is embedded in the app and shown in a panel right under the video, above the transport row (`Tag <` / `Tag >`), for the ayah of the currently active tag.

- **Indonesian** — Kementerian Agama RI via QuranEnc, edition `indonesian_affairs` v1.0.1 ("Indonesian Translation - Ministry of Religious Affairs"); data from quran-json (<https://quran-json.risanb.com/>, translation `id-affairs`). Credit line: `Terjemahan: Kemenag RI · QuranEnc v1.0.1`.
- **English** — Noor International Center via QuranEnc, edition `english_saheeh` v1.1.2 ("English Translation - Noor International Center"). Shown verbatim as in the source, including the verse number prefix (`(n)`) and footnote markers such as `[2]`. Credit line: `Translation: Noor International Center · QuranEnc v1.1.2`.

The language picker is the dropdown at the right end of the panel header; the active language's credit line sits to its left. The choice applies immediately and is stored in `settings.json` via `translation_lang` (e.g. `"id"` or `"en"`), so the last language picked becomes the default next time the app opens. If `translation_lang` holds an unknown code, the app falls back to the first language in `languages.json` and corrects the stored value.

Translation language is separate from the app's UI language (see [UI language](#ui-language)): changing one does not change the other.

### Data format

- `data/terjemahan/languages.json` — the available languages, ordered as in the dropdown; the first entry is the default fallback. Each entry has `code`, `label`, and `attribution`:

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

- `data/terjemahan/<code>/NNN.json` — one file per surah per language: file name = surah number, one chapter object (`{"id":N,"verses":[...]}`) per file, verbatim from the source.
- At build time, `build.rs` reads `languages.json` and generates the `EMBEDDED_LANGUAGES` table in `OUT_DIR`, pairing each language (code, label, attribution) with the surah number (taken from the file name) and the bytes of `data/terjemahan/<code>/NNN.json` via `include_bytes!`; `src/translation.rs` `include!`s that table. The translations are baked into the exe, so nothing needs to be copied to the data folder.
- Every surah is validated on load for every language: the chapter `id` must equal the surah number (from the file name), verse ids must be sequential `1..=n`, and the verse count must match the surah table. A surah that fails validation is not shown at all for that language only (the panel shows its normal hint), so file contents can never get mixed up between surahs or languages.
- The panel shows `Terjemahan · Ayat N` (or `Translation · Verse N` in the English UI), the active ayah's translation in the selected language, the language dropdown, and that language's credit line in the header row. Translation text is never altered; long verses scroll inside the panel.
- Verses with footnotes carry a footnote marker in the text (e.g. `1)` or `[2]`); click the translation text to open/close `Catatan kaki: …` below it. Switching language closes an open footnote.
- Licence: QuranEnc permits verbatim redistribution of the translations as long as source and version are credited; the translation text must therefore stay unmodified and the credit line in the panel must stay visible.

### Adding a language

1. Create `data/terjemahan/<code>/` and add `001.json` … `114.json` (one chapter object per surah, same format as above).
2. Add an entry `{"code": "<code>", "label": "<language name>", "attribution": "<credit line>"}` to `data/terjemahan/languages.json`. Entry order = dropdown order; the first entry = default.
3. Rebuild. The build fails with a clear message if `languages.json` is empty or invalid, has duplicate codes, or any surah file is missing; the per-surah validation still applies to the new language.

## Themes

The theme is chosen in the **Settings** dialog, opened by the gear icon button (tooltip `Settings`; Indonesian UI: `Pengaturan`) at the top of the left **Surah** panel — the top-left corner of the window. The dialog contains **Interface language** and **Theme**. A theme applies as soon as it is picked and is stored in `settings.json` via the `theme` field:

- **Dark** (`"dark"`, default) — standard dark look.
- **Light** (`"light"`) — standard light look.
- **Green** (`"green"`) — light look with a soft light-green tint.
- **Blue** (`"blue"`) — light look with a soft light-blue tint.

Older `settings.json` files without `"theme"` still load and use the Dark theme.

<p align="center">
  <img src="docs/images/theme-dark.jpg" width="49%" alt="Dark theme">
  <img src="docs/images/theme-light.jpg" width="49%" alt="Light theme">
  <br>
  <img src="docs/images/theme-green.jpg" width="49%" alt="Green theme">
  <img src="docs/images/theme-blue.jpg" width="49%" alt="Blue theme">
</p>

### UI language

The **Settings** dialog also holds the interface language: **Indonesian** (default) and **English**. As soon as the language changes, all interface text switches without a restart — panel labels, buttons, tooltips, the hotkey help window, dialogs, toasts, and error/validation messages (including theme names, e.g. Gelap/Terang ↔ Dark/Light). The choice is stored in `settings.json` via `ui_lang` (`"id"` or `"en"`); older files without the field load as `"id"`. An unknown code falls back to Indonesian and the stored value is corrected.

What is not translated: surah names, the translation text and its credit lines, the languages' own names in dropdowns (`Indonesia`, `English`), and the `Memorize Quran` brand (window title and error/hint screens).

<p align="center">
  <img src="docs/images/ui-english.jpg" width="88%" alt="English interface: the Surah panel with the settings gear at the top-left, Verse 2 title, English translation and English-language controls">
  <br>
  <sub>English UI and English translation — the translation language in the bottom panel is picked separately from the interface language.</sub>
</p>

Adding a new UI language takes one new `const Strings` in `src/i18n.rs` (the compiler checks that every text field is filled) plus one entry in `LANGUAGES` (`code`, native name, `&Strings`); the first entry is the default. All UI text is read from the active language's `Strings`, so no other code needs touching.

## Usage

- Click a surah in the left panel to open and play it (starting from `last_position`). Surahs with tags show a `• N tags` marker.
- Press `T` when an ayah begins; press `Shift+T` to tag another part of the same ayah (e.g. mid-ayah). Tags are saved immediately.
- Click a tag row, the `Tag <`/`Tag >` buttons, or `↑`/`↓` to jump.
- Tag markers on the seek bar can be clicked-and-dragged left/right to adjust their start time (hold `Shift` while dragging for 0.1× fine motion). Clicking a marker without dragging jumps to that tag and selects it. The selected tag can also be nudged with `Alt+←`/`Alt+→` by 50 ms (`Alt+Shift+←`/`Alt+Shift+→` by 10 ms). Changes save immediately; an active loop follows along.
- The `Edit` / `Delete` buttons on a tag row change its note, ayah number, or start time, or delete the tag (with confirmation).
- The gear button at the top of the Surah panel opens the settings dialog (interface language and theme); `Esc` or `Close` (Indonesian: `Tutup`) closes it, and other hotkeys are disabled while it is open.
- The `?` button in the controls row opens the hotkey list; typing in a text field (search, note, form) never triggers hotkeys.

### Hotkeys

| Key | Action |
|---|---|
| Space | play / pause (at the end of the video: replay from the start) |
| ← / → | seek back / forward 5 seconds |
| Shift+← / Shift+→ | seek back / forward 1 second |
| Alt+← / Alt+→ | nudge the selected tag's start 50 ms left / right |
| Alt+Shift+← / Alt+Shift+→ | fine-nudge the selected tag's start 10 ms left / right |
| , / . | step one frame back / forward (pauses first) |
| ↑ / ↓ | previous / next tag |
| T | tag the next ayah at the current position |
| Shift+T | tag another part of this ayah (same ayah number) |
| L | loop the active tag's segment (on / off) |
| Delete / Backspace | delete the selected tag (with confirmation) |
| F / F11 | fullscreen |
| Esc | exit fullscreen / close dialog |
| M | mute / unmute |
| [ / ] | speed down / up |
| ? | hotkey list (also via the `?` button in the controls row) |

### Loop

The `Loop:` panel under the controls:

- **Off** (Indonesian: `Mati`) — no loop.
- **This segment** (`Segmen ini`) — repeats from the active tag to the next tag (or the end of the video). When you jump to another tag, the loop follows that tag. Hotkey `L` toggles this mode.
- **Range** (`Rentang`) — repeats from the `from` tag until before the `to` tag, or until `End of video` (e.g. one whole ayah, several ayahs, half an ayah, or between any two tags). Seeking or jumping outside the range turns the loop off.
- Repeat choices `∞`, `1×`, `3×`, `5×`, `10×`: **`N×` means the segment plays in full N times, then playback continues normally past the end**; the loop mode automatically returns to Off with the message `Loop selesai (N×)` / `Loop finished (N×)` — e.g. `Loop finished (3×)`. The indicator near the timeline uses the same form, e.g. `Loop: #2 -> #3 3×`.

### Fullscreen

`F`, `F11`, or the `Fullscreen` button makes a borderless window covering the primary monitor (over the taskbar) and hides the left/right panels; `Esc` restores the frame, position, size, and panels exactly as before. This is borderless emulation (`Decorations(false)` + `AlwaysOnTop` + monitor size), not OS fullscreen mode, because `ViewportCommand::Fullscreen` in eframe/winit 0.38.1 stops presenting frames on the target machine. On multi-monitor setups, fullscreen fills the primary monitor.

## Tags & data

Data layout inside the data root folder:

```
<root>/
├─ Al-Quran/        per-surah videos (never modified by the app)
├─ tags/NNN.json    tags + last position per surah (created automatically)
└─ settings.json    volume, mute, speed, last_surah, theme, translation_lang, ui_lang (created automatically)
```

Example `tags/002.json`:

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

- `start` is in seconds (rounded to 3 decimals); `ayah` is just a label — several tags may use the same ayah number (e.g. start and middle of an ayah); `note` is optional, max. 40 characters.
- A tag's segment ends where the next tag starts; the last tag runs to the end of the video.
- `last_position` is saved on pause, on switching surahs, and on app exit. When a surah is opened, playback starts from `last_position` if it is ≥ 1 second and < duration − 1; otherwise (including a position in the final second or beyond the video duration) it starts from 0.
- A corrupt tag file never crashes the app: the tag panel shows a warning and starts with an empty list; on the first successful save the old file is backed up to `NNN.json.bak`, then overwritten, and the warning disappears.

Example `settings.json`:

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

When the app opens, the last surah (`last_surah`) is loaded paused at its `last_position`.

## Running from source

### Requirements

- Windows 10/11 x64.
- Rust (MSVC toolchain) 1.99+ (only when building from source).
- Your own recitation videos in an `Al-Quran/` folder — **not included in this repo**, see [Bring Your Own Videos](#bring-your-own-videos).
- `libmpv-2.dll` (see below; also not included in this repo).

### Bring Your Own Videos

This repo only carries the application code and translations; **video files are not included**. Use your own recitation videos: prepare one folder and put `quran-player.exe`, `libmpv-2.dll`, and an `Al-Quran/` folder with the videos inside it:

```
D:\Quran\
├─ quran-player.exe        ← from dist\ (or cargo build --release)
├─ libmpv-2.dll            ← copied here too
├─ Al-Quran\               ← put your videos here (never modified by the app)
│  ├─ 001 Surah Al Fatiha ... .mp4
│  ├─ 002 Surah Al Baqara ... .mp4
│  └─ …
└─ tags\ , settings.json   ← created automatically in this folder
```

- **File naming**: starts with the 3-digit surah number (001–114), followed by any name, with a
  `.mp4` extension — e.g. `001 Surah Al Fatiha with Tajweed by Mishary Al Afasy (iRecite).mp4`.
  Other files in the folder are ignored; surahs without a file are shown greyed out in the surah list.
- **Format**: MP4 (H.264 + AAC). Files are never modified by the app.
- **Data folder lookup**: `quran-player.exe` looks for an `Al-Quran/` folder in its own folder,
  then the parent folder, then the grandparent folder; the first one found becomes the data root
  (where `tags/` and `settings.json` are created). You can also set it explicitly with
  `--data <folder>` or the `QURAN_DATA_DIR` environment variable.
- Everything inside `Al-Quran/` is git-ignored; only `Al-Quran/README.md` is tracked.

### Preparing libmpv-2.dll

1. Download the `shinchiro/mpv-winbuild-cmake` release dated **20261210**, asset `mpv-dev-x86_64-20261210-git-afd386480c.7z`.
2. Extract it with 7-Zip (7z archive; Windows' built-in `tar` cannot read it).
3. Copy `libmpv-2.dll` to the project root (next to `Cargo.toml`). It is not tracked by git. During a build, `build.rs` copies it next to the exe; `scripts/make-dist.ps1` copies it into `dist/`.

### Running

```
cargo run
cargo run -- --data D:\folder\data
set QURAN_DATA_DIR=D:\folder\data && cargo run
```

The data root is searched in order: the `--data <folder>` argument, the `QURAN_DATA_DIR` env var, the exe folder, the exe's parent folder, the exe's grandparent folder (dev: `target/debug` → project root), then the project folder. The root must contain an `Al-Quran/` folder.

### Release build and distribution package

```
cargo build --release
```

Output: `target/release/quran-player.exe` (plus the `libmpv-2.dll` copied by `build.rs`).

For a distribution package:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\make-dist.ps1
```

The script runs `cargo build --release`, creates `dist/`, and copies `quran-player.exe` and `libmpv-2.dll` into it. Keep `dist/` in the project root (next to `Al-Quran/`) so `dist/quran-player.exe` finds the data via its parent folder; or run it with `--data <root>`.

## Repository structure

```
<repo>/
├─ src/                     application code (Rust, egui + libmpv)
├─ data/terjemahan/         languages.json + <code>/NNN.json (translations per language & surah)
├─ Al-Quran/README.md       Bring Your Own Videos notes (the folder's contents are not tracked)
├─ tests/                   libmpv integration tests
├─ scripts/make-dist.ps1    dist/ package builder
├─ docs/                    design, plans, brand, README images
├─ build.rs                 copies libmpv-2.dll + generates the embedded translation tables
└─ Cargo.toml
```

## Tests

```
cargo test
```

121 automated tests: 113 unit tests (tags, surahs, paths, settings, theme, looping, timefmt, translation, render, player, i18n, app) and 8 libmpv integration tests (they need `libmpv-2.dll` and video 001 in `Al-Quran/`).

## Credits & licence

- **Indonesian translation**: Kementerian Agama RI via QuranEnc, edition `indonesian_affairs` v1.0.1; data from quran-json (<https://quran-json.risanb.com/>). Redistributed verbatim under QuranEnc's terms (no text changes, credit and version included).
- **English translation**: Noor International Center via QuranEnc, edition `english_saheeh` v1.1.2. Redistributed verbatim under QuranEnc's terms (no text changes, credit and version included).
- **Playback engine**: [mpv/libmpv](https://mpv.io/). `libmpv-2.dll` is not included in this repo; download it yourself as described above.
- **UI & rendering**: [egui/eframe](https://github.com/emilk/egui) (MIT/Apache-2.0) and [glow](https://github.com/grovesNL/glow).
- **Recitation videos**: not included in this repo; put your own files in `Al-Quran/`.
