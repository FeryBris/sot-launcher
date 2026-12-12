//! Finished Forever fights waiting for the website, kept on disk so a closed
//! Companion, no network or no sign-in loses nothing: each fight is
//! `<key>.json` (forever_log::Fight's metadata) plus `<key>.log.gz` (its raw
//! lines) in one of two folders:
//!   - `<config>/forever_fights/`: the upload queue. Live fights go straight
//!     here; uploads go one at a time, oldest first, and a fight leaves only
//!     once the website took it.
//!   - `<config>/forever_fights_fetched/`: fights fetched from older logs,
//!     held until the player picks them (Upload checked / Upload all -
//!     `release` moves them into the queue).
//!   - `<config>/forever_fights_ignored/`: fights the player chose not to
//!     upload (Ignore); Unignore puts them back with the fetched ones.
//! Uploaded fights are remembered (`forever_fights_uploaded.json`, the newest
//! MAX_UPLOADED): listed as Uploaded, and never fetched again.
//! Everyone with the Companion uploads - the website keeps one copy per
//! encounter + start.

use crate::commands::AppState;
use crate::forever_log::{Encounter, Fight};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};

/// Uploaded fights remembered (newest kept): enough for months of raids
/// and dungeons, so an older log fetched again doesn't offer them.
const MAX_UPLOADED: usize = 2000;

static UPLOADING: AtomicBool = AtomicBool::new(false);
static LAST_ERROR: Mutex<Option<String>> = Mutex::new(None);

/// A fight as the Companion's view lists it.
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FightSummary {
    pub key: String,
    pub zone: Option<String>,
    pub started_at_ms: i64,
    pub ended_at_ms: i64,
    pub outcome: String,
    pub encounters: Vec<Encounter>,
    /// "fetched" (from an older log, waiting for the player), "pending"
    /// (queued, uploading by itself), "ignored" or "uploaded".
    pub status: String,
}

impl FightSummary {
    fn of(fight: &Fight, status: &str) -> Self {
        Self {
            key: fight.key.clone(),
            zone: fight.zone.clone(),
            started_at_ms: fight.started_at_ms,
            ended_at_ms: fight.ended_at_ms,
            outcome: fight.outcome.clone(),
            encounters: fight.encounters.clone(),
            status: status.to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForeverFights {
    pub fights: Vec<FightSummary>,
    pub last_error: Option<String>,
}

fn config_subdir(app: &AppHandle, name: &str) -> Option<PathBuf> {
    let dir = app.path().app_config_dir().ok()?.join(name);
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

fn queue_dir(app: &AppHandle) -> Option<PathBuf> {
    config_subdir(app, "forever_fights")
}

fn fetched_dir(app: &AppHandle) -> Option<PathBuf> {
    config_subdir(app, "forever_fights_fetched")
}

fn ignored_dir(app: &AppHandle) -> Option<PathBuf> {
    config_subdir(app, "forever_fights_ignored")
}

/// Serializes reads and writes of the uploaded list.
static UPLOADED_LOCK: Mutex<()> = Mutex::new(());

fn uploaded_file(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("forever_fights_uploaded.json"))
}

fn load_uploaded(app: &AppHandle) -> Vec<FightSummary> {
    uploaded_file(app)
        .and_then(|f| std::fs::read_to_string(f).ok())
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn remember_uploaded(app: &AppHandle, fight: &Fight) {
    let _guard = UPLOADED_LOCK.lock().unwrap();
    let mut list = load_uploaded(app);
    list.retain(|f| f.key != fight.key);
    list.push(FightSummary::of(fight, "uploaded"));
    let overflow = list.len().saturating_sub(MAX_UPLOADED);
    list.drain(0..overflow);
    if let (Some(file), Ok(raw)) = (uploaded_file(app), serde_json::to_string(&list)) {
        let _ = std::fs::write(file, raw);
    }
}

/// A key is digits and one dash (forever_log::Fight::key); anything else
/// never becomes a file name.
fn safe_key(key: &str) -> bool {
    !key.is_empty() && key.chars().all(|c| c.is_ascii_digit() || c == '-')
}

/// Puts a finished live fight in the upload queue (replacing one with the
/// same key).
pub fn enqueue(app: &AppHandle, fight: &Fight) -> Result<(), String> {
    write_fight(&queue_dir(app).ok_or("no config folder")?, fight)
}

/// Keeps a fight fetched from an older log until the player uploads it.
/// One already uploaded, queued (the live watcher read that log too) or
/// ignored stays where it is.
pub fn hold(app: &AppHandle, fight: &Fight) -> Result<(), String> {
    let file = format!("{}.json", fight.key);
    let known = [queue_dir(app), ignored_dir(app)].into_iter().flatten().any(|d| d.join(&file).exists())
        || load_uploaded(app).iter().any(|f| f.key == fight.key);
    if known {
        return Ok(());
    }
    write_fight(&fetched_dir(app).ok_or("no config folder")?, fight)
}

/// Moves the fights in `from` (the given keys, or all) to `to`.
fn move_fights(app: &AppHandle, from: Option<PathBuf>, to: Option<PathBuf>, keys: Option<&[String]>) {
    let (Some(from), Some(to)) = (from, to) else {
        return;
    };
    for (json_path, fight) in fights_in(&from) {
        if keys.is_some_and(|k| !k.contains(&fight.key)) {
            continue;
        }
        let gz_path = json_path.with_extension("log.gz");
        // The log first: a .json without its .log.gz is never uploaded.
        let moved = std::fs::rename(&gz_path, to.join(format!("{}.log.gz", fight.key))).is_ok()
            && std::fs::rename(&json_path, to.join(format!("{}.json", fight.key))).is_ok();
        if !moved {
            crate::debug_log::verbose(app, "forever_fight_queue", &format!("couldn't move fight {}", fight.key));
        }
    }
}

/// Moves fetched fights (the given keys, or all) into the upload queue and
/// starts uploading.
pub fn release(app: &AppHandle, keys: Option<Vec<String>>) {
    move_fights(app, fetched_dir(app), queue_dir(app), keys.as_deref());
    let _ = app.emit("forever-fights-changed", ());
    upload_pending(app);
}

/// Clean up: deletes every fight not uploaded (queued, fetched, ignored)
/// and the last error. Uploaded fights stay remembered. The watcher's list of
/// fetched logs is cleared by the caller, so Fetch older logs reads them all
/// again.
pub fn clear(app: &AppHandle) {
    for dir in [queue_dir(app), fetched_dir(app), ignored_dir(app)].into_iter().flatten() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    *LAST_ERROR.lock().unwrap() = None;
    let _ = app.emit("forever-fights-changed", ());
}

/// Ignore (the fights in `keys`, fetched or still queued) or bring ignored
/// ones back to the fetched list.
pub fn set_ignored(app: &AppHandle, keys: Vec<String>, ignored: bool) {
    if ignored {
        move_fights(app, fetched_dir(app), ignored_dir(app), Some(&keys));
        move_fights(app, queue_dir(app), ignored_dir(app), Some(&keys));
    } else {
        move_fights(app, ignored_dir(app), fetched_dir(app), Some(&keys));
    }
    let _ = app.emit("forever-fights-changed", ());
}

fn write_fight(dir: &std::path::Path, fight: &Fight) -> Result<(), String> {
    if !safe_key(&fight.key) {
        return Err(format!("odd fight key {}", fight.key));
    }
    let gz = crate::commands::gzip_text(&fight.raw)?;
    std::fs::write(dir.join(format!("{}.log.gz", fight.key)), gz).map_err(|e| e.to_string())?;
    let json = serde_json::to_string(fight).map_err(|e| e.to_string())?;
    // The metadata last: a .json without its .log.gz is never uploaded.
    std::fs::write(dir.join(format!("{}.json", fight.key)), json).map_err(|e| e.to_string())
}

fn pending(app: &AppHandle) -> Vec<(PathBuf, Fight)> {
    queue_dir(app).map(|d| fights_in(&d)).unwrap_or_default()
}

/// The fights stored in `dir`, oldest first.
fn fights_in(dir: &std::path::Path) -> Vec<(PathBuf, Fight)> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<(PathBuf, Fight)> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .filter_map(|p| {
            let fight: Fight = serde_json::from_str(&std::fs::read_to_string(&p).ok()?).ok()?;
            Some((p, fight))
        })
        .collect();
    out.sort_by_key(|(_, f)| f.started_at_ms);
    out
}

/// What the view shows: fights waiting, ignored and uploaded.
pub fn list(app: &AppHandle) -> ForeverFights {
    let mut fights: Vec<FightSummary> = load_uploaded(app);
    fights.extend(pending(app).iter().map(|(_, f)| FightSummary::of(f, "pending")));
    for (dir, status) in [(fetched_dir(app), "fetched"), (ignored_dir(app), "ignored")] {
        if let Some(dir) = dir {
            fights.extend(fights_in(&dir).iter().map(|(_, f)| FightSummary::of(f, status)));
        }
    }
    fights.sort_by_key(|f| std::cmp::Reverse(f.started_at_ms));
    ForeverFights {
        fights,
        last_error: LAST_ERROR.lock().unwrap().clone(),
    }
}

/// What GET /me reports to the site (Admin > Launcher > Companions): how
/// many fights wait in the queue and whether the last upload failed.
pub fn health(app: &AppHandle) -> (usize, bool) {
    (pending(app).len(), LAST_ERROR.lock().unwrap().is_some())
}

/// Uploads every queued fight, oldest first, stopping at the first failure
/// (the next call - after the next fight, or the watcher's retry tick -
/// tries again). Does nothing while another run is still going.
pub fn upload_pending(app: &AppHandle) {
    // Not in the guild (GET /me): the site would refuse every fight - they
    // stay queued until a guild character is linked (fetch_launcher_me).
    if crate::settings::load_settings(app).is_ok_and(|s| s.not_guild_member) {
        return;
    }
    if UPLOADING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let http = app.state::<AppState>().http.clone();
        let mut error = None;
        for (json_path, fight) in pending(&app) {
            let gz_path = json_path.with_extension("log.gz");
            match upload_one(&http, &fight, &gz_path).await {
                Ok(()) => {
                    let _ = std::fs::remove_file(&gz_path);
                    let _ = std::fs::remove_file(&json_path);
                    remember_uploaded(&app, &fight);
                    crate::debug_log::verbose(&app, "forever_fight_upload", &format!("uploaded fight {}", fight.key));
                    let _ = app.emit("forever-fights-changed", ());
                }
                Err(e) => {
                    crate::debug_log::verbose(&app, "forever_fight_upload", &format!("fight {}: {e}", fight.key));
                    error = Some(e);
                    break;
                }
            }
        }
        let changed = *LAST_ERROR.lock().unwrap() != error;
        *LAST_ERROR.lock().unwrap() = error;
        if changed {
            let _ = app.emit("forever-fights-changed", ());
        }
        UPLOADING.store(false, Ordering::SeqCst);
    });
}

/// POST `combat-log/forever/fights`: multipart `payload` (the fight's JSON)
/// + `rawLog` (gzipped lines), like the WotLK combat log sync.
async fn upload_one(http: &reqwest::Client, fight: &Fight, gz_path: &std::path::Path) -> Result<(), String> {
    let token = crate::keychain::get_token()
        .filter(|t| !t.is_empty())
        .ok_or_else(|| "sign in with Discord first".to_string())?;
    let gz = std::fs::read(gz_path).map_err(|e| e.to_string())?;
    let payload = serde_json::to_string(fight).map_err(|e| e.to_string())?;
    let part = reqwest::multipart::Part::bytes(gz)
        .file_name("combat.log.gz")
        .mime_str("application/gzip")
        .map_err(|e| e.to_string())?;
    let form = reqwest::multipart::Form::new().text("payload", payload).part("rawLog", part);

    let resp = http
        .post(format!("{}/combat-log/forever/fights", crate::config::api_base_url()))
        .bearer_auth(token)
        .headers(crate::config::api_headers())
        .header("Accept", "application/json")
        .multipart(form)
        // A raid boss's log can run to megabytes; the shared client's 30s is
        // sized for small JSON.
        .timeout(std::time::Duration::from_secs(5 * 60))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    crate::api_error::ensure_ok(resp, "uploading a fight").await.map(|_| ())
}

/// POST `combat-log/forever/pulls`: a pull just started, for the website's
/// live "in progress" (raid page) and its "raid started" notice. Best effort:
/// the fight itself still uploads when it ends.
/// The player left the last fight's instance (FightEvent::InstanceLeft):
/// the website ends that dungeon run's "in progress" (POST
/// /combat-log/forever/left). Fire and forget, like announce_pull.
pub fn announce_left(
    app: &AppHandle,
    instance_id: Option<i64>,
    instance_uid: Option<i64>,
    zone: Option<String>,
    left_at_ms: i64,
) {
    let Some(token) = crate::keychain::get_token().filter(|t| !t.is_empty()) else {
        return;
    };
    let app = app.clone();
    let body = serde_json::json!({
        "client": "forever",
        "instanceId": instance_id,
        "instanceUid": instance_uid,
        "zone": zone,
        "leftAtMs": left_at_ms,
    });
    tauri::async_runtime::spawn(async move {
        let http = app.state::<AppState>().http.clone();
        let result = async {
            let resp = http
                .post(format!("{}/combat-log/forever/left", crate::config::api_base_url()))
                .bearer_auth(token)
                .headers(crate::config::api_headers())
                .header("Accept", "application/json")
                .json(&body)
                .send()
                .await
                .map_err(|e| e.to_string())?;
            let resp = crate::api_error::ensure_ok(resp, "announcing leaving an instance").await?;
            // The server's answer ("ok" with the pull / run id, or
            // "ignored" - the time too far from the server's clock).
            Ok::<String, String>(resp.text().await.unwrap_or_default())
        }
        .await;
        match result {
            Ok(answer) => crate::debug_log::verbose(&app, "forever_left_announce", &format!("sent: {answer}")),
            Err(e) => crate::debug_log::verbose(&app, "forever_left_announce", &e),
        }
    });
}

pub fn announce_pull(app: &AppHandle, encounter: &Encounter, zone: Option<String>) {
    let Some(token) = crate::keychain::get_token().filter(|t| !t.is_empty()) else {
        return;
    };
    let app = app.clone();
    let body = serde_json::json!({
        "client": "forever",
        "zone": zone,
        "encounter": encounter,
    });
    tauri::async_runtime::spawn(async move {
        let http = app.state::<AppState>().http.clone();
        let result = async {
            let resp = http
                .post(format!("{}/combat-log/forever/pulls", crate::config::api_base_url()))
                .bearer_auth(token)
                .headers(crate::config::api_headers())
                .header("Accept", "application/json")
                .json(&body)
                .send()
                .await
                .map_err(|e| e.to_string())?;
            let resp = crate::api_error::ensure_ok(resp, "announcing a pull").await?;
            // The server's answer ("ok" with the pull / run id, or
            // "ignored" - the time too far from the server's clock).
            Ok::<String, String>(resp.text().await.unwrap_or_default())
        }
        .await;
        match result {
            Ok(answer) => crate::debug_log::verbose(&app, "forever_pull_announce", &format!("sent: {answer}")),
            Err(e) => crate::debug_log::verbose(&app, "forever_pull_announce", &e),
        }
    });
}
