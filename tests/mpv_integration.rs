use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use eframe::egui;
use quran_player::looping::{Repeat, ab_loop_count};
use quran_player::mpv::{Format, Lib, Mpv, MpvEvent, PropValue, load_lib};
use quran_player::player::{SharedState, open_file, spawn_event_thread};
use quran_player::surahs::VideoLibrary;

/// libmpv/FFmpeg keep process-global log state, so several mpv cores running at
/// once can leak FFmpeg trace lines to stderr. Serialize the tests so only one
/// mpv instance is alive at a time.
static TEST_LOCK: Mutex<()> = Mutex::new(());

fn serialize() -> MutexGuard<'static, ()> {
    TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn video_001() -> PathBuf {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("Al-Quran");
    VideoLibrary::scan(&folder)
        .expect("folder Al-Quran harus bisa di-scan")
        .get(1)
        .expect("video surah 001 harus ditemukan")
        .path
        .clone()
}

fn mpv_offline() -> (Arc<Lib>, Mpv) {
    let lib = load_lib().expect("libmpv-2.dll harus bisa dimuat");
    let mpv = Mpv::new_with(lib.clone(), &[("vo", "null"), ("ao", "null")])
        .expect("instance mpv offline harus bisa dibuat");
    (lib, mpv)
}

fn load_video_001(mpv: &Mpv) {
    let path = video_001();
    let path = path.to_str().expect("path video 001 harus UTF-8");
    mpv.command(&["loadfile", path, "replace"])
        .expect("perintah loadfile harus diterima");
}

fn quit_and_destroy(mpv: &Mpv) {
    let _ = mpv.command(&["quit"]);
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if matches!(mpv.wait_event(0.1), MpvEvent::Shutdown) {
            break;
        }
    }
    mpv.destroy();
}

/// Wait up to `timeout` for the event thread to finish after `quit`.
fn joins_within(handle: std::thread::JoinHandle<()>, timeout: Duration) -> bool {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = handle.join();
        let _ = tx.send(());
    });
    rx.recv_timeout(timeout).is_ok()
}

#[test]
fn loads_file_and_reports_duration() {
    let _guard = serialize();
    let (_lib, mpv) = mpv_offline();
    mpv.observe_property(1, "duration", Format::Double)
        .expect("observe duration harus berhasil");
    load_video_001(&mpv);

    let deadline = Instant::now() + Duration::from_secs(10);
    let mut duration = None;
    while Instant::now() < deadline {
        if let MpvEvent::PropertyChange {
            id: 1,
            name,
            value: PropValue::Double(value),
        } = mpv.wait_event(0.1)
            && name == "duration"
            && (61.0..=64.0).contains(&value)
        {
            duration = Some(value);
            break;
        }
    }
    quit_and_destroy(&mpv);

    let duration =
        duration.expect("tidak ada PropertyChange duration dalam 61.0..=64.0 dalam 10 detik");
    assert!((61.0..=64.0).contains(&duration));
}

#[test]
fn seek_exact_lands_on_target_time() {
    let _guard = serialize();
    let (_lib, mpv) = mpv_offline();
    load_video_001(&mpv);

    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if mpv.get_property_f64("time-pos").is_ok_and(|pos| pos > 0.5) {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        Instant::now() < deadline,
        "time-pos tidak melewati 0.5 dalam 10 detik"
    );

    mpv.command(&["seek", "30", "absolute", "exact"])
        .expect("perintah seek harus diterima");

    let deadline = Instant::now() + Duration::from_secs(3);
    let mut landed = None;
    while Instant::now() < deadline {
        if let Ok(pos) = mpv.get_property_f64("time-pos")
            && (29.5..=30.5).contains(&pos)
        {
            landed = Some(pos);
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    quit_and_destroy(&mpv);

    let pos = landed.expect("time-pos tidak mendarat di 29.5..=30.5 dalam 3 detik setelah seek");
    assert!((29.5..=30.5).contains(&pos));
}

#[test]
fn property_change_events_are_delivered() {
    let _guard = serialize();
    let (_lib, mpv) = mpv_offline();
    mpv.observe_property(1, "time-pos", Format::Double)
        .expect("observe time-pos harus berhasil");
    load_video_001(&mpv);

    let deadline = Instant::now() + Duration::from_secs(3);
    let mut values: Vec<f64> = Vec::new();
    while Instant::now() < deadline && values.len() < 2 {
        if let MpvEvent::PropertyChange {
            id: 1,
            name,
            value: PropValue::Double(value),
        } = mpv.wait_event(0.1)
            && name == "time-pos"
            && values.last().is_none_or(|last| value > *last)
        {
            values.push(value);
        }
    }
    quit_and_destroy(&mpv);

    assert!(
        values.len() >= 2,
        "butuh >= 2 PropertyChange time-pos yang naik dalam 3 detik, dapat {values:?}"
    );
    assert!(values[1] > values[0]);
}

#[test]
fn ab_loop_properties_can_be_set_and_cleared() {
    let _guard = serialize();
    let (_lib, mpv) = mpv_offline();

    mpv.set_property_string("ab-loop-a", "1.000")
        .expect("set ab-loop-a harus berhasil");
    mpv.set_property_string("ab-loop-b", "2.000")
        .expect("set ab-loop-b harus berhasil");
    mpv.set_property_string("ab-loop-count", "2")
        .expect("set ab-loop-count harus berhasil");

    let a = mpv
        .get_property_string("ab-loop-a")
        .expect("get ab-loop-a harus berhasil");
    let a: f64 = a.parse().expect("ab-loop-a harus berupa angka");
    assert!((a - 1.0).abs() < 1e-3, "ab-loop-a ≈ 1.0, dapat {a}");

    mpv.set_property_string("ab-loop-a", "no")
        .expect("hapus ab-loop-a harus berhasil");
    mpv.set_property_string("ab-loop-b", "no")
        .expect("hapus ab-loop-b harus berhasil");
    mpv.set_property_string("ab-loop-count", "inf")
        .expect("reset ab-loop-count harus berhasil");

    assert_eq!(
        mpv.get_property_string("ab-loop-a")
            .expect("get ab-loop-a harus berhasil"),
        "no"
    );
    assert_eq!(
        mpv.get_property_string("ab-loop-b")
            .expect("get ab-loop-b harus berhasil"),
        "no"
    );

    quit_and_destroy(&mpv);
}

#[test]
fn ab_loop_count_matches_total_plays() {
    let _guard = serialize();
    let (_lib, mpv) = mpv_offline();
    load_video_001(&mpv);

    // Wait for playback to get going before arming the loop.
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if mpv.get_property_f64("time-pos").is_ok_and(|pos| pos > 0.3) {
            break;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    assert!(
        Instant::now() < deadline,
        "time-pos tidak melewati 0.3 dalam 10 detik"
    );

    mpv.set_property_string("ab-loop-a", "1.000")
        .expect("set ab-loop-a harus berhasil");
    mpv.set_property_string("ab-loop-b", "2.500")
        .expect("set ab-loop-b harus berhasil");
    mpv.set_property_string("ab-loop-count", &ab_loop_count(Repeat::N(2)))
        .expect("set ab-loop-count harus berhasil");

    // Repeat::N(2) means "play the segment twice in total": the first pass
    // wraps back once (2.5 -> 1.0) and the second pass continues past B.
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut prev: Option<f64> = None;
    let mut wraps = 0u32;
    let mut final_t = 0.0_f64;
    while Instant::now() < deadline {
        if let Ok(t) = mpv.get_property_f64("time-pos") {
            if let Some(prev_t) = prev
                && prev_t >= 2.40
                && t <= 1.9
                && t < prev_t
            {
                wraps += 1;
            }
            prev = Some(t);
            final_t = t;
            if t > 2.65 {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    quit_and_destroy(&mpv);

    assert_eq!(
        wraps, 1,
        "2 kali putar penuh harus 1 lompatan balik, dapat {wraps} (time-pos akhir {final_t})"
    );
    assert!(
        final_t > 2.65,
        "setelah 2 kali putar, pemutaran harus lanjut melewati B (2.5); time-pos akhir {final_t}"
    );
}

#[test]
fn loading_missing_file_reports_error_event() {
    let _guard = serialize();
    let (_lib, mpv) = mpv_offline();
    mpv.command(&["loadfile", "Z:/tidak/ada.mp4", "replace"])
        .expect("perintah loadfile harus diterima");

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut error = None;
    while Instant::now() < deadline {
        if let MpvEvent::EndFile { error: message, .. } = mpv.wait_event(0.1)
            && !message.is_empty()
        {
            error = Some(message);
            break;
        }
    }
    quit_and_destroy(&mpv);

    let message = error.expect("tidak ada EndFile dengan error dalam 5 detik");
    assert!(!message.is_empty());
}

#[test]
fn event_thread_updates_state_and_handles_load() {
    let _guard = serialize();
    let (_lib, mpv) = mpv_offline();
    let mpv = Arc::new(mpv);
    let state: SharedState = SharedState::default();
    let handle = spawn_event_thread(mpv.clone(), state.clone(), egui::Context::default());

    open_file(&mpv, &video_001(), 0.0).expect("open_file harus berhasil");

    let deadline = Instant::now() + Duration::from_secs(10);
    let mut reached = false;
    while Instant::now() < deadline {
        let current = state.lock().unwrap();
        if (61.0..=64.0).contains(&current.duration)
            && current.file_loaded_count == 1
            && current.time_pos > 0.5
        {
            reached = true;
            break;
        }
        drop(current);
        std::thread::sleep(Duration::from_millis(50));
    }

    let _ = mpv.command(&["quit"]);
    let joined = joins_within(handle, Duration::from_secs(3));
    mpv.destroy();

    let snapshot = state.lock().unwrap().clone();
    assert!(
        reached,
        "state tidak mencapai duration 61..=64, file_loaded_count 1, time_pos > 0.5 dalam 10 detik: {snapshot:?}"
    );
    assert!(
        joined,
        "event thread tidak berhenti dalam 3 detik setelah quit: {snapshot:?}"
    );
    assert!(
        (61.0..=64.0).contains(&snapshot.duration),
        "duration di luar 61..=64: {snapshot:?}"
    );
    assert_eq!(snapshot.file_loaded_count, 1);
    assert!(snapshot.time_pos > 0.5, "time_pos tidak maju: {snapshot:?}");
}

#[test]
fn event_thread_sets_failed_on_load_error() {
    let _guard = serialize();
    let (_lib, mpv) = mpv_offline();
    let mpv = Arc::new(mpv);
    let state: SharedState = SharedState::default();
    let handle = spawn_event_thread(mpv.clone(), state.clone(), egui::Context::default());

    open_file(&mpv, Path::new("Z:/tidak/ada.mp4"), 0.0).expect("open_file harus berhasil");

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut failed = false;
    while Instant::now() < deadline {
        let current = state.lock().unwrap();
        if current.failed.is_some() && current.file_loaded_count == 0 {
            failed = true;
            break;
        }
        drop(current);
        std::thread::sleep(Duration::from_millis(50));
    }

    let _ = mpv.command(&["quit"]);
    let joined = joins_within(handle, Duration::from_secs(3));
    mpv.destroy();

    let snapshot = state.lock().unwrap().clone();
    assert!(
        failed,
        "state.failed tidak terisi dalam 5 detik: {snapshot:?}"
    );
    assert_eq!(snapshot.file_loaded_count, 0);
    assert!(
        snapshot
            .failed
            .as_deref()
            .is_some_and(|msg| !msg.is_empty()),
        "pesan error kosong: {snapshot:?}"
    );
    assert!(
        joined,
        "event thread tidak berhenti dalam 3 detik setelah quit"
    );
}
