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
///
/// Both can exist while the ledger moves over: SoT_EPGP starts with an empty
/// one, and takes the old one only once the SoTEPGP stub has loaded. Until
/// then the export with more entries is the real ledger (the new one wins a
/// tie). The site only adds entries it lacks, so an empty upload never
/// deletes anything - it just wouldn't send the ledger.
pub fn read_epgp_export(game_path: &Path) -> Result<Option<EpgpExport>, String> {
    let mut best: Option<EpgpExport> = None;
    for file in ["SoT_EPGP.lua", "SoTEPGP.lua"] {
        let Some(json) = first_json_string(game_path, &[file], "json") else {
            continue;
        };
        let export = parse_export(json)?;
        if best.as_ref().map_or(true, |b| export.entries > b.entries) {
            best = Some(export);
        }
    }
    Ok(best)
}

fn parse_export(json: String) -> Result<EpgpExport, String> {
    let parsed: serde_json::Value =
        serde_json::from_str(&json).map_err(|e| format!("SoTEPGP export isn't valid JSON: {e}"))?;

    Ok(EpgpExport {
        exported_at: parsed["exportedAt"].as_i64().unwrap_or(0),
        exported_by: parsed["exportedBy"].as_str().map(str::to_string),
        entries: parsed["entries"].as_array().map_or(0, Vec::len),
        json,
    })
}

