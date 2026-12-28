use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::Context;
use serde::{Deserialize, Serialize};

use crate::i18n::{Strings, fill1, fill2};

/// Tolerance when deciding which tag is active at a playback position (seconds).
pub const ACTIVE_EPS: f64 = 0.05;
/// Maximum length of a tag note, in characters.
pub const MAX_NOTE_LEN: usize = 40;

/// A free marker at a playback position, labelled with an ayah number.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tag {
    pub id: u64,
    pub ayah: u16,
    pub start: f64,
    #[serde(default)]
    pub note: Option<String>,
}

/// Validation errors when adding or updating a tag.
#[derive(Debug, Clone, PartialEq)]
pub enum TagError {
    AyahOutOfRange { max: u16 },
    StartInvalid,
    StartAfterDuration { duration: f64 },
    NoteTooLong,
}

impl TagError {
    /// Message in `strings`' language, suitable for showing to the user.
    pub fn message(&self, strings: &Strings) -> String {
        match self {
            TagError::AyahOutOfRange { max } => fill1(strings.tag_err_ayah_range, max),
            TagError::StartInvalid => strings.tag_err_start_invalid.to_string(),
            TagError::StartAfterDuration { duration } => fill1(
                strings.tag_err_start_after_duration,
                format!("{duration:.2}"),
            ),
            TagError::NoteTooLong => fill1(strings.tag_err_note_too_long, MAX_NOTE_LEN),
        }
    }
}

impl fmt::Display for TagError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message(crate::i18n::default_language().strings))
    }
}

/// Reason a tag file was rejected as corrupt by [`TagBook::load`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CorruptReason {
    /// The file is not valid JSON in the tag-file shape.
    InvalidJson,
    /// The file parsed but failed content validation (version, surah, ids,
    /// ayah range, start time, note length).
    InvalidContent,
}

/// Why [`TagBook::load`] started with an empty book; rendered for the UI in
/// the active UI language with [`TagLoadWarning::message`].
#[derive(Debug, Clone, PartialEq)]
pub enum TagLoadWarning {
    /// The file exists but could not be read (I/O error detail).
    Unreadable { surah: u16, error: String },
    /// The file was rejected as corrupt; the next save backs it up to `.bak`.
    Corrupt { surah: u16, reason: CorruptReason },
}

impl TagLoadWarning {
    /// Localized warning suitable for showing to the user.
    pub fn message(&self, strings: &Strings) -> String {
        match self {
            TagLoadWarning::Unreadable { surah, error } => {
                fill2(strings.tag_warning_unreadable, surah, error)
            }
            TagLoadWarning::Corrupt { surah, reason } => {
                let reason = match reason {
                    CorruptReason::InvalidJson => strings.tag_corrupt_reason_json,
                    CorruptReason::InvalidContent => strings.tag_corrupt_reason_content,
                };
                fill2(strings.tag_warning_corrupt, surah, reason)
            }
        }
    }
}

/// On-disk representation of one surah's tag file (`NNN.json`).
#[derive(Serialize, Deserialize)]
struct TagFile {
    version: u32,
    surah: u16,
    #[serde(default)]
    video_file: Option<String>,
    #[serde(default)]
    last_position: f64,
    #[serde(default)]
    next_id: Option<u64>,
    #[serde(default)]
    tags: Vec<Tag>,
}

/// Tags, playback position and video reference for one surah.
pub struct TagBook {
    surah: u16,
    ayah_count: u16,
    video_file: Option<String>,
    last_position: f64,
    next_id: u64,
    tags: Vec<Tag>,
    corrupt_backup: Option<PathBuf>,
}

impl TagBook {
    /// Create an empty book for `surah` with `ayah_count` ayahs.
    pub fn empty(surah: u16, ayah_count: u16) -> Self {
        Self {
            surah,
            ayah_count,
            video_file: None,
            last_position: 0.0,
            next_id: 1,
            tags: Vec::new(),
            corrupt_backup: None,
        }
    }

    /// Load `NNN.json` from `tags_dir`.
    ///
    /// Returns `(empty, None)` when the file does not exist. A corrupt or
    /// invalid file yields an empty book that remembers the corrupt path (so
    /// the next save moves it to `.bak`) plus a warning describing what
    /// happened (localized by the UI with [`TagLoadWarning::message`]).
    pub fn load(tags_dir: &Path, surah: u16, ayah_count: u16) -> (TagBook, Option<TagLoadWarning>) {
        let path = tag_file_path(tags_dir, surah);
        let raw = match fs::read_to_string(&path) {
            Ok(raw) => raw,
            Err(err) if err.kind() == ErrorKind::NotFound => {
                return (TagBook::empty(surah, ayah_count), None);
            }
            Err(err) => {
                let warning = TagLoadWarning::Unreadable {
                    surah,
                    error: err.to_string(),
                };
                return (TagBook::empty(surah, ayah_count), Some(warning));
            }
        };

        let Ok(mut file) = serde_json::from_str::<TagFile>(&raw) else {
            return corrupt_book(surah, ayah_count, &path, CorruptReason::InvalidJson);
        };
        if !validate_loaded(&file, surah, ayah_count) {
            return corrupt_book(surah, ayah_count, &path, CorruptReason::InvalidContent);
        }

        sort_tags(&mut file.tags);
        let computed_next = file
            .tags
            .iter()
            .map(|tag| tag.id)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        let next_id = file.next_id.unwrap_or(computed_next).max(computed_next);

        let book = TagBook {
            surah,
            ayah_count,
            video_file: file.video_file,
            last_position: file.last_position,
            next_id,
            tags: file.tags,
            corrupt_backup: None,
        };
        (book, None)
    }

    /// Write the book to `tags_dir/NNN.json` atomically.
    ///
    /// Tags are sorted first, `tags_dir` is created if needed, the JSON is
    /// written to `NNN.json.tmp`, a pending corrupt file is moved to
    /// `NNN.json.bak`, and finally the temp file replaces `NNN.json`.
    pub fn save(
        &mut self,
        tags_dir: &Path,
        video_file: Option<&str>,
        strings: &Strings,
    ) -> anyhow::Result<()> {
        self.video_file = video_file.map(str::to_owned);
        sort_tags(&mut self.tags);

        fs::create_dir_all(tags_dir)
            .with_context(|| fill1(strings.tag_save_err_create_dir, tags_dir.display()))?;
        let path = tag_file_path(tags_dir, self.surah);
        let tmp = tag_tmp_path(tags_dir, self.surah);
        let file = TagFile {
            version: 1,
            surah: self.surah,
            video_file: self.video_file.clone(),
            last_position: self.last_position,
            next_id: Some(self.next_id),
            tags: self.tags.clone(),
        };
        let json = serde_json::to_string_pretty(&file)
            .with_context(|| strings.tag_save_err_serialize.to_string())?;
        fs::write(&tmp, json).with_context(|| fill1(strings.tag_save_err_write, tmp.display()))?;

        if let Some(corrupt) = self.corrupt_backup.as_ref()
            && corrupt.exists()
        {
            let bak = corrupt.with_extension("json.bak");
            if bak.exists() {
                fs::remove_file(&bak)
                    .with_context(|| fill1(strings.tag_save_err_remove_backup, bak.display()))?;
            }
            fs::rename(corrupt, &bak).with_context(|| {
                fill2(
                    strings.tag_save_err_backup,
                    corrupt.display(),
                    bak.display(),
                )
            })?;
        }
        fs::rename(&tmp, &path)
            .with_context(|| fill2(strings.tag_save_err_rename, tmp.display(), path.display()))?;

        self.corrupt_backup = None;
        Ok(())
    }

    /// All tags, sorted by `(start, id)`.
    pub fn tags(&self) -> &[Tag] {
        &self.tags
    }

    pub fn get(&self, id: u64) -> Option<&Tag> {
        self.tags.iter().find(|tag| tag.id == id)
    }

    /// Last tag with `start <= t + ACTIVE_EPS`; ties on start pick the larger id.
    pub fn active_tag(&self, t: f64) -> Option<&Tag> {
        self.active_index(t).map(|index| &self.tags[index])
    }

    /// `[start, next tag start | duration)` for `id`; `None` when missing or empty.
    pub fn segment_bounds(&self, id: u64, duration: f64) -> Option<(f64, f64)> {
        let index = self.position(id)?;
        let start = self.tags[index].start;
        let end = self.tags.get(index + 1).map_or(duration, |next| next.start);
        (end > start).then_some((start, end))
    }

    pub fn next_tag_id(&self, id: u64) -> Option<u64> {
        let index = self.position(id)?;
        self.tags.get(index + 1).map(|tag| tag.id)
    }

    pub fn prev_tag_id(&self, id: u64) -> Option<u64> {
        let index = self.position(id)?;
        index.checked_sub(1).map(|prev| self.tags[prev].id)
    }

    pub fn first_tag_id(&self) -> Option<u64> {
        self.tags.first().map(|tag| tag.id)
    }

    pub fn last_tag_id(&self) -> Option<u64> {
        self.tags.last().map(|tag| tag.id)
    }

    /// Tag after the active tag, or the first tag starting after `t`.
    pub fn next_tag_from(&self, t: f64) -> Option<&Tag> {
        match self.active_index(t) {
            Some(index) => self.tags.get(index + 1),
            None => self.tags.iter().find(|tag| tag.start > t),
        }
    }

    /// Tag before the active tag, or the last tag starting before `t` when
    /// there is no active tag.
    ///
    /// When `t` lies strictly inside the active tag's segment and that
    /// segment is followed by another tag, the active tag itself is returned
    /// (e.g. tags at 10/20/30, `t = 25` → tag 20); at a tag's exact start or
    /// in the last segment, the tag before the active one is returned.
    pub fn prev_tag_from(&self, t: f64) -> Option<&Tag> {
        match self.active_index(t) {
            Some(index) => {
                let active = &self.tags[index];
                if index + 1 < self.tags.len() && active.start < t {
                    Some(active)
                } else {
                    index.checked_sub(1).map(|prev| &self.tags[prev])
                }
            }
            None => self.tags.iter().rev().find(|tag| tag.start < t),
        }
    }

    /// Validate and append a tag, returning its new id.
    pub fn add_tag(
        &mut self,
        ayah: u16,
        start: f64,
        note: Option<String>,
        duration: Option<f64>,
    ) -> Result<u64, TagError> {
        let (start, note) = validate_input(self.ayah_count, ayah, start, note, duration)?;
        let id = self.next_id;
        self.next_id += 1;
        self.tags.push(Tag {
            id,
            ayah,
            start,
            note,
        });
        sort_tags(&mut self.tags);
        Ok(id)
    }

    /// Validate and update an existing tag; the tag is untouched on error.
    pub fn update_tag(
        &mut self,
        id: u64,
        ayah: u16,
        start: f64,
        note: Option<String>,
        duration: Option<f64>,
    ) -> Result<(), TagError> {
        let (start, note) = validate_input(self.ayah_count, ayah, start, note, duration)?;
        let Some(index) = self.position(id) else {
            return Ok(());
        };
        let tag = &mut self.tags[index];
        tag.ayah = ayah;
        tag.start = start;
        tag.note = note;
        sort_tags(&mut self.tags);
        Ok(())
    }

    pub fn remove_tag(&mut self, id: u64) -> bool {
        let Some(index) = self.position(id) else {
            return false;
        };
        self.tags.remove(index);
        true
    }

    pub fn last_position(&self) -> f64 {
        self.last_position
    }

    pub fn set_last_position(&mut self, t: f64) {
        self.last_position = t;
    }

    pub fn ayah_count(&self) -> u16 {
        self.ayah_count
    }

    /// Ayah to use for a new tag stamped at `t`: active ayah + 1, or 1.
    pub fn next_ayah_for_stamp(&self, t: f64) -> u16 {
        self.active_tag(t).map_or(1, |tag| tag.ayah + 1)
    }

    /// Ayah of the active tag at `t`, or 1 when there is none.
    pub fn same_ayah_for_stamp(&self, t: f64) -> u16 {
        self.active_tag(t).map_or(1, |tag| tag.ayah)
    }

    fn position(&self, id: u64) -> Option<usize> {
        self.tags.iter().position(|tag| tag.id == id)
    }

    fn active_index(&self, t: f64) -> Option<usize> {
        let limit = t + ACTIVE_EPS;
        self.tags.iter().rposition(|tag| tag.start <= limit)
    }
}

/// Round a time in seconds to milliseconds.
pub fn round_ms(t: f64) -> f64 {
    (t * 1000.0).round() / 1000.0
}

/// Count tags stored in each valid `NNN.json` file under `tags_dir`.
///
/// Uses the same parsing and validation as [`TagBook::load`], so a file that
/// would load as empty-with-warning (wrong version/surah, out-of-range ayah,
/// duplicate id, over-long note, ...) is not counted.
pub fn scan_tag_counts(tags_dir: &Path) -> HashMap<u16, usize> {
    let mut counts = HashMap::new();
    let Ok(entries) = fs::read_dir(tags_dir) else {
        return counts;
    };
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let Some(name) = file_name.to_str() else {
            continue;
        };
        let Some(surah) = name.strip_suffix(".json").and_then(parse_tag_file_number) else {
            continue;
        };
        let Some(ayah_count) = crate::surahs::surah_info(surah).map(|info| info.ayah_count) else {
            continue;
        };
        let Ok(raw) = fs::read_to_string(entry.path()) else {
            continue;
        };
        let Ok(file) = serde_json::from_str::<TagFile>(&raw) else {
            continue;
        };
        if !validate_loaded(&file, surah, ayah_count) {
            continue;
        }
        counts.insert(surah, file.tags.len());
    }
    counts
}

fn parse_tag_file_number(stem: &str) -> Option<u16> {
    if stem.len() != 3 || !stem.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let number: u16 = stem.parse().ok()?;
    (1..=114).contains(&number).then_some(number)
}

fn tag_file_path(tags_dir: &Path, surah: u16) -> PathBuf {
    tags_dir.join(format!("{surah:03}.json"))
}

fn tag_tmp_path(tags_dir: &Path, surah: u16) -> PathBuf {
    tags_dir.join(format!("{surah:03}.json.tmp"))
}

fn sort_tags(tags: &mut [Tag]) {
    tags.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.id.cmp(&b.id)));
}

/// Validate raw tag form fields without allocating.
///
/// Checks the same rules as `add_tag`/`update_tag` (which additionally trim
/// and round). The UI uses this to show an inline error and keep `Simpan`
/// disabled; `duration` is `None` when the current video's duration is not
/// known yet, in which case the upper bound is not checked.
pub fn validate_tag_fields(
    ayah_count: u16,
    ayah: u16,
    start: f64,
    note: &str,
    duration: Option<f64>,
) -> Result<(), TagError> {
    if ayah == 0 || ayah > ayah_count {
        return Err(TagError::AyahOutOfRange { max: ayah_count });
    }
    if !start.is_finite() || start < 0.0 {
        return Err(TagError::StartInvalid);
    }
    let start = round_ms(start);
    if !start.is_finite() {
        return Err(TagError::StartInvalid);
    }
    if let Some(duration) = duration
        && start > duration
    {
        return Err(TagError::StartAfterDuration { duration });
    }
    if note.trim().chars().count() > MAX_NOTE_LEN {
        return Err(TagError::NoteTooLong);
    }
    Ok(())
}

fn validate_input(
    ayah_count: u16,
    ayah: u16,
    start: f64,
    note: Option<String>,
    duration: Option<f64>,
) -> Result<(f64, Option<String>), TagError> {
    validate_tag_fields(
        ayah_count,
        ayah,
        start,
        note.as_deref().unwrap_or(""),
        duration,
    )?;
    let start = round_ms(start);
    let note = note
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty());
    Ok((start, note))
}

fn validate_loaded(file: &TagFile, surah: u16, ayah_count: u16) -> bool {
    if file.version != 1 || file.surah != surah {
        return false;
    }
    let mut ids = HashSet::new();
    for tag in &file.tags {
        if tag.id == 0 || !ids.insert(tag.id) {
            return false;
        }
        if tag.ayah == 0 || tag.ayah > ayah_count {
            return false;
        }
        if !tag.start.is_finite() || tag.start < 0.0 {
            return false;
        }
        if tag
            .note
            .as_ref()
            .is_some_and(|text| text.chars().count() > MAX_NOTE_LEN)
        {
            return false;
        }
    }
    true
}

fn corrupt_book(
    surah: u16,
    ayah_count: u16,
    path: &Path,
    reason: CorruptReason,
) -> (TagBook, Option<TagLoadWarning>) {
    let mut book = TagBook::empty(surah, ayah_count);
    book.corrupt_backup = Some(path.to_path_buf());
    let warning = TagLoadWarning::Corrupt { surah, reason };
    (book, Some(warning))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surahs::surah_info;
    use std::fs;
    use tempfile::tempdir;

    fn id_strings() -> &'static Strings {
        crate::i18n::default_language().strings
    }

    fn en_strings() -> &'static Strings {
        crate::i18n::language("en").unwrap().strings
    }

    fn book(surah: u16) -> TagBook {
        let ayah_count = surah_info(surah).unwrap().ayah_count;
        TagBook::empty(surah, ayah_count)
    }

    fn tmp() -> tempfile::TempDir {
        tempdir().unwrap()
    }

    #[test]
    fn roundtrip_save_and_load() {
        let dir = tmp();
        let mut b = book(2);
        b.add_tag(1, 5.0, Some("awal".into()), None).unwrap();
        b.add_tag(2, 12.5, None, None).unwrap();
        b.save(dir.path(), Some("f.mp4"), id_strings()).unwrap();

        let raw = fs::read_to_string(dir.path().join("002.json")).unwrap();
        let json: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(json["version"], 1);
        assert_eq!(json["surah"], 2);
        assert_eq!(json["next_id"], 3);
        assert_eq!(json["tags"].as_array().unwrap().len(), 2);

        let (loaded, warning) = TagBook::load(dir.path(), 2, 286);
        assert!(warning.is_none());
        assert_eq!(loaded.tags(), b.tags());
        assert_eq!(loaded.video_file.as_deref(), Some("f.mp4"));
    }

    #[test]
    fn multiple_tags_same_ayah_allowed() {
        let mut b = book(2);
        let late = b.add_tag(2, 20.0, None, None).unwrap();
        let early = b.add_tag(2, 10.0, None, None).unwrap();

        assert_eq!(b.tags().len(), 2);
        assert_eq!(b.tags()[0].start, 10.0);
        assert_eq!(b.tags()[1].start, 20.0);
        assert_eq!(b.tags()[0].id, early);
        assert_eq!(b.tags()[1].id, late);
        assert_eq!(b.tags()[0].ayah, 2);
        assert_eq!(b.tags()[1].ayah, 2);
    }

    #[test]
    fn add_rounds_start_to_ms() {
        let mut b = book(2);
        let id = b.add_tag(1, 12.3456789, None, None).unwrap();
        assert_eq!(b.get(id).unwrap().start, 12.346);
        assert_eq!(round_ms(12.3456789), 12.346);
    }

    #[test]
    fn add_rejects_ayah_out_of_range() {
        let mut b = book(2);
        assert_eq!(
            b.add_tag(0, 1.0, None, None),
            Err(TagError::AyahOutOfRange { max: 286 })
        );
        assert_eq!(
            b.add_tag(287, 1.0, None, None),
            Err(TagError::AyahOutOfRange { max: 286 })
        );
        assert!(b.add_tag(286, 2.0, None, None).is_ok());
        assert!(b.add_tag(1, 3.0, None, None).is_ok());
        assert_eq!(b.tags().len(), 2);
    }

    #[test]
    fn add_rejects_invalid_start() {
        let mut b = book(2);
        assert_eq!(b.add_tag(1, -1.0, None, None), Err(TagError::StartInvalid));
        assert_eq!(
            b.add_tag(1, f64::NAN, None, None),
            Err(TagError::StartInvalid)
        );
        assert_eq!(
            b.add_tag(1, f64::INFINITY, None, None),
            Err(TagError::StartInvalid)
        );
        assert_eq!(
            b.add_tag(1, 70.0, None, Some(62.27)),
            Err(TagError::StartAfterDuration { duration: 62.27 })
        );
        assert!(b.tags().is_empty());
        assert!(b.add_tag(1, 70.0, None, None).is_ok());
        assert_eq!(b.tags().len(), 1);
    }

    #[test]
    fn note_trimmed_and_limited() {
        let mut b = book(2);
        let id = b.add_tag(1, 1.0, Some("  tengah  ".into()), None).unwrap();
        assert_eq!(b.get(id).unwrap().note.as_deref(), Some("tengah"));

        let id = b.add_tag(1, 2.0, Some(String::new()), None).unwrap();
        assert_eq!(b.get(id).unwrap().note, None);

        let id = b.add_tag(1, 3.0, Some("   ".into()), None).unwrap();
        assert_eq!(b.get(id).unwrap().note, None);

        assert_eq!(
            b.add_tag(1, 4.0, Some("x".repeat(41)), None),
            Err(TagError::NoteTooLong)
        );

        let forty = "y".repeat(40);
        let id = b.add_tag(1, 5.0, Some(forty.clone()), None).unwrap();
        assert_eq!(b.get(id).unwrap().note.as_deref(), Some(forty.as_str()));

        let padded = format!("  {}  ", "z".repeat(40));
        let trimmed = "z".repeat(40);
        let id = b.add_tag(1, 6.0, Some(padded), None).unwrap();
        assert_eq!(b.get(id).unwrap().note.as_deref(), Some(trimmed.as_str()));
    }

    #[test]
    fn active_tag_lookup_and_eps() {
        let mut b = book(2);
        b.add_tag(1, 10.0, None, None).unwrap();
        b.add_tag(2, 20.0, None, None).unwrap();
        b.add_tag(3, 30.0, None, None).unwrap();

        assert_eq!(b.active_tag(9.9), None);
        assert_eq!(b.active_tag(9.96).unwrap().start, 10.0);
        assert_eq!(b.active_tag(19.97).unwrap().start, 20.0);
        assert_eq!(b.active_tag(20.0).unwrap().start, 20.0);
        assert_eq!(b.active_tag(30.1).unwrap().start, 30.0);
    }

    #[test]
    fn tie_break_same_start_higher_id() {
        let mut b = book(2);
        let first = b.add_tag(1, 15.0, None, None).unwrap();
        let second = b.add_tag(2, 15.0, None, None).unwrap();

        assert_eq!(first, 1);
        assert_eq!(second, 2);
        assert_eq!(b.tags()[0].id, 1);
        assert_eq!(b.tags()[1].id, 2);
        assert_eq!(b.active_tag(15.0).unwrap().id, 2);
    }

    #[test]
    fn segment_bounds_next_tag_or_duration() {
        let mut b = book(2);
        let a = b.add_tag(1, 10.0, None, None).unwrap();
        let c = b.add_tag(2, 20.0, None, None).unwrap();

        assert_eq!(b.segment_bounds(a, 100.0), Some((10.0, 20.0)));
        assert_eq!(b.segment_bounds(c, 100.0), Some((20.0, 100.0)));
        assert_eq!(b.segment_bounds(999, 100.0), None);
    }

    #[test]
    fn segment_bounds_none_when_zero_length() {
        let mut b = book(2);
        let a = b.add_tag(1, 10.0, None, None).unwrap();
        let c = b.add_tag(2, 10.0, None, None).unwrap();

        assert_eq!(a, 1);
        assert_eq!(c, 2);
        assert_eq!(b.segment_bounds(a, 100.0), None);
        assert_eq!(b.segment_bounds(c, 100.0), Some((10.0, 100.0)));
    }

    #[test]
    fn next_prev_ids_follow_time_order() {
        let mut b = book(2);
        let t1 = b.add_tag(1, 10.0, None, None).unwrap();
        let t2 = b.add_tag(2, 20.0, None, None).unwrap();
        let t3 = b.add_tag(3, 30.0, None, None).unwrap();

        assert_eq!(b.next_tag_id(t1), Some(t2));
        assert_eq!(b.prev_tag_id(t1), None);
        assert_eq!(b.next_tag_id(t3), None);
        assert_eq!(b.prev_tag_id(t3), Some(t2));
        assert_eq!(b.first_tag_id(), Some(t1));
        assert_eq!(b.last_tag_id(), Some(t3));
        assert_eq!(b.next_tag_id(999), None);
        assert_eq!(b.prev_tag_id(999), None);
    }

    #[test]
    fn next_prev_tag_from_position() {
        let mut b = book(2);
        b.add_tag(1, 10.0, None, None).unwrap();
        b.add_tag(2, 20.0, None, None).unwrap();
        b.add_tag(3, 30.0, None, None).unwrap();

        assert_eq!(b.next_tag_from(25.0).unwrap().start, 30.0);
        assert_eq!(b.prev_tag_from(25.0).unwrap().start, 20.0);
        assert_eq!(b.next_tag_from(5.0).unwrap().start, 10.0);
        assert_eq!(b.prev_tag_from(5.0), None);
        assert_eq!(b.next_tag_from(35.0), None);
        assert_eq!(b.prev_tag_from(35.0).unwrap().start, 20.0);
        assert_eq!(b.next_tag_from(20.0).unwrap().start, 30.0);
        assert_eq!(b.prev_tag_from(20.0).unwrap().start, 10.0);
    }

    #[test]
    fn stamp_ayah_defaults() {
        let mut b = book(2);
        b.add_tag(1, 10.0, None, None).unwrap();
        b.add_tag(2, 20.0, None, None).unwrap();

        assert_eq!(b.next_ayah_for_stamp(25.0), 3);
        assert_eq!(b.next_ayah_for_stamp(5.0), 1);
        assert_eq!(b.next_ayah_for_stamp(20.0), 3);
        assert_eq!(b.same_ayah_for_stamp(25.0), 2);
        assert_eq!(b.same_ayah_for_stamp(5.0), 1);
    }

    #[test]
    fn update_tag_and_reject_invalid() {
        let mut b = book(2);
        let id = b.add_tag(1, 10.0, Some("lama".into()), None).unwrap();
        b.update_tag(id, 5, 12.3456, Some("  baru  ".into()), Some(100.0))
            .unwrap();

        let tag = b.get(id).unwrap();
        assert_eq!(tag.ayah, 5);
        assert_eq!(tag.start, 12.346);
        assert_eq!(tag.note.as_deref(), Some("baru"));

        assert_eq!(
            b.update_tag(id, 999, 15.0, None, None),
            Err(TagError::AyahOutOfRange { max: 286 })
        );
        let tag = b.get(id).unwrap();
        assert_eq!(tag.ayah, 5);
        assert_eq!(tag.start, 12.346);
        assert_eq!(tag.note.as_deref(), Some("baru"));

        assert_eq!(
            b.update_tag(id, 5, 120.0, None, Some(100.0)),
            Err(TagError::StartAfterDuration { duration: 100.0 })
        );
        assert_eq!(b.get(id).unwrap().start, 12.346);

        let other = b.add_tag(2, 20.0, None, None).unwrap();
        b.update_tag(id, 7, 25.0, None, None).unwrap();
        assert_eq!(b.tags()[0].id, other);
        assert_eq!(b.tags()[1].id, id);
        assert_eq!(b.get(id).unwrap().ayah, 7);
        assert_eq!(b.get(id).unwrap().start, 25.0);
    }

    #[test]
    fn remove_tag_works() {
        let mut b = book(2);
        let id = b.add_tag(1, 10.0, None, None).unwrap();
        assert!(b.remove_tag(id));
        assert!(b.get(id).is_none());
        assert!(b.tags().is_empty());
        assert!(!b.remove_tag(id));
    }

    #[test]
    fn save_atomic_no_tmp_left() {
        let dir = tmp();
        let mut b = book(2);
        b.add_tag(1, 10.0, None, None).unwrap();
        b.save(dir.path(), Some("f.mp4"), id_strings()).unwrap();

        assert!(!dir.path().join("002.json.tmp").exists());
        let raw = fs::read_to_string(dir.path().join("002.json")).unwrap();
        let json: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(json["version"], 1);
        assert_eq!(json["surah"], 2);
        assert_eq!(json["tags"].as_array().unwrap().len(), 1);

        let nested = dir.path().join("nested").join("tags");
        b.save(&nested, Some("f.mp4"), id_strings()).unwrap();
        assert!(nested.join("002.json").exists());
        assert!(!nested.join("002.json.tmp").exists());
    }

    #[test]
    fn corrupt_file_loads_empty_with_warning_and_backup() {
        let dir = tmp();
        fs::write(dir.path().join("002.json"), "bukan json").unwrap();

        let (mut b, warning) = TagBook::load(dir.path(), 2, 286);
        assert!(b.tags().is_empty());
        let warning = warning.expect("corrupt file must warn");
        assert_eq!(
            warning,
            TagLoadWarning::Corrupt {
                surah: 2,
                reason: CorruptReason::InvalidJson
            }
        );
        let msg = warning.message(id_strings());
        assert!(msg.contains("rusak") && msg.contains("2"), "id: {msg}");
        let msg = warning.message(en_strings());
        assert!(msg.contains("corrupt") && msg.contains("2"), "en: {msg}");
        assert!(!msg.contains("rusak"), "en: {msg}");

        let id = b.add_tag(1, 10.0, None, None).unwrap();
        assert_eq!(id, 1);
        b.save(dir.path(), Some("f.mp4"), id_strings()).unwrap();

        assert_eq!(
            fs::read_to_string(dir.path().join("002.json.bak")).unwrap(),
            "bukan json"
        );
        let raw = fs::read_to_string(dir.path().join("002.json")).unwrap();
        let json: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(json["version"], 1);
        assert_eq!(json["tags"].as_array().unwrap().len(), 1);
        assert!(!dir.path().join("002.json.tmp").exists());
    }

    #[test]
    fn invalid_content_treated_as_corrupt() {
        let dir = tmp();
        let long_note = "x".repeat(MAX_NOTE_LEN + 1);
        let cases = [
            r#"{"version":1,"surah":2,"next_id":2,"tags":[{"id":1,"ayah":999,"start":10.0}]}"#
                .to_string(),
            r#"{"version":2,"surah":2,"next_id":1,"tags":[]}"#.to_string(),
            r#"{"version":1,"surah":3,"next_id":1,"tags":[]}"#.to_string(),
            r#"{"version":1,"surah":2,"next_id":2,"tags":[{"id":1,"ayah":1,"start":-1.0}]}"#
                .to_string(),
            format!(
                r#"{{"version":1,"surah":2,"next_id":2,"tags":[{{"id":1,"ayah":1,"start":1.0,"note":"{long_note}"}}]}}"#
            ),
            r#"{"version":1,"surah":2,"next_id":2,"tags":[{"id":0,"ayah":1,"start":1.0}]}"#
                .to_string(),
            r#"{"version":1,"surah":2,"next_id":3,"tags":[{"id":1,"ayah":1,"start":1.0},{"id":1,"ayah":2,"start":2.0}]}"#
                .to_string(),
        ];

        for case in cases {
            fs::write(dir.path().join("002.json"), &case).unwrap();
            let (b, warning) = TagBook::load(dir.path(), 2, 286);
            assert_eq!(
                warning,
                Some(TagLoadWarning::Corrupt {
                    surah: 2,
                    reason: CorruptReason::InvalidContent
                }),
                "expected warning for {case}"
            );
            assert!(b.tags().is_empty(), "expected empty tags for {case}");
            assert_eq!(b.video_file, None, "expected no video_file for {case}");
        }
    }

    #[test]
    fn next_id_recomputed_when_missing() {
        let dir = tmp();
        let content = r#"{
            "version": 1,
            "surah": 2,
            "last_position": 0.0,
            "tags": [
                {"id": 5, "ayah": 1, "start": 10.0},
                {"id": 9, "ayah": 2, "start": 20.0}
            ]
        }"#;
        fs::write(dir.path().join("002.json"), content).unwrap();

        let (mut b, warning) = TagBook::load(dir.path(), 2, 286);
        assert!(warning.is_none());
        assert_eq!(b.tags().len(), 2);

        let id = b.add_tag(3, 30.0, None, None).unwrap();
        assert_eq!(id, 10);

        b.save(dir.path(), None, id_strings()).unwrap();
        let raw = fs::read_to_string(dir.path().join("002.json")).unwrap();
        let json: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(json["next_id"], 11);
    }

    #[test]
    fn last_position_roundtrip() {
        let dir = tmp();
        let mut b = book(2);
        assert_eq!(b.last_position(), 0.0);
        b.set_last_position(42.5);
        assert_eq!(b.last_position(), 42.5);
        b.save(dir.path(), None, id_strings()).unwrap();

        let (loaded, warning) = TagBook::load(dir.path(), 2, 286);
        assert!(warning.is_none());
        assert_eq!(loaded.last_position(), 42.5);
        assert_eq!(loaded.ayah_count(), 286);
    }

    #[test]
    fn scan_tag_counts_counts_valid_files() {
        let dir = tmp();
        let mut b = book(1);
        b.add_tag(1, 1.0, None, None).unwrap();
        b.add_tag(2, 2.0, None, None).unwrap();
        b.save(dir.path(), None, id_strings()).unwrap();
        fs::write(dir.path().join("002.json"), "rusak").unwrap();
        fs::write(dir.path().join("notes.txt"), "{}").unwrap();
        fs::write(dir.path().join("115.json"), r#"{"tags": []}"#).unwrap();
        fs::write(dir.path().join("abc.json"), r#"{"tags": []}"#).unwrap();
        fs::write(dir.path().join("004.json"), r#"{"version": 1}"#).unwrap();

        let counts = scan_tag_counts(dir.path());

        assert_eq!(counts.len(), 1);
        assert_eq!(counts.get(&1), Some(&2));
        assert!(scan_tag_counts(&dir.path().join("missing")).is_empty());
    }

    #[test]
    fn scan_tag_counts_ignores_invalid_content() {
        let dir = tmp();
        let long_note = "x".repeat(MAX_NOTE_LEN + 1);
        let cases = [
            // A syntactically valid `tags` array is not enough: the same
            // content checks as `TagBook::load` must pass.
            r#"{"version":2,"surah":2,"tags":[]}"#.to_string(),
            r#"{"version":1,"surah":3,"tags":[]}"#.to_string(),
            r#"{"version":1,"surah":2,"tags":[{"id":1,"ayah":999,"start":10.0}]}"#.to_string(),
            r#"{"version":1,"surah":2,"tags":[{"id":1,"ayah":1,"start":-1.0}]}"#.to_string(),
            r#"{"version":1,"surah":2,"tags":[{"id":0,"ayah":1,"start":1.0}]}"#.to_string(),
            r#"{"version":1,"surah":2,"tags":[{"id":1,"ayah":1,"start":1.0},{"id":1,"ayah":2,"start":2.0}]}"#
                .to_string(),
            format!(
                r#"{{"version":1,"surah":2,"tags":[{{"id":1,"ayah":1,"start":1.0,"note":"{long_note}"}}]}}"#
            ),
        ];
        for case in &cases {
            fs::write(dir.path().join("002.json"), case).unwrap();
            let counts = scan_tag_counts(dir.path());
            assert!(
                !counts.contains_key(&2),
                "invalid content must not be counted: {case}"
            );
        }

        // A file whose contents are valid for surah 2 but stored as another
        // surah's file is rejected as well (the `surah` field disagrees).
        fs::write(
            dir.path().join("003.json"),
            r#"{"version":1,"surah":2,"tags":[{"id":1,"ayah":1,"start":1.0}]}"#,
        )
        .unwrap();
        fs::write(
            dir.path().join("002.json"),
            r#"{"version":1,"surah":2,"tags":[{"id":1,"ayah":286,"start":10.0},{"id":2,"ayah":1,"start":20.0}]}"#,
        )
        .unwrap();
        let counts = scan_tag_counts(dir.path());
        assert_eq!(counts.get(&2), Some(&2));
        assert!(!counts.contains_key(&3));
    }

    #[test]
    fn validate_tag_fields_matches_add_rules() {
        assert_eq!(
            validate_tag_fields(7, 0, 1.0, "", None),
            Err(TagError::AyahOutOfRange { max: 7 })
        );
        assert_eq!(
            validate_tag_fields(7, 8, 1.0, "", None),
            Err(TagError::AyahOutOfRange { max: 7 })
        );
        assert_eq!(
            validate_tag_fields(7, 1, -0.5, "", None),
            Err(TagError::StartInvalid)
        );
        assert_eq!(
            validate_tag_fields(7, 1, f64::NAN, "", None),
            Err(TagError::StartInvalid)
        );
        assert_eq!(
            validate_tag_fields(7, 1, 70.0, "", Some(62.3)),
            Err(TagError::StartAfterDuration { duration: 62.3 })
        );
        // The upper bound applies to the millisecond-rounded value.
        assert_eq!(validate_tag_fields(7, 1, 62.3004, "", Some(62.3)), Ok(()));
        assert_eq!(
            validate_tag_fields(7, 1, 62.301, "", Some(62.3)),
            Err(TagError::StartAfterDuration { duration: 62.3 })
        );
        let too_long = "x".repeat(MAX_NOTE_LEN + 1);
        assert_eq!(
            validate_tag_fields(7, 1, 1.0, &too_long, None),
            Err(TagError::NoteTooLong)
        );
        // Without a known duration an existing start above any video length
        // is accepted (the form/UI does not guess a bound).
        assert_eq!(validate_tag_fields(7, 1, 100.0, "", None), Ok(()));
        assert_eq!(
            validate_tag_fields(7, 7, 62.3, "  tengah  ", Some(62.3)),
            Ok(())
        );
        let max_note = "y".repeat(MAX_NOTE_LEN);
        assert_eq!(validate_tag_fields(7, 1, 1.0, &max_note, None), Ok(()));
    }

    #[test]
    fn error_messages_are_localized() {
        let after = TagError::StartAfterDuration { duration: 100.0 };
        assert!(after.message(id_strings()).contains("durasi"));
        assert!(after.message(en_strings()).contains("duration"));
        assert!(after.message(en_strings()).contains("100.00"));
        // `Display` keeps the default (Indonesian) text.
        assert!(after.to_string().contains("durasi"));

        let ayah = TagError::AyahOutOfRange { max: 286 };
        assert!(ayah.message(id_strings()).contains("ayat"));
        assert!(ayah.message(en_strings()).contains("Verse"));
        assert!(ayah.message(en_strings()).contains("286"));
        assert!(ayah.to_string().contains("ayat"));

        let invalid = TagError::StartInvalid;
        assert!(!invalid.message(id_strings()).is_empty());
        assert!(!invalid.message(en_strings()).is_empty());
        assert_ne!(invalid.message(id_strings()), invalid.message(en_strings()));

        let note = TagError::NoteTooLong;
        assert!(note.message(id_strings()).contains("40"));
        assert!(note.message(en_strings()).contains("40"));
        assert_ne!(note.message(id_strings()), note.message(en_strings()));
    }

    #[test]
    fn corrupt_warning_distinguishes_json_and_content_in_both_languages() {
        for (reason, id_word, en_word) in [
            (CorruptReason::InvalidJson, "JSON", "JSON"),
            (CorruptReason::InvalidContent, "isi", "content"),
        ] {
            let warning = TagLoadWarning::Corrupt { surah: 3, reason };
            let id_msg = warning.message(id_strings());
            let en_msg = warning.message(en_strings());
            assert!(
                id_msg.contains("surah 3") && id_msg.contains(id_word),
                "{id_msg}"
            );
            assert!(
                en_msg.contains("surah 3") && en_msg.contains(en_word),
                "{en_msg}"
            );
            assert!(id_msg.contains(".bak") && en_msg.contains(".bak"));
        }
    }
}
