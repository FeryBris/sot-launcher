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
/// No line at all for this long after a fight = left too: outside an
/// instance Forever usually logs nothing (8 Dec: nothing after the last
/// boss although the player left), inside trash, buffs and regen keep the
/// log going. AFK inside ends the run as well - the next pull opens it again.
pub const QUIET_LEFT_MS: i64 = 5 * 60 * 1000;
/// SPELL_CAST_SUCCESS fields after the event: source (4), target (4), spell
/// (3), then the advanced block - its unit (whose position it is) first,
/// its uiMapID 17th.
const CAST_INFO_GUID: usize = 11;
const CAST_MAP_ID: usize = 11 + 16;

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
    InstanceLeft { instance_id: Option<i64>, zone: Option<String>, left_at_ms: i64 },
}

/// The last fight's place, watched for leaving it (FightEvent::InstanceLeft).
struct RunPlace {
    instance_id: Option<i64>,
    zone: Option<String>,
    map_id: Option<String>,
    outside_since: Option<i64>,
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
                self.instance_id = int(&fields, 0);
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
                    let encounter = Encounter {
                        encounter_id: id,
                        name: fields.get(1).cloned().unwrap_or_default(),
                        difficulty_id: int(&fields, 2),
                        group_size: int(&fields, 3),
                        instance_id: int(&fields, 4).or(self.instance_id),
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
                }
                if fight.all_ended() {
                    events.extend(self.finish());
                }
            }
        } else if event != "COMBAT_LOG_VERSION" && event != "ZONE_CHANGE" {
            self.lead_in.push_back((at, line.to_string()));
            while self.lead_in.front().is_some_and(|(t, _)| *t < at - LEAD_IN_MS) {
                self.lead_in.pop_front();
            }
        }

        events
    }

    /// A player's cast showed this map id: learnt during a fight, compared
    /// with it after.
    fn saw_map(&mut self, map: String, at: i64) -> Option<FightEvent> {
        if self.open.is_some() {
            let zone = self.open.as_ref().and_then(|f| f.zone.clone());
            match self.place.as_mut() {
                Some(place) if place.zone == zone => place.map_id = Some(map),
                _ => {
                    self.place = Some(RunPlace { instance_id: None, zone, map_id: Some(map), outside_since: None });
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
    /// leaving (AFK outside, logged off, or - usually - the game logging
    /// nothing outside the instance: QUIET_LEFT_MS).
    pub fn check_left_at(&mut self, now_ms: i64) -> Option<FightEvent> {
        if self.open.is_some() {
            return None;
        }
        // The log quiet since the fight (or since the last line): left then.
        let quiet = self.place.as_ref().is_some_and(|p| p.outside_since.is_none()) && now_ms - self.last_ms >= QUIET_LEFT_MS;
        if quiet {
            if let Some(place) = self.place.as_mut() {
                place.outside_since = Some(self.last_ms);
            }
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
        Some(FightEvent::InstanceLeft { instance_id: place.instance_id, zone: place.zone, left_at_ms: since })
    }

    /// Ends an open fight without its ENCOUNTER_END (left the zone, the log
    /// went quiet, a new session file began). Encounters still open get no
    /// result.
    pub fn close_incomplete(&mut self) -> Option<FightEvent> {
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
        // Watch for leaving this place; the map id seen in the fight stays
        // (or is learnt from the next cast outside a fight - same place).
        let map_id = self.place.as_ref().filter(|p| p.zone == fight.zone).and_then(|p| p.map_id.clone());
        self.place = Some(RunPlace {
            instance_id: first.instance_id,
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
            started_at_ms: fight.started_at_ms,
            ended_at_ms: fight.last_ms,
            outcome: outcome.to_string(),
            encounters: fight.encounters,
            line_count: fight.line_count,
            raw: fight.raw,
        }))
    }
}
