use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

/// Number of surahs: each language folder holds one `NNN.json` per surah.
const SURAH_COUNT: u16 = 114;

fn main() {
    println!("cargo:rerun-if-changed=libmpv-2.dll");
    println!("cargo:rerun-if-changed=data/terjemahan");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    copy_libmpv(&manifest_dir);
    generate_translation_table(&manifest_dir);
    embed_exe_icon(&manifest_dir);
}

/// Embed `assets/icon.ico` as the Windows executable icon (Explorer, taskbar).
fn embed_exe_icon(manifest_dir: &Path) {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let icon = manifest_dir.join("assets").join("icon.ico");
    if !icon.is_file() {
        return;
    }
    println!("cargo:rerun-if-changed={}", icon.display());
    let mut res = winresource::WindowsResource::new();
    res.set_icon(&icon.to_string_lossy());
    if let Err(err) = res.compile() {
        panic!("gagal menyematkan ikon exe {}: {err}", icon.display());
    }
}

/// Copy `libmpv-2.dll` next to the built executable.
fn copy_libmpv(manifest_dir: &Path) {
    let src = manifest_dir.join("libmpv-2.dll");
    if !src.exists() {
        return;
    }

    // OUT_DIR = <target_dir>/<profile>/build/<pkg>-<hash>/out
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let profile_dir = out_dir
        .ancestors()
        .nth(3)
        .expect("layout OUT_DIR tidak terduga");
    let dst = profile_dir.join("libmpv-2.dll");

    // Lewati bila DLL tujuan sudah sama (menghindari gagal saat DLL sedang dipakai).
    if let (Ok(src_meta), Ok(dst_meta)) = (fs::metadata(&src), fs::metadata(&dst))
        && src_meta.len() == dst_meta.len()
    {
        return;
    }

    if let Err(e) = fs::copy(&src, &dst) {
        panic!("gagal menyalin libmpv-2.dll ke {}: {e}", dst.display());
    }
}

/// One language listed in `data/terjemahan/languages.json`.
struct LanguageMeta {
    code: String,
    label: String,
    attribution: String,
}

/// Read and validate `data/terjemahan/languages.json`: a non-empty JSON array
/// of `{"code", "label", "attribution"}` objects in display order (first =
/// default fallback), with non-empty fields and unique, path-safe codes.
/// Codes are compared case-insensitively because they become folder names,
/// which are case-insensitive on Windows. Any problem fails the build with a
/// clear message.
fn read_languages(data_dir: &Path) -> Vec<LanguageMeta> {
    let path = data_dir.join("languages.json");
    println!("cargo:rerun-if-changed=data/terjemahan/languages.json");
    let raw = fs::read_to_string(&path).unwrap_or_else(|err| {
        panic!(
            "gagal membaca daftar bahasa terjemahan {}: {err}",
            path.display()
        )
    });
    let value: serde_json::Value = serde_json::from_str(&raw).unwrap_or_else(|err| {
        panic!(
            "daftar bahasa terjemahan {} bukan JSON yang valid: {err}",
            path.display()
        )
    });
    let items = value.as_array().unwrap_or_else(|| {
        panic!(
            "daftar bahasa terjemahan {} harus berupa array JSON",
            path.display()
        )
    });
    if items.is_empty() {
        panic!(
            "daftar bahasa terjemahan {} kosong; minimal satu bahasa diperlukan",
            path.display()
        );
    }

    let mut languages: Vec<LanguageMeta> = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let field = |name: &str| -> String {
            item.get(name)
                .and_then(serde_json::Value::as_str)
                .unwrap_or_else(|| {
                    panic!(
                        "entri #{} di {} harus punya field string {name:?}",
                        index + 1,
                        path.display()
                    )
                })
                .to_string()
        };
        let meta = LanguageMeta {
            code: field("code"),
            label: field("label"),
            attribution: field("attribution"),
        };
        if meta.code.is_empty()
            || meta.label.trim().is_empty()
            || meta.attribution.trim().is_empty()
        {
            panic!(
                "entri #{} di {}: code, label, dan attribution tidak boleh kosong",
                index + 1,
                path.display()
            );
        }
        if !meta
            .code
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            panic!(
                "entri #{} di {}: code {:?} hanya boleh berisi huruf, angka, '-' atau '_'",
                index + 1,
                path.display(),
                meta.code
            );
        }
        if languages
            .iter()
            .any(|existing| existing.code.eq_ignore_ascii_case(&meta.code))
        {
            panic!(
                "daftar bahasa terjemahan {}: code {:?} duplikat (tanpa membedakan huruf besar/kecil)",
                path.display(),
                meta.code
            );
        }
        languages.push(meta);
    }
    languages
}

/// Generate `$OUT_DIR/translation_embed.rs`: `EMBEDDED_LANGUAGES`, one entry
/// per language in `data/terjemahan/languages.json` (in file order), holding
/// its `code`, `label`, `attribution` and the chapters of
/// `data/terjemahan/<code>/NNN.json` embedded via `include_bytes!`.
///
/// Every chapter's surah number comes from the file name (`NNN.json`), and the
/// paths are written as Rust string literals (`{:?}` escapes backslashes).
/// Missing language files, an empty/invalid `languages.json` or duplicate
/// codes fail the build instead of producing a partial table.
fn generate_translation_table(manifest_dir: &Path) {
    let data_dir = manifest_dir.join("data").join("terjemahan");
    let languages = read_languages(&data_dir);

    let mut entries = String::new();
    let mut missing = Vec::new();
    for language in &languages {
        let dir_rel = format!("data/terjemahan/{}", language.code);
        println!("cargo:rerun-if-changed={dir_rel}");
        let _ = writeln!(
            entries,
            "    EmbeddedLanguage {{\n        code: {:?},\n        label: {:?},\n        attribution: {:?},\n        chapters: &[",
            language.code, language.label, language.attribution
        );
        for surah in 1..=SURAH_COUNT {
            let rel = format!("{dir_rel}/{surah:03}.json");
            println!("cargo:rerun-if-changed={rel}");
            let path = data_dir
                .join(&language.code)
                .join(format!("{surah:03}.json"));
            if !path.is_file() {
                missing.push(rel);
                continue;
            }
            let _ = writeln!(
                entries,
                "            ({surah}u16, include_bytes!({path:?})),"
            );
        }
        entries.push_str("        ],\n    },\n");
    }
    if !missing.is_empty() {
        panic!(
            "file terjemahan tidak ditemukan di {}: {}",
            data_dir.display(),
            missing.join(", ")
        );
    }

    let generated = format!(
        "// @generated by build.rs from data/terjemahan/languages.json and\n\
         // data/terjemahan/<code>/NNN.json (nama file = nomor surah).\n\
         // Jangan diedit; ubah file JSON di data/terjemahan/ lalu build ulang.\n\
         static EMBEDDED_LANGUAGES: &[EmbeddedLanguage] = &[\n\
         {entries}];\n"
    );
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let out_path = out_dir.join("translation_embed.rs");
    if let Err(err) = fs::write(&out_path, generated) {
        panic!("gagal menulis {}: {err}", out_path.display());
    }
}
