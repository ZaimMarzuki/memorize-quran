use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Context;
use serde::{Deserialize, Serialize};

use crate::i18n::{Strings, fill1, fill2};
use crate::theme::ThemeChoice;

/// Persistent user settings, stored in `<root>/settings.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub volume: f64,
    pub mute: bool,
    pub speed: f64,
    pub last_surah: Option<u16>,
    /// Selected color theme. Older `settings.json` files without this field
    /// load as the default (`Dark`), keeping the previous look.
    #[serde(default)]
    pub theme: ThemeChoice,
    /// Translation language code (one of `data/terjemahan/languages.json`).
    /// Older `settings.json` files without this field load as `"id"`
    /// (Indonesia). An unknown code falls back to the default language when
    /// the app starts.
    #[serde(default = "default_translation_lang")]
    pub translation_lang: String,
    /// UI language code (one of `i18n::LANGUAGES`). Older `settings.json`
    /// files without this field load as `"id"` (Indonesia). An unknown code
    /// falls back to the default UI language when the app starts.
    #[serde(default = "default_ui_lang")]
    pub ui_lang: String,
}

fn default_translation_lang() -> String {
    "id".to_string()
}

fn default_ui_lang() -> String {
    "id".to_string()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            volume: 100.0,
            mute: false,
            speed: 1.0,
            last_surah: None,
            theme: ThemeChoice::Dark,
            translation_lang: "id".into(),
            ui_lang: "id".into(),
        }
    }
}

/// Load settings from `path`; a missing or corrupt file yields the defaults.
pub fn load(path: &Path) -> Settings {
    let Ok(raw) = fs::read_to_string(path) else {
        return Settings::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

/// Save settings to `path` atomically (write `settings.json.tmp`, then rename).
pub fn save(path: &Path, s: &Settings, strings: &Strings) -> anyhow::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .with_context(|| fill1(strings.settings_save_err_create_dir, parent.display()))?;
    }
    let tmp = tmp_path(path);
    let json = serde_json::to_string_pretty(s)
        .with_context(|| strings.settings_save_err_serialize.to_string())?;
    fs::write(&tmp, json).with_context(|| fill1(strings.settings_save_err_write, tmp.display()))?;
    fs::rename(&tmp, path).with_context(|| {
        fill2(
            strings.settings_save_err_rename,
            tmp.display(),
            path.display(),
        )
    })
}

fn tmp_path(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|name| name.to_os_string())
        .unwrap_or_default();
    name.push(".tmp");
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n;
    use std::fs;
    use tempfile::tempdir;

    fn id_strings() -> &'static Strings {
        i18n::default_language().strings
    }

    #[test]
    fn default_when_missing() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");

        assert_eq!(load(&path), Settings::default());
        assert_eq!(
            Settings::default(),
            Settings {
                volume: 100.0,
                mute: false,
                speed: 1.0,
                last_surah: None,
                theme: ThemeChoice::Dark,
                translation_lang: "id".into(),
                ui_lang: "id".into(),
            }
        );
    }

    #[test]
    fn legacy_json_without_theme_translation_or_ui_lang_loads_defaults() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        // The format written before themes, translation languages and UI
        // languages existed: no `theme`, `translation_lang` or `ui_lang` key.
        fs::write(
            &path,
            r#"{"volume":100.0,"mute":false,"speed":1.0,"last_surah":null}"#,
        )
        .unwrap();

        let loaded = load(&path);

        assert_eq!(loaded.theme, ThemeChoice::Dark);
        assert_eq!(loaded.translation_lang, "id");
        assert_eq!(loaded.ui_lang, "id");
        assert_eq!(loaded, Settings::default());
    }

    #[test]
    fn json_without_ui_lang_but_with_other_fields_loads_default_ui_lang() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        // The format written before UI languages existed: it has `theme` and
        // `translation_lang`, but no `ui_lang`.
        fs::write(
            &path,
            r#"{"volume":75.0,"mute":true,"speed":1.25,"last_surah":2,"theme":"green","translation_lang":"en"}"#,
        )
        .unwrap();

        let loaded = load(&path);

        assert_eq!(loaded.theme, ThemeChoice::Green);
        assert_eq!(loaded.translation_lang, "en");
        assert_eq!(loaded.ui_lang, "id");
    }

    #[test]
    fn roundtrip() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let settings = Settings {
            volume: 75.5,
            mute: true,
            speed: 1.25,
            last_surah: Some(2),
            theme: ThemeChoice::Blue,
            translation_lang: "en".into(),
            ui_lang: "en".into(),
        };

        save(&path, &settings, id_strings()).unwrap();

        assert_eq!(load(&path), settings);
        assert_eq!(load(&path).last_surah, Some(2));
        assert_eq!(load(&path).theme, ThemeChoice::Blue);
        assert_eq!(load(&path).translation_lang, "en");
        assert_eq!(load(&path).ui_lang, "en");
        let raw = fs::read_to_string(&path).unwrap();
        assert!(raw.contains("\"theme\": \"blue\""), "raw: {raw}");
        assert!(raw.contains("\"translation_lang\": \"en\""), "raw: {raw}");
        assert!(raw.contains("\"ui_lang\": \"en\""), "raw: {raw}");
        assert!(!dir.path().join("settings.json.tmp").exists());

        // Parent folders are created and an existing file is replaced.
        let nested = dir.path().join("nested").join("settings.json");
        save(&nested, &settings, id_strings()).unwrap();
        let updated = Settings {
            last_surah: Some(114),
            ui_lang: "id".into(),
            ..settings
        };
        save(&nested, &updated, id_strings()).unwrap();
        assert_eq!(load(&nested), updated);
        assert!(!nested.with_file_name("settings.json.tmp").exists());
    }

    #[test]
    fn corrupt_falls_back_to_default() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, "{{{").unwrap();

        assert_eq!(load(&path), Settings::default());
    }

    #[test]
    fn save_errors_are_localized() {
        // A directory where the settings file should be makes the rename fail
        // (or the temp write fail) with a localized context message.
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::create_dir(&path).unwrap();
        let err = save(&path, &Settings::default(), id_strings()).unwrap_err();
        let text = format!("{err:#}");
        assert!(
            text.contains("gagal") || text.contains("sistem") || text.contains("os error"),
            "unexpected error text: {text}"
        );
        let en = i18n::language("en").unwrap().strings;
        let err = save(&path, &Settings::default(), en).unwrap_err();
        let text = format!("{err:#}");
        assert!(
            !text.contains("gagal"),
            "English error must not use Indonesian context: {text}"
        );
    }
}
