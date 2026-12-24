use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Metadata for one surah of the Quran.
#[derive(Debug, Clone, Copy)]
pub struct SurahInfo {
    pub number: u16,
    pub name: &'static str,
    pub ayah_count: u16,
}

const fn surah(number: u16, name: &'static str, ayah_count: u16) -> SurahInfo {
    SurahInfo {
        number,
        name,
        ayah_count,
    }
}

/// All 114 surahs in order, with standard Latin names and ayah counts (total 6236).
pub const SURAHS: [SurahInfo; 114] = [
    surah(1, "Al-Fatihah", 7),
    surah(2, "Al-Baqarah", 286),
    surah(3, "Ali 'Imran", 200),
    surah(4, "An-Nisa", 176),
    surah(5, "Al-Ma'idah", 120),
    surah(6, "Al-An'am", 165),
    surah(7, "Al-A'raf", 206),
    surah(8, "Al-Anfal", 75),
    surah(9, "At-Tawbah", 129),
    surah(10, "Yunus", 109),
    surah(11, "Hud", 123),
    surah(12, "Yusuf", 111),
    surah(13, "Ar-Ra'd", 43),
    surah(14, "Ibrahim", 52),
    surah(15, "Al-Hijr", 99),
    surah(16, "An-Nahl", 128),
    surah(17, "Al-Isra", 111),
    surah(18, "Al-Kahf", 110),
    surah(19, "Maryam", 98),
    surah(20, "Taha", 135),
    surah(21, "Al-Anbya", 112),
    surah(22, "Al-Hajj", 78),
    surah(23, "Al-Mu'minun", 118),
    surah(24, "An-Nur", 64),
    surah(25, "Al-Furqan", 77),
    surah(26, "Ash-Shu'ara", 227),
    surah(27, "An-Naml", 93),
    surah(28, "Al-Qasas", 88),
    surah(29, "Al-'Ankabut", 69),
    surah(30, "Ar-Rum", 60),
    surah(31, "Luqman", 34),
    surah(32, "As-Sajdah", 30),
    surah(33, "Al-Ahzab", 73),
    surah(34, "Saba", 54),
    surah(35, "Fatir", 45),
    surah(36, "Ya-Sin", 83),
    surah(37, "As-Saffat", 182),
    surah(38, "Sad", 88),
    surah(39, "Az-Zumar", 75),
    surah(40, "Ghafir", 85),
    surah(41, "Fussilat", 54),
    surah(42, "Ash-Shuraa", 53),
    surah(43, "Az-Zukhruf", 89),
    surah(44, "Ad-Dukhan", 59),
    surah(45, "Al-Jathiyah", 37),
    surah(46, "Al-Ahqaf", 35),
    surah(47, "Muhammad", 38),
    surah(48, "Al-Fath", 29),
    surah(49, "Al-Hujurat", 18),
    surah(50, "Qaf", 45),
    surah(51, "Adh-Dhariyat", 60),
    surah(52, "At-Tur", 49),
    surah(53, "An-Najm", 62),
    surah(54, "Al-Qamar", 55),
    surah(55, "Ar-Rahman", 78),
    surah(56, "Al-Waqi'ah", 96),
    surah(57, "Al-Hadid", 29),
    surah(58, "Al-Mujadila", 22),
    surah(59, "Al-Hashr", 24),
    surah(60, "Al-Mumtahanah", 13),
    surah(61, "As-Saff", 14),
    surah(62, "Al-Jumu'ah", 11),
    surah(63, "Al-Munafiqun", 11),
    surah(64, "At-Taghabun", 18),
    surah(65, "At-Talaq", 12),
    surah(66, "At-Tahrim", 12),
    surah(67, "Al-Mulk", 30),
    surah(68, "Al-Qalam", 52),
    surah(69, "Al-Haqqah", 52),
    surah(70, "Al-Ma'arij", 44),
    surah(71, "Nuh", 28),
    surah(72, "Al-Jinn", 28),
    surah(73, "Al-Muzzammil", 20),
    surah(74, "Al-Muddaththir", 56),
    surah(75, "Al-Qiyamah", 40),
    surah(76, "Al-Insan", 31),
    surah(77, "Al-Mursalat", 50),
    surah(78, "An-Naba", 40),
    surah(79, "An-Nazi'at", 46),
    surah(80, "'Abasa", 42),
    surah(81, "At-Takwir", 29),
    surah(82, "Al-Infitar", 19),
    surah(83, "Al-Mutaffifin", 36),
    surah(84, "Al-Inshiqaq", 25),
    surah(85, "Al-Buruj", 22),
    surah(86, "At-Tariq", 17),
    surah(87, "Al-A'la", 19),
    surah(88, "Al-Ghashiyah", 26),
    surah(89, "Al-Fajr", 30),
    surah(90, "Al-Balad", 20),
    surah(91, "Ash-Shams", 15),
    surah(92, "Al-Layl", 21),
    surah(93, "Ad-Duhaa", 11),
    surah(94, "Ash-Sharh", 8),
    surah(95, "At-Tin", 8),
    surah(96, "Al-'Alaq", 19),
    surah(97, "Al-Qadr", 5),
    surah(98, "Al-Bayyinah", 8),
    surah(99, "Az-Zalzalah", 8),
    surah(100, "Al-'Adiyat", 11),
    surah(101, "Al-Qari'ah", 11),
    surah(102, "At-Takathur", 8),
    surah(103, "Al-'Asr", 3),
    surah(104, "Al-Humazah", 9),
    surah(105, "Al-Fil", 5),
    surah(106, "Quraysh", 4),
    surah(107, "Al-Ma'un", 7),
    surah(108, "Al-Kawthar", 3),
    surah(109, "Al-Kafirun", 6),
    surah(110, "An-Nasr", 3),
    surah(111, "Al-Masad", 5),
    surah(112, "Al-Ikhlas", 4),
    surah(113, "Al-Falaq", 5),
    surah(114, "An-Nas", 6),
];

/// Look up a surah by its 1-based number.
pub fn surah_info(number: u16) -> Option<&'static SurahInfo> {
    SURAHS.get((number as usize).checked_sub(1)?)
}

/// One video file found in the video folder, mapped to its surah.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFile {
    pub surah: u16,
    pub path: PathBuf,
    pub file_name: String,
}

/// Videos found in the video folder, keyed by surah number.
#[derive(Debug, Default)]
pub struct VideoLibrary {
    pub by_surah: BTreeMap<u16, VideoFile>,
}

impl VideoLibrary {
    /// Scan `video_dir` for `.mp4` files named with a 3-digit surah prefix.
    ///
    /// Only the first 114 surahs are kept. When several files map to the same
    /// surah, the first one in file-name order wins.
    pub fn scan(video_dir: &Path) -> std::io::Result<Self> {
        let mut entries: Vec<(String, PathBuf)> = Vec::new();
        for entry in fs::read_dir(video_dir)? {
            let entry = entry?;
            let path = entry.path();
            let is_mp4 = path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("mp4"));
            if !is_mp4 {
                continue;
            }
            let file_name = entry.file_name().to_string_lossy().into_owned();
            entries.push((file_name, path));
        }
        entries.sort_by(|a, b| a.0.cmp(&b.0));

        let mut by_surah = BTreeMap::new();
        for (file_name, path) in entries {
            let Some(surah) = surah_number_from_filename(&file_name) else {
                continue;
            };
            by_surah.entry(surah).or_insert_with(|| VideoFile {
                surah,
                path,
                file_name,
            });
        }
        Ok(Self { by_surah })
    }

    pub fn get(&self, surah: u16) -> Option<&VideoFile> {
        self.by_surah.get(&surah)
    }

    pub fn len(&self) -> usize {
        self.by_surah.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_surah.is_empty()
    }
}

/// Parse the surah number from a video file name such as
/// `"001 Surah Al Fatiha ... .mp4"`.
///
/// The name must be at least 4 bytes long, start with three ASCII digits, and
/// the byte right after those digits must not be an ASCII alphanumeric
/// character (so both `"0012 ..."` and `"001x..."` are rejected). The number
/// must be in `1..=114`.
pub fn surah_number_from_filename(name: &str) -> Option<u16> {
    let bytes = name.as_bytes();
    if bytes.len() < 4 {
        return None;
    }
    if !bytes[..3].iter().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if bytes[3].is_ascii_alphanumeric() {
        return None;
    }
    let number = u16::from(bytes[0] - b'0') * 100
        + u16::from(bytes[1] - b'0') * 10
        + u16::from(bytes[2] - b'0');
    (1..=114).contains(&number).then_some(number)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn table_has_114_surahs_numbered_1_to_114() {
        assert_eq!(SURAHS.len(), 114);
        for (index, surah) in SURAHS.iter().enumerate() {
            assert_eq!(surah.number, (index + 1) as u16);
        }
    }

    #[test]
    fn total_ayahs_is_6236() {
        let total: u32 = SURAHS.iter().map(|surah| u32::from(surah.ayah_count)).sum();
        assert_eq!(total, 6236);
    }

    #[test]
    fn sample_names_and_counts() {
        let samples = [
            (1, "Al-Fatihah", 7),
            (2, "Al-Baqarah", 286),
            (36, "Ya-Sin", 83),
            (112, "Al-Ikhlas", 4),
            (114, "An-Nas", 6),
        ];
        for (number, name, ayah_count) in samples {
            let info = surah_info(number).unwrap();
            assert_eq!(info.number, number);
            assert_eq!(info.name, name);
            assert_eq!(info.ayah_count, ayah_count);
        }
        assert!(surah_info(0).is_none());
        assert!(surah_info(115).is_none());
    }

    #[test]
    fn filename_parsing() {
        assert_eq!(
            surah_number_from_filename(
                "001 Surah Al Fatiha with Tajweed by Mishary Al Afasy (iRecite).mp4"
            ),
            Some(1)
        );
        assert_eq!(
            surah_number_from_filename(
                "114 Surah An Nas with Tajweed by Mishary Al Afasy (iRecite).mp4"
            ),
            Some(114)
        );
        assert_eq!(surah_number_from_filename("000 x.mp4"), None);
        assert_eq!(surah_number_from_filename("115 x.mp4"), None);
        assert_eq!(surah_number_from_filename("12 x.mp4"), None);
        assert_eq!(surah_number_from_filename("abc.mp4"), None);
        assert_eq!(surah_number_from_filename("002x.mp4"), None);
    }

    #[test]
    fn scan_picks_valid_mp4_and_ignores_others() {
        let tmp = tempdir().unwrap();
        for name in [
            "001 a.mp4",
            "001 z duplicate.mp4",
            "002 b.mp4",
            "abc.mp4",
            "note.txt",
            "200 c.mp4",
        ] {
            fs::write(tmp.path().join(name), b"").unwrap();
        }

        let library = VideoLibrary::scan(tmp.path()).unwrap();

        assert_eq!(library.len(), 2);
        assert!(!library.is_empty());
        let first = library.get(1).unwrap();
        assert_eq!(first.surah, 1);
        assert_eq!(first.file_name, "001 a.mp4");
        assert_eq!(first.path, tmp.path().join("001 a.mp4"));
        assert!(library.get(2).is_some());
        assert!(library.get(3).is_none());
        assert!(VideoLibrary::scan(&tmp.path().join("missing")).is_err());
    }

    #[test]
    fn scan_real_folder_finds_all_114() {
        let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Al-Quran");
        if !folder.is_dir() {
            return;
        }

        let library = VideoLibrary::scan(&folder).unwrap();

        assert_eq!(library.len(), 114);
        assert!(library.get(1).is_some());
        assert!(library.get(2).is_some());
        assert!(library.get(114).is_some());
    }
}
