//! Finished Forever fights waiting for the website, kept on disk so a closed
//! Companion, no network or no sign-in loses nothing: each fight is
//! `<config>/forever_fights/<key>.json` (forever_log::Fight's metadata) plus
//! `<key>.log.gz` (its raw lines). Uploads go one at a time, oldest first;
//! a fight leaves the queue only once the website took it. Everyone with
//! the Companion uploads - the website keeps one copy per encounter + start.

use crate::commands::AppState;
use crate::forever_log::{Encounter, Fight};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};

/// Uploaded fights the Companion still lists (newest last), so the view can
/// show what went up this session.
const MAX_RECENT: usize = 50;

static UPLOADING: AtomicBool = AtomicBool::new(false);
static RECENT: Mutex<Vec<FightSummary>> = Mutex::new(Vec::new());
static LAST_ERROR: Mutex<Option<String>> = Mutex::new(None);

/// A fight as the Companion's view lists it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FightSummary {
    pub key: String,
    pub zone: Option<String>,
    pub started_at_ms: i64,
    pub ended_at_ms: i64,
    pub outcome: String,
    pub encounters: Vec<Encounter>,
    /// "pending" (waiting to upload) or "uploaded".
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

fn queue_dir(app: &AppHandle) -> Option<PathBuf> {
    let dir = app.path().app_config_dir().ok()?.join("forever_fights");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// A key is digits and one dash (forever_log::Fight::key); anything else
/// never becomes a file name.
fn safe_key(key: &str) -> bool {
    !key.is_empty() && key.chars().all(|c| c.is_ascii_digit() || c == '-')
}

/// Puts a finished fight in the queue (replacing one with the same key -
/// a backlog import of a log the live watcher already read).
pub fn enqueue(app: &AppHandle, fight: &Fight) -> Result<(), String> {
    if !safe_key(&fight.key) {
        return Err(format!("odd fight key {}", fight.key));
    }
    let dir = queue_dir(app).ok_or("no config folder")?;
    let gz = crate::commands::gzip_text(&fight.raw)?;
    std::fs::write(dir.join(format!("{}.log.gz", fight.key)), gz).map_err(|e| e.to_string())?;
    let json = serde_json::to_string(fight).map_err(|e| e.to_string())?;
    // The metadata last: a .json without its .log.gz is never uploaded.
    std::fs::write(dir.join(format!("{}.json", fight.key)), json).map_err(|e| e.to_string())
}

fn pending(app: &AppHandle) -> Vec<(PathBuf, Fight)> {
    let Some(dir) = queue_dir(app) else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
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

/// What the view shows: queued fights and the ones uploaded this session.
pub fn list(app: &AppHandle) -> ForeverFights {
    let mut fights: Vec<FightSummary> = RECENT.lock().unwrap().clone();
    fights.extend(pending(app).iter().map(|(_, f)| FightSummary::of(f, "pending")));
    fights.sort_by_key(|f| std::cmp::Reverse(f.started_at_ms));
    ForeverFights {
        fights,
        last_error: LAST_ERROR.lock().unwrap().clone(),
    }
}

/// Uploads every queued fight, oldest first, stopping at the first failure
/// (the next call - after the next fight, or the watcher's retry tick -
/// tries again). Does nothing while another run is still going.
pub fn upload_pending(app: &AppHandle) {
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
                    {
                        let mut recent = RECENT.lock().unwrap();
                        recent.push(FightSummary::of(&fight, "uploaded"));
                        let overflow = recent.len().saturating_sub(MAX_RECENT);
                        recent.drain(0..overflow);
                    }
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
            crate::api_error::ensure_ok(resp, "announcing a pull").await.map(|_| ())
        }
        .await;
        if let Err(e) = result {
            crate::debug_log::verbose(&app, "forever_pull_announce", &e);
        }
    });
}
