//! Follows Forever's combat log live: the newest `Logs/WoWCombatLog-*.txt`
//! (one file per game session - a new one appears when the game starts or
//! logging is turned on again), polled once a second from a byte offset that
//! survives restarts (`forever_combat_log.chk`). Lines go through
//! forever_log::FightTracker; a pull start is announced to the website right
//! away, a finished fight goes to forever_fight_queue for upload.
//!
//! The SoT addon turns combat logging on inside raids and dungeons, so there
//! is no switch here: whatever has ENCOUNTER markers is a fight. Where a raid
//! or dungeon run begins and ends is the website's call (pulls + SoT's own
//! raid records), not the Companion's.

use crate::forever_fight_queue;
use crate::forever_log::{FightEvent, FightTracker};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime};
use tauri::{AppHandle, Emitter, Manager};

const POLL: Duration = Duration::from_secs(1);
/// An open fight with no new lines for this long is closed as incomplete
/// (disconnect, game closed mid-fight).
const IDLE_CLOSE: Duration = Duration::from_secs(10 * 60);
/// How often queued fights are retried (no network, not signed in, the
/// website down).
const RETRY: Duration = Duration::from_secs(60);
/// A pull is announced as live only if it started this recently - a log
/// read late (the Companion started after the game) doesn't ping the site
/// about pulls from an hour ago.
const LIVE_WINDOW_MS: i64 = 5 * 60 * 1000;
/// With no checkpoint yet, a log written to within this long is read from
/// its start (this evening's session); an older one only from its end.
const FRESH_LOG: Duration = Duration::from_secs(12 * 60 * 60);

static EPOCH: AtomicU64 = AtomicU64::new(0);
static IMPORTING: AtomicBool = AtomicBool::new(false);

fn is_session_log(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with("WoWCombatLog-") && n.ends_with(".txt"))
}

fn session_logs(logs_dir: &Path) -> Vec<(PathBuf, SystemTime)> {
    let Ok(entries) = std::fs::read_dir(logs_dir) else {
        return Vec::new();
    };
    let mut out: Vec<(PathBuf, SystemTime)> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| is_session_log(p))
        .filter_map(|p| {
            let modified = std::fs::metadata(&p).and_then(|m| m.modified()).ok()?;
            Some((p, modified))
        })
        .collect();
    out.sort_by_key(|(_, m)| *m);
    out
}

fn file_name(path: &Path) -> String {
    path.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string()
}

/// Complete lines written since `offset`, and the offset after the last
/// one (a line still being written waits for the next poll). Bytes, not
/// read_line: a name the game wrote in another encoding must not stall the
/// reader on a UTF-8 error. A file shorter than `offset` is read from 0.
fn read_new_lines(path: &Path, offset: u64) -> (Vec<String>, u64) {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut file) = std::fs::File::open(path) else {
        return (Vec::new(), offset);
    };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let start = if len < offset { 0 } else { offset };
    let mut bytes = Vec::new();
    if file.seek(SeekFrom::Start(start)).is_err() || file.read_to_end(&mut bytes).is_err() {
        return (Vec::new(), start);
    }
    let Some(last_newline) = bytes.iter().rposition(|&b| b == b'\n') else {
        return (Vec::new(), start);
    };
    let lines = String::from_utf8_lossy(&bytes[..last_newline])
        .lines()
        .map(|l| l.trim_end().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    (lines, start + last_newline as u64 + 1)
}

#[derive(Serialize, Deserialize, Default)]
struct Checkpoint {
    path: String,
    offset: u64,
}

fn config_file(app: &AppHandle, name: &str) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join(name))
}

fn load_checkpoint(app: &AppHandle) -> Option<Checkpoint> {
    let raw = std::fs::read_to_string(config_file(app, "forever_combat_log.chk")?).ok()?;
    serde_json::from_str(&raw).ok()
}

fn save_checkpoint(app: &AppHandle, path: &Path, offset: u64) {
    let Some(file) = config_file(app, "forever_combat_log.chk") else {
        return;
    };
    let checkpoint = Checkpoint {
        path: path.to_string_lossy().to_string(),
        offset,
    };
    if let Ok(raw) = serde_json::to_string(&checkpoint) {
        let _ = std::fs::write(file, raw);
    }
}

fn now_ms() -> i64 {
    crate::sync_log::now_ms()
}

/// Acts on what the tracker reported. With automatic upload on (the
/// default) fights are queued for upload - live ones and those fetched from
/// older logs alike (owner, 2026-12-08: "it would sync everything") - and a
/// live pull's start is announced. With it off, fights are held for the
/// player to upload or ignore, and nothing is sent.
fn handle(app: &AppHandle, events: Vec<FightEvent>, live: bool) {
    if events.is_empty() {
        return;
    }
    let auto = !crate::settings::load_settings(app)
        .map(|s| s.auto_upload_fights_off)
        .unwrap_or(false);
    let announce = live && auto;
    let mut queued = false;
    for event in events {
        match event {
            FightEvent::PullStarted { encounter, zone } => {
                if announce && now_ms() - encounter.started_at_ms < LIVE_WINDOW_MS {
                    let _ = app.emit("forever-pull-started", &encounter);
                    forever_fight_queue::announce_pull(app, &encounter, zone);
                }
            }
            FightEvent::InstanceLeft { instance_id, instance_uid, zone, left_at_ms } => {
                // Only when it happens now: the Logs view closes the run
                // that's going on, the website ends its "in progress".
                if live && now_ms() - left_at_ms < LIVE_WINDOW_MS + crate::forever_log::LEFT_CONFIRM_MS {
                    let payload = serde_json::json!({
                        "instanceId": instance_id,
                        "instanceUid": instance_uid,
                        "zone": zone,
                        "leftAtMs": left_at_ms,
                    });
                    let _ = app.emit("forever-instance-left", &payload);
                    if auto {
                        forever_fight_queue::announce_left(app, instance_id, instance_uid, zone, left_at_ms);
                    }
                }
            }
            FightEvent::Finished(fight) => {
                let stored = if auto {
                    forever_fight_queue::enqueue(app, &fight)
                } else {
                    forever_fight_queue::hold(app, &fight)
                };
                match stored {
                    Ok(()) => queued = true,
                    Err(e) => crate::debug_log::verbose(app, "forever_fight_queue", &e),
                }
            }
        }
    }
    if queued {
        let _ = app.emit("forever-fights-changed", ());
        if auto {
            forever_fight_queue::upload_pending(app);
        }
    }
}

/// The log being followed.
struct Followed {
    path: PathBuf,
    offset: u64,
    tracker: FightTracker,
    last_line: Instant,
}

/// Starts following `path`. A checkpoint for this very file resumes there,
/// after replaying the part before it into the tracker (events dropped) so
/// it knows the session's header, zone, pets and a fight still open.
fn follow(app: &AppHandle, path: PathBuf, modified: SystemTime, fresh_file: bool) -> Followed {
    let mut tracker = FightTracker::new(&file_name(&path));
    let len = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let offset = match load_checkpoint(app) {
        Some(c) if c.path == path.to_string_lossy() && c.offset <= len => c.offset,
        // A file that appeared while the Companion was running: all of it.
        _ if fresh_file => 0,
        _ if modified.elapsed().unwrap_or(Duration::MAX) < FRESH_LOG => 0,
        _ => len,
    };
    if offset > 0 {
        if let Ok(bytes) = std::fs::read(&path) {
            let end = (offset as usize).min(bytes.len());
            for line in String::from_utf8_lossy(&bytes[..end]).lines() {
                tracker.record_line(line.trim_end());
            }
        }
    }
    Followed {
        path,
        offset,
        tracker,
        last_line: Instant::now(),
    }
}

/// Stops following; returns the new epoch, which ends the earlier thread.
pub fn stop_forever_log_watch() -> u64 {
    EPOCH.fetch_add(1, Ordering::SeqCst) + 1
}

/// (Re)starts following `<game_path>/Logs`, replacing any earlier watch.
/// Called with the other watchers (commands::restart_watchers) for Forever.
pub fn watch_forever_log(app: &AppHandle, game_path: &Path) {
    let epoch = stop_forever_log_watch();
    let app = app.clone();
    let logs_dir = game_path.join("Logs");

    std::thread::spawn(move || {
        let mut followed: Option<Followed> = None;
        let mut first_pass = true;
        let mut last_retry = Instant::now() - RETRY;

        while EPOCH.load(Ordering::SeqCst) == epoch {
            if let Some((newest, modified)) = session_logs(&logs_dir).pop() {
                if followed.as_ref().map(|f| &f.path) != Some(&newest) {
                    // A new session: whatever was still open in the old one ended with it.
                    if let Some(mut old) = followed.take() {
                        let (lines, _) = read_new_lines(&old.path, old.offset);
                        let mut events = Vec::new();
                        for line in &lines {
                            events.extend(old.tracker.record_line(line));
                        }
                        events.extend(old.tracker.close_incomplete());
                        handle(&app, events, true);
                    }
                    followed = Some(follow(&app, newest, modified, !first_pass));
                }
            }
            first_pass = false;

            if let Some(f) = followed.as_mut() {
                let (lines, offset) = read_new_lines(&f.path, f.offset);
                if offset != f.offset {
                    f.offset = offset;
                    save_checkpoint(&app, &f.path, offset);
                }
                if !lines.is_empty() {
                    f.last_line = Instant::now();
                    let mut events = Vec::new();
                    for line in &lines {
                        events.extend(f.tracker.record_line(line));
                    }
                    handle(&app, events, true);
                } else if f.tracker.has_open_fight() && f.last_line.elapsed() > IDLE_CLOSE {
                    let events = f.tracker.close_incomplete().into_iter().collect();
                    handle(&app, events, true);
                } else if let Some(left) = f.tracker.check_left_at(now_ms()) {
                    // Outside the instance and quiet since (AFK, logged off).
                    handle(&app, vec![left], true);
                }
            }

            if last_retry.elapsed() >= RETRY {
                last_retry = Instant::now();
                forever_fight_queue::upload_pending(&app);
            }
            std::thread::sleep(POLL);
        }
    });
}

fn imported_file(app: &AppHandle) -> Option<PathBuf> {
    config_file(app, "forever_imported_logs.json")
}

/// Clean up (Logs view): every fight not uploaded is deleted and every older
/// log counts as not fetched yet (a new fetch skips the uploaded fights).
pub fn clean_up(app: &AppHandle) -> Result<(), String> {
    if IMPORTING.load(Ordering::SeqCst) {
        return Err("wait until the older logs are read".to_string());
    }
    if let Some(file) = imported_file(app) {
        let _ = std::fs::remove_file(file);
    }
    forever_fight_queue::clear(app);
    Ok(())
}

/// Cuts the fights out of every older session log (not a recent newest one,
/// which the live watcher reads) - for logs from before the Companion
/// recorded, e.g. past dungeon runs. Queued for upload with automatic
/// upload on, else held for the player (handle). A log imported once is
/// skipped next time. Runs in the background; emits
/// `forever-import-finished` with the number of fights found.
pub fn import_past_logs(app: &AppHandle, game_path: &Path) -> Result<(), String> {
    if IMPORTING.swap(true, Ordering::SeqCst) {
        return Err("an import is already running".to_string());
    }
    let app = app.clone();
    let logs_dir = game_path.join("Logs");
    std::thread::spawn(move || {
        let mut logs = session_logs(&logs_dir);
        // The newest log is the live watcher's when it's recent (follow()
        // reads it from the start); an old one it only follows from the end.
        if logs.last().is_some_and(|(_, m)| m.elapsed().unwrap_or(Duration::MAX) < FRESH_LOG) {
            logs.pop();
        }
        let mut done: Vec<String> = imported_file(&app)
            .and_then(|f| std::fs::read_to_string(f).ok())
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default();
        let mut fights = 0usize;
        for (path, _) in logs {
            let name = file_name(&path);
            if done.contains(&name) {
                continue;
            }
            let (lines, _) = read_new_lines(&path, 0);
            let mut tracker = FightTracker::new(&name);
            let mut events = Vec::new();
            for line in &lines {
                events.extend(tracker.record_line(line));
            }
            events.extend(tracker.close_incomplete());
            fights += events.iter().filter(|e| matches!(e, FightEvent::Finished(_))).count();
            handle(&app, events, false);
            done.push(name);
        }
        if let (Some(file), Ok(raw)) = (imported_file(&app), serde_json::to_string(&done)) {
            let _ = std::fs::write(file, raw);
        }
        IMPORTING.store(false, Ordering::SeqCst);
        let _ = app.emit("forever-import-finished", fights);
    });
    Ok(())
}
