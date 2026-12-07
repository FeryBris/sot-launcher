//! The few SavedVariables shapes the SoT addons write, read without a Lua
//! parser. Forever's SoT 1.0+ keeps every part in one file (`SoT.lua`:
//! `SoTDB = { ["chars"] = {...}, ["raid"] = {...} }`); the officer and guild
//! master parts have their own (`SoT_EPGP.lua`, `SoT_Guild.lua`). WotLK and
//! older Forever installs still have one file per addon (SoTCharacterSync,
//! SoTRaid, SoTEPGP, SoTGuildSync, SoTRaidLootSync), so every reader tries
//! the new file first and the old one after.

use crate::guild_sync::{extract_json_string, find_saved_variables_file};
use std::fs;
use std::path::Path;

/// Forever's SoT addon's SavedVariables file.
pub const SOT_FILE: &str = "SoT.lua";

/// Given text starting right after an opening `{` (i.e. already at depth
/// 1), finds the matching closing `}` and returns everything before it.
/// String-aware: raidJson/lootJson are themselves JSON text embedded as
/// Lua string values, so the raw file is full of literal `{`/`}`
/// characters that belong to an embedded string, not real Lua table
/// nesting — those must be skipped rather than counted.
pub fn find_balanced_block(text: &str) -> Option<&str> {
    let bytes = text.as_bytes();
    let mut depth: i32 = 1;
    let mut in_string = false;
    let mut i = 0;

    while i < bytes.len() {
        let c = bytes[i];
        if in_string {
            if c == b'\\' {
                i += 1; // skip whatever's escaped, don't inspect it
            } else if c == b'"' {
                in_string = false;
            }
        } else {
            match c {
                b'"' => in_string = true,
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(&text[..i]);
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }

    None
}

/// The inner text of the `{ ... }` assigned to `["key"]` directly inside
/// `block` (a table's inner text) - not a same-named key nested deeper. The
/// game writes a table's keys in no fixed order, so the first match in the
/// text could otherwise belong to another part.
pub fn top_level_table<'a>(block: &'a str, key: &str) -> Option<&'a str> {
    let marker = format!("[\"{key}\"] = {{");
    let marker = marker.as_bytes();
    let bytes = block.as_bytes();
    let mut depth: i32 = 0;
    let mut in_string = false;
    let mut i = 0;

    while i < bytes.len() {
        let c = bytes[i];
        if in_string {
            if c == b'\\' {
                i += 1;
            } else if c == b'"' {
                in_string = false;
            }
        } else if depth == 0 && bytes[i..].starts_with(marker) {
            // The marker is ASCII, so i + its length is a char boundary.
            return find_balanced_block(&block[i + marker.len()..]);
        } else {
            match c {
                b'"' => in_string = true,
                b'{' => depth += 1,
                b'}' => depth -= 1,
                _ => {}
            }
        }
        i += 1;
    }

    None
}

/// One part of SoT.lua's `SoTDB` ("chars", "raid") as table text, which
/// the readers then search like a whole old-style file.
pub fn sot_part<'a>(raw: &'a str, part: &str) -> Option<&'a str> {
    let marker = "SoTDB = {";
    let start = raw.find(marker)? + marker.len();
    let db = find_balanced_block(&raw[start..])?;
    top_level_table(db, part)
}

/// The JSON string `field` from the first of `files` (newest account's copy
/// of each) that has one - so a new file that hasn't saved yet, or an old
/// one the new addon took the data out of, falls through to the next.
pub fn first_json_string(game_path: &Path, files: &[&str], field: &str) -> Option<String> {
    files.iter().find_map(|file| {
        let path = find_saved_variables_file(game_path, file)?;
        let raw = fs::read_to_string(&path).ok()?;
        extract_json_string(&raw, field)
    })
}
