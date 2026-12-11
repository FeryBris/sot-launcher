//! Forever's combat log, cut into fights by the game's own markers.
//!
//! Forever writes one file per game session (`Logs/WoWCombatLog-MMDDYY_HHMMSS.txt`)
//! in the modern advanced format: `M/D/YYYY HH:MM:SS.ffff  EVENT,fields...`
//! (local time, with the year), `COMBAT_LOG_VERSION,22,...` at the top and
//! again after every /reload. Unlike WotLK's log (where the website has to
//! guess pulls from gaps - PullSegmenter), every boss fight is marked:
//!
//!   ENCOUNTER_START,id,"name",difficultyID,groupSize,instanceID
//!   ENCOUNTER_END,id,"name",difficultyID,groupSize,success(1/0),fightMs
//!
//! Two bosses can overlap (Zul'Farrak: Nekrum + Sezz'ziz; Sunken Temple:
//! Dreamscythe + Weaver), so a fight runs from the first START until every
//! encounter in it has ended, and holds them all.
//!
//! This module is pure (no files, no clock): FightTracker takes lines and
//! gives back what happened. forever_log_watcher.rs feeds it.

use chrono::{Local, NaiveDateTime, TimeZone};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Lines from before a fight's first ENCOUNTER_START sent along with it:
/// buffs, pre-pots, the pull itself.
const LEAD_IN_MS: i64 = 20_000;
/// SPELL_SUMMON lines kept from the whole session: a pet or totem summoned
/// long before the pull is the only evidence of who owns it.
const MAX_SUMMONS: usize = 400;
/// Outside the run's map this long (by the log's own times) = left the
/// instance. A release and corpse run back in stays under it.
pub const LEFT_CONFIRM_MS: i64 = 3 * 60 * 1000;
/// SPELL_CAST_SUCCESS fields after the event: source (4), target (4), spell
/// (3), then the advanced block - its unit (whose position it is) first,
/// its uiMapID 17th.
const CAST_INFO_GUID: usize = 11;
const CAST_MAP_ID: usize = 11 + 16;
/// An encounter that ends unsuccessfully this fast is the game starting a
/// boss event, not a pull (owner, 2026-12-11: Pyroguard Emberseer's START /
/// failed END 1.2 s apart when the event begins) - dropped.
pub const EVENT_START_MAX_MS: i64 = 5_000;
/// A boss without markers (forever_bosses) gets a pull of its own: its
/// encounter id is this + its NPC id (the website's ForeverJournal).
pub const MARKERLESS_BASE: i64 = 1_000_000;
/// Such a pull ends as a wipe when its boss is out of the log this long.
const MARKERLESS_IDLE_MS: i64 = 60_000;

/// `Creature-0-<server>-<map>-<copy>-<npc>-<spawn>`: (map, copy, npc).
fn creature_parts(guid: &str) -> Option<(i64, i64, u32)> {
    let rest = guid.strip_prefix("Creature-0-")?;
    let mut parts = rest.split('-');
    parts.next()?;
    let map = parts.next()?.parse().ok()?;
    let copy = parts.next()?.parse().ok()?;
    let npc = parts.next()?.parse().ok()?;
    Some((map, copy, npc))
}

fn markerless_boss(npc: u32) -> Option<&'static str> {
    let list = crate::forever_bosses::MARKERLESS_BOSSES;
    list.binary_search_by_key(&npc, |(id, _)| *id).ok().map(|i| list[i].1)
}

/// The line's timestamp part (`12/11/2026 20:45:35.3901`), for marker lines
/// written for a boss without markers.
fn stamp_of(line: &str) -> &str {
    line.split_once("  ").map(|(s, _)| s).unwrap_or("")
}

/// A line's local timestamp as Unix milliseconds (the player's PC time zone,
/// which is what the game writes).
pub fn line_time_ms(line: &str) -> Option<i64> {
    let (stamp, _) = line.split_once("  ")?;
    let naive = NaiveDateTime::parse_from_str(stamp.trim(), "%m/%d/%Y %H:%M:%S%.f").ok()?;
    Local.from_local_datetime(&naive).earliest().map(|t| t.timestamp_millis())
}

/// The event name and the text after it (`ENCOUNTER_START`, `173,"Theka",1,5,209`).
fn event_of(line: &str) -> Option<(&str, &str)> {
    let (_, rest) = line.split_once("  ")?;
    Some(rest.split_once(',').unwrap_or((rest, "")))
}

/// Comma-separated fields, double quotes kept together (a name may hold a
/// comma) and removed. Only used on the few marker lines, never per damage line.
fn split_fields(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    for c in s.chars() {
        match c {
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(std::mem::take(&mut field)),
            _ => field.push(c),
        }
    }
    out.push(field);
    out
}

fn int(fields: &[String], i: usize) -> Option<i64> {
    fields.get(i)?.trim().parse().ok()
}

/// A SPELL_CAST_SUCCESS whose advanced block is a player's: its uiMapID.
fn player_map(rest: &str) -> Option<String> {
    let fields = split_fields(rest);
    if !fields.get(CAST_INFO_GUID)?.starts_with("Player-") {
        return None;
    }
    let map = fields.get(CAST_MAP_ID)?.trim();
    map.parse::<i64>().ok().map(|_| map.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Encounter {
    pub encounter_id: i64,
    pub name: String,
    pub difficulty_id: Option<i64>,
    pub group_size: Option<i64>,
    pub instance_id: Option<i64>,
    /// The instance copy (from its creatures' GUIDs): a new group is a new
    /// copy, so a new run even in the same instance within the hour.
    #[serde(default)]
    pub instance_uid: Option<i64>,
    pub started_at_ms: i64,
    pub ended_at_ms: Option<i64>,
    /// None: the fight was closed without its ENCOUNTER_END (left the zone,
    /// disconnected, the log went quiet).
    pub success: Option<bool>,
    /// The game's own fight length from ENCOUNTER_END.
    pub fight_ms: Option<i64>,
}

/// One fight: what the Companion uploads (the metadata as JSON, `raw` as
/// the gzipped log next to it).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fight {
    /// `<first encounter id>-<start, Unix seconds>`: the same fight recorded
    /// by several players gets the same key, give or take their clocks - the
    /// website matches those itself.
    pub key: String,
    pub client: String,
    pub log_file: String,
    pub zone: Option<String>,
    pub instance_id: Option<i64>,
    #[serde(default)]
    pub instance_uid: Option<i64>,
    pub started_at_ms: i64,
    pub ended_at_ms: i64,
    /// "kill" (every encounter in it killed), "wipe", or "incomplete".
    pub outcome: String,
    pub encounters: Vec<Encounter>,
    pub line_count: usize,
    #[serde(skip)]
    pub raw: String,
}

#[derive(Debug, Clone)]
pub enum FightEvent {
    /// An ENCOUNTER_START (also the second boss of an overlapping pair):
    /// the website shows "in progress" right away.
    PullStarted { encounter: Encounter, zone: Option<String> },
    Finished(Fight),
    /// The player left the instance of the last fight (owner, 2026-12-08:
    /// the run stayed "in progress" after leaving). The log has no line for
    /// it - Forever writes no ZONE_CHANGE on the way out - so: the players'
    /// map id (advanced block of their casts) differs from the one seen
    /// during the fight, or a ZONE_CHANGE names another zone, for
    /// LEFT_CONFIRM_MS. `left_at_ms`: the first line outside.
    /// A different copy of the same instance (a new group) counts as
    /// leaving the old one, at once.
    InstanceLeft { instance_id: Option<i64>, instance_uid: Option<i64>, zone: Option<String>, left_at_ms: i64 },
}

/// The last fight's place, watched for leaving it (FightEvent::InstanceLeft).
struct RunPlace {
    instance_id: Option<i64>,
    instance_uid: Option<i64>,
    zone: Option<String>,
    map_id: Option<String>,
    outside_since: Option<i64>,
}

/// A boss without markers in combat (forever_bosses): its pull is open.
struct Markerless {
    guid: String,
    encounter_id: i64,
    name: String,
    last_seen_ms: i64,
    last_stamp: String,
}

struct OpenFight {
    encounters: Vec<Encounter>,
    zone: Option<String>,
    started_at_ms: i64,
    last_ms: i64,
    raw: String,
    line_count: usize,
}

impl OpenFight {
    fn push(&mut self, line: &str) {
        self.raw.push_str(line);
        self.raw.push('\n');
        self.line_count += 1;
    }

    fn all_ended(&self) -> bool {
        self.encounters.iter().all(|e| e.ended_at_ms.is_some())
    }
}

/// Follows one log file's lines (one game session).
pub struct FightTracker {
    log_file: String,
    header: Option<String>,
    zone_line: Option<String>,
    zone: Option<String>,
    instance_id: Option<i64>,
    /// The copy of `instance_id` the player is in (last creature GUID seen there).
    instance_uid: Option<i64>,
    /// The last real encounter's difficulty and group size, for the pulls
    /// of bosses without markers.
    last_difficulty: Option<i64>,
    last_group_size: Option<i64>,
    markerless: Option<Markerless>,
    /// Bosses without markers already dead (their corpse shows up in the log).
    dead_bosses: Vec<String>,
    summons: VecDeque<String>,
    lead_in: VecDeque<(i64, String)>,
    open: Option<OpenFight>,
    last_ms: i64,
    place: Option<RunPlace>,
}

impl FightTracker {
    pub fn new(log_file: &str) -> Self {
        Self {
            log_file: log_file.to_string(),
            header: None,
            zone_line: None,
            zone: None,
            instance_id: None,
            instance_uid: None,
            last_difficulty: None,
            last_group_size: None,
            markerless: None,
            dead_bosses: Vec::new(),
            summons: VecDeque::new(),
            lead_in: VecDeque::new(),
            open: None,
            last_ms: 0,
            place: None,
        }
    }

    pub fn has_open_fight(&self) -> bool {
        self.open.is_some()
    }

    pub fn record_line(&mut self, line: &str) -> Vec<FightEvent> {
        let mut events = Vec::new();
        let Some((event, rest)) = event_of(line) else {
            return events;
        };
        let at = line_time_ms(line).unwrap_or(self.last_ms);
        self.last_ms = at;

        if let Some(e) = self.markerless_idle(at) {
            events.extend(e);
        }
        if rest.contains("Creature-0-") {
            events.extend(self.saw_creatures(line, event, rest, at));
        }

        match event {
            "COMBAT_LOG_VERSION" => self.header = Some(line.to_string()),
            "ZONE_CHANGE" => {
                let fields = split_fields(rest);
                let zone = fields.get(1).cloned();
                // Leaving the instance mid-fight (release, hearth): no END will come.
                let left = self.open.as_ref().is_some_and(|f| f.zone.is_some() && f.zone != zone);
                if left {
                    events.extend(self.close_incomplete());
                }
                if self.open.is_none() {
                    if let Some(place) = self.place.as_mut() {
                        if place.zone.is_some() && zone.is_some() && place.zone != zone {
                            place.outside_since.get_or_insert(at);
                        } else if place.zone == zone {
                            place.outside_since = None;
                        }
                    }
                }
                self.zone = zone;
                let map = int(&fields, 0);
                if map != self.instance_id {
                    self.instance_uid = None;
                }
                self.instance_id = map;
                self.zone_line = Some(line.to_string());
            }
            "SPELL_SUMMON" => {
                self.summons.push_back(line.to_string());
                if self.summons.len() > MAX_SUMMONS {
                    self.summons.pop_front();
                }
            }
            "ENCOUNTER_START" => {
                let fields = split_fields(rest);
                if let Some(id) = int(&fields, 0) {
                    // The same boss again while still open: its END was lost.
                    let restarted = self
                        .open
                        .as_ref()
                        .is_some_and(|f| f.encounters.iter().any(|e| e.encounter_id == id && e.ended_at_ms.is_none()));
                    if restarted {
                        events.extend(self.close_incomplete());
                    }
                    self.last_difficulty = int(&fields, 2);
                    self.last_group_size = int(&fields, 3);
                    let encounter = Encounter {
                        encounter_id: id,
                        name: fields.get(1).cloned().unwrap_or_default(),
                        difficulty_id: int(&fields, 2),
                        group_size: int(&fields, 3),
                        instance_id: int(&fields, 4).or(self.instance_id),
                        instance_uid: self.instance_uid,
                        started_at_ms: at,
                        ended_at_ms: None,
                        success: None,
                        fight_ms: None,
                    };
                    if self.open.is_none() {
                        self.open = Some(self.start_fight(at));
                    }
                    let fight = self.open.as_mut().unwrap();
                    fight.encounters.push(encounter.clone());
                    events.push(FightEvent::PullStarted { encounter, zone: self.zone.clone() });
                }
            }
            "SPELL_CAST_SUCCESS" if self.open.is_some() || self.place.is_some() => {
                if let Some(map) = player_map(rest) {
                    events.extend(self.saw_map(map, at));
                }
            }
            _ => {}
        }
        if self.open.is_none() {
            events.extend(self.check_left(at));
        }

        if let Some(fight) = self.open.as_mut() {
            fight.push(line);
            fight.last_ms = at;
            if event == "ENCOUNTER_END" {
                let fields = split_fields(rest);
                if let Some(id) = int(&fields, 0) {
                    if let Some(e) = fight
                        .encounters
                        .iter_mut()
                        .find(|e| e.encounter_id == id && e.ended_at_ms.is_none())
                    {
                        e.ended_at_ms = Some(at);
                        e.success = int(&fields, 4).map(|s| s == 1);
                        e.fight_ms = int(&fields, 5);
                    }
                    // A boss event starting, not a pull: dropped (a fight
                    // of nothing else is dropped whole, lines and all).
                    fight.encounters.retain(|e| {
                        !(e.encounter_id == id
                            && e.success == Some(false)
                            && e.fight_ms.is_some_and(|ms| ms < EVENT_START_MAX_MS))
                    });
                    if fight.encounters.is_empty() {
                        self.open = None;
                        return events;
                    }
                }
                if fight.all_ended() {
                    events.extend(self.finish());
                }
            } else if event == "UNIT_DIED" {
                events.extend(self.markerless_died(rest, line));
            }
        } else if event != "COMBAT_LOG_VERSION" && event != "ZONE_CHANGE" {
            self.lead_in.push_back((at, line.to_string()));
            while self.lead_in.front().is_some_and(|(t, _)| *t < at - LEAD_IN_MS) {
                self.lead_in.pop_front();
            }
        }

        events
    }

    /// A line naming creatures: the instance copy, and a boss without
    /// markers coming into combat (its pull starts).
    fn saw_creatures(&mut self, line: &str, event: &str, rest: &str, at: i64) -> Vec<FightEvent> {
        let mut events = Vec::new();
        let mut parts = rest.splitn(6, ',');
        let source = parts.next().unwrap_or("");
        let target = parts.nth(3).unwrap_or("");
        for guid in [source, target] {
            let Some((map, copy, npc)) = creature_parts(guid) else { continue };
            if Some(map) != self.instance_id {
                continue;
            }
            if self.instance_uid != Some(copy) {
                self.instance_uid = Some(copy);
                events.extend(self.new_copy(copy, at));
            }
            if let Some(m) = self.markerless.as_mut() {
                if m.guid == guid {
                    m.last_seen_ms = at;
                    m.last_stamp = stamp_of(line).to_string();
                }
                continue;
            }
            let fighting = event.ends_with("_DAMAGE") || event.ends_with("_MISSED") || event == "SPELL_CAST_SUCCESS";
            if !fighting || self.dead_bosses.iter().any(|g| g == guid) {
                continue;
            }
            let Some(name) = markerless_boss(npc) else { continue };
            events.extend(self.markerless_start(guid, npc, name, line, at));
        }
        events
    }

    /// Another copy of the run's instance (a new group): the old one is left.
    fn new_copy(&mut self, copy: i64, at: i64) -> Option<FightEvent> {
        let place = self.place.as_ref()?;
        if self.open.is_some() || place.instance_id != self.instance_id || place.instance_uid.is_none_or(|u| u == copy) {
            return None;
        }
        let place = self.place.take()?;
        Some(FightEvent::InstanceLeft {
            instance_id: place.instance_id,
            instance_uid: place.instance_uid,
            zone: place.zone,
            left_at_ms: place.outside_since.unwrap_or(at),
        })
    }

    fn markerless_start(&mut self, guid: &str, npc: u32, name: &str, line: &str, at: i64) -> Option<FightEvent> {
        let id = MARKERLESS_BASE + npc as i64;
        let encounter = Encounter {
            encounter_id: id,
            name: name.to_string(),
            difficulty_id: self.last_difficulty,
            group_size: self.last_group_size,
            instance_id: self.instance_id,
            instance_uid: self.instance_uid,
            started_at_ms: at,
            ended_at_ms: None,
            success: None,
            fight_ms: None,
        };
        let stamp = stamp_of(line).to_string();
        self.markerless = Some(Markerless {
            guid: guid.to_string(),
            encounter_id: id,
            name: name.to_string(),
            last_seen_ms: at,
            last_stamp: stamp.clone(),
        });
        if self.open.is_none() {
            self.open = Some(self.start_fight(at));
        }
        let marker = format!(
            "{stamp}  ENCOUNTER_START,{id},\"{name}\",{},{},{}",
            encounter.difficulty_id.unwrap_or(1),
            encounter.group_size.unwrap_or(5),
            encounter.instance_id.unwrap_or(0),
        );
        let fight = self.open.as_mut().unwrap();
        fight.push(&marker);
        fight.encounters.push(encounter.clone());
        Some(FightEvent::PullStarted { encounter, zone: self.zone.clone() })
    }

    /// Ends the open pull of a boss without markers with a marker line of
    /// its own, as the game would.
    fn markerless_end(&mut self, success: bool, stamp: &str, at: i64) -> Option<FightEvent> {
        let m = self.markerless.take()?;
        let fight = self.open.as_mut()?;
        let e = fight.encounters.iter_mut().find(|e| e.encounter_id == m.encounter_id && e.ended_at_ms.is_none())?;
        let fight_ms = at - e.started_at_ms;
        e.ended_at_ms = Some(at);
        e.success = Some(success);
        e.fight_ms = Some(fight_ms);
        let marker = format!(
            "{stamp}  ENCOUNTER_END,{},\"{}\",{},{},{},{fight_ms}",
            m.encounter_id,
            m.name,
            e.difficulty_id.unwrap_or(1),
            e.group_size.unwrap_or(5),
            if success { 1 } else { 0 },
        );
        fight.push(&marker);
        fight.last_ms = at;
        if fight.all_ended() {
            return self.finish();
        }
        None
    }

    /// UNIT_DIED of the boss without markers in combat: killed.
    fn markerless_died(&mut self, rest: &str, line: &str) -> Option<FightEvent> {
        let guid = rest.split(',').nth(4)?;
        if self.markerless.as_ref()?.guid != guid {
            return None;
        }
        self.dead_bosses.push(guid.to_string());
        let at = line_time_ms(line).unwrap_or(self.last_ms);
        self.markerless_end(true, stamp_of(line), at)
    }

    /// The boss without markers gone from the log MARKERLESS_IDLE_MS: a wipe
    /// (or it reset), ending at its last line.
    fn markerless_idle(&mut self, at: i64) -> Option<Option<FightEvent>> {
        let m = self.markerless.as_ref()?;
        if at - m.last_seen_ms < MARKERLESS_IDLE_MS {
            return None;
        }
        let (stamp, last) = (m.last_stamp.clone(), m.last_seen_ms);
        Some(self.markerless_end(false, &stamp, last))
    }

    /// A player's cast showed this map id: learnt during a fight, compared
    /// with it after.
    fn saw_map(&mut self, map: String, at: i64) -> Option<FightEvent> {
        if self.open.is_some() {
            let zone = self.open.as_ref().and_then(|f| f.zone.clone());
            match self.place.as_mut() {
                Some(place) if place.zone == zone => place.map_id = Some(map),
                _ => {
                    self.place = Some(RunPlace {
                        instance_id: None,
                        instance_uid: None,
                        zone,
                        map_id: Some(map),
                        outside_since: None,
                    });
                }
            }
            return None;
        }
        let place = self.place.as_mut()?;
        match &place.map_id {
            None => place.map_id = Some(map),
            Some(m) if *m == map => place.outside_since = None,
            Some(_) => {
                place.outside_since.get_or_insert(at);
            }
        }
        None
    }

    /// check_left by the clock: the watcher's poll, when no line comes after
    /// leaving (AFK outside, logged off). A quiet log alone is not leaving
    /// (a break between bosses is quiet too) - End run covers the rest.
    pub fn check_left_at(&mut self, now_ms: i64) -> Option<FightEvent> {
        if self.open.is_some() {
            return None;
        }
        self.check_left(now_ms)
    }

    /// Outside the last fight's place for LEFT_CONFIRM_MS: InstanceLeft, once.
    fn check_left(&mut self, at: i64) -> Option<FightEvent> {
        let since = self.place.as_ref()?.outside_since?;
        if at - since < LEFT_CONFIRM_MS {
            return None;
        }
        let place = self.place.take()?;
        Some(FightEvent::InstanceLeft {
            instance_id: place.instance_id,
            instance_uid: place.instance_uid,
            zone: place.zone,
            left_at_ms: since,
        })
    }

    /// Ends an open fight without its ENCOUNTER_END (left the zone, the log
    /// went quiet, a new session file began). Encounters still open get no
    /// result.
    pub fn close_incomplete(&mut self) -> Option<FightEvent> {
        self.markerless = None;
        let fight = self.open.as_mut()?;
        let last = fight.last_ms;
        for e in fight.encounters.iter_mut().filter(|e| e.ended_at_ms.is_none()) {
            e.ended_at_ms = Some(last);
        }
        self.finish()
    }

    fn start_fight(&mut self, at: i64) -> OpenFight {
        let mut fight = OpenFight {
            encounters: Vec::new(),
            zone: self.zone.clone(),
            started_at_ms: at,
            last_ms: at,
            raw: String::new(),
            line_count: 0,
        };
        // Context first, so the website can read the fight on its own: the
        // format header, where it is, every pet summoned this session, then
        // the lead-in.
        for line in self.header.iter().chain(self.zone_line.iter()) {
            fight.push(&line.clone());
        }
        for line in self.summons.iter() {
            fight.push(&line.clone());
        }
        for (_, line) in self.lead_in.drain(..) {
            fight.push(&line);
        }
        fight
    }

    fn finish(&mut self) -> Option<FightEvent> {
        let fight = self.open.take()?;
        let first = fight.encounters.first()?;
        let instance_uid = fight.encounters.iter().find_map(|e| e.instance_uid).or(self.instance_uid);
        // Watch for leaving this place; the map id seen in the fight stays
        // (or is learnt from the next cast outside a fight - same place).
        let map_id = self.place.as_ref().filter(|p| p.zone == fight.zone).and_then(|p| p.map_id.clone());
        self.place = Some(RunPlace {
            instance_id: first.instance_id,
            instance_uid,
            zone: fight.zone.clone(),
            map_id,
            outside_since: None,
        });
        let outcome = if fight.encounters.iter().any(|e| e.success.is_none()) {
            "incomplete"
        } else if fight.encounters.iter().all(|e| e.success == Some(true)) {
            "kill"
        } else {
            "wipe"
        };
        Some(FightEvent::Finished(Fight {
            key: format!("{}-{}", first.encounter_id, fight.started_at_ms / 1000),
            client: "forever".to_string(),
            log_file: self.log_file.clone(),
            zone: fight.zone.clone(),
            instance_id: first.instance_id,
            instance_uid,
            started_at_ms: fight.started_at_ms,
            ended_at_ms: fight.last_ms,
            outcome: outcome.to_string(),
            encounters: fight.encounters,
            line_count: fight.line_count,
            raw: fight.raw,
        }))
    }
}
