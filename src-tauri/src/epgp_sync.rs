use crate::saved_vars::first_json_string;
use serde::Serialize;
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

/// Reads `SoT_EPGPDB.json` (SoT_EPGP writes it at logout / reload), or the
/// older SoTEPGP's `SoTEPGPDB.json`. None when neither is installed or has
/// saved yet.
pub fn read_epgp_export(game_path: &Path) -> Result<Option<EpgpExport>, String> {
    let Some(json) = first_json_string(game_path, &["SoT_EPGP.lua", "SoTEPGP.lua"], "json") else {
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
