//! Shared mpv state, the event thread that keeps it up to date, and
//! high-level playback commands.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;

use eframe::egui;

use crate::looping::{LoopInterval, Repeat, ab_loop_count};
use crate::mpv::{Format, Mpv, MpvError, MpvEvent, PropValue};

pub const OBS_TIME_POS: u64 = 1;
pub const OBS_DURATION: u64 = 2;
pub const OBS_PAUSE: u64 = 3;
pub const OBS_EOF: u64 = 4;
pub const OBS_SPEED: u64 = 5;
pub const OBS_VOLUME: u64 = 6;
pub const OBS_MUTE: u64 = 7;

/// Last known mpv properties plus bookkeeping for the UI.
#[derive(Debug, Clone)]
pub struct MpvState {
    pub time_pos: f64,
    pub duration: f64,
    pub paused: bool,
    pub eof: bool,
    pub speed: f64,
    pub volume: f64,
    pub mute: bool,
    /// Incremented on every `MPV_EVENT_FILE_LOADED`.
    pub file_loaded_count: u32,
    /// Last load error message (from `MPV_EVENT_END_FILE`), cleared on success.
    pub failed: Option<String>,
}

impl Default for MpvState {
    fn default() -> Self {
        Self {
            time_pos: 0.0,
            duration: 0.0,
            paused: false,
            eof: false,
            speed: 1.0,
            volume: 100.0,
            mute: false,
            file_loaded_count: 0,
            failed: None,
        }
    }
}

pub type SharedState = Arc<Mutex<MpvState>>;

fn lock(state: &SharedState) -> MutexGuard<'_, MpvState> {
    state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Apply a `PropertyChange` value to `state`; returns whether anything changed.
fn apply_property(state: &mut MpvState, id: u64, value: PropValue) -> bool {
    match (id, value) {
        (OBS_TIME_POS, PropValue::Double(v)) if v.is_finite() => {
            state.time_pos = v.max(0.0);
            true
        }
        (OBS_DURATION, PropValue::Double(v)) if v.is_finite() => {
            state.duration = v.max(0.0);
            true
        }
        (OBS_PAUSE, PropValue::Flag(v)) => {
            state.paused = v;
            true
        }
        (OBS_EOF, PropValue::Flag(v)) => {
            state.eof = v;
            true
        }
        (OBS_SPEED, PropValue::Double(v)) if v.is_finite() => {
            state.speed = v;
            true
        }
        (OBS_VOLUME, PropValue::Double(v)) if v.is_finite() => {
            state.volume = v;
            true
        }
        (OBS_MUTE, PropValue::Flag(v)) => {
            state.mute = v;
            true
        }
        _ => false,
    }
}

/// Spawn the thread that observes mpv properties and forwards events into
/// `state`, requesting a repaint on `ctx` whenever the state changes.
pub fn spawn_event_thread(mpv: Arc<Mpv>, state: SharedState, ctx: egui::Context) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let observed = [
            (OBS_TIME_POS, "time-pos", Format::Double),
            (OBS_DURATION, "duration", Format::Double),
            (OBS_PAUSE, "pause", Format::Flag),
            (OBS_EOF, "eof-reached", Format::Flag),
            (OBS_SPEED, "speed", Format::Double),
            (OBS_VOLUME, "volume", Format::Double),
            (OBS_MUTE, "mute", Format::Flag),
        ];
        for (id, name, format) in observed {
            let _ = mpv.observe_property(id, name, format);
        }

        loop {
            let changed = match mpv.wait_event(0.1) {
                MpvEvent::PropertyChange { id, value, .. } => {
                    apply_property(&mut lock(&state), id, value)
                }
                MpvEvent::FileLoaded => {
                    let mut guard = lock(&state);
                    guard.file_loaded_count = guard.file_loaded_count.saturating_add(1);
                    guard.failed = None;
                    true
                }
                MpvEvent::EndFile { error, .. } => {
                    if error.is_empty() {
                        false
                    } else {
                        lock(&state).failed = Some(error);
                        true
                    }
                }
                MpvEvent::Shutdown => break,
                MpvEvent::Other(_) | MpvEvent::None => false,
            };
            if changed {
                ctx.request_repaint();
            }
        }
    })
}

/// Load `path` with `replace`, starting playback at `start_sec` seconds.
pub fn open_file(mpv: &Mpv, path: &Path, start_sec: f64) -> Result<(), MpvError> {
    // `start` is a time option: libmpv rejects MPV_FORMAT_DOUBLE for it and
    // expects the string form (seconds, e.g. "12.500").
    mpv.set_property_string("start", &format!("{start_sec:.3}"))?;
    mpv.command(&["loadfile", &path.to_string_lossy(), "replace"])
}

/// Seek to an absolute position in seconds, landing as exactly as mpv can.
pub fn seek_exact(mpv: &Mpv, secs: f64) -> Result<(), MpvError> {
    let target = format!("{secs:.3}");
    mpv.command(&["seek", &target, "absolute", "exact"])
}

/// Whether a saved `last_position` is a usable resume point for a video of
/// `duration` seconds: at least 1 s in and not within the last second before
/// the end. A position at/near EOF or beyond the duration (e.g. the video was
/// replaced by a shorter one) starts from 0 instead.
pub fn can_resume(pos: f64, duration: f64) -> bool {
    pos >= 1.0 && pos < duration - 1.0
}

/// Arm mpv's A-B loop for `iv`, repeating as configured by `repeat`.
pub fn set_ab_loop(mpv: &Mpv, iv: &LoopInterval, repeat: Repeat) -> Result<(), MpvError> {
    let start = format!("{:.3}", iv.start);
    let end = format!("{:.3}", iv.end);
    mpv.set_property_string("ab-loop-a", &start)?;
    mpv.set_property_string("ab-loop-b", &end)?;
    mpv.set_property_string("ab-loop-count", &ab_loop_count(repeat))
}

/// Turn off mpv's A-B loop.
pub fn clear_ab_loop(mpv: &Mpv) -> Result<(), MpvError> {
    mpv.set_property_string("ab-loop-a", "no")?;
    mpv.set_property_string("ab-loop-b", "no")?;
    mpv.set_property_string("ab-loop-count", "inf")
}

#[cfg(test)]
mod tests {
    use super::can_resume;

    #[test]
    fn can_resume_requires_one_second_margins() {
        assert!(!can_resume(0.0, 62.3));
        assert!(!can_resume(0.999, 62.3));
        assert!(can_resume(1.0, 62.3));
        assert!(can_resume(12.646, 62.3));
        // Within the last second of the video: start from 0 instead.
        assert!(!can_resume(61.3, 62.3));
        assert!(!can_resume(61.8, 62.3));
        assert!(!can_resume(62.3, 62.3));
        // Position beyond the current duration (shorter replacement video).
        assert!(!can_resume(100.0, 59.4));
        // Very short videos have no usable resume window.
        assert!(!can_resume(1.0, 1.5));
        assert!(!can_resume(1.0, 2.0));
        assert!(can_resume(1.0, 2.5));
    }
}
