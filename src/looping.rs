use crate::i18n::Strings;
use crate::tags::{ACTIVE_EPS, TagBook};

/// Keeps a loop's end this far away from the very end of the video (seconds).
pub const VIDEO_END_MARGIN: f64 = 0.05;

/// End point of a range loop: a tag, or the end of the video.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToPoint {
    Tag(u64),
    VideoEnd,
}

/// Active loop mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopMode {
    Off,
    Segment,
    Range { from: u64, to: ToPoint },
}

/// How many times a loop plays before stopping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repeat {
    Inf,
    N(u32),
}

impl Repeat {
    pub const OPTIONS: [Repeat; 5] = [
        Repeat::Inf,
        Repeat::N(1),
        Repeat::N(3),
        Repeat::N(5),
        Repeat::N(10),
    ];

    /// Display label: "∞" for infinite, "{n}×" for a fixed count.
    pub fn label(&self) -> String {
        match self {
            Repeat::Inf => "∞".to_string(),
            Repeat::N(n) => format!("{n}×"),
        }
    }
}

/// Resolved `[start, end)` interval of a loop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoopInterval {
    pub start: f64,
    pub end: f64,
}

/// What to do with an active loop after a seek or tag jump.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LoopDecision {
    Keep,
    Retarget(LoopInterval),
    Off,
}

/// Why a loop could not be resolved; rendered for the UI in the active UI
/// language with [`LoopError::message`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopError {
    /// No loop mode is active.
    Inactive,
    /// The segment mode has no active tag at the playback position.
    NoActiveTag,
    /// The segment is empty (end not after start).
    SegmentTooShort,
    /// The range's start tag does not exist.
    FromTagNotFound,
    /// The range's end tag does not exist.
    ToTagNotFound,
    /// The range's end is not after its start.
    EndBeforeStart,
}

impl LoopError {
    /// Localized message suitable for showing to the user.
    pub fn message(&self, strings: &Strings) -> String {
        match self {
            LoopError::Inactive => strings.loop_err_inactive.to_string(),
            LoopError::NoActiveTag => strings.no_tag_at_position.to_string(),
            LoopError::SegmentTooShort => strings.loop_err_segment_too_short.to_string(),
            LoopError::FromTagNotFound => strings.loop_err_from_not_found.to_string(),
            LoopError::ToTagNotFound => strings.loop_err_to_not_found.to_string(),
            LoopError::EndBeforeStart => strings.loop_err_end_before_start.to_string(),
        }
    }
}

/// Loop interval for an active mode. `active_id` is the active tag id (for `Segment`).
/// Errors are [`LoopError`] values meant for the user.
pub fn loop_interval(
    mode: LoopMode,
    book: &TagBook,
    active_id: Option<u64>,
    duration: f64,
) -> Result<LoopInterval, LoopError> {
    match mode {
        LoopMode::Off => Err(LoopError::Inactive),
        LoopMode::Segment => {
            let id = active_id.ok_or(LoopError::NoActiveTag)?;
            let tag = book.get(id).ok_or(LoopError::NoActiveTag)?;
            let start = tag.start;
            let end = match book.next_tag_id(id).and_then(|next| book.get(next)) {
                Some(next) => next.start,
                None => duration - VIDEO_END_MARGIN,
            };
            if end <= start {
                return Err(LoopError::SegmentTooShort);
            }
            Ok(LoopInterval { start, end })
        }
        LoopMode::Range { from, to } => {
            let from_tag = book.get(from).ok_or(LoopError::FromTagNotFound)?;
            let start = from_tag.start;
            let end = match to {
                ToPoint::Tag(to_id) => book.get(to_id).ok_or(LoopError::ToTagNotFound)?.start,
                ToPoint::VideoEnd => duration - VIDEO_END_MARGIN,
            };
            if end <= start {
                return Err(LoopError::EndBeforeStart);
            }
            Ok(LoopInterval { start, end })
        }
    }
}

/// Value for mpv's `ab-loop-count` property: "inf" or a number.
///
/// mpv counts the jumps back to A, not the total passes: `ab-loop-count=1`
/// plays the segment twice (initial pass plus one jump back) and then
/// continues past B. `Repeat::N(n)` means "play the segment n times in
/// total", so mpv gets `n - 1` (`0` plays once and continues).
pub fn ab_loop_count(repeat: Repeat) -> String {
    match repeat {
        Repeat::Inf => "inf".to_string(),
        Repeat::N(n) => n.saturating_sub(1).to_string(),
    }
}

/// Decision after a seek/jump to `target_t` (only called while a loop is active).
pub fn decide_after_seek(
    mode: LoopMode,
    applied: Option<LoopInterval>,
    book: &TagBook,
    duration: f64,
    target_t: f64,
) -> LoopDecision {
    match mode {
        LoopMode::Off => LoopDecision::Keep,
        LoopMode::Segment => match book.active_tag(target_t) {
            Some(tag) => match loop_interval(mode, book, Some(tag.id), duration) {
                Ok(interval) => LoopDecision::Retarget(interval),
                Err(_) => LoopDecision::Off,
            },
            None => LoopDecision::Off,
        },
        LoopMode::Range { .. } => match applied {
            Some(interval)
                if target_t >= interval.start - ACTIVE_EPS && target_t < interval.end =>
            {
                LoopDecision::Keep
            }
            _ => LoopDecision::Off,
        },
    }
}

/// Slack before the loop start / after the loop end when deciding whether a
/// `time-pos` sample belongs to the loop (seconds). The end slack also covers
/// the small end shift the app applies to loops that run to the video end.
const INSIDE_START_SLACK: f64 = 0.1;
const INSIDE_END_SLACK: f64 = 0.05;

/// Detects completion of a fixed `Repeat::N` from a stream of `time-pos` values.
pub struct RepeatTracker {
    wraps: u32,
    prev_t: Option<f64>,
    /// A sample inside the loop was observed since the last reset.
    seen_inside: bool,
}

impl RepeatTracker {
    pub fn new() -> Self {
        Self {
            wraps: 0,
            prev_t: None,
            seen_inside: false,
        }
    }

    pub fn reset(&mut self) {
        self.wraps = 0;
        self.prev_t = None;
        self.seen_inside = false;
    }

    /// Whether `t` is a plausible playback position inside the loop.
    ///
    /// `time-pos` is updated asynchronously while a seek is in flight, so the
    /// first sample after a (re)activation can still be the old playback
    /// position. Samples that are not inside the loop can neither count as a
    /// wrap nor complete the repeat.
    fn inside(interval: &LoopInterval, t: f64) -> bool {
        t >= interval.start - INSIDE_START_SLACK && t <= interval.end + INSIDE_END_SLACK
    }

    /// Feed one `time-pos` sample; `true` once N plays finished and `t` passed `end`.
    ///
    /// A wrap is only counted when the previous sample was inside the loop as
    /// well, and completion requires that a sample inside the loop has been
    /// observed since the last [`Self::reset`].
    pub fn on_time(&mut self, t: f64, interval: &LoopInterval, repeat: Repeat) -> bool {
        if let Some(prev) = self.prev_t
            && Self::inside(interval, prev)
            && prev >= interval.end - 0.25
            && t <= interval.start + 0.5
            && t < prev
        {
            self.wraps += 1;
        }
        if Self::inside(interval, t) {
            self.seen_inside = true;
        }
        self.prev_t = Some(t);

        let past_end = t > interval.end + 0.05;
        match repeat {
            Repeat::Inf => false,
            Repeat::N(1) => self.seen_inside && past_end,
            Repeat::N(n) => self.seen_inside && self.wraps >= n.saturating_sub(1) && past_end,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tags::TagBook;

    const DURATION: f64 = 100.0;

    fn book_with(tags: &[(u16, f64)]) -> TagBook {
        let mut sorted = tags.to_vec();
        sorted.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut book = TagBook::empty(2, 286);
        for (ayah, start) in sorted {
            book.add_tag(ayah, start, None, None).unwrap();
        }
        book
    }

    #[test]
    fn segment_middle_and_last() {
        let book = book_with(&[(1, 10.0), (2, 20.0)]);
        assert_eq!(
            loop_interval(LoopMode::Segment, &book, Some(1), DURATION),
            Ok(LoopInterval {
                start: 10.0,
                end: 20.0
            })
        );
        assert_eq!(
            loop_interval(LoopMode::Segment, &book, Some(2), DURATION),
            Ok(LoopInterval {
                start: 20.0,
                end: 99.95
            })
        );
    }

    fn id_strings() -> &'static Strings {
        crate::i18n::default_language().strings
    }

    fn en_strings() -> &'static Strings {
        crate::i18n::language("en").unwrap().strings
    }

    #[test]
    fn segment_without_active_is_err() {
        let book = book_with(&[(1, 10.0), (2, 20.0)]);
        let err = loop_interval(LoopMode::Segment, &book, None, DURATION).unwrap_err();
        assert_eq!(err, LoopError::NoActiveTag);
        assert_eq!(
            loop_interval(LoopMode::Segment, &book, Some(99), DURATION),
            Err(LoopError::NoActiveTag)
        );
    }

    #[test]
    fn segment_zero_length_is_err() {
        let book = book_with(&[(1, 10.0), (2, 10.0)]);
        let err = loop_interval(LoopMode::Segment, &book, Some(1), DURATION).unwrap_err();
        assert_eq!(err, LoopError::SegmentTooShort);
    }

    #[test]
    fn segment_last_tag_too_close_to_end_is_err() {
        let book = book_with(&[(1, 99.96)]);
        let err = loop_interval(LoopMode::Segment, &book, Some(1), DURATION).unwrap_err();
        assert_eq!(err, LoopError::SegmentTooShort);
    }

    #[test]
    fn range_tag_to_tag() {
        let book = book_with(&[(1, 10.0), (2, 20.0), (3, 30.0)]);
        let result = loop_interval(
            LoopMode::Range {
                from: 1,
                to: ToPoint::Tag(3),
            },
            &book,
            None,
            DURATION,
        );
        assert_eq!(
            result,
            Ok(LoopInterval {
                start: 10.0,
                end: 30.0
            })
        );
    }

    #[test]
    fn range_to_video_end() {
        let book = book_with(&[(1, 10.0), (2, 20.0), (3, 30.0)]);
        let result = loop_interval(
            LoopMode::Range {
                from: 3,
                to: ToPoint::VideoEnd,
            },
            &book,
            None,
            DURATION,
        );
        assert_eq!(
            result,
            Ok(LoopInterval {
                start: 30.0,
                end: 99.95
            })
        );
    }

    #[test]
    fn range_invalid_cases() {
        let book = book_with(&[(1, 10.0), (2, 20.0), (3, 30.0)]);

        let err = loop_interval(
            LoopMode::Range {
                from: 2,
                to: ToPoint::Tag(2),
            },
            &book,
            None,
            DURATION,
        )
        .unwrap_err();
        assert_eq!(err, LoopError::EndBeforeStart);

        let err = loop_interval(
            LoopMode::Range {
                from: 3,
                to: ToPoint::Tag(2),
            },
            &book,
            None,
            DURATION,
        )
        .unwrap_err();
        assert_eq!(err, LoopError::EndBeforeStart);

        let err = loop_interval(
            LoopMode::Range {
                from: 99,
                to: ToPoint::Tag(2),
            },
            &book,
            None,
            DURATION,
        )
        .unwrap_err();
        assert_eq!(err, LoopError::FromTagNotFound);

        let err = loop_interval(
            LoopMode::Range {
                from: 1,
                to: ToPoint::Tag(99),
            },
            &book,
            None,
            DURATION,
        )
        .unwrap_err();
        assert_eq!(err, LoopError::ToTagNotFound);

        let late = book_with(&[(1, 99.96)]);
        let err = loop_interval(
            LoopMode::Range {
                from: 1,
                to: ToPoint::VideoEnd,
            },
            &late,
            None,
            DURATION,
        )
        .unwrap_err();
        assert_eq!(err, LoopError::EndBeforeStart);

        let err = loop_interval(LoopMode::Off, &book, None, DURATION).unwrap_err();
        assert_eq!(err, LoopError::Inactive);
    }

    #[test]
    fn loop_error_messages_are_localized() {
        let cases = [
            (LoopError::Inactive, "tidak aktif", "not active"),
            (LoopError::NoActiveTag, "Belum ada tag", "No tag"),
            (LoopError::SegmentTooShort, "terlalu pendek", "too short"),
            (LoopError::FromTagNotFound, "awal loop", "start tag"),
            (LoopError::ToTagNotFound, "akhir loop", "end tag"),
            (LoopError::EndBeforeStart, "harus setelah", "must be after"),
        ];
        for (err, id_part, en_part) in cases {
            let id_msg = err.message(id_strings());
            let en_msg = err.message(en_strings());
            assert!(id_msg.contains(id_part), "id: {id_msg}");
            assert!(en_msg.contains(en_part), "en: {en_msg}");
            assert!(!en_msg.contains("Loop dimatikan"), "en: {en_msg}");
        }
    }

    #[test]
    fn ab_loop_count_values() {
        // mpv's ab-loop-count counts jumps back to A, so N total plays need N - 1.
        assert_eq!(ab_loop_count(Repeat::Inf), "inf");
        assert_eq!(ab_loop_count(Repeat::N(1)), "0");
        assert_eq!(ab_loop_count(Repeat::N(3)), "2");
        assert_eq!(ab_loop_count(Repeat::N(10)), "9");
        assert_eq!(ab_loop_count(Repeat::N(0)), "0");
    }

    #[test]
    fn repeat_labels_and_options() {
        assert_eq!(
            Repeat::OPTIONS,
            [
                Repeat::Inf,
                Repeat::N(1),
                Repeat::N(3),
                Repeat::N(5),
                Repeat::N(10)
            ]
        );
        assert_eq!(Repeat::Inf.label(), "∞");
        assert_eq!(Repeat::N(1).label(), "1×");
        assert_eq!(Repeat::N(3).label(), "3×");
        assert_eq!(Repeat::N(10).label(), "10×");
    }

    #[test]
    fn decide_segment_retargets_to_active_tag() {
        let book = book_with(&[(1, 10.0), (2, 20.0), (3, 30.0)]);
        let applied = Some(LoopInterval {
            start: 10.0,
            end: 20.0,
        });

        assert_eq!(
            decide_after_seek(LoopMode::Segment, applied, &book, DURATION, 20.0),
            LoopDecision::Retarget(LoopInterval {
                start: 20.0,
                end: 30.0
            })
        );
        assert_eq!(
            decide_after_seek(LoopMode::Segment, applied, &book, DURATION, 25.0),
            LoopDecision::Retarget(LoopInterval {
                start: 20.0,
                end: 30.0
            })
        );
        assert_eq!(
            decide_after_seek(LoopMode::Segment, applied, &book, DURATION, 5.0),
            LoopDecision::Off
        );
        assert_eq!(
            decide_after_seek(LoopMode::Segment, applied, &book, DURATION, 35.0),
            LoopDecision::Retarget(LoopInterval {
                start: 30.0,
                end: 99.95
            })
        );
    }

    #[test]
    fn decide_range_keeps_inside_turns_off_outside() {
        let book = book_with(&[(1, 10.0), (2, 20.0), (3, 30.0)]);
        let applied = Some(LoopInterval {
            start: 10.0,
            end: 30.0,
        });
        let mode = LoopMode::Range {
            from: 1,
            to: ToPoint::Tag(3),
        };

        for t in [10.0, 15.0, 29.99] {
            assert_eq!(
                decide_after_seek(mode, applied, &book, DURATION, t),
                LoopDecision::Keep,
                "t={t}"
            );
        }
        for t in [30.0, 9.9, 40.0] {
            assert_eq!(
                decide_after_seek(mode, applied, &book, DURATION, t),
                LoopDecision::Off,
                "t={t}"
            );
        }
        assert_eq!(
            decide_after_seek(mode, None, &book, DURATION, 15.0),
            LoopDecision::Off
        );
    }

    #[test]
    fn decide_off_is_keep() {
        let book = book_with(&[(1, 10.0)]);
        assert_eq!(
            decide_after_seek(LoopMode::Off, None, &book, DURATION, 15.0),
            LoopDecision::Keep
        );
    }

    #[test]
    fn tracker_n2_finishes_after_two_plays() {
        let interval = LoopInterval {
            start: 10.0,
            end: 12.0,
        };
        let mut tracker = RepeatTracker::new();
        for t in [10.0, 10.5, 11.0, 11.9, 10.05, 10.5, 11.0, 11.9] {
            assert!(!tracker.on_time(t, &interval, Repeat::N(2)), "t={t}");
        }
        assert!(tracker.on_time(12.1, &interval, Repeat::N(2)));
    }

    #[test]
    fn tracker_n1_finishes_after_one_play() {
        let interval = LoopInterval {
            start: 10.0,
            end: 12.0,
        };
        let mut tracker = RepeatTracker::new();
        for t in [10.0, 11.0, 11.9] {
            assert!(!tracker.on_time(t, &interval, Repeat::N(1)), "t={t}");
        }
        assert!(tracker.on_time(12.1, &interval, Repeat::N(1)));
    }

    #[test]
    fn tracker_inf_never_finishes() {
        let interval = LoopInterval {
            start: 10.0,
            end: 12.0,
        };
        let mut tracker = RepeatTracker::new();
        for t in [10.0, 11.9, 10.05, 11.9, 12.5] {
            assert!(!tracker.on_time(t, &interval, Repeat::Inf), "t={t}");
        }
    }

    #[test]
    fn tracker_reset_clears_wraps() {
        let interval = LoopInterval {
            start: 10.0,
            end: 12.0,
        };
        let mut tracker = RepeatTracker::new();
        for t in [10.0, 11.9, 10.05] {
            assert!(!tracker.on_time(t, &interval, Repeat::N(2)), "t={t}");
        }
        tracker.reset();

        for t in [10.0, 11.9, 12.1] {
            assert!(!tracker.on_time(t, &interval, Repeat::N(2)), "t={t}");
        }
        // 12.1 is past the loop end and cannot serve as the pre-wrap sample:
        // return inside the loop before the wrap.
        assert!(!tracker.on_time(11.9, &interval, Repeat::N(2)));
        assert!(!tracker.on_time(10.05, &interval, Repeat::N(2)));
        assert!(!tracker.on_time(11.9, &interval, Repeat::N(2)));
        assert!(tracker.on_time(12.1, &interval, Repeat::N(2)));
    }

    #[test]
    fn tracker_n1_ignores_stale_sample_after_end() {
        let interval = LoopInterval {
            start: 10.0,
            end: 12.0,
        };
        let mut tracker = RepeatTracker::new();
        // Stale pre-seek samples from after the new loop end must not complete N(1).
        assert!(!tracker.on_time(30.0, &interval, Repeat::N(1)));
        assert!(!tracker.on_time(12.1, &interval, Repeat::N(1)));
        // Once a sample inside the loop is seen, normal completion works.
        assert!(!tracker.on_time(10.0, &interval, Repeat::N(1)));
        assert!(!tracker.on_time(11.9, &interval, Repeat::N(1)));
        assert!(tracker.on_time(12.1, &interval, Repeat::N(1)));
    }

    #[test]
    fn tracker_n2_stale_sample_does_not_count_as_wrap() {
        let interval = LoopInterval {
            start: 10.0,
            end: 12.0,
        };
        let mut tracker = RepeatTracker::new();
        // A stale sample far after the loop, then the seek landing at the start:
        // the jump from the stale position must not count as a wrap.
        assert!(!tracker.on_time(30.0, &interval, Repeat::N(2)));
        assert!(!tracker.on_time(10.05, &interval, Repeat::N(2)));
        // The first pass alone (no wrap) must not finish N(2).
        assert!(!tracker.on_time(11.9, &interval, Repeat::N(2)));
        assert!(!tracker.on_time(12.1, &interval, Repeat::N(2)));
    }

    #[test]
    fn tracker_requires_inside_sample_since_reset() {
        let interval = LoopInterval {
            start: 10.0,
            end: 12.0,
        };
        let mut tracker = RepeatTracker::new();
        // Samples that never fall inside the loop cannot complete a repeat.
        for t in [30.0, 25.0, 13.0, 12.5] {
            assert!(!tracker.on_time(t, &interval, Repeat::N(1)), "t={t}");
        }
        // An inside sample arms completion.
        assert!(!tracker.on_time(10.0, &interval, Repeat::N(1)));
        assert!(tracker.on_time(12.1, &interval, Repeat::N(1)));
        // reset() clears the seen-inside state again.
        tracker.reset();
        assert!(!tracker.on_time(12.1, &interval, Repeat::N(1)));
        assert!(!tracker.on_time(10.0, &interval, Repeat::N(1)));
        assert!(tracker.on_time(12.1, &interval, Repeat::N(1)));
    }

    #[test]
    fn tracker_video_end_interval_completes_at_duration() {
        // `check_repeat_exhausted` passes video-end loops with `end - 0.01`;
        // mpv's EOF time-pos is exactly `duration` (= original end + 0.05).
        let tracked = LoopInterval {
            start: 60.0,
            end: 62.2159,
        };
        let duration = 62.2759;
        let mut tracker = RepeatTracker::new();
        // Two passes: one wrap back to 60, then the final pass to EOF.
        for t in [60.0, 61.0, 62.1, 62.16, 60.0, 62.16] {
            assert!(!tracker.on_time(t, &tracked, Repeat::N(2)), "t={t}");
        }
        assert!(tracker.on_time(duration, &tracked, Repeat::N(2)));
    }
}
