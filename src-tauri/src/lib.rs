mod addon_data;
mod combat_log_chunker;
mod combat_log_parser;
mod combat_log_watcher;
mod api_error;
mod commands;
mod config;
mod debug_log;
mod guild_roster;
mod guild_sync;
mod ignored_combat_sessions;
mod ignored_raids;
mod keychain;
mod raid_loot_sync;
mod saved_vars;
mod epgp_sync;
mod forever_bosses;
mod forever_fight_queue;
mod forever_log;
mod forever_log_watcher;
mod settings;
mod steam_launch;
mod sync;
mod sync_log;
mod types;
mod virtualstore;
mod watcher;
mod wtf_sync;

use commands::AppState;
use types::GameClient;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager};
use tauri_plugin_deep_link::DeepLinkExt;

/// Brings the main window back, whether it was hidden (via `hide_on_launch`)
/// or just minimized by the user/window manager — `show()` alone doesn't
/// undo the latter.
fn show_main_window(app: &tauri::AppHandle) {
  if let Some(window) = app.get_webview_window("main") {
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
  }
}

/// A tray "Play <game>" click. A game with no folder set up yet can't
/// launch, so the window opens on it instead of the click doing nothing.
fn tray_play(app: &tauri::AppHandle, client: GameClient) {
  let configured = settings::load_settings(app)
    .ok()
    .and_then(|s| s.game_path_for(client))
    .is_some_and(|p| !p.trim().is_empty());
  if !configured {
    show_main_window(app);
  }
  let _ = app.emit("tray-play", TrayPlay { client, launch: configured });
}

#[derive(Clone, serde::Serialize)]
struct TrayPlay {
  client: GameClient,
  launch: bool,
}

/// Pulls the `code` query param out of a `sot-launcher://pair?code=...`
/// URL, via plain string splitting rather than a URL-parsing crate — this
/// needs to work both on tauri-plugin-deep-link's own Url type (via
/// `.as_str()`, in `on_open_url` below) and on raw argv strings from a
/// second-instance launch (the single-instance callback only gets argv,
/// never a parsed Url).
fn extract_pair_code(url_str: &str) -> Option<String> {
  if !url_str.starts_with("sot-launcher://") {
    return None;
  }
  let query = url_str.split_once('?')?.1;
  query.split('&').find_map(|pair| {
    let (key, value) = pair.split_once('=')?;
    (key == "code").then(|| value.to_string())
  })
}

/// Exchanges a pairing code for a token and emits the result — shared by
/// both places a sot-launcher://pair URL can arrive at (see the
/// single-instance plugin's doc comment below for why there are two).
fn dispatch_pair_code(app: &tauri::AppHandle, code: String) {
  let handle = app.clone();
  tauri::async_runtime::spawn(async move {
    let http = handle.state::<AppState>().http.clone();
    match commands::exchange_pair_code(&handle, &http, code).await {
      Ok(settings) => {
        debug_log::verbose(&handle, "discord_pair", &format!("paired as {:?} (via deep link)", settings.discord_username));
        let _ = handle.emit("discord-paired", &settings);
      }
      Err(e) => {
        // Pairing codes are single-use server-side (Cache::pull) - the
        // bridge page's "open app" link staying clickable after the
        // automatic sot-launcher:// navigation already consumed it (or a
        // second on_open_url/single-instance delivery of the same URL)
        // means this fails every time on a redundant attempt, even though
        // nothing is actually wrong. Only surface it as a real error when
        // we're not already paired - a genuinely invalid/expired code
        // still needs to be visible then.
        let already_paired = settings::load_settings(&handle)
          .map(|s| s.discord_signed_in)
          .unwrap_or(false);

        if already_paired {
          debug_log::verbose(&handle, "discord_pair", &format!("ignored pair failure, already paired: {e}"));
        } else {
          debug_log::error(&handle, "discord_pair", &e);
          let _ = handle.emit("discord-pair-error", &e);
        }
      }
    }
  });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  // Configured once here (not passed from the frontend on each check) so
  // the API key never needs to reach JS at all.
  let updater = tauri_plugin_updater::Builder::new()
    .header("X-API-KEY", config::API_KEY)
    .expect("invalid API key header value")
    .build();

  tauri::Builder::default()
    // Must be registered first: on Windows/Linux a deep link relaunches the
    // app as a brand new process, so without this every sot-launcher://
    // click would open a second window instead of reaching the running one.
    //
    // tauri-plugin-single-instance's own "deep-link" cargo feature claims to
    // auto-forward the second launch's URL into the deep-link plugin's
    // on_open_url below, but that forwarding doesn't fire reliably in
    // practice (confirmed live on Linux: the window refocuses correctly —
    // proving this callback IS reached with the URL in argv — but the
    // pairing exchange never happens, meaning on_open_url never sees it).
    // So this parses argv itself instead of trusting that mechanism.
    .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
      if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_focus();
      }
      if let Some(code) = argv.iter().find_map(|arg| extract_pair_code(arg)) {
        dispatch_pair_code(app, code);
      }
    }))
    .manage(AppState::default())
    .setup(|app| {
      if cfg!(debug_assertions) {
        app.handle().plugin(
          tauri_plugin_log::Builder::default()
            .level(log::LevelFilter::Info)
            .build(),
        )?;
      }

      // Starts watching the SavedVariables files for changes (see
      // watcher.rs) instead of the frontend polling on a timer. If no
      // game folder is configured yet, this is a no-op — set_game_path_*
      // starts it once the player actually picks one.
      match settings::load_settings(app.handle()) {
        Ok(s) => commands::restart_watchers(app.handle(), &s),
        Err(e) => debug_log::error(app.handle(), "startup_load_settings", &e),
      }

      // On Windows/Linux the OS only knows to route sot-launcher:// links
      // here if something has told it to — installers do this on a real
      // install, but an unbundled `tauri dev` binary is never registered
      // that way, so without this the link silently goes nowhere (no
      // error, since the OS never hands it to the app at all).
      if let Err(e) = app.deep_link().register_all() {
        debug_log::warn(app.handle(), "startup_register_deep_link", &e.to_string());
      }

      let handle = app.handle().clone();
      app.deep_link().on_open_url(move |event| {
        let Some(url) = event.urls().first().cloned() else { return };
        let Some(code) = extract_pair_code(url.as_str()) else { return };
        dispatch_pair_code(&handle, code);
      });

      // One Play item per game; a click emits an event and lets the
      // frontend switch to that game and run its usual sync-then-launch
      // (store.ts: playNow) rather than duplicating it here. "Update" is
      // only in the menu while an update is available
      // (set_tray_update_available).
      let update_i = MenuItem::with_id(app, "update", "Update", true, None::<&str>)?;
      let play_wotlk_i = MenuItem::with_id(app, "play:wotlk", "Play WotLK", true, None::<&str>)?;
      let play_forever_i = MenuItem::with_id(app, "play:forever", "Play Forever", true, None::<&str>)?;
      let separator = PredefinedMenuItem::separator(app)?;
      let show_i = MenuItem::with_id(app, "show", "Open", true, None::<&str>)?;
      let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
      let tray_menu = Menu::with_items(app, &[&play_wotlk_i, &play_forever_i, &separator, &show_i, &quit_i])?;

      app.state::<AppState>().tray_menu.lock().unwrap().replace((tray_menu.clone(), update_i));

      TrayIconBuilder::new()
        .icon(app.default_window_icon().unwrap().clone())
        .menu(&tray_menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
          "update" => {
            let _ = app.emit("tray-update-clicked", ());
          }
          "play:wotlk" => tray_play(app, GameClient::Wotlk),
          "play:forever" => tray_play(app, GameClient::Forever),
          "show" => show_main_window(app),
          "quit" => app.exit(0),
          _ => {}
        })
        .on_tray_icon_event(|tray, event| {
          if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
            show_main_window(tray.app_handle());
          }
        })
        .build(app)?;

      Ok(())
    })
    .plugin(tauri_plugin_dialog::init())
    .plugin(tauri_plugin_shell::init())
    .plugin(updater)
    .plugin(tauri_plugin_process::init())
    .plugin(tauri_plugin_notification::init())
    .plugin(tauri_plugin_deep_link::init())
    // Reads the setting fresh on every close (not cached), same as any
    // other command, so a change takes effect without a restart.
    .on_window_event(|window, event| {
      if let tauri::WindowEvent::CloseRequested { api, .. } = event {
        let close_to_tray = settings::load_settings(window.app_handle())
          .map(|s| s.close_to_tray)
          .unwrap_or(true);
        if close_to_tray {
          api.prevent_close();
          let _ = window.hide();
        }
      }
    })
    .invoke_handler(tauri::generate_handler![
      commands::get_settings,
      commands::get_api_base_url,
      commands::is_self_update_supported,
      commands::set_tray_update_available,
      commands::set_game_path_windows,
      commands::set_game_path_linux,
      commands::set_active_client,
      commands::fetch_launcher_me,
      commands::set_auto_upload,
      commands::detect_game_client,
      commands::set_launch_command,
      commands::set_hide_on_launch,
      commands::set_close_to_tray,
      commands::set_auto_launch,
      commands::set_verbose_logging,
      commands::pick_game_folder,
      commands::fetch_manifest,
      commands::get_installed_state,
      commands::set_addon_disabled,
      commands::delete_addon,
      commands::delete_addon_forever,
      commands::restore_addon,
      commands::run_sync,
      commands::launch_game,
      commands::pair_with_code,
      commands::clear_discord_login,
      commands::list_lutris_games,
      commands::get_guild_sync_data,
      commands::sync_guild_data_to_web,
      commands::get_captured_combat_sessions,
      commands::set_combat_session_ignored,
      commands::sync_combat_session_to_web,
      commands::reprocess_combat_log,
      commands::get_forever_fights,
      commands::get_forever_loot,
      commands::import_forever_logs,
      commands::upload_forever_fights,
      commands::set_forever_fights_ignored,
      commands::end_forever_run,
      commands::clean_up_forever_fights,
      commands::get_guild_roster,
      commands::sync_guild_roster_to_web,
      commands::get_sync_log,
      commands::get_debug_log,
      commands::log_client_event,
      commands::get_captured_raids,
      commands::sync_raid_to_web,
      commands::get_epgp_export,
      commands::get_local_loot,
      commands::sync_epgp_to_web,
      commands::set_raid_ignored,
      commands::get_my_loot,
      commands::get_home_overview,
      commands::refresh_addon_data,
      commands::get_wtf_accounts,
      commands::get_wtf_cloud_accounts,
      commands::set_wtf_sync_auto_pull,
      commands::set_wtf_sync_auto_push,
      commands::set_notifications_off,
      commands::show_notification,
      commands::set_wtf_account_auto_sync_enabled,
      commands::get_wtf_sync_info,
      commands::wtf_push,
      commands::wtf_pull,
    ])
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
}
