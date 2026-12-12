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

/// The Loot page's local data: SoTEPGP's whole ledger as the addon exported
/// it (entries, settings, item values) and the names of the items the
/// SavedVariables mention - the export itself only carries item ids.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalLoot {
    /// The ledger export (`json`), parsed - None before the addon saved one.
    pub epgp: Option<serde_json::Value>,
    /// Item id -> name and quality, from every item link in the SoT files.
    pub items: std::collections::HashMap<u32, LinkedItem>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct LinkedItem {
    pub name: String,
    /// WoW quality 0-7 from the link's colour code (`|cnIQ4:`), when it has one.
    pub quality: Option<u8>,
}

/// Files whose item links name the ledger's and the raids' items.
const ITEM_LINK_FILES: [&str; 4] = ["SoT_EPGP.lua", "SoTEPGP.lua", "SoT.lua", "SoTRaid.lua"];

pub fn read_local_loot(game_path: &Path) -> Result<LocalLoot, String> {
    let epgp = read_epgp_export(game_path)?
        .map(|export| serde_json::from_str(&export.json).map_err(|e| e.to_string()))
        .transpose()?;

    let mut items = std::collections::HashMap::new();
    for file in ITEM_LINK_FILES {
        let Some(path) = crate::guild_sync::find_saved_variables_file(game_path, file) else {
            continue;
        };
        if let Ok(raw) = std::fs::read_to_string(&path) {
            for (id, item) in item_links(&raw) {
                items.entry(id).or_insert(item);
            }
        }
    }

    Ok(LocalLoot { epgp, items })
}

/// Every `|Hitem:<id>:...|h[<name>]|h` link in a SavedVariables file, with
/// the quality from the colour code before it (`|cnIQ<q>:` on Forever,
/// `|cff<hex>` elsewhere gives none).
pub fn item_links(raw: &str) -> Vec<(u32, LinkedItem)> {
    let mut found = Vec::new();
    let mut rest = raw;
    while let Some(at) = rest.find("|Hitem:") {
        let before = &rest[..at];
        let after = &rest[at + "|Hitem:".len()..];
        let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        let name = after.find("|h[").and_then(|start| {
            let tail = &after[start + 3..];
            tail.find("]|h").map(|end| tail[..end].to_string())
        });
        if let (Ok(id), Some(name)) = (digits.parse::<u32>(), name) {
            // The colour code sits right before the link, within the same string.
            let quality = before
                .rfind("|cnIQ")
                .filter(|q| !before[*q..].contains('"'))
                .and_then(|q| before[q + 5..].chars().next())
                .and_then(|c| c.to_digit(10))
                .map(|d| d as u8);
            found.push((id, LinkedItem { name, quality }));
        }
        rest = after;
    }
    found
}

#[cfg(test)]
mod item_link_tests {
    use super::*;

    #[test]
    fn reads_id_name_and_quality() {
        let raw = r#"["link"] = "|cnIQ2:|Hitem:15235::::::::51:1491:::1:12730::::::|h[Crescent Edge of Spirit]|h|r",
["other"] = "|Hitem:19022::|h[Nat Pagle's Extreme Angler FC-5000]|h|r","#;
        let links = item_links(raw);
        assert_eq!(links.len(), 2);
        assert_eq!(links[0].0, 15235);
        assert_eq!(
            links[0].1,
            LinkedItem {
                name: "Crescent Edge of Spirit".into(),
                quality: Some(2)
            }
        );
        assert_eq!(links[1].0, 19022);
        assert_eq!(links[1].1.quality, None);
    }
}
