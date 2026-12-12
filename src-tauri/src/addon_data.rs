//! What the website gives the game (GET /addon-data: council wishlists,
//! tonight's raid signups) written into the SoT addon as
//! `Interface/AddOns/SoT/WebData.lua` - `SoT_WebData = { ... }`. The addon
//! ships that file empty; the game reads it at login and on /reload (addon
//! files are read again then, SavedVariables would be written over by the
//! game). The same way Guilded's companion writes its Standings.lua.

use serde_json::Value;
use std::path::{Path, PathBuf};

const FILE: &str = "WebData.lua";
const GLOBAL: &str = "SoT_WebData";

pub fn file_path(game_path: &Path) -> PathBuf {
    game_path.join("Interface").join("AddOns").join("SoT").join(FILE)
}

/// A Lua 5.1 string literal: quotes, backslashes and control characters
/// escaped (`\ddd`), anything else (UTF-8 names) as it is.
fn lua_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 32 || c as u32 == 127 => out.push_str(&format!("\\{:03}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A table key: `[123]` for whole numbers (item ids), `["text"]` otherwise.
fn lua_key(key: &str) -> String {
    if !key.is_empty() && key.len() <= 15 && key.bytes().all(|b| b.is_ascii_digit()) && !key.starts_with('0') {
        format!("[{key}]")
    } else {
        format!("[{}]", lua_string(key))
    }
}

pub fn to_lua(value: &Value) -> String {
    match value {
        Value::Null => "nil".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => {
            // Lua reads both; a non-finite number can't come from JSON.
            n.to_string()
        }
        Value::String(s) => lua_string(s),
        Value::Array(items) => {
            let parts: Vec<String> = items.iter().map(to_lua).collect();
            format!("{{{}}}", parts.join(","))
        }
        Value::Object(map) => {
            let parts: Vec<String> = map
                .iter()
                .filter(|(_, v)| !v.is_null())
                .map(|(k, v)| format!("{}={}", lua_key(k), to_lua(v)))
                .collect();
            format!("{{{}}}", parts.join(","))
        }
    }
}

/// The whole file. `updatedAt` on its own line so an unchanged answer
/// doesn't rewrite the file (see `write`).
pub fn render(data: &Value) -> String {
    let mut rest = data.clone();
    let updated = rest.as_object_mut().and_then(|m| m.remove("updatedAt")).unwrap_or(Value::Null);
    format!(
        "-- Written by SoT Companion from the website (GET /addon-data). Don't edit: it's replaced.\n\
         {GLOBAL} = {}\n\
         {GLOBAL}.updatedAt = {}\n",
        to_lua(&rest),
        to_lua(&updated),
    )
}

fn without_updated_at(text: &str) -> String {
    text.lines()
        .filter(|line| !line.starts_with(&format!("{GLOBAL}.updatedAt")))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Writes the file when the SoT addon is installed and the data changed.
/// Returns whether it was written.
pub fn write(game_path: &Path, data: &Value) -> Result<bool, String> {
    let path = file_path(game_path);
    let Some(dir) = path.parent().filter(|d| d.is_dir()) else {
        return Ok(false); // no SoT addon (yet): nothing reads it
    };
    let body = render(data);
    if let Ok(old) = std::fs::read_to_string(&path) {
        if without_updated_at(&old) == without_updated_at(&body) {
            return Ok(false);
        }
    }
    // Whole file or nothing: the game may read it at any /reload.
    let tmp = dir.join(format!(".{FILE}.tmp"));
    std::fs::write(&tmp, &body).map_err(|e| format!("writing {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("writing {}: {e}", path.display()))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn renders_lua_with_item_id_keys_and_escaped_strings() {
        let data = json!({
            "updatedAt": 1797077049,
            "wishlist": { "275005": ["Blue Black", "Šárka"] },
            "raid": { "title": "MC \"farm\"\n", "startsAt": 1797080000, "signups": [{ "name": "A", "answer": "late", "coming": true, "class": null }] }
        });
        let lua = render(&data);
        assert!(lua.contains("[275005]={\"Blue Black\",\"Šárka\"}"), "{lua}");
        assert!(lua.contains("[\"title\"]=\"MC \\\"farm\\\"\\n\""), "{lua}");
        assert!(!lua.contains("class"), "nulls are left out: {lua}");
        assert!(lua.contains("SoT_WebData.updatedAt = 1797077049"));
        assert_eq!(lua_key("0123"), "[\"0123\"]");
        assert_eq!(to_lua(&json!("\u{1}")), "\"\\001\"");
    }

    #[test]
    fn writes_only_with_the_addon_and_only_when_changed() {
        let tmp = std::env::temp_dir().join(format!("sot-addon-data-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let data = json!({ "updatedAt": 1, "wishlist": {} });
        assert!(!write(&tmp, &data).unwrap(), "no SoT folder");
        std::fs::create_dir_all(tmp.join("Interface/AddOns/SoT")).unwrap();
        assert!(write(&tmp, &data).unwrap());
        assert!(!write(&tmp, &json!({ "updatedAt": 2, "wishlist": {} })).unwrap(), "only the time changed");
        assert!(write(&tmp, &json!({ "updatedAt": 3, "wishlist": { "5": ["X"] } })).unwrap());
        let text = std::fs::read_to_string(file_path(&tmp)).unwrap();
        assert!(text.contains("[5]={\"X\"}"));
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
