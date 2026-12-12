import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { open } from '@tauri-apps/plugin-shell'
import type {
  RecordedLoot,
  CombatLogSession,
  CombinedSyncResult,
  DebugLogEntry,
  EpgpExport,
  EpgpSyncResult,
  ForeverEncounter,
  ForeverFights,
  GameClient,
  GuildRosterData,
  SyncedCharacter,
  InstalledState,
  LutrisGame,
  Manifest,
  MyLootResponse,
  HomeOverview,
  LocalLoot,
  LauncherMe,
  Settings,
  SyncableCombatLogSession,
  SyncableRaid,
  SyncLogEntry,
  SyncProgress,
  WtfCloudAccountEntry,
  WtfSyncInfo,
} from './types'

export function getSettings(): Promise<Settings> {
  return invoke('get_settings')
}

export function setGamePathWindows(path: string): Promise<Settings> {
  return invoke('set_game_path_windows', { path })
}

export function setGamePathLinux(path: string): Promise<Settings> {
  return invoke('set_game_path_linux', { path })
}

/** Who is signed in on the site (officer, council, guild master) and its
 *  latest roster upload; the returned settings carry the updated flags. */
export function fetchLauncherMe(): Promise<LauncherMe> {
  return invoke('fetch_launcher_me')
}

/** An "Upload automatically" switch: a Sync page section, or Forever's live fights. */
export function setAutoUpload(section: 'characters' | 'roster' | 'fights', enabled: boolean): Promise<Settings> {
  return invoke('set_auto_upload', { section, enabled })
}

/** Switches the whole launcher to the other game - see Settings.activeClient. */
export function setActiveClient(client: GameClient): Promise<Settings> {
  return invoke('set_active_client', { client })
}

/** Which game a folder belongs to, and the folder that actually holds its
 *  Wow.exe (null: no WoW executable found there or one level down). */
export function detectGameClient(path: string): Promise<{ client: GameClient; folder: string } | null> {
  return invoke('detect_game_client', { path })
}

/** The guild site's base URL — safe to expose (not a secret), baked in at
 *  build time. Used only to build browser-open links. */
export function getApiBaseUrl(): Promise<string> {
  return invoke('get_api_base_url')
}

/** False on a Linux install that isn't an AppImage (.deb/.rpm/pacman) —
 *  Tauri's self-updater can't replace a binary under /usr/bin there. */
export function isSelfUpdateSupported(): Promise<boolean> {
  return invoke('is_self_update_supported')
}

export function setLaunchCommand(command: string): Promise<Settings> {
  return invoke('set_launch_command', { command })
}

export function setHideOnLaunch(enabled: boolean): Promise<Settings> {
  return invoke('set_hide_on_launch', { enabled })
}

export function setCloseToTray(enabled: boolean): Promise<Settings> {
  return invoke('set_close_to_tray', { enabled })
}

export function setAutoLaunch(enabled: boolean): Promise<Settings> {
  return invoke('set_auto_launch', { enabled })
}

export function setVerboseLogging(enabled: boolean): Promise<Settings> {
  return invoke('set_verbose_logging', { enabled })
}

export function pickGameFolder(): Promise<string | null> {
  return invoke('pick_game_folder')
}

export function fetchManifest(): Promise<Manifest> {
  return invoke('fetch_manifest')
}

export function getInstalledState(manifest: Manifest): Promise<InstalledState> {
  return invoke('get_installed_state', { manifest })
}

export function setAddonDisabled(manifest: Manifest, name: string, disabled: boolean): Promise<InstalledState> {
  return invoke('set_addon_disabled', { manifest, name, disabled })
}

export function deleteAddon(manifest: Manifest, name: string): Promise<InstalledState> {
  return invoke('delete_addon', { manifest, name })
}

export function deleteAddonForever(manifest: Manifest, name: string): Promise<InstalledState> {
  return invoke('delete_addon_forever', { manifest, name })
}

/** `force: true` permanently deletes whatever currently occupies the
 *  restored addon's folder — only pass it after the user has confirmed. */
export function restoreAddon(manifest: Manifest, name: string, force: boolean): Promise<InstalledState> {
  return invoke('restore_addon', { manifest, name, force })
}

export function runSync(manifest: Manifest, addonEnabled: Record<string, boolean>): Promise<CombinedSyncResult> {
  return invoke('run_sync', { manifest, addonEnabled })
}

export function launchGame(): Promise<void> {
  return invoke('launch_game')
}

export function listLutrisGames(): Promise<LutrisGame[]> {
  return invoke('list_lutris_games')
}

export function getGuildSyncData(): Promise<SyncedCharacter[]> {
  return invoke('get_guild_sync_data')
}

export function syncGuildDataToWeb(): Promise<void> {
  return invoke('sync_guild_data_to_web')
}

export function getGuildRoster(): Promise<GuildRosterData | null> {
  return invoke('get_guild_roster')
}

export function syncGuildRosterToWeb(): Promise<void> {
  return invoke('sync_guild_roster_to_web')
}

/** Newest first — see Settings > Sync Logs. */
export function getSyncLog(): Promise<SyncLogEntry[]> {
  return invoke('get_sync_log')
}

/** Newest first — the persistent error/warning log (debug.json), active
 *  in every build unlike the dev-only console log. */
export function getDebugLog(): Promise<DebugLogEntry[]> {
  return invoke('get_debug_log')
}

/** Bridges a frontend-only event into debug.json — for operations that
 *  never go through a Rust command (the updater plugin's check()/
 *  downloadAndInstall()/relaunch() are called directly from App.vue), this
 *  is the only way to leave a trace of what was attempted. */
export function logClientEvent(level: 'error' | 'warn' | 'info', context: string, message: string): Promise<void> {
  return invoke('log_client_event', { level, context, message })
}

/** Recent raids the SoTRaidLootSync addon has captured, each annotated
 *  with whether this launcher has already synced it — powers the Raids tab. */
export function getCapturedRaids(): Promise<SyncableRaid[]> {
  return invoke('get_captured_raids')
}

/** Pushes one captured raid to the website (RaidImport + LootImport
 *  server-side) — officer-gated server-side regardless of what this UI shows. */
export function syncRaidToWeb(raidId: string, isMain: boolean): Promise<void> {
  return invoke('sync_raid_to_web', { raidId, isMain })
}

/** SoTEPGP's saved export (when, by whom, how many rows); null before the
 *  addon has saved one. */
export function getEpgpExport(): Promise<EpgpExport | null> {
  return invoke('get_epgp_export')
}

/** Uploads SoTEPGP's whole ledger; the website keeps only the rows it lacks.
 *  Officer-gated server-side. */
export function syncEpgpToWeb(): Promise<EpgpSyncResult> {
  return invoke('sync_epgp_to_web')
}

/** Local-only — hides (or restores) a captured raid in the Raids tab,
 *  e.g. a pug/alt run HeadCount happened to finalize. */
export function setRaidIgnored(raidId: string, ignored: boolean): Promise<void> {
  return invoke('set_raid_ignored', { raidId, ignored })
}

export function getMyLoot(): Promise<MyLootResponse> {
  return invoke('get_my_loot')
}

/** Desktop notifications on / off (Settings). */
export function setNotificationsOff(off: boolean): Promise<Settings> {
  return invoke('set_notifications_off', { off })
}

/** A desktop notification; dropped on the Rust side while they're off. */
export function showNotification(title: string, body: string): Promise<void> {
  return invoke('show_notification', { title, body })
}

/** Home's website overview: EPGP standings, latest awards, next / last raids. */
export function getHomeOverview(): Promise<HomeOverview> {
  return invoke('get_home_overview')
}

/** Writes the website's wishlists and tonight's signups into the SoT addon
 *  (WebData.lua); true when the file changed. */
export function refreshAddonData(): Promise<boolean> {
  return invoke('refresh_addon_data')
}

/** SoTEPGP's ledger and the item names in the SoT SavedVariables (Loot page). */
export function getLocalLoot(): Promise<LocalLoot> {
  return invoke('get_local_loot')
}

/** Combat log session chunks captured so far this session (see
 *  src-tauri/src/combat_log_chunker.rs), each annotated with whether
 *  this launcher has already synced it — powers the Logs tab. */
export function getCapturedCombatSessions(): Promise<SyncableCombatLogSession[]> {
  return invoke('get_captured_combat_sessions')
}

/** Pushes one captured combat log session chunk to the website, along with
 *  its raw log text - see CombatLogSyncController's own doc comment for
 *  what happens server-side. */
export function syncCombatSessionToWeb(sessionId: string): Promise<void> {
  return invoke('sync_combat_session_to_web', { sessionId })
}

/** Local-only — hides (or restores) a captured combat session in the Logs tab. */
export function setCombatSessionIgnored(sessionId: string, ignored: boolean): Promise<void> {
  return invoke('set_combat_session_ignored', { sessionId, ignored })
}

/** Discards the saved checkpoint and reprocesses the whole current combat
 *  log as historical backlog - normally only happens automatically the
 *  very first time a log path is watched (see combat_log_watcher.rs), this
 *  forces it again (e.g. a checkpoint saved by an older build). */
export function reprocessCombatLog(): Promise<void> {
  return invoke('reprocess_combat_log')
}

/** Fires whenever the watcher finalizes a new combat log session chunk (see
 *  src-tauri/src/combat_log_watcher.rs) - lets the Logs tab update live
 *  instead of only refreshing on mount. The payload is the raw chunk, not a
 *  SyncableCombatLogSession — it was only just captured, so alreadySynced/
 *  isIgnored are always false and the frontend adds them itself. */
export function onCombatLogSessionCompleted(
  handler: (session: CombatLogSession) => void,
): Promise<UnlistenFn> {
  return listen<CombatLogSession>('combat-log-session-completed', (event) => handler(event.payload))
}

/** Forever fights: queued for upload and uploaded this session. */
export function getForeverFights(): Promise<ForeverFights> {
  return invoke('get_forever_fights')
}

/** The loot the SoT addon recorded in its exported runs (oldest first). */
export function getForeverLoot(): Promise<RecordedLoot[]> {
  return invoke('get_forever_loot')
}

/** Fetches the fights from Forever's older session logs (each log once);
 *  they wait in the list until uploaded. */
export function importForeverLogs(): Promise<void> {
  return invoke('import_forever_logs')
}

/** Uploads the given waiting fights (all when no keys), and retries the
 *  queue. */
export function uploadForeverFights(keys?: string[]): Promise<void> {
  return invoke('upload_forever_fights', { keys: keys ?? null })
}

/** Ends the run going on now by hand: the website stops showing it in progress. */
export function endForeverRun(
  instanceId: number | null,
  instanceUid: number | null,
  zone: string | null,
): Promise<void> {
  return invoke('end_forever_run', { instanceId, instanceUid, zone })
}

/** Deletes every fight not uploaded and forgets which older logs were
 *  fetched, so Fetch older logs reads them all again. */
export function cleanUpForeverFights(): Promise<void> {
  return invoke('clean_up_forever_fights')
}

/** Ignores fights (never uploaded) or brings ignored ones back. */
export function setForeverFightsIgnored(keys: string[], ignored: boolean): Promise<void> {
  return invoke('set_forever_fights_ignored', { keys, ignored })
}

/** A fight was queued or uploaded, or the upload error changed. */
export function onForeverFightsChanged(handler: () => void): Promise<UnlistenFn> {
  return listen('forever-fights-changed', () => handler())
}

/** A boss pull just started (live, from the combat log). */
export function onForeverPullStarted(handler: (e: ForeverEncounter) => void): Promise<UnlistenFn> {
  return listen<ForeverEncounter>('forever-pull-started', (event) => handler(event.payload))
}

/** The player left the last fight's instance (the run is over). */
export interface ForeverInstanceLeft {
  instanceId: number | null
  instanceUid?: number | null
  zone: string | null
  leftAtMs: number
}
export function onForeverInstanceLeft(handler: (e: ForeverInstanceLeft) => void): Promise<UnlistenFn> {
  return listen<ForeverInstanceLeft>('forever-instance-left', (event) => handler(event.payload))
}

/** A fetch of older logs finished; the payload is the number of fights found. */
export function onForeverImportFinished(handler: (fights: number) => void): Promise<UnlistenFn> {
  return listen<number>('forever-import-finished', (event) => handler(event.payload))
}

export function onSyncProgress(handler: (p: SyncProgress) => void): Promise<UnlistenFn> {
  return listen<SyncProgress>('sync-progress', (event) => handler(event.payload))
}

/** Fires whenever SoTCharacterSync.lua or SoTGuildSync.lua actually changes
 *  on disk (see src-tauri/src/watcher.rs) — replaces polling on a timer. */
export function onGuildDataChanged(handler: () => void): Promise<UnlistenFn> {
  return listen('guild-data-changed', () => handler())
}

/** Opens the guild site's Discord sign-in page in the system browser. */
export function startDiscordLogin(apiBaseUrl: string): Promise<void> {
  const site = new URL(apiBaseUrl)
  site.pathname = '/launcher/connect'
  site.search = ''
  return open(site.toString())
}

/** Opens a character's public page on the guild site in the system browser. */
export function openCharacterPage(apiBaseUrl: string, name: string, tab?: string): Promise<void> {
  const site = new URL(apiBaseUrl)
  site.pathname = `/character/${encodeURIComponent(name)}`
  // The character page opens the tab named in ?tab= (e.g. "legacy").
  site.search = tab ? `?tab=${encodeURIComponent(tab)}` : ''
  return open(site.toString())
}

/** Opens a page of the guild site the website itself linked (a raid's
 *  `url` in the Home overview) in the system browser. */
export function openSitePage(url: string): Promise<void> {
  if (!/^https?:\/\//.test(url)) return Promise.resolve()
  return open(url)
}

/** Opens an item's Wowhead page (WotLK client DB) in the system browser. */
export function openWowheadItem(wowheadId: number): Promise<void> {
  return open(`https://www.wowhead.com/wotlk/item=${wowheadId}`)
}

/** Opens the guild site's launcher download page — where isSelfUpdateSupported()
 *  is false, App.vue links here instead of offering an in-app install. */
export function openLauncherDownloadPage(apiBaseUrl: string): Promise<void> {
  const site = new URL(apiBaseUrl)
  site.pathname = '/sot-launcher'
  site.search = ''
  return open(site.toString())
}

export function pairWithCode(code: string): Promise<Settings> {
  return invoke('pair_with_code', { code })
}

export function clearDiscordLogin(): Promise<Settings> {
  return invoke('clear_discord_login')
}

export function onDiscordPaired(handler: (s: Settings) => void): Promise<UnlistenFn> {
  return listen<Settings>('discord-paired', (event) => handler(event.payload))
}

export function onDiscordPairError(handler: (message: string) => void): Promise<UnlistenFn> {
  return listen<string>('discord-pair-error', (event) => handler(event.payload))
}

/** Every WTF/Account/* subfolder found locally — for the WTF Sync table's
 *  rows (unioned with getWtfCloudAccounts). */
export function getWtfAccounts(): Promise<string[]> {
  return invoke('get_wtf_accounts')
}

/** Every account this Discord user has a cloud backup for, regardless of
 *  whether it exists locally on this device. */
export function getWtfCloudAccounts(): Promise<WtfCloudAccountEntry[]> {
  return invoke('get_wtf_cloud_accounts')
}

export function setWtfSyncAutoPull(enabled: boolean): Promise<Settings> {
  return invoke('set_wtf_sync_auto_pull', { enabled })
}

export function setWtfSyncAutoPush(enabled: boolean): Promise<Settings> {
  return invoke('set_wtf_sync_auto_push', { enabled })
}

export function setWtfAccountAutoSyncEnabled(account: string, enabled: boolean): Promise<Settings> {
  return invoke('set_wtf_account_auto_sync_enabled', { account, enabled })
}

/** Cloud status + local-change check for one account, without pushing or
 *  pulling anything. */
export function getWtfSyncInfo(account: string): Promise<WtfSyncInfo> {
  return invoke('get_wtf_sync_info', { account })
}

/** `force: true` overwrites the cloud copy even if it changed since this
 *  device last synced it — only pass it after the user has confirmed. */
export function wtfPush(account: string, force: boolean): Promise<Settings> {
  return invoke('wtf_push', { account, force })
}

/** `force: true` overwrites local changes even if they haven't been
 *  pushed yet — only pass it after the user has confirmed. */
export function wtfPull(account: string, force: boolean): Promise<Settings> {
  return invoke('wtf_pull', { account, force })
}

/** Fires once the game process is seen to exit, if wtfSyncAutoPush was on
 *  when it launched (see src-tauri/src/wtf_sync.rs::watch_for_game_close). */
export function onGameClosed(handler: () => void): Promise<UnlistenFn> {
  return listen('game-closed', () => handler())
}

/** Shows or hides the tray menu's "Update" item. */
export function setTrayUpdateAvailable(available: boolean): Promise<void> {
  return invoke('set_tray_update_available', { available })
}

/** Fired when the tray menu's "Update" item is clicked. */
export function onTrayUpdateClicked(handler: () => void): Promise<UnlistenFn> {
  return listen('tray-update-clicked', () => handler())
}

/** Fired when a tray "Play <game>" item is clicked. `launch` is false when
 *  that game has no folder set up yet - the window has been opened on it
 *  instead (lib.rs: tray_play). */
export function onTrayPlay(
  handler: (play: { client: GameClient; launch: boolean }) => void
): Promise<UnlistenFn> {
  return listen<{ client: GameClient; launch: boolean }>('tray-play', (e) => handler(e.payload))
}
