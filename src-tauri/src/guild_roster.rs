use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::saved_vars::first_json_string;

/// One guild member as reported by GetGuildRosterInfo() via the separate
/// SoTGuildSync addon — visible for the WHOLE guild from any single
/// member's client, unlike SoTCharacterSync's own-character-only data.
/// Deliberately a SEPARATE addon rather than folded into SoTCharacterSync:
/// every guild member runs SoTCharacterSync, but a full-roster sync touches
/// every OTHER member's rank/level/class in one batch, so only whoever
/// installs SoTGuildSync (an officer, in practice) can submit it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildRosterMember {
    pub name: String,
    pub class: Option<String>,
    pub level: Option<i64>,
    pub guild_rank: Option<String>,
    pub guild_rank_index: Option<i64>,
    pub zone: Option<String>,
    pub public_note: Option<String>,
    pub officer_note: Option<String>,
    pub is_online: Option<bool>,
    /// The only source of this for a character that never runs
    /// SoTCharacterSync itself.
    pub achievement_points: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildRosterData {
    pub guild_name: Option<String>,
    pub realm: Option<String>,
    pub updated_at: i64,
    #[serde(default)]
    pub members: Vec<GuildRosterMember>,
}

/// Reads the SoTGuildSync addon's current full-roster snapshot, if any.
/// `None` covers both "no game folder" and "nobody's run the addon yet" —
/// neither is an error, just "no roster data available right now".
pub fn read_guild_roster(game_path: &Path) -> Result<Option<GuildRosterData>, String> {
    let Some(json) = read_guild_roster_json(game_path)? else {
        return Ok(None);
    };
    let data: GuildRosterData =
        serde_json::from_value(json).map_err(|e| format!("failed to parse guild roster data: {e}"))?;
    Ok(Some(data))
}

/// The SoTGuildSync export exactly as the addon wrote it. The Forever
/// upload sends it as-is: besides `members` it carries `client`, `ranks`,
/// `permissionLabels`, the guild event log and the times they were read,
/// which the website stores and GuildRosterData doesn't keep.
pub fn read_guild_roster_json(game_path: &Path) -> Result<Option<serde_json::Value>, String> {
    // SoT_Guild (Forever, SoT 1.0+), else SoTGuildSync (WotLK, older Forever).
    let Some(json) = first_json_string(game_path, &["SoT_Guild.lua", "SoTGuildSync.lua"], "json") else {
        return Ok(None);
    };

    serde_json::from_str(&json)
        .map(Some)
        .map_err(|e| format!("failed to parse guild roster data: {e}"))
}
