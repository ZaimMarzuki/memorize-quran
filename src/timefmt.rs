//! Formatting helpers for playback and tag times shown in the UI.

use crate::tags::round_ms;

/// Format a playback position: `MM:SS.d` below one hour (e.g. `"01:02.3"`),
/// `H:MM:SS` from one hour on (e.g. `"2:05:50"`).
pub fn format_time(t: f64) -> String {
    // Round to tenths first so a carry (e.g. 59.96 s) shows as "01:00.0"
    // instead of "00:60.0". `f64::max` maps NaN to 0.0.
    let tenths = (t.max(0.0) * 10.0).round() as u64;
    if tenths >= 36_000 {
        let total = tenths / 10;
        format!(
            "{}:{:02}:{:02}",
            total / 3600,
            (total % 3600) / 60,
            total % 60
        )
    } else {
        format!(
            "{:02}:{:02}.{}",
            tenths / 600,
            (tenths % 600) / 10,
            tenths % 10
        )
    }
}

/// Format a tag start time: `MM:SS.mmm` below one hour (e.g. `"01:04.800"`),
/// `H:MM:SS.mmm` from one hour on (e.g. `"2:05:50.660"`).
pub fn format_tag_time(t: f64) -> String {
    // Tags are stored rounded to milliseconds; count whole milliseconds so
    // float formatting cannot produce artifacts such as "01:04.799".
    let ms = (round_ms(t.max(0.0)) * 1000.0).round() as u64;
    if ms >= 3_600_000 {
        let total = ms / 1000;
        format!(
            "{}:{:02}:{:02}.{:03}",
            total / 3600,
            (total % 3600) / 60,
            total % 60,
            ms % 1000
        )
    } else {
        format!(
            "{:02}:{:02}.{:03}",
            ms / 60_000,
            (ms % 60_000) / 1000,
            ms % 1000
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_time_below_hour() {
        assert_eq!(format_time(0.0), "00:00.0");
        assert_eq!(format_time(62.275), "01:02.3");
        assert_eq!(format_time(65.0), "01:05.0");
        assert_eq!(format_time(3599.9), "59:59.9");
        assert_eq!(format_time(-5.0), "00:00.0");
        assert_eq!(format_time(59.96), "01:00.0");
    }

    #[test]
    fn format_time_with_hour() {
        assert_eq!(format_time(3600.0), "1:00:00");
        assert_eq!(format_time(7550.66), "2:05:50");
    }

    #[test]
    fn format_tag_time() {
        // The test name shadows the glob-imported function, so qualify it.
        assert_eq!(super::format_tag_time(0.0), "00:00.000");
        assert_eq!(super::format_tag_time(64.8), "01:04.800");
        assert_eq!(super::format_tag_time(85.1234), "01:25.123");
        assert_eq!(super::format_tag_time(7550.66), "2:05:50.660");
    }
}
