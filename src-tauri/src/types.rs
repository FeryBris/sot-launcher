use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddonEntry {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub version: String,
    pub url: String,
    pub sha256: String,
    /// "mandatory" | "recommended" | "optional"
    pub category: String,
    #[serde(default)]
    pub changelog: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WtfEntry {
    pub name: String,
    pub version: String,
    pub url: String,
    pub sha256: String,
    /// path relative to the WoW install root, e.g. "WTF/Account/ACCOUNTNAME/SavedVariables/HealBot.lua"
    pub target_path: String,
}

/// The cloud copy's state for the paired user's personal WTF backup —
/// distinct from WtfEntry/manifest wtf_files, which are guild-wide,
/// admin-managed template files pushed one-directionally to everyone.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct WtfSyncStatus {
    pub exists: bool,
    #[serde(default)]
    pub updated_at: Option<i64>,
    #[serde(default)]
    pub size: Option<i64>,
}

/// One cloud-known WTF account backup, from GET /wtf-sync/accounts — unlike
/// WtfSyncStatus (one specific account's status) this is the full list, so
/// the launcher can offer a Pull for an account backed up from another
/// device that hasn't logged into this one yet (its WTF/Account/<name>
/// folder wouldn't exist locally, so list_wtf_accounts() alone can't find it).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WtfCloudAccountEntry {
    pub account: String,
    #[serde(default)]
    pub updated_at: Option<i64>,
    #[serde(default)]
    pub size: Option<i64>,
}

/// Per-account sync bookkeeping — see Settings::wtf_account_sync. Default is
/// implemented by hand (not derived) so `WtfAccountSyncState::default()` -
/// used by `.unwrap_or_default()` wherever a not-yet-synced account has no
/// entry yet - agrees with auto_sync_enabled's serde default below: derive
/// would give `bool::default()` (false), silently starting brand-new
/// accounts with auto-sync OFF instead of on.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WtfAccountSyncState {
    /// Fingerprint (see wtf_sync::fingerprint_account) of the local account
    /// folder as of the last successful push or pull — compared against the
    /// current fingerprint to detect local changes made since, so a pull
    /// can warn before silently discarding them.
    #[serde(default)]
    pub last_synced_fingerprint: Option<String>,
    /// The cloud copy's updatedAt as of the last successful push or pull —
    /// compared against a fresh status check to detect another device
    /// having pushed since, so a push can warn before silently overwriting it.
    #[serde(default)]
    pub last_known_remote_updated_at: Option<i64>,
    /// Wall-clock ms of the last successful push or pull, for display only.
    #[serde(default)]
    pub last_synced_at: Option<i64>,
    /// Whether this account participates in wtf_sync_auto_push/auto_pull -
    /// defaults to true so existing installs keep backing up every account
    /// they already had (see Settings::wtf_sync_auto_push's own doc
    /// comment), opt-out rather than opt-in. Manual Back Up/Restore from
    /// the Settings Backup dialog ignore this - it only gates the
    /// automatic, unattended sync.
    #[serde(default = "default_true")]
    pub auto_sync_enabled: bool,
}

impl Default for WtfAccountSyncState {
    fn default() -> Self {
        Self {
            last_synced_fingerprint: None,
            last_known_remote_updated_at: None,
            last_synced_at: None,
            auto_sync_enabled: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewsItem {
    pub title: String,
    pub body: String,
    pub date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    /// The game this list is for, as the website echoes `?client=` back.
    /// Missing from sites that predate per-game lists - see
    /// commands.rs fetch_manifest_inner.
    #[serde(default)]
    pub client: Option<String>,
    #[serde(default)]
    pub addons: Vec<AddonEntry>,
    #[serde(default)]
    pub wtf_files: Vec<WtfEntry>,
    #[serde(default)]
    pub news: Vec<NewsItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// Stored separately per OS so the same settings.json (e.g. synced
    /// across machines) doesn't show one platform's path under the
    /// other's label — see `Settings::game_path()` for the one that
    /// actually matters at runtime.
    #[serde(default)]
    pub game_path_windows: Option<String>,
    #[serde(default)]
    pub game_path_linux: Option<String>,
    /// Overrides how the game is launched (e.g. a Lutris/Bottles/custom Wine
    /// invocation). "{game_path}" is substituted with the configured game folder.
    #[serde(default)]
    pub launch_command: Option<String>,
    /// If set, the main window is hidden to the system tray (rather than
    /// left open) once `launch_game` successfully starts the game.
    /// Defaults to on (see `default_true` and `Settings::default()`'s
    /// override in settings.rs for brand-new installs).
    #[serde(default = "default_true")]
    pub hide_on_launch: bool,
    /// If set, the window's own close (X) button hides it to the tray
    /// instead of quitting the app — see the CloseRequested handler in
    /// lib.rs. Same default-true treatment as hide_on_launch.
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
    #[serde(default)]
    pub auto_launch: bool,
    /// addon name -> whether the user wants it active. Only stores explicit
    /// overrides; anything absent falls back to its category default
    /// (mandatory: always on, recommended: on, optional: off). This is a
    /// user preference, not installation state, so it lives here rather
    /// than being derived from the game folder like everything else.
    #[serde(default)]
    pub addon_enabled: std::collections::HashMap<String, bool>,
    /// Whether a Discord pairing token is currently held in the OS
    /// keychain (see keychain.rs) — the actual token never lives in this
    /// struct or settings.json, so it can never round-trip to the
    /// frontend or an on-disk config bundle. Always recomputed from the
    /// keychain at load time (see settings::load_settings), never trusted
    /// from a deserialized settings.json.
    #[serde(skip_deserializing, default)]
    pub discord_signed_in: bool,
    #[serde(default)]
    pub discord_username: Option<String>,
    #[serde(default)]
    pub discord_avatar: Option<String>,
    /// Whether the paired Discord user holds officer guild rank, as of the
    /// last pairing exchange — gates the Raids tab/Sync Raid action.
    #[serde(default)]
    pub is_officer: bool,
    /// The council (the site's `view-council` permission) and the guild
    /// master (a member character at rank 0), as of the last GET /me
    /// (fetch_launcher_me) - the Sync → Guild roster tab is theirs.
    #[serde(default)]
    pub is_council: bool,
    #[serde(default)]
    pub is_guild_master: bool,
    /// GET /me said this account has no character in the guild: the site
    /// refuses its combat logs (GuildMemberOnly), so fights wait instead of
    /// uploading. Stored as "not", so older settings and a site without the
    /// flag mean allowed.
    #[serde(default)]
    pub not_guild_member: bool,
    /// Automatic upload turned off for a Sync section (Characters, Guild
    /// roster): stored as "off", so a missing value - older settings, a game
    /// never set up - means on, the default.
    #[serde(default)]
    pub auto_upload_characters_off: bool,
    #[serde(default)]
    pub auto_upload_roster_off: bool,
    /// Forever's Logs view: live fights upload (and pull starts are
    /// announced) as they happen unless this is set - then they wait in the
    /// list with the fetched ones (forever_log_watcher::handle).
    #[serde(default)]
    pub auto_upload_fights_off: bool,
    /// Desktop notifications (raid reminders, your loot, EP changes - the
    /// webview's notifications.ts) unless this is set.
    #[serde(default)]
    pub notifications_off: bool,
    /// Applies to every detected WTF/Account/<name> folder, not just one —
    /// a single WoW install can have several (shared PC, multiple
    /// accounts), and each is synced to its own cloud slot (see
    /// wtf_account_sync below) rather than picking one as "the" account.
    #[serde(default)]
    pub wtf_sync_auto_pull: bool,
    #[serde(default)]
    pub wtf_sync_auto_push: bool,
    /// Per-account sync bookkeeping, keyed by WTF/Account/<name> — lets
    /// several accounts under the same WoW install each track their own
    /// last-synced state independently instead of sharing one slot.
    #[serde(default)]
    pub wtf_account_sync: std::collections::HashMap<String, WtfAccountSyncState>,
    /// When on, debug_log::verbose() calls actually persist to debug.json
    /// instead of being dropped — see that function's doc comment. Off by
    /// default since most players never need to see "every action", just
    /// errors (which always log regardless of this).
    #[serde(default)]
    pub verbose_logging: bool,
    /// Which game the launcher is showing. Everything above that belongs to
    /// one game (game paths, launch command, addon choices, WTF sync state)
    /// always holds the ACTIVE game's values; the other game's values sit in
    /// `stored_profiles` until `switch_client` swaps them back. Keeping the
    /// active game's values in the original fields means every existing
    /// reader of `game_path()`, `addon_enabled`, ... works unchanged, and a
    /// settings.json from before Forever support loads as the WotLK profile.
    #[serde(default)]
    pub active_client: GameClient,
    #[serde(default)]
    pub stored_profiles: std::collections::HashMap<GameClient, GameProfile>,
    /// False until the player has picked a game on the first-open picker
    /// (App.vue: GamePicker). Any later switch keeps it true, and the game
    /// last switched to is the one the launcher opens with.
    #[serde(default)]
    pub client_chosen: bool,
}

/// The game a profile belongs to - see `Settings::active_client`. Also the
/// `client` value the website stores with every upload.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum GameClient {
    #[default]
    Wotlk,
    Forever,
}

impl GameClient {
    /// The serialized name - the website's `client` value.
    pub fn as_str(self) -> &'static str {
        match self {
            GameClient::Wotlk => "wotlk",
            GameClient::Forever => "forever",
        }
    }
}

/// One game's own settings, for the game that is NOT currently active (the
/// active one's live in `Settings` itself - see `Settings::active_client`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GameProfile {
    #[serde(default)]
    pub game_path_windows: Option<String>,
    #[serde(default)]
    pub game_path_linux: Option<String>,
    #[serde(default)]
    pub launch_command: Option<String>,
    #[serde(default)]
    pub addon_enabled: std::collections::HashMap<String, bool>,
    #[serde(default)]
    pub wtf_account_sync: std::collections::HashMap<String, WtfAccountSyncState>,
    /// Each game's site has its own Discord sign-in (keychain.rs), so who is
    /// signed in is per game too.
    #[serde(default)]
    pub discord_username: Option<String>,
    #[serde(default)]
    pub discord_avatar: Option<String>,
    #[serde(default)]
    pub is_officer: bool,
    #[serde(default)]
    pub is_council: bool,
    #[serde(default)]
    pub is_guild_master: bool,
    #[serde(default)]
    pub not_guild_member: bool,
    #[serde(default)]
    pub auto_upload_characters_off: bool,
    #[serde(default)]
    pub auto_upload_roster_off: bool,
}

fn default_true() -> bool {
    true
}

impl Settings {
    /// Makes `to` the active game: parks the current game's values in
    /// `stored_profiles` and loads `to`'s (empty for a game never set up).
    pub fn switch_client(&mut self, to: GameClient) {
        if to == self.active_client {
            return;
        }
        let current = GameProfile {
            game_path_windows: self.game_path_windows.take(),
            game_path_linux: self.game_path_linux.take(),
            launch_command: self.launch_command.take(),
            addon_enabled: std::mem::take(&mut self.addon_enabled),
            wtf_account_sync: std::mem::take(&mut self.wtf_account_sync),
            discord_username: self.discord_username.take(),
            discord_avatar: self.discord_avatar.take(),
            is_officer: std::mem::take(&mut self.is_officer),
            is_council: std::mem::take(&mut self.is_council),
            is_guild_master: std::mem::take(&mut self.is_guild_master),
            not_guild_member: std::mem::take(&mut self.not_guild_member),
            auto_upload_characters_off: std::mem::take(&mut self.auto_upload_characters_off),
            auto_upload_roster_off: std::mem::take(&mut self.auto_upload_roster_off),
        };
        self.stored_profiles.insert(self.active_client, current);

        let next = self.stored_profiles.remove(&to).unwrap_or_default();
        self.game_path_windows = next.game_path_windows;
        self.game_path_linux = next.game_path_linux;
        self.launch_command = next.launch_command;
        self.addon_enabled = next.addon_enabled;
        self.wtf_account_sync = next.wtf_account_sync;
        self.discord_username = next.discord_username;
        self.discord_avatar = next.discord_avatar;
        self.is_officer = next.is_officer;
        self.is_council = next.is_council;
        self.is_guild_master = next.is_guild_master;
        self.not_guild_member = next.not_guild_member;
        self.auto_upload_characters_off = next.auto_upload_characters_off;
        self.auto_upload_roster_off = next.auto_upload_roster_off;
        self.active_client = to;
    }

    /// The game path for whichever OS this build is actually running on.
    /// The Settings UI can show/edit both platforms' paths (so switching
    /// tabs isn't confusingly showing the same value under both labels),
    /// but only one of them is ever real for a given running instance.
    pub fn game_path(&self) -> Option<String> {
        if cfg!(target_os = "windows") {
            self.game_path_windows.clone()
        } else {
            self.game_path_linux.clone()
        }
    }

    /// `game_path()` for either game, whether or not it is the active one.
    pub fn game_path_for(&self, client: GameClient) -> Option<String> {
        if client == self.active_client {
            return self.game_path();
        }
        let profile = self.stored_profiles.get(&client)?;
        if cfg!(target_os = "windows") {
            profile.game_path_windows.clone()
        } else {
            profile.game_path_linux.clone()
        }
    }
}

/// One entry in `Interface/AddOns/.sotlauncher.json` — the single file that
/// records everything the launcher knows about every addon folder, managed
/// or not. Rewritten in full on every sync and every state refresh.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AddonStateEntry {
    pub name: String,
    /// "mandatory" | "recommended" | "optional" | "custom"
    #[serde(rename = "type")]
    pub kind: String,
    /// Version read fresh from the addon's own .toc file on disk — what's
    /// actually installed right now, independent of anything we recorded.
    pub version: String,
    /// Version the guild manifest currently declares. Absent for custom addons.
    #[serde(default)]
    pub api_version: Option<String>,
    /// sha256 the manifest declared when this was installed. Absent for
    /// custom addons. This, not `version`, is what decides whether a sync
    /// re-downloads something — addon authors don't always bump their .toc
    /// Version field when they ship a fix, so trusting the hash is safer.
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default)]
    pub notes: String,
    /// Top-level folder(s) this addon owns, under Interface/AddOns,
    /// Interface/.DisabledAddons, or Interface/.DeletedAddons depending on
    /// disabled/deleted below.
    #[serde(default)]
    pub files: Vec<String>,
    /// False if any folder in `files` is actually missing from its expected location.
    #[serde(default)]
    pub files_present: bool,
    /// True if this addon's folders currently live in Interface/.DisabledAddons
    /// instead of Interface/AddOns. Always false once `deleted` is true —
    /// disabled and deleted are two different locations, never both at once.
    #[serde(default)]
    pub disabled: bool,
    /// True if this addon's folders currently live in Interface/.DeletedAddons
    /// (soft-deleted — recoverable via Restore, or purged via Delete Forever).
    /// A separate flag from `disabled` (rather than folding it into one
    /// enum) so existing .sotlauncher.json files from before this field
    /// existed keep working unchanged — everything just defaults to false.
    #[serde(default)]
    pub deleted: bool,
    /// Folder names of other addons this one requires to function, read from
    /// its .toc `## Dependencies:`/`## RequiredDeps:` line. Used to warn
    /// before disabling/deleting something another installed addon needs.
    #[serde(default)]
    pub dependencies: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AddonsStateFile {
    #[serde(default)]
    pub addons: Vec<AddonStateEntry>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct InstalledState {
    pub addons: std::collections::HashMap<String, AddonStateEntry>,
    /// wtf file name -> sha256 currently on disk (absent if the file doesn't exist)
    pub wtf_files: std::collections::HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncProgress {
    pub item: String,
    pub stage: String, // "downloading" | "verifying" | "extracting" | "done" | "error"
    pub current: usize,
    pub total: usize,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncResult {
    pub updated: Vec<String>,
    pub skipped: Vec<String>,
    pub removed: Vec<String>,
    pub failed: Vec<(String, String)>,
}

/// One game from Lutris's own library (native or Flatpak install), with a
/// ready-to-save launch_command already built for it — the Settings UI
/// just needs to display `name` and save `launch_command` verbatim, no
/// native-vs-Flatpak or slug-vs-id logic on the frontend.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LutrisGame {
    pub id: u64,
    pub slug: String,
    pub name: String,
    pub runner: String,
    pub launch_command: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildSyncEquipmentItem {
    pub item_id: i64,
    #[serde(default)]
    pub enchant_id: i64,
    #[serde(default)]
    pub gem_ids: Vec<i64>,
    /// The remaining fields come straight from the addon's own
    /// GetItemInfo() read of this server's item cache — absent (rather
    /// than a placeholder) when the client hasn't cached that item's
    /// tooltip data yet.
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub level: Option<i64>,
    #[serde(default)]
    pub quality: Option<String>,
    #[serde(default)]
    pub item_type: Option<String>,
    #[serde(default)]
    pub item_sub_type: Option<String>,
    #[serde(default)]
    pub equip_loc_type: Option<String>,
    #[serde(default)]
    pub equip_loc_name: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
}

/// Deliberately not camelCase-renamed, matching GuildSyncGlyphs — the
/// addon's collectEquipment() writes these 2 keys as snake_case. Equipment
/// is tied to the active dual-spec loadout the same way talents and glyphs
/// are (same "can't read the inactive group" server limitation — see
/// GuildSyncTalents below): a character can gear up differently per spec
/// (e.g. a tank/DPS Warrior), so first_equipment/second_equipment follow
/// the identical convention as first_glyphs/second_glyphs — whichever spec
/// is active gets refreshed, the other slot carries forward its last-known
/// snapshot.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GuildSyncEquipment {
    #[serde(default)]
    pub first_equipment: Vec<GuildSyncEquipmentItem>,
    #[serde(default)]
    pub second_equipment: Vec<GuildSyncEquipmentItem>,
}

/// Deliberately not camelCase-renamed, unlike its sibling structs — the
/// addon's own collectTalents() emits these 4 keys as snake_case already
/// (same reasoning as GuildSyncStats below). The camelCase rename that
/// used to be here was silently discarding every one of these fields on
/// deserialization (missing Option<T>/#[serde(default)] fields just come
/// back None/empty instead of erroring), so talents were empty both in
/// the launcher's own display and in what got synced to the website.
///
/// `first_tree`/`second_tree` name whichever tree has the most points in
/// that loadout, for display — but WotLK dual spec means each of
/// first/second is a full independent loadout that can spend points in
/// all 3 of the class's trees at once (e.g. a Demonology-leaning build
/// still putting points in Affliction), so `first_points`/`second_points`
/// carry every tree's full per-talent point array, in tab order — not
/// just the dominant tree's. `second_*` are empty/None when the
/// character hasn't unlocked dual spec yet.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildSyncTalents {
    pub first_tree: Option<String>,
    #[serde(default)]
    pub first_points: Vec<Vec<i64>>,
    pub second_tree: Option<String>,
    #[serde(default)]
    pub second_points: Vec<Vec<i64>>,
    /// Which dual-spec group (1 or 2) was actually active in-game during
    /// this collection — first_points/second_points look identical
    /// whether freshly collected or carried forward from a previous
    /// snapshot, so the website needs this to know which one is current.
    /// Defaults to 1 for older SavedVariables entries written before this
    /// field existed.
    #[serde(default = "default_active_group")]
    pub active_group: i64,
}

fn default_active_group() -> i64 {
    1
}

/// A single socketed glyph — `id` is the glyph EFFECT's spell ID (what
/// GetGlyphSocketInfo reports), not an item ID.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildSyncGlyph {
    pub id: i64,
    pub name: Option<String>,
    #[serde(rename = "type")]
    pub glyph_type: Option<String>,
}

/// Deliberately not camelCase-renamed, matching GuildSyncTalents — the
/// addon's collectGlyphs() writes these 2 keys as snake_case. Glyphs are
/// tied to the active dual-spec loadout the same way talents are (and
/// this server's client has the same "can't read the inactive group"
/// limitation, confirmed for talents — see GuildSyncTalents above), so
/// first_glyphs/second_glyphs follow the identical convention: whichever
/// spec is active gets refreshed, the other slot carries forward its
/// last-known snapshot.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GuildSyncGlyphs {
    #[serde(default)]
    pub first_glyphs: Vec<GuildSyncGlyph>,
    #[serde(default)]
    pub second_glyphs: Vec<GuildSyncGlyph>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildSyncProfessions {
    pub first: Option<String>,
    pub first_skill: Option<i64>,
    pub second: Option<String>,
    pub second_skill: Option<i64>,
    pub first_aid: Option<i64>,
    pub cooking: Option<i64>,
    pub fishing: Option<i64>,
}

/// Deliberately not camelCase-renamed — the addon writes these keys as
/// snake_case already (they map 1:1 onto `character_stats`' columns on
/// the web side). Stats are split first_stats/second_stats the same way
/// GuildSyncTalents/GuildSyncEquipment are (see GuildSyncTalents' doc
/// comment above) - a character can gear up/talent differently per
/// dual-spec loadout, so stats are just as spec-dependent.
///
/// Untyped serde_json::Value rather than a fixed struct of named fields
/// (unlike GuildSyncTalents) - this side never reads individual stat
/// values, only forwards them to the web API as-is, and a fixed struct is
/// exactly the class of bug that silently emptied out talents before (see
/// GuildSyncTalents' doc comment): serde_json::from_value doesn't error on
/// a shape mismatch, it just leaves unmatched Option<T> fields as None, so
/// this struct going stale after the addon switched to first_stats/
/// second_stats silently uploaded all-empty stats instead of failing loudly.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GuildSyncStats {
    #[serde(default)]
    pub first_stats: serde_json::Value,
    #[serde(default)]
    pub second_stats: serde_json::Value,
}

/// One faction row from GetFactionInfo, reported unfiltered — isHeader/
/// hasRep don't reliably mark "real faction" on this server (confirmed
/// live), so the addon just sends everything it saw and lets the website
/// decide what's worth showing.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildSyncReputationEntry {
    pub name: String,
    pub standing: Option<i64>,
    pub value: Option<i64>,
    pub max: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildSyncRecentAchievement {
    pub id: i64,
    pub name: Option<String>,
    pub points: Option<i64>,
    pub month: Option<i64>,
    pub day: Option<i64>,
    pub year: Option<i64>,
}

/// `total`/`completed` come from a GetCategoryNumAchievements(catID, true)
/// scan — the `true` (includeAll) is required, without it this undercounts
/// (confirmed live: 911 vs. the 1058 the in-game Achievements frame itself
/// reports). Overall point total is tracked separately on
/// GuildSyncData::achievement_points, not duplicated here.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildSyncAchievements {
    #[serde(default)]
    pub total: i64,
    #[serde(default)]
    pub completed: i64,
    #[serde(default)]
    pub recent: Vec<GuildSyncRecentAchievement>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildSyncCurrencyItem {
    pub name: String,
    pub count: Option<i64>,
    pub item_id: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildSyncCurrency {
    pub honor: Option<i64>,
    pub arena: Option<i64>,
    #[serde(default)]
    pub items: Vec<GuildSyncCurrencyItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildSyncArenaTeamMember {
    pub name: String,
    pub rank: Option<i64>,
    pub level: Option<i64>,
    pub class: Option<String>,
    pub online: bool,
    pub played: Option<i64>,
    pub wins: Option<i64>,
    pub season_played: Option<i64>,
    pub season_wins: Option<i64>,
    pub personal_rating: Option<i64>,
}

/// `size` (2/3/5) is what the website maps to "2v2"/"3v3"/"5v5" — the
/// addon has no way to read those strings directly, only team size.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildSyncArenaTeam {
    pub name: String,
    pub size: Option<i64>,
    pub rating: Option<i64>,
    pub week_played: Option<i64>,
    pub week_wins: Option<i64>,
    pub season_played: Option<i64>,
    pub season_wins: Option<i64>,
    pub player_played: Option<i64>,
    pub season_player_played: Option<i64>,
    pub rank: Option<i64>,
    pub player_rating: Option<i64>,
    #[serde(default)]
    pub members: Vec<GuildSyncArenaTeamMember>,
}

/// todayHK/todayHonor/yesterdayHK/yesterdayHonor/lifetimeHK/lifetimeRank —
/// confirmed field order live via GetInspectHonorData(). "lifetime" here
/// reads as current-season-only on this server (a level 80 with real past
/// honorable kills came back 0 across the board), so it's complementary
/// to `GuildSyncData::honorable_kills` (the true lifetime total from
/// GetPVPLifetimeStats()), not a replacement for it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildSyncHonorData {
    pub today_honorable_kills: Option<i64>,
    pub today_honor: Option<i64>,
    pub yesterday_honorable_kills: Option<i64>,
    pub yesterday_honor: Option<i64>,
    pub lifetime_honorable_kills: Option<i64>,
    pub lifetime_rank: Option<i64>,
}

/// One attempt at syncing data to the guild website — recorded for both
/// successes and failures so the Settings > Sync Logs view can show why an
/// auto-sync silently didn't go through (e.g. not signed in, server error),
/// not just that data hasn't updated. See sync_log.rs.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncLogEntry {
    /// Unix epoch milliseconds when the attempt finished.
    pub at: i64,
    /// "characters" | "guild-roster" | "raid"
    pub kind: String,
    pub success: bool,
    #[serde(default)]
    pub error: Option<String>,
    /// Set only for kind "raid" — the HeadCount raid start-time id (see
    /// raid_loot_sync::CapturedRaid). get_captured_raids scans successful
    /// "raid" entries by this to mark a raid as already synced.
    #[serde(default)]
    pub raid_id: Option<String>,
    /// Set only for kind "combat_session" — combat_log_chunker::FinishedChunk's
    /// session_id. get_captured_combat_sessions scans successful
    /// "combat_session" entries by this to mark one as already synced, same
    /// convention as raid_id above.
    #[serde(default)]
    pub session_id: Option<String>,
    /// The game the attempt was for; set by sync_log::append_sync_log.
    /// Missing on entries from before Forever support, which were WotLK.
    #[serde(default)]
    pub client: Option<GameClient>,
}

/// Parsed straight from the SoTCharacterSync addon's SavedVariables JSON blob.
/// Used unchanged both to display in the launcher and as the sync-to-web
/// payload — see `guild_sync::read_guild_sync_data`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildSyncData {
    pub name: String,
    pub class: String,
    pub race: String,
    pub gender: Option<String>,
    pub guild_rank: Option<String>,
    pub guild_rank_index: Option<i64>,
    pub level: i64,
    pub gold: i64,
    // Older SavedVariables entries (written before dual-spec equipment
    // existed) won't have a "equipment" key shaped like this at all —
    // default to empty rather than failing to deserialize the whole
    // character.
    #[serde(default)]
    pub equipment: GuildSyncEquipment,
    pub talents: GuildSyncTalents,
    // Older SavedVariables entries (written before this field existed)
    // won't have a "glyphs" key at all — default to empty instead of
    // failing to deserialize the whole character.
    #[serde(default)]
    pub glyphs: GuildSyncGlyphs,
    pub honorable_kills: i64,
    pub achievement_points: i64,
    pub stats: GuildSyncStats,
    pub professions: GuildSyncProfessions,
    // Reputation/achievements/currency/arenaTeams are all newer than the
    // rest of this payload — default to empty/zeroed rather than failing
    // to deserialize a character synced before the addon gathered them.
    #[serde(default)]
    pub reputation: Vec<GuildSyncReputationEntry>,
    #[serde(default)]
    pub achievements: GuildSyncAchievements,
    #[serde(default)]
    pub currency: GuildSyncCurrency,
    #[serde(default)]
    pub arena_teams: Vec<GuildSyncArenaTeam>,
    #[serde(default)]
    pub honor_data: Option<GuildSyncHonorData>,
    pub updated_at: i64,
    /// Which local WTF/Account/<name> folder this character was read from —
    /// set by guild_sync::read_guild_sync_data after parsing, never present
    /// in the addon's own JSON payload (a player can have several WoW
    /// accounts under one install, each with its own SavedVariables file;
    /// see that function's doc comment).
    #[serde(default)]
    pub account: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wotlk_settings() -> Settings {
        let mut addons = std::collections::HashMap::new();
        addons.insert("SoTBookie".to_string(), false);
        Settings {
            game_path_windows: Some(r"C:\Games\Warmane".to_string()),
            launch_command: Some("lutris rungame/wotlk".to_string()),
            addon_enabled: addons,
            hide_on_launch: true,
            ..Settings::default()
        }
    }

    #[test]
    fn a_settings_file_from_before_forever_support_loads_as_the_wotlk_profile() {
        let old = r#"{"gamePathWindows":"C:/Games/Warmane","hideOnLaunch":true}"#;
        let s: Settings = serde_json::from_str(old).unwrap();
        assert_eq!(s.active_client, GameClient::Wotlk);
        assert_eq!(s.game_path_windows.as_deref(), Some("C:/Games/Warmane"));
        assert!(s.stored_profiles.is_empty());
    }

    #[test]
    fn switching_to_a_game_never_set_up_starts_it_empty_and_parks_the_other() {
        let mut s = wotlk_settings();
        s.switch_client(GameClient::Forever);

        assert_eq!(s.active_client, GameClient::Forever);
        assert_eq!(s.game_path(), None);
        assert!(s.launch_command.is_none());
        assert!(s.addon_enabled.is_empty());
        // Shared settings are not per game.
        assert!(s.hide_on_launch);
        assert_eq!(
            s.stored_profiles[&GameClient::Wotlk].game_path_windows.as_deref(),
            Some(r"C:\Games\Warmane")
        );
    }

    #[test]
    fn switching_back_restores_each_game_exactly_and_survives_a_save() {
        let mut s = wotlk_settings();
        s.switch_client(GameClient::Forever);
        s.game_path_windows = Some(r"C:\Games\WoW\_forever_".to_string());
        s.addon_enabled.insert("SoTGuildSync".to_string(), true);

        // Round-trip through settings.json between the two switches.
        let mut s: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        s.switch_client(GameClient::Wotlk);

        assert_eq!(s.game_path_windows.as_deref(), Some(r"C:\Games\Warmane"));
        assert_eq!(s.launch_command.as_deref(), Some("lutris rungame/wotlk"));
        assert_eq!(s.addon_enabled.get("SoTBookie"), Some(&false));
        assert!(!s.addon_enabled.contains_key("SoTGuildSync"));

        s.switch_client(GameClient::Forever);
        assert_eq!(s.game_path_windows.as_deref(), Some(r"C:\Games\WoW\_forever_"));
        assert_eq!(s.addon_enabled.get("SoTGuildSync"), Some(&true));
    }

    #[test]
    fn each_game_keeps_its_own_discord_identity() {
        let mut s = wotlk_settings();
        s.discord_username = Some("fery".to_string());
        s.is_officer = true;
        s.switch_client(GameClient::Forever);
        assert!(s.discord_username.is_none());
        assert!(!s.is_officer);
        s.switch_client(GameClient::Wotlk);
        assert_eq!(s.discord_username.as_deref(), Some("fery"));
        assert!(s.is_officer);
    }

    #[test]
    fn switching_to_the_active_game_changes_nothing() {
        let mut s = wotlk_settings();
        s.switch_client(GameClient::Wotlk);
        assert_eq!(s.game_path_windows.as_deref(), Some(r"C:\Games\Warmane"));
        assert!(s.stored_profiles.is_empty());
    }

    #[test]
    fn game_path_for_finds_the_inactive_game_too() {
        // Both platforms' paths: game_path_for reads the one for the OS the
        // test runs on (setting only Linux's made this fail on Windows).
        let mut s = wotlk_settings();
        s.game_path_windows = Some("/games/warmane".to_string());
        s.game_path_linux = Some("/games/warmane".to_string());
        assert!(s.game_path_for(GameClient::Forever).is_none());
        s.switch_client(GameClient::Forever);
        s.game_path_windows = Some("/games/forever".to_string());
        s.game_path_linux = Some("/games/forever".to_string());
        assert_eq!(s.game_path_for(GameClient::Forever).as_deref(), Some("/games/forever"));
        assert_eq!(s.game_path_for(GameClient::Wotlk).as_deref(), Some("/games/warmane"));
    }

    #[test]
    fn a_settings_file_without_a_chosen_game_shows_the_picker() {
        let old = r#"{"gamePathWindows":"C:/Games/Warmane"}"#;
        let s: Settings = serde_json::from_str(old).unwrap();
        assert!(!s.client_chosen);
    }
}
