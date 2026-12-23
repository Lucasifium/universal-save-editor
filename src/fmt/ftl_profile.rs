//! FTL: Faster Than Light profile (`ae_prof.sav`, format 9): the ships unlocked, the lifetime
//! counters and the crew records. Little-endian 32-bit values and length-prefixed strings.
//!
//! The layout and the achievement ids follow enoy19's ftl-editor and Vhati's FTL Profile Editor
//! (both GPL-3.0; the code here is new).

use crate::tree::{Backend, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;

pub const KIND: &str = "FTL profile";
const FORMAT: i32 = 9;
const SLOTS: usize = 12;
/// Leaves: three per ship, then the counters, then the crew records.
const COUNTERS: usize = 100;
const RECORDS: usize = 200;

/// A ship: its name, its id in the file, its three achievements (two of them unlock its second
/// layout) and whether there is a third layout.
struct Ship(&'static str, &'static str, [&'static str; 3], bool);

/// In the order of the file.
static SHIPS: [Ship; 10] = [
    Ship("Kestrel Cruiser", "PLAYER_SHIP_HARD", ["ACH_UNITED_FEDERATION", "ACH_FULL_ARSENAL", "ACH_TOUGH_SHIP"], true),
    Ship("Stealth Cruiser", "PLAYER_SHIP_STEALTH", ["ACH_STEALTH_DESTROY", "ACH_STEALTH_AVOID", "ACH_STEALTH_TACTICAL"], true),
    Ship("Mantis Cruiser", "PLAYER_SHIP_MANTIS", ["ACH_MANTIS_CREW_DEAD", "ACH_MANTIS_SLAUGHTER", "ACH_MANTIS_SURVIVOR"], true),
    Ship("Engi Cruiser", "PLAYER_SHIP_CIRCLE", ["ACH_ROBOTIC", "ACH_ONLY_DRONES", "ACH_IONED"], true),
    Ship("Federation Cruiser", "PLAYER_SHIP_FED", ["ACH_FED_PATIENCE", "ACH_FED_DIPLOMACY", "ACH_FED_UPGRADE"], true),
    Ship("Slug Cruiser", "PLAYER_SHIP_JELLY", ["ACH_SLUG_VISION", "ACH_SLUG_NEBULA", "ACH_SLUG_BIO"], true),
    Ship("Rock Cruiser", "PLAYER_SHIP_ROCK", ["ACH_ROCK_FIRE", "ACH_ROCK_MISSILES", "ACH_ROCK_CRYSTAL"], true),
    Ship("Zoltan Cruiser", "PLAYER_SHIP_ENERGY", ["ACH_ENERGY_SHIELDS", "ACH_ENERGY_POWER", "ACH_ENERGY_MANPOWER"], true),
    Ship("Crystal Cruiser", "PLAYER_SHIP_CRYSTAL", ["ACH_CRYSTAL_SHARD", "ACH_CRYSTAL_LOCKDOWN", "ACH_CRYSTAL_CLASH"], false),
    Ship("Lanius Cruiser", "PLAYER_SHIP_ANAEROBIC", ["ACH_LANIUS_ADVANCED", "ACH_LANIUS_SCRAP", "ACH_LANIUS_OXYGEN"], false),
];
static TYPES: [&str; 3] = ["Type A", "Type B", "Type C"];

static COUNTER_NAMES: [&str; 10] = [
    "Most ships defeated",
    "Total ships defeated",
    "Most beacons explored",
    "Total beacons explored",
    "Most scrap collected",
    "Total scrap collected",
    "Most crew hired",
    "Total crew hired",
    "Games played",
    "Victories",
];
static RECORD_NAMES: [&str; 5] = ["Most repairs", "Most combat kills", "Most piloted evasions", "Most jumps survived", "Most skill masteries"];

/// One achievement as it stands in the file.
#[derive(Clone, Debug)]
struct Earned {
    id: String,
    raw: Vec<u8>,
}

#[derive(Clone, Debug)]
struct Profile {
    head: [u8; 8],
    earned: Vec<Earned>,
    /// The first and third layout of each slot.
    ships: [[bool; 2]; SLOTS],
    /// The scores and everything after them.
    tail: Vec<u8>,
    /// Where the counters start in `tail`, and each crew record's value.
    counters: usize,
    records: [usize; 5],
}

struct R<'a> {
    d: &'a [u8],
    at: usize,
}

impl R<'_> {
    fn i32(&mut self) -> Option<i32> {
        let v = i32::from_le_bytes(self.d.get(self.at..self.at + 4)?.try_into().ok()?);
        self.at += 4;
        Some(v)
    }
    fn flag(&mut self) -> Option<bool> {
        match self.i32()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }
    fn count(&mut self, max: i32) -> Option<usize> {
        let n = self.i32()?;
        (0..=max).contains(&n).then_some(n as usize)
    }
    fn text(&mut self) -> Option<String> {
        let n = self.count(256)?;
        let s = self.d.get(self.at..self.at + n)?;
        self.at += n;
        String::from_utf8(s.to_vec()).ok()
    }
}

fn read(d: &[u8]) -> Option<(Profile, [String; 5])> {
    let mut r = R { d, at: 0 };
    if r.i32()? != FORMAT || !(0..=2).contains(&r.i32()?) {
        return None;
    }
    let mut earned = vec![];
    for _ in 0..r.count(4096)? {
        let from = r.at;
        let id = r.text()?;
        if !(0..=2).contains(&r.i32()?) {
            return None;
        }
        // A victory says how hard the game was for each layout it was won with.
        if SHIPS.iter().any(|s| id.strip_prefix(s.1) == Some("_VICTORY")) {
            for _ in 0..3 {
                if !(-1..=2).contains(&r.i32()?) {
                    return None;
                }
            }
        }
        earned.push(Earned { id, raw: d[from..r.at].to_vec() });
    }
    let mut ships = [[false; 2]; SLOTS];
    for s in &mut ships {
        *s = [r.flag()?, r.flag()?];
    }
    let tail = r.at;
    for _ in 0..2 {
        for _ in 0..r.count(4096)? {
            r.text()?;
            r.text()?;
            r.i32()?; // score
            r.i32()?; // sector
            r.flag()?; // victory
            r.count(2)?; // difficulty
            r.flag()?; // advanced content
        }
    }
    let counters = r.at - tail;
    for _ in 0..COUNTER_NAMES.len() {
        r.i32()?;
    }
    let mut records = [0; 5];
    let mut who: [String; 5] = Default::default();
    for (at, who) in records.iter_mut().zip(&mut who) {
        *at = r.at - tail;
        r.i32()?;
        *who = r.text()?;
        r.text()?; // race
        r.flag()?; // male
    }
    let p = Profile { head: d[..8].try_into().ok()?, earned, ships, tail: d[tail..].to_vec(), counters, records };
    Some((p, who))
}

impl Profile {
    fn has(&self, id: &str) -> bool {
        self.earned.iter().any(|e| e.id == id)
    }

    fn unlocked(&self, ship: usize, layout: usize) -> bool {
        match layout {
            1 => SHIPS[ship].2.iter().filter(|a| self.has(a)).count() >= 2,
            n => self.ships[ship][n / 2],
        }
    }

    /// The second layout has no switch of its own: two of the ship's achievements open it.
    fn unlock(&mut self, ship: usize, layout: usize, on: bool) {
        if layout != 1 {
            self.ships[ship][layout / 2] = on;
            return;
        }
        let ids = &SHIPS[ship].2;
        for id in ids.iter().rev() {
            if on == self.unlocked(ship, 1) {
                return;
            }
            if on && !self.has(id) {
                let mut raw = (id.len() as i32).to_le_bytes().to_vec();
                raw.extend(id.as_bytes());
                raw.extend(0i32.to_le_bytes()); // earned on Easy
                self.earned.push(Earned { id: (*id).to_string(), raw });
            } else if !on {
                self.earned.retain(|e| e.id != *id);
            }
        }
    }

    fn at(&self, leaf: usize) -> Option<usize> {
        match leaf {
            COUNTERS.. if leaf < COUNTERS + COUNTER_NAMES.len() => Some(self.counters + (leaf - COUNTERS) * 4),
            RECORDS.. => self.records.get(leaf - RECORDS).copied(),
            _ => None,
        }
    }

    fn bytes(&self) -> Vec<u8> {
        let mut out = self.head.to_vec();
        out.extend((self.earned.len() as i32).to_le_bytes());
        for e in &self.earned {
            out.extend(&e.raw);
        }
        for s in self.ships.iter().flatten() {
            out.extend(i32::from(*s).to_le_bytes());
        }
        out.extend(&self.tail);
        out
    }
}

impl Backend for Profile {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = self.clone();
        for (leaf, v) in changes {
            self.check(*leaf, v)?;
            if let Some(at) = p.at(*leaf) {
                let n = v.as_i64().unwrap_or(0) as i32;
                p.tail[at..at + 4].copy_from_slice(&n.to_le_bytes());
            } else if leaf / 3 < SHIPS.len() {
                p.unlock(leaf / 3, leaf % 3, v.as_bool().unwrap_or(false));
            }
        }
        Ok(p.bytes())
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        if leaf < COUNTERS {
            return v.is_boolean().then_some(()).ok_or_else(|| "Must be yes or no".into());
        }
        match v.as_i64() {
            Some(0..=999_999_999) => Ok(()),
            _ => Err("Must be a whole number from 0 to 999,999,999".into()),
        }
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if d.len() < 200 || d[..4] != FORMAT.to_le_bytes() {
        return None;
    }
    let (p, who) = read(d)?;
    let mut edit = HashMap::new();
    let mut ships = Map::new();
    for (i, s) in SHIPS.iter().enumerate() {
        let mut m = Map::new();
        for (n, t) in TYPES.iter().enumerate().filter(|(n, _)| *n < 2 || s.3) {
            m.insert((*t).into(), p.unlocked(i, n).into());
            edit.insert(format!("/Ships/{}/{t}", s.0), i * 3 + n);
        }
        ships.insert(s.0.into(), Value::Object(m));
    }
    let value = |leaf: usize| p.at(leaf).and_then(|at| R { d: &p.tail, at }.i32()).unwrap_or(0);
    let mut counters = Map::new();
    for (i, n) in COUNTER_NAMES.iter().enumerate() {
        counters.insert((*n).into(), value(COUNTERS + i).into());
        edit.insert(format!("/Statistics/{n}"), COUNTERS + i);
    }
    let mut records = Map::new();
    for (i, (n, who)) in RECORD_NAMES.iter().zip(who).enumerate() {
        let mut m = Map::new();
        m.insert("Crew member".into(), who.into());
        m.insert("Record".into(), value(RECORDS + i).into());
        records.insert((*n).into(), Value::Object(m));
        edit.insert(format!("/Crew records/{n}/Record"), RECORDS + i);
    }
    let mut root = Map::new();
    root.insert("Ships".into(), ships.into());
    root.insert("Statistics".into(), counters.into());
    root.insert("Crew records".into(), records.into());
    Some(TreeDoc::new(Value::Object(root), edit, KIND, Box::new(p)))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    fn int(o: &mut Vec<u8>, v: i32) {
        o.extend(v.to_le_bytes());
    }
    fn text(o: &mut Vec<u8>, s: &str) {
        int(o, s.len() as i32);
        o.extend(s.as_bytes());
    }

    /// A made-up profile: the Kestrel won once, the Engi Cruiser unlocked, one score.
    pub(crate) fn synthetic() -> Vec<u8> {
        let mut o = vec![];
        for v in [FORMAT, 1, 2] {
            int(&mut o, v);
        }
        text(&mut o, "ACH_TOUGH_SHIP");
        int(&mut o, 1);
        text(&mut o, "PLAYER_SHIP_HARD_VICTORY");
        for v in [1, 1, -1, -1] {
            int(&mut o, v);
        }
        for n in 0..SLOTS {
            int(&mut o, i32::from(n == 0 || n == 3));
            int(&mut o, 0);
        }
        int(&mut o, 1);
        text(&mut o, "The Kestrel");
        text(&mut o, "PLAYER_SHIP_HARD");
        for v in [4000, 8, 1, 1, 0, 0] {
            int(&mut o, v); // the last one: no best scores by ship
        }
        for v in 1..=10 {
            int(&mut o, v);
        }
        for v in 21..=25 {
            int(&mut o, v);
            text(&mut o, "Ann");
            text(&mut o, "human");
            int(&mut o, 0);
        }
        o
    }

    #[test]
    fn unlocks_every_layout_and_takes_them_back() {
        let d = synthetic();
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Ships"]["Kestrel Cruiser"], json!({"Type A": true, "Type B": false, "Type C": false}));
        assert!(t.view["Ships"]["Crystal Cruiser"].get("Type C").is_none());
        for p in ["Kestrel Cruiser/Type B", "Kestrel Cruiser/Type C", "Lanius Cruiser/Type A", "Lanius Cruiser/Type B"] {
            t.set(&format!("/Ships/{p}"), json!(true)).unwrap();
        }
        t.set("/Statistics/Victories", json!(77)).unwrap();
        t.set("/Crew records/Most repairs/Record", json!(500)).unwrap();
        assert!(t.set("/Statistics/Victories", json!(-1)).is_err());
        let out = t.to_bytes().unwrap();
        let mut back = parse(&out).unwrap();
        assert_eq!(*back.view, *t.view);
        // One achievement was there already: one more opens the second layout.
        assert_eq!(read(&out).unwrap().0.earned.iter().filter(|e| SHIPS[0].2.contains(&e.id.as_str())).count(), 2);
        back.set("/Ships/Kestrel Cruiser/Type B", json!(false)).unwrap();
        assert_eq!(parse(&back.to_bytes().unwrap()).unwrap().view["Ships"]["Kestrel Cruiser"]["Type B"], json!(false));
    }

    #[test]
    fn rejects_other_files() {
        assert!(parse(&[]).is_none());
        assert!(parse(&[9; 400]).is_none());
        let d = synthetic();
        for n in 0..d.len() {
            assert!(parse(&d[..n]).is_none());
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("synthetic", &synthetic(), 30);
    }
}
