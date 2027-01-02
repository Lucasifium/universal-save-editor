//! Kenshi `.save`: lists of named values (u32 name length, name, 4-byte value). The
//! player's money is the one value named "player money".

mod bags;
mod world;

pub use bags::left_over;
pub use world::{subjects, Subject};

use super::bytes::{ReadBytes, i32_at};
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;
use std::collections::HashMap;

const MONEY: &[u8] = b"\x0c\x00\x00\x00player money";

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    crate::fmt::find_bytes(hay, needle)
}

pub fn looks(d: &[u8]) -> bool {
    // A Kenshi save names itself ("…-quick.save-INGAME") near the start; saves whose ids
    // don't carry the name are told by their header (file type 15) and the money record.
    d.len() > 4096 && (find(&d[..256], b".save-").is_some() || (d[..4] == [15, 0, 0, 0] && find(d, MONEY).is_some()))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Kenshi save").into());
    }
    let at = find(d, MONEY).ok_or(problem!(NoPlayer, "no player money in this save"))? + MONEY.len();
    let mut b = Builder::new(d);
    b.ranged(&["Player", "Money (cats)"], at, Kind::I32, 0, i32::MAX as i64);
    let post = world::show(&mut b, d);
    Ok(b.finish_with("Kenshi save", Checksum::None, post).with_note(crate::i18n::tx("The player faction's cats. Each squad's characters (stats, health) are in the save's platoon folder: open the .platoon file named after your faction (Nameless_0.platoon unless you renamed it).")))
}

// ------------------------------------------------------------------ squad (.platoon) files

/// The player's own faction in the game's data.
const PLAYER_FACTION: &str = "204-gamedata.base";

const ATTRIBUTES: &[(&str, &str)] = &[("strength", "Strength"), ("toughness2", "Toughness"), ("dexterity", "Dexterity"), ("perception", "Perception")];

/// The skills the game's character screen shows, by their key in the stats record.
pub const SKILLS: &[(&str, &str)] = &[
    ("attack", "Melee Attack"),
    ("defence", "Melee Defence"),
    ("dodge", "Dodge"),
    ("unarmed", "Martial Arts"),
    ("katana", "Katanas"),
    ("sabres", "Sabres"),
    ("hackers", "Hackers"),
    ("heavy weapons", "Heavy Weapons"),
    ("blunt", "Blunt"),
    ("poles", "Polearms"),
    ("bow", "Crossbows"),
    ("turrets", "Turrets"),
    ("ff", "Precision Shooting"),
    ("stealth", "Stealth"),
    ("lockpicking", "Lockpicking"),
    ("thievery", "Thievery"),
    ("assassin", "Assassination"),
    ("athletics", "Athletics"),
    ("swimming", "Swimming"),
    ("medic", "Field Medic"),
    ("robotics", "Robotics"),
    ("engineer", "Engineer"),
    ("science", "Science"),
    ("weapon smith", "Weapon Smith"),
    ("armour smith", "Armour Smith"),
    ("bow smith", "Crossbow Smith"),
    ("labouring", "Labouring"),
    ("farming", "Farming"),
    ("cooking", "Cooking"),
];

/// Body parts in the order the medical record keeps them (the same slots for every race;
/// an animal's forelegs use the arm slots).
pub const PARTS: &[&str] = &["Head", "Chest", "Stomach", "Left arm", "Right arm", "Left leg", "Right leg"];

/// One record of a Kenshi data file: where each named value of it lives.
#[derive(Default)]
struct Rec {
    /// Where the record starts and ends in the file.
    at: usize,
    end: usize,
    kind: i32,
    id: i32,
    name: String,
    sid: String,
    bools: Vec<(String, usize)>,
    floats: Vec<(String, usize)>,
    ints: Vec<(String, usize)>,
    /// Text values: the name, the text and where the text (its length first) starts.
    strings: Vec<(String, String, usize)>,
    /// Where the lists of floats and text values start, each with its count first.
    floats_at: usize,
    strings_at: usize,
    /// The factions listed as known.
    known: Vec<String>,
    /// Where the instances start, with their count first.
    instances_at: usize,
    /// (instance id, the record it is made from, ids of the records that belong to it)
    instances: Vec<(String, String, Vec<String>)>,
}

impl Rec {
    fn float(&self, k: &str) -> Option<usize> {
        self.floats.iter().find(|(n, _)| n == k).map(|(_, a)| *a)
    }
    fn boolean(&self, k: &str) -> Option<usize> {
        self.bools.iter().find(|(n, _)| n == k).map(|(_, a)| *a)
    }
    fn int(&self, k: &str) -> Option<usize> {
        self.ints.iter().find(|(n, _)| n == k).map(|(_, a)| *a)
    }
    fn string(&self, k: &str) -> Option<&str> {
        self.strings.iter().find(|(n, ..)| n == k).map(|(_, v, _)| v.as_str())
    }
}

struct Rd<'a> {
    d: &'a [u8],
    p: usize,
}

impl<'a> ReadBytes<'a> for Rd<'a> {
    fn place(&mut self) -> (&'a [u8], &mut usize) {
        (self.d, &mut self.p)
    }
}

impl Rd<'_> {
    fn count(&mut self) -> Option<usize> {
        let n = self.i32()?;
        // Every entry takes at least four bytes.
        (n >= 0 && (n as usize) <= (self.d.len() - self.p) / 4 + 1).then_some(n as usize)
    }
    fn str(&mut self) -> Option<String> {
        let n = self.i32()?;
        if n <= 0 {
            return (n == 0).then(String::new);
        }
        Some(String::from_utf8_lossy(self.take(n as usize)?).into_owned())
    }
    /// A section of (name, fixed-size value) pairs: the name and where its value starts.
    fn section(&mut self, size: usize) -> Option<Vec<(String, usize)>> {
        let n = self.count()?;
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            let k = self.str()?;
            out.push((k, self.p));
            self.take(size)?;
        }
        Some(out)
    }
}

fn record(r: &mut Rd) -> Option<Rec> {
    let mut rec = Rec { at: r.p, ..Rec::default() };
    r.i32()?; // instance count (only filled in for inventories and items)
    rec.kind = r.i32()?;
    rec.id = r.i32()?;
    rec.name = r.str()?;
    rec.sid = r.str()?;
    r.i32()?; // flags
    rec.bools = r.section(1)?;
    rec.floats_at = r.p;
    rec.floats = r.section(4)?;
    rec.ints = r.section(4)?;
    r.section(12)?; // 3D vectors
    r.section(16)?; // 4D vectors
    rec.strings_at = r.p;
    for _ in 0..2 {
        // text values, then file names
        for _ in 0..r.count()? {
            let (k, at) = (r.str()?, r.p);
            rec.strings.push((k, r.str()?, at));
        }
    }
    for _ in 0..r.count()? {
        let category = r.str()?;
        for _ in 0..r.count()? {
            let name = r.str()?;
            if category == "known" {
                rec.known.push(name);
            }
            r.take(12)?;
        }
    }
    rec.instances_at = r.p;
    for _ in 0..r.count()? {
        let id = r.str()?;
        let made_from = r.str()?;
        r.take(28)?; // position, rotation
        let mut states = vec![];
        for _ in 0..r.count()? {
            states.push(r.str()?);
        }
        rec.instances.push((id, made_from, states));
    }
    rec.end = r.p;
    Some(rec)
}

/// Where the highest record id and the number of records are.
const LAST_ID: usize = 4;
const RECORDS: usize = 8;

/// The records of a Kenshi file and where they end.
fn records(d: &[u8]) -> Option<(Vec<Rec>, usize)> {
    let mut r = Rd { d, p: 0 };
    if r.i32()? != 15 {
        return None;
    }
    r.i32()?; // highest id
    let recs = (0..r.count()?).map(|_| record(&mut r)).collect::<Option<_>>()?;
    Some((recs, r.p))
}

type Ids<'a> = HashMap<&'a str, &'a Rec>;

/// The records by their own id; the first one counts if a damaged file repeats an id.
fn by_id(recs: &[Rec]) -> Ids<'_> {
    recs.iter().rev().map(|r| (r.sid.as_str(), r)).collect()
}

/// Every record of a squad file, if `d` is one (read to the last byte).
fn platoon(d: &[u8]) -> Option<Vec<Rec>> {
    let (recs, end) = records(d)?;
    (end == d.len() && recs.iter().any(|x| x.kind == SQUAD)).then_some(recs)
}

/// A text as the file keeps it.
fn text(s: &str) -> Vec<u8> {
    let mut out = vec![];
    put_str(&mut out, s);
    out
}

fn put_i32(out: &mut Vec<u8>, v: usize) {
    out.extend((v as i32).to_le_bytes());
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    put_i32(out, s.len());
    out.extend_from_slice(s.as_bytes());
}

/// Replaces parts of the file (start, end, new bytes). They must not overlap.
fn splice(d: &mut Vec<u8>, mut parts: Vec<(usize, usize, Vec<u8>)>) {
    parts.sort_by_key(|p| std::cmp::Reverse((p.0, p.1)));
    for (from, to, new) in parts {
        d.splice(from..to, new);
    }
}

const STATS: i32 = 25;
const SQUAD: i32 = 30;
const CHARACTER: i32 = 36;
const MEDICAL: i32 = 57;
/// Squads hold a few dozen; a damaged file could claim far more.
const MOST_MEMBERS: usize = 1000;

pub fn looks_platoon(d: &[u8]) -> bool {
    // filetype 15, then a small id and record count, then the first record's header.
    d.len() > 40 && d[..4] == [15, 0, 0, 0] && platoon(d).is_some()
}

pub fn parse_platoon(d: &[u8]) -> Result<TreeDoc, String> {
    let recs = platoon(d).ok_or(problem!(OtherFile, "not a Kenshi squad file"))?;
    let ids = by_id(&recs);
    let mut b = Builder::new(d);
    let mut names = serde_json::Map::new();
    let mut players = 0;
    for squad in recs.iter().filter(|r| r.kind == SQUAD) {
        for (id, _, states) in squad.instances.iter().take(MOST_MEMBERS) {
            let own: Vec<&Rec> = states.iter().filter_map(|s| ids.get(s.as_str()).copied()).collect();
            let pick = |k: i32| own.iter().copied().find(|r| r.kind == k);
            let (Some(stats), ch) = (pick(STATS), pick(CHARACTER)) else { continue };
            let mut name = ch.and_then(|c| c.string("name")).filter(|n| !n.trim().is_empty()).unwrap_or(&stats.name).trim().to_string();
            if name.is_empty() || name == "0" {
                name = format!("Member {}", names.len() + 1);
            }
            name = crate::tree::unique_key(&names, &name);
            names.insert(name.clone(), serde_json::Value::Null);
            let m = name.as_str();
            let player = ch.and_then(|c| c.string("owner faction ID")) == Some(PLAYER_FACTION);
            players += usize::from(player);
            b.info(&["Members", m, "Id"], id.as_str());
            b.info(&["Members", m, "Player's"], player);
            if ch.is_some_and(|c| c.boolean("is leader").is_some_and(|a| d[a] != 0)) {
                b.info(&["Members", m, "Squad leader"], true);
            }
            for (k, label) in ATTRIBUTES {
                if let Some(at) = stats.float(k) {
                    // Like skills, one a character never used can sit below zero.
                    b.ranged(&["Members", m, "Attributes", label], at, Kind::F32, -100, 100);
                }
            }
            // Skills a character never trained sit a little below zero in the game's own saves.
            for (k, label) in SKILLS {
                if let Some(at) = stats.float(k) {
                    b.ranged(&["Members", m, "Skills", label], at, Kind::F32, -100, 100);
                }
            }
            bags::show(&mut b, &ids, m, &own);
            let Some(med) = pick(MEDICAL) else { continue };
            for (i, part) in PARTS.iter().enumerate() {
                if let Some(at) = med.float(&format!("flesh{i}")) {
                    // A lost limb reads far below zero.
                    b.ranged(&["Members", m, "Health", part], at, Kind::F32, -1000, OPEN);
                }
            }
            // "hung" is how fed the character is, a hundredth of the game's number: 3 for its 300.
            for (k, label, lo, hi) in [("blood", "Blood", 0, OPEN), ("bleeding", "Bleeding", 0, OPEN), ("hung", "Hunger (3 is fed, 0 is starving)", 0, OPEN), ("KO", "Knocked out (time)", 0, OPEN)] {
                if let Some(at) = med.float(k) {
                    b.ranged(&["Members", m, "Condition", label], at, Kind::F32, lo, hi);
                }
            }
            // "unconcious" is the game's own spelling.
            for (k, label) in [("dead", "Dead"), ("unconcious", "Unconscious"), ("coma", "Coma"), ("incapacitated", "Incapacitated")] {
                if let Some(at) = med.boolean(k) {
                    b.field(&["Members", m, "Status", label], at, Kind::B8);
                }
            }
            // Two bits per limb: own, lost or robotic. Only kept once a limb isn't the character's own.
            if let Some(at) = med.int("limbs") {
                let opts: Vec<(String, u64)> = ["Own", "Lost", "Robotic"].iter().enumerate().map(|(i, s)| (s.to_string(), i as u64)).collect();
                for (k, part) in PARTS[3..].iter().enumerate() {
                    b.pick_bits(&["Members", m, "Limbs", part], at, Kind::I32, k as u32 * 2, 2, &opts);
                }
            }
        }
    }
    if names.is_empty() {
        return Err(problem!(NoPlayer, "no characters in this squad file").into());
    }
    let faction = recs.iter().filter(|r| r.kind == CHARACTER).find_map(|r| r.string("owner faction ID")).unwrap_or_default();
    b.info(&["Squad", "Members"], names.len() as i64);
    b.info(&["Squad", "Player's squad"], players > 0 || faction == PLAYER_FACTION);
    b.agree_by(bags::agrees);
    Ok(b.finish_with("Kenshi squad", Checksum::None, Some(bags::finish)).with_note(crate::i18n::tx("One squad of a Kenshi save (a file in the save's platoon folder). The player's squads are the files named after your faction, \"Nameless\" unless you renamed it.")))
}

#[cfg(any(test, feature = "testing"))]
pub mod tests {
    use super::*;
    use crate::tree::TreeDoc;
    use serde_json::json;

    fn s(o: &mut Vec<u8>, t: &str) {
        o.extend((t.len() as i32).to_le_bytes());
        o.extend(t.as_bytes());
    }
    fn n(o: &mut Vec<u8>, v: i32) {
        o.extend(v.to_le_bytes());
    }

    /// One record: bools, floats, ints, strings and instances (id, states).
    #[allow(clippy::too_many_arguments)]
    fn rec(o: &mut Vec<u8>, kind: i32, sid: &str, bools: &[(&str, u8)], floats: &[(&str, f32)], ints: &[(&str, i32)], strs: &[(&str, &str)], inst: &[(&str, &[&str])]) {
        let rows: Vec<(&str, &str, &[&str])> = inst.iter().map(|(id, states)| (*id, "", *states)).collect();
        rec_from(o, kind, sid, bools, floats, ints, strs, &rows);
    }

    /// The same, with the record each instance is made from.
    #[allow(clippy::too_many_arguments)]
    fn rec_from(o: &mut Vec<u8>, kind: i32, sid: &str, bools: &[(&str, u8)], floats: &[(&str, f32)], ints: &[(&str, i32)], strs: &[(&str, &str)], inst: &[(&str, &str, &[&str])]) {
        n(o, 0);
        n(o, kind);
        n(o, 1);
        s(o, "0");
        s(o, sid);
        n(o, 0);
        n(o, bools.len() as i32);
        for (k, v) in bools {
            s(o, k);
            o.push(*v);
        }
        n(o, floats.len() as i32);
        for (k, v) in floats {
            s(o, k);
            o.extend(v.to_le_bytes());
        }
        n(o, ints.len() as i32);
        for (k, v) in ints {
            s(o, k);
            n(o, *v);
        }
        n(o, 0);
        n(o, 0);
        n(o, strs.len() as i32);
        for (k, v) in strs {
            s(o, k);
            s(o, v);
        }
        n(o, 0);
        n(o, 0);
        n(o, inst.len() as i32);
        for (id, from, states) in inst {
            s(o, id);
            s(o, from);
            o.extend([0u8; 28]);
            n(o, states.len() as i32);
            for st in *states {
                s(o, st);
            }
        }
    }

    pub fn sample() -> Vec<u8> {
        let mut o = vec![];
        n(&mut o, 15);
        n(&mut o, 13);
        n(&mut o, 13);
        rec(&mut o, CHARACTER, "1-x", &[("is leader", 1)], &[], &[], &[("name", "Beep"), ("owner faction ID", PLAYER_FACTION)], &[]);
        rec(&mut o, MEDICAL, "2-x", &[("dead", 0), ("unconcious", 1)], &[("flesh0", 100.0), ("flesh3", -80.0), ("bleeding", 2.0)], &[("limbs", 1)], &[], &[]);
        rec(&mut o, STATS, "3-x", &[], &[("strength", 5.0), ("ff", 1.0), ("thievery", -3.4)], &[], &[], &[]);
        rec(&mut o, SQUAD, "4-x", &[], &[], &[("char count", 1)], &[], &[("5-x", &["1-x", "2-x", "3-x", "5-x"])]);
        inventory(&mut o, "5-x", &["6-x", "7-x", "8-x"]);
        item(&mut o, "6-x", "52292-rebirth.mod", "hip", 15, 1, (0, 0), ("918-gamedata.base", "917-gamedata.base"), &[]);
        item(&mut o, "7-x", "1498-gamedata.base", "backpack_attach", 0, 1, (0, 0), ("911-gamedata.base", ""), &["9-x"]);
        item(&mut o, "8-x", "209-gamedata.base", "main", 0, 1, (0, 0), ("5263-lanterns_otto.mod", ""), &[]);
        inventory(&mut o, "9-x", &["10-x", "11-x"]);
        item(&mut o, "10-x", "580-gamedata.base", "backpack_content", 0, 1, (0, 0), ("5263-lanterns_otto.mod", ""), &[]);
        item(&mut o, "11-x", "2305-clothes_v1.mod", "backpack_content", 40, 1, (0, 3), ("2310-clothes_v1.mod", ""), &[]);
        rec(&mut o, 66, "12-x", &[], &[], &[], &[], &[]);
        rec(&mut o, 67, "13-x", &[], &[], &[], &[], &[]);
        o
    }

    fn listed(o: &mut [u8], at: usize, count: usize) {
        o[at..at + 4].copy_from_slice(&(count as i32).to_le_bytes());
    }

    fn inventory(o: &mut Vec<u8>, sid: &str, items: &[&str]) {
        let at = o.len();
        let numbers: Vec<String> = (1..=items.len()).map(|i| i.to_string()).collect();
        let rows: Vec<(&str, &str, &[&str])> = numbers.iter().zip(items).map(|(i, s)| (i.as_str(), *s, &[][..])).collect();
        rec_from(o, 41, sid, &[], &[], &[], &[], &rows);
        listed(o, at, items.len());
    }

    #[allow(clippy::too_many_arguments)]
    fn item(o: &mut Vec<u8>, sid: &str, base: &str, section: &str, level: i32, count: i32, spot: (i32, i32), made: (&str, &str), inside: &[&str]) {
        let at = o.len();
        let rows: Vec<(&str, &str, &[&str])> = inside.iter().map(|s| ("1", *s, &[][..])).collect();
        let ints = [("inventory x", spot.0), ("inventory y", spot.1), ("level", level), ("quantity", count)];
        let texts = [("base data sid", base), ("material sid", made.0), ("company sid", made.1), ("section", section)];
        rec_from(o, 42, sid, &[("in inventory", 1)], &[("charges", 1.0), ("quality", 100.0)], &ints, &texts, &rows);
        listed(o, at, inside.len());
    }

    /// The start of a `quick.save`: two factions, one of them the player's, and the research done.
    pub fn world_sample() -> Vec<u8> {
        let mut o = vec![];
        n(&mut o, 15);
        n(&mut o, 90);
        n(&mut o, 16);
        // The rest of the world, so the list is as long as a real one.
        for (i, (sid, _)) in include_str!("data/kenshi_factions.tsv").lines().filter_map(|l| l.split_once('\t')).filter(|f| f.0 != "1088-gamedata.base").take(12).enumerate() {
            rec(&mut o, 37, &format!("{}-quick.save-INGAME", i + 10), &[], &[("relation0", 0.0)], &[], &[("gamedata stringID", sid), ("relationSID0", PLAYER_FACTION)], &[]);
        }
        rec(&mut o, 37, "1-quick.save-INGAME", &[], &[("global trust", 0.0)], &[], &[("gamedata stringID", PLAYER_FACTION)], &[]);
        let known = [("gamedata stringID", "1088-gamedata.base"), ("relationSID0", "2607-gamedata.base"), ("relationSID1", PLAYER_FACTION)];
        rec(&mut o, 37, "2-quick.save-INGAME", &[], &[("relation0", 5.0), ("relation1", -20.0)], &[], &known, &[]);
        let done = [("finished0", "1888-gamedata.base"), ("finished1", "777-other.mod"), ("current0", "1892-gamedata.base"), ("paid0", "1892-gamedata.base")];
        rec(&mut o, 21, "3-quick.save-INGAME", &[], &[("current prog0", 12.5), ("num finished", 2.0), ("num currents", 1.0)], &[], &done, &[]);
        rec(&mut o, 5, "4-quick.save-INGAME", &[], &[], &[("player money", 900)], &[], &[]);
        // More of the world follows, in a layout of its own.
        o.extend([7u8; 4096]);
        o
    }

    fn doc(d: &[u8]) -> TreeDoc {
        assert!(looks_platoon(d));
        parse_platoon(d).unwrap()
    }

    #[test]
    fn reads_a_squad() {
        let d = sample();
        let t = doc(&d);
        let m = &t.view["Members"]["Beep"];
        assert_eq!(m["Player's"], json!(true));
        assert_eq!(m["Squad leader"], json!(true));
        assert_eq!(m["Attributes"]["Strength"].as_f64(), Some(5.0));
        assert_eq!(m["Skills"]["Precision Shooting"].as_f64(), Some(1.0));
        assert!((m["Skills"]["Thievery"].as_f64().unwrap() + 3.4).abs() < 1e-4);
        assert_eq!(m["Health"]["Left arm"].as_f64(), Some(-80.0));
        assert_eq!(m["Status"]["Unconscious"], json!(true));
        assert_eq!(m["Limbs"]["Left arm"], json!("Lost"));
        assert_eq!(m["Limbs"]["Right leg"], json!("Own"));
        assert_eq!(t.view["Squad"]["Player's squad"], json!(true));
    }

    #[test]
    fn edits_in_place() {
        let d = sample();
        let mut t = doc(&d);
        t.set("/Members/Beep/Attributes/Strength", json!(100.0)).unwrap();
        t.set("/Members/Beep/Limbs/Left arm", json!("Own")).unwrap();
        t.set("/Members/Beep/Status/Unconscious", json!(false)).unwrap();
        assert!(t.set("/Members/Beep/Skills/Thievery", json!(101.0)).is_err());
        let out = t.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let again = doc(&out);
        let m = &again.view["Members"]["Beep"];
        assert_eq!(m["Attributes"]["Strength"].as_f64(), Some(100.0));
        assert_eq!(m["Limbs"]["Left arm"], json!("Own"));
        assert_eq!(m["Status"]["Unconscious"], json!(false));
    }

    #[test]
    fn bags_can_be_filled_and_emptied() {
        let d = sample();
        let mut t = doc(&d);
        assert_eq!(t.to_bytes().unwrap(), d);
        let bag = t.view["Members"]["Beep"]["Bag"].clone();
        assert_eq!(bag["1"]["Item"], json!("Combat Cleaver"));
        assert_eq!(bag["1"]["Grade"], json!("Mid-Grade Salvage"));
        assert_eq!(bag["4"]["Item"], json!("Building Material"));
        // This pack stacks everything three high.
        assert_eq!(bag["4"]["Stack"], json!(3));
        t.set("/Members/Beep/Bag/1/Grade", json!("Edge Type 3")).unwrap();
        t.set("/Members/Beep/Bag/4/Amount", json!(3)).unwrap();
        assert!(t.set("/Members/Beep/Bag/4/Amount", json!(4)).is_err());
        t.set("/Members/Beep/Bag/5/Take out", json!(true)).unwrap();
        t.set("/Members/Beep/Bag/3/Take out", json!(true)).unwrap();
        t.set("/Members/Beep/New items/1", json!("Iron Plates")).unwrap();
        t.set("/Members/Beep/New items/2", json!("Katana")).unwrap();
        let out = t.to_bytes().unwrap();
        let back = doc(&out);
        assert!(t.agrees_with(&back));
        assert!(!doc(&d).agrees_with(&back));
        let bag = back.view["Members"]["Beep"]["Bag"].as_object().unwrap();
        let rows: Vec<String> = bag.values().map(|i| format!("{} {} {}", i["Item"], i["Amount"], i["Grade"])).collect();
        assert_eq!(rows, [r#""Combat Cleaver" 1 "Edge Type 3""#, r#""Traders Backpack Medium" 1 null"#, r#""Building Material" 3 null"#, r#""Iron Plates" 3 null"#, r#""Katana" 1 "Edge Type 3""#]);
        // Two records went and two came.
        assert_eq!(out[4..12], [15, 0, 0, 0, 13, 0, 0, 0]);
        // Taking the new ones out and putting nothing in works as well.
        let mut t = back;
        t.set("/Members/Beep/Bag/4/Take out", json!(true)).unwrap();
        assert_eq!(doc(&t.to_bytes().unwrap()).view["Members"]["Beep"]["Bag"].as_object().unwrap().len(), 4);
    }

    #[test]
    fn a_full_backpack_takes_no_more() {
        let mut t = doc(&sample());
        for i in 1..=3 {
            t.set(&format!("/Members/Beep/New items/{i}"), json!("Iron Plates")).unwrap();
            assert_eq!(left_over(&t.view["Members"]["Beep"]).len(), usize::from(i > 1) * (i - 1), "{i}");
        }
        assert!(t.to_bytes().is_err());
    }

    #[test]
    fn relations_and_research() {
        let d = world_sample();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Relations/Not met yet/Traders Guild", json!(100.0)).unwrap();
        assert!(t.set("/Relations/Not met yet/Traders Guild", json!(101.0)).is_err());
        assert_eq!(t.view["Research"]["Core"]["Small House"], json!(false));
        for s in ["Core/Small House", "Core/Tech Level 3", "Industry/Iron Plates"] {
            t.set(&format!("/Research/{s}"), json!(true)).unwrap();
        }
        let out = t.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        assert!(t.agrees_with(&back));
        assert!(!parse(&d).unwrap().agrees_with(&back));
        assert_eq!(back.view["Relations"]["Not met yet"]["Traders Guild"].as_f64(), Some(100.0));
        // What it builds on is learned too, and nothing is left on the bench.
        assert_eq!(back.view["Research"]["Core"]["Tech Level 2"], json!(true));
        let (recs, end) = records(&out).unwrap();
        let r = recs.iter().find(|r| r.kind == 21).unwrap();
        let done: Vec<&str> = r.strings.iter().filter(|s| s.0.starts_with("finished")).map(|s| s.1.as_str()).collect();
        assert_eq!(done[1], "777-other.mod");
        assert!(done.iter().filter(|s| s.contains(".mod.") || s.contains(".base.")).count() == 3);
        assert!(r.string("paid0").is_some() && r.string("current0").is_none() && r.float("current prog0").is_none());
        let value = |k: &str| f32::from_le_bytes(out[r.float(k).unwrap()..][..4].try_into().unwrap());
        assert_eq!((value("num finished"), value("num currents")), (done.len() as f32, 0.0));
        assert_eq!(out[end..], d[d.len() - 4096..]);
    }

    /// Edits real saves: `KENSHI_SAVES` holds the files, the results go to `KENSHI_OUT`.
    #[test]
    #[ignore]
    fn real_kenshi() {
        let (from, to) = (std::env::var("KENSHI_SAVES").unwrap(), std::env::var("KENSHI_OUT").unwrap());
        for f in std::fs::read_dir(from).unwrap().flatten() {
            let d = std::fs::read(f.path()).unwrap();
            let squad = looks_platoon(&d);
            let read = |d: &[u8]| if squad { parse_platoon(d) } else { parse(d) }.unwrap();
            let mut t = read(&d);
            assert!(t.to_bytes().unwrap() == d);
            let ptrs: Vec<String> = t.editable.keys().map(|k| k.to_string()).collect();
            let mut changed = 0;
            for p in ptrs {
                let now = t.view.pointer(&p).cloned().unwrap_or_default();
                let new = match p.rsplit('/').next().unwrap_or_default() {
                    "Grade" => json!(if now == "Masterwork" || now == "Edge Type 3" { continue } else if t.choices(&p).unwrap().contains(&"Mk II".to_string()) { "Mk II" } else { "Specialist" }),
                    "Take out" => json!(p.contains("/2/")),
                    "1" if p.contains("New items") => json!("Iron Plates"),
                    "2" if p.contains("New items") => json!("Basic First Aid Kit"),
                    "3" if p.contains("New items") => json!("Hacksaw"),
                    _ if p.starts_with("/Research/Core") => json!(true),
                    _ if p.starts_with("/Relations/Met") => json!(55.0),
                    _ => continue,
                };
                if t.set(&p, new).is_ok() {
                    changed += 1;
                }
            }
            let short: Vec<_> = t.view["Members"].as_object().into_iter().flatten().filter(|m| !left_over(m.1).is_empty()).map(|m| m.0.clone()).collect();
            for m in &short {
                for i in 1..=3 {
                    t.set(&format!("/Members/{}/New items/{i}", crate::tree::esc(m)), json!("Empty")).unwrap();
                }
            }
            let out = t.to_bytes().unwrap();
            assert!(t.agrees_with(&read(&out)), "{f:?}");
            println!("{:?}: {changed} changes, {} full backpacks", f.file_name(), short.len());
            std::fs::write(std::path::Path::new(&to).join(f.file_name()), out).unwrap();
        }
    }

    #[test]
    fn other_files_are_not_squads() {
        let mut d = sample();
        d.push(0);
        assert!(!looks_platoon(&d));
        assert!(!looks_platoon(&[15, 0, 0, 0, 1, 0, 0, 0, 255, 255, 255, 127]));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
        crate::edit_fuzz::edits_hold("world_sample", &world_sample(), 30);
    }
}
