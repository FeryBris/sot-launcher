use crate::guild_sync::{extract_json_string, find_saved_variables_file};
use serde::Serialize;
use std::fs;
use std::path::Path;

/// What the Raids view shows about SoTEPGP's export before it's uploaded.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EpgpExport {
    pub exported_at: i64,
    pub exported_by: Option<String>,
    pub entries: usize,
    /// The export itself - uploaded, never sent to the view.
    #[serde(skip)]
    pub json: String,
}

/// Reads `SoTEPGPDB.json` (the SoTEPGP addon writes it at logout / reload).
/// None when the addon isn't installed or hasn't saved yet.
pub fn read_epgp_export(game_path: &Path) -> Result<Option<EpgpExport>, String> {
    let Some(path) = find_saved_variables_file(game_path, "SoTEPGP.lua") else {
        return Ok(None);
    };
    let raw = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let Some(json) = extract_json_string(&raw, "json") else {
        return Ok(None);
    };
    let parsed: serde_json::Value =
        serde_json::from_str(&json).map_err(|e| format!("SoTEPGP export isn't valid JSON: {e}"))?;

    Ok(Some(EpgpExport {
        exported_at: parsed["exportedAt"].as_i64().unwrap_or(0),
        exported_by: parsed["exportedBy"].as_str().map(str::to_string),
        entries: parsed["entries"].as_array().map_or(0, Vec::len),
        json,
    }))
}
