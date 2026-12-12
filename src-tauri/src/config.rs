//! Baked in at compile time from `.env` by `build.rs` — see
//! `.env.example`. Deliberately not part of `Settings`: these aren't
//! player-editable, and the API key must never reach the frontend.
//!
//! ONE guild site for both games (decided 2026-12-04): sot.sk stores WotLK
//! and Forever data side by side, keyed by `client`. Every request says
//! which game it is for with the `X-SoT-Client` header (api_headers), and
//! everything goes to SOT_API_BASE_URL with SOT_API_KEY.
//!
//! sot.sk runs the `web` repo since 2026-12-04 (Forever moved there from
//! forever.sot.sk). SOT_API_BASE_URL_FOREVER / SOT_API_KEY_FOREVER are an
//! optional override, unset in the build: set, they send Forever to another
//! site, which then also gets its own Discord sign-in (keychain.rs).
//!
//! `set_active_client` is called by settings::load_settings, which every
//! command runs first, so the active game always follows the one shown.

use crate::types::GameClient;
use std::sync::atomic::{AtomicBool, Ordering};

/// The main site's key - also what the self-updater sends (launcher
/// releases are published on the main site only).
pub const API_KEY: &str = env!("SOT_API_KEY");
const API_BASE_URL: &str = env!("SOT_API_BASE_URL");
/// Optional override (see the module comment): without them Forever uses
/// the main site, which is the intended setup.
const API_KEY_FOREVER: Option<&str> = option_env!("SOT_API_KEY_FOREVER");
const API_BASE_URL_FOREVER: Option<&str> = option_env!("SOT_API_BASE_URL_FOREVER");

/// WotLK hidden for now (owner, 2026-12-05): the app runs as Forever only -
/// settings::load_settings moves a WotLK setup over to Forever, and
/// set_active_client refuses WotLK. The WotLK code stays for the merge of
/// both games into one site (web docs/TODO.md); true brings it back, with
/// ENABLED_GAMES in src/store.ts.
pub const WOTLK_ENABLED: bool = false;

static FOREVER_ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn set_active_client(client: GameClient) {
    FOREVER_ACTIVE.store(client == GameClient::Forever, Ordering::Relaxed);
}

pub fn active_client() -> GameClient {
    if FOREVER_ACTIVE.load(Ordering::Relaxed) {
        GameClient::Forever
    } else {
        GameClient::Wotlk
    }
}

/// The active game's site API base, e.g. `https://sot.sk/api/launcher`.
pub fn api_base_url() -> &'static str {
    let url = match active_client() {
        GameClient::Wotlk => API_BASE_URL,
        GameClient::Forever => API_BASE_URL_FOREVER.filter(|u| !u.is_empty()).unwrap_or(API_BASE_URL),
    };
    url.trim_end_matches('/')
}

/// The active game's site launcher API key.
pub fn api_key() -> &'static str {
    match active_client() {
        GameClient::Wotlk => API_KEY,
        GameClient::Forever => API_KEY_FOREVER.filter(|k| !k.is_empty()).unwrap_or(API_KEY),
    }
}

/// True while the temporary Forever override points at a different site
/// than the main one - then Forever needs its own Discord sign-in.
pub fn forever_has_own_site() -> bool {
    API_BASE_URL_FOREVER
        .filter(|u| !u.is_empty())
        .is_some_and(|u| u.trim_end_matches('/') != API_BASE_URL.trim_end_matches('/'))
}

/// `wotlk` / `forever` - the `client` value the site stores data under.
pub fn client_name() -> &'static str {
    match active_client() {
        GameClient::Wotlk => "wotlk",
        GameClient::Forever => "forever",
    }
}

/// Headers for every request to the guild site: the launcher API key, and
/// which game the request is for (`X-SoT-Client`). One site keeps both
/// games' data apart by this header - an upload's own `client` field only
/// exists in the Forever addons, so the header is the one signal every
/// request has. Requests that only carry the Discord token send it too.
pub fn api_headers() -> reqwest::header::HeaderMap {
    let mut headers = reqwest::header::HeaderMap::new();
    if let Ok(value) = reqwest::header::HeaderValue::from_str(api_key()) {
        headers.insert("X-API-KEY", value);
    }
    headers.insert("X-SoT-Client", reqwest::header::HeaderValue::from_static(client_name()));
    // Which Companion it is - the site lists old versions (Admin > Launcher > Companions).
    headers.insert(
        "X-SoT-Version",
        reqwest::header::HeaderValue::from_static(env!("CARGO_PKG_VERSION")),
    );
    headers
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_request_says_which_game_it_is_for() {
        set_active_client(GameClient::Forever);
        let forever = api_headers();
        set_active_client(GameClient::Wotlk);
        let wotlk = api_headers();

        assert_eq!(forever.get("X-SoT-Client").unwrap(), "forever");
        assert_eq!(wotlk.get("X-SoT-Client").unwrap(), "wotlk");
        // The API key always goes along with it.
        assert!(forever.contains_key("X-API-KEY") && wotlk.contains_key("X-API-KEY"));
    }
}