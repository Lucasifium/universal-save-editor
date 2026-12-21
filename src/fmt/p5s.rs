//! Persona 5 Strikers save slots, inside the plain data `koei` opens. Slot 0 is the game's own
//! blank slot, 1 to 9 are the player's. In each slot: item counts of two bytes (see
//! `p5s_tables`), a 128-byte record per character (experience, then the level), the list of
//! carried Personas, and two 64-byte records per Persona: the one in use and the compendium's.
//! A Persona's record always holds its starting level and skills until it's used, so adding one
//! to the list is enough.
//!
//! Money, Persona points and item positions follow Sanrenan's Universal Koei Tecmo Save Editor
//! (MIT) and Amuyea's save editor script (GPL-3.0).

use super::fields::{Builder, Checksum, Choices, Kind};
use super::koei::{p5s_fix, KIND_P5S, P5S_SIZE};
use super::p5s_tables::{ITEMS, PERSONAS, SKILLS};
use super::persona::{MAX_EXP, NONE};
use crate::tree::{Rules, TreeDoc};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

const HEADER: usize = 0x1C;
const SLOT: usize = 0x88DF4 + 2 * 33;
const NAME: usize = 0x87842;
/// The characters' levels; the experience is 8 bytes before and the Persona they use 4 after.
const LEVELS: usize = 0x7F846;
const CHARACTER: usize = 128;
/// Everyone with a level of their own. Futaba (7) and the unused records 10 to 15 always have
/// the protagonist's.
const PARTY: [(usize, &str); 9] =
    [(0, "Protagonist"), (1, "Ryuji"), (2, "Morgana"), (3, "Ann"), (4, "Yusuke"), (5, "Makoto"), (6, "Haru"), (8, "Sophia"), (9, "Zenkichi")];
const WITH_PROTAGONIST: [usize; 7] = [7, 10, 11, 12, 13, 14, 15];
const FUTABA_PERSONA: usize = 7;
/// Each Persona's two records.
const RECORDS: usize = 0x80030;
const RECORD: usize = 64;
const EXP: usize = 34;
/// The experience before the last battle.
const EXP_BEFORE: usize = 38;
const LEVEL: usize = 42;
const SKILL: usize = 44;
const ID: usize = 60;
const REGISTERED: usize = 63;
/// The carried Personas' ids, then (at +22) which of them is in use and (at +23) how many fit.
const STOCK: usize = 0x832CA;
const STOCK_SLOTS: usize = 10;
const EMPTY: u16 = 0xFFFF;

fn u16_at(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

fn occupied(d: &[u8], slot: usize) -> bool {
    let base = HEADER + slot * SLOT;
    if d[base..base + 2] == [0xff, 0xff] {
        return false;
    }
    [NAME, NAME + 33].iter().all(|off| {
        let name = &d[base + off..base + off + 33];
        match name.iter().position(|b| *b == 0) {
            Some(n) if name[0] != 0 => std::str::from_utf8(&name[..n]).is_ok_and(|s| !s.chars().any(|c| c.is_control())),
            _ => false,
        }
    })
}

/// The party's own Personas (1 to 10) can't be carried by the protagonist.
fn carried(id: usize) -> bool {
    id == 0 || id > 10
}

/// Experience the game gives a Persona that starts at each of these levels.
const LOW: [(i64, i64); 11] =
    [(1, 0), (2, 200), (4, 1_020), (6, 2_264), (8, 3_898), (10, 5_976), (11, 7_210), (12, 8_592), (13, 10_136), (15, 13_774), (16, 15_900)];

/// The experience a Persona's level starts at. From level 16 this curve is at most 8 above each
/// of the game's 51 known values up to level 90, and never below.
fn persona_exp(level: i64) -> i64 {
    match LOW.windows(2).find(|w| (w[0].0..w[1].0).contains(&level)) {
        Some(w) => w[0].1 + (w[1].1 - w[0].1) * (level - w[0].0) / (w[1].0 - w[0].0),
        None => (250_000 * level.pow(3) - 1_920_114 * level.pow(2) + 70_956_821 * level - 236_988_007) / 90_000 + 5,
    }
}

/// The party needs half as much (it fits the known levels from 54 to 94).
fn party_exp(level: i64) -> i64 {
    (persona_exp(level) + 1) / 2
}

/// The list of carried Personas, when it's as the game writes it: known ones, each once, with
/// no gaps, and the one in use among them.
fn stock(d: &[u8], base: usize) -> Option<Vec<u16>> {
    let at = base + STOCK;
    let room = usize::from(d[at + 23]);
    let all: Vec<u16> = (0..STOCK_SLOTS).map(|i| u16_at(d, at + 2 * i)).collect();
    let held: Vec<u16> = all.iter().copied().take_while(|i| *i != EMPTY).collect();
    let once = held.iter().enumerate().all(|(n, i)| usize::from(*i) < PERSONAS.len() && carried(usize::from(*i)) && !held[..n].contains(i));
    let used = held.get(usize::from(d[at + 22])).is_some_and(|i| *i == u16_at(d, base + LEVELS + 4));
    (once && used && all[held.len()..].iter().all(|i| *i == EMPTY) && (held.len()..=STOCK_SLOTS).contains(&room)).then_some(held)
}

/// Whether the character and Persona records are where they should be.
fn records_ok(d: &[u8], base: usize) -> bool {
    (0..2 * PERSONAS.len()).all(|n| {
        let at = base + RECORDS + RECORD * n;
        usize::from(u16_at(d, at + ID)) == n / 2 && (1..=99).contains(&u16_at(d, at + LEVEL))
    }) && (0..16).all(|c| {
        let at = base + LEVELS + CHARACTER * c;
        (1..=99).contains(&u16_at(d, at)) && usize::from(u16_at(d, at + 2)) == c
    })
}

fn registered_at(base: usize, id: usize) -> [usize; 2] {
    [0, 1].map(|half| base + RECORDS + RECORD * (2 * id + half) + REGISTERED)
}

/// Keeps "which Persona is in use" on the same Persona after the list has changed.
fn settle(d: &mut Vec<u8>, touched: &[usize]) {
    for slot in 1..10 {
        let at = HEADER + slot * SLOT + STOCK;
        if touched.iter().any(|t| (at..at + 2 * STOCK_SLOTS).contains(t)) {
            let used = u16_at(d, HEADER + slot * SLOT + LEVELS + 4);
            if let Some(i) = (0..STOCK_SLOTS).find(|i| u16_at(d, at + 2 * i) == used) {
                d[at + 22] = i as u8;
            }
        }
    }
    p5s_fix(d);
}

/// Shows the eight skills of the record at `at`.
fn skills(b: &mut Builder, path: &[&str], at: usize, table: &Choices) {
    for i in 0..8 {
        let at = at + SKILL + 2 * i;
        let id = u16_at(b.d, at);
        let key = format!("Skill {}", i + 1);
        let path = [path, &[&key]].concat();
        if table.has(u64::from(id)) {
            b.pick_from(&path, at, Kind::U16, table);
        } else {
            b.info(&path, format!("#{id}"));
        }
    }
}

/// Level and experience of the record at `at`, whose Persona levels with its owner.
fn mirror_record(b: &mut Builder, level: &[&str], exp: &[&str], at: usize) {
    b.mirror(level, at + LEVEL);
    b.mirror(exp, at + EXP);
    b.mirror(exp, at + EXP_BEFORE);
}

fn details(b: &mut Builder, s: &str, base: usize, table: &Choices) {
    let d = b.d;
    let record = |id: usize| base + RECORDS + 2 * RECORD * id;
    for (c, who) in PARTY {
        let at = base + LEVELS + CHARACTER * c;
        let persona = usize::from(u16_at(d, at + 4));
        let Some(name) = PERSONAS.get(persona) else { continue };
        let (level, exp) = ([s, "Party", who, "Level"], [s, "Party", who, "Experience"]);
        b.ranged(&level, at, Kind::U16, 1, 99);
        b.ranged(&exp, at - 8, Kind::U32, 0, MAX_EXP);
        b.mirror(&exp, at - 4);
        b.info(&[s, "Party", who, "Persona"], *name);
        if c == 0 {
            for other in WITH_PROTAGONIST {
                let at = base + LEVELS + CHARACTER * other;
                b.mirror(&level, at);
                b.mirror(&exp, at - 8);
            }
            mirror_record(b, &level, &exp, record(FUTABA_PERSONA));
        } else if !carried(persona) {
            mirror_record(b, &level, &exp, record(persona));
            skills(b, &[s, "Party", who], record(persona), table);
        }
    }
    if let Some(held) = stock(d, base) {
        let mut list: Vec<(String, u64)> = (0..PERSONAS.len()).filter(|i| carried(*i)).map(|i| (PERSONAS[i].to_string(), i as u64)).collect();
        list.sort_by_key(|p| p.0.to_lowercase());
        list.insert(0, (NONE.into(), u64::from(EMPTY)));
        let list = Choices::new(&list);
        for i in 0..usize::from(d[base + STOCK + 23]).max(held.len()) {
            b.pick_from(&[s, "Carried", &format!("Persona {:02}", i + 1)], base + STOCK + 2 * i, Kind::U16, &list);
        }
    }
    for (id, name) in PERSONAS.iter().enumerate().filter(|(id, _)| carried(*id)) {
        let at = record(id);
        let exp = [s, "Personas", name, "Experience"];
        b.ranged(&[s, "Personas", name, "Level"], at + LEVEL, Kind::U16, 1, 99);
        b.ranged(&exp, at + EXP, Kind::U32, 0, MAX_EXP);
        b.mirror(&exp, at + EXP_BEFORE);
        skills(b, &[s, "Personas", name], at, table);
        let [live, kept] = registered_at(base, id);
        let path = [s, "Compendium", name];
        if d[kept] == 0 {
            b.field(&path, kept, Kind::B8);
            b.mirror(&path, live);
        } else {
            b.info(&path, true);
        }
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if d.len() != P5S_SIZE {
        return Err("not a Persona 5 Strikers save".into());
    }
    let mut b = Builder::new(d);
    let mut table: Vec<(String, u64)> = SKILLS.iter().map(|&(i, n)| (n.to_string(), u64::from(i))).collect();
    table.sort_by_key(|s| s.0.to_lowercase());
    table.insert(0, (NONE.into(), u64::from(EMPTY)));
    let table = Choices::new(&table);
    let mut used = HashMap::new();
    for slot in 1..10 {
        if !occupied(d, slot) {
            continue;
        }
        let base = HEADER + slot * SLOT;
        let s = format!("Save slot {slot}");
        b.ranged(&[&s, "Money"], base + 0x8788E, Kind::U32, 0, 9_999_999);
        b.ranged(&[&s, "Persona points"], base + 0x87892, Kind::U32, 0, 9_999_999);
        b.ranged(&[&s, "Unspent BOND points"], base + 0x876E2, Kind::U32, 0, 999);
        if records_ok(d, base) {
            details(&mut b, &s, base, &table);
            if let Some(name) = PERSONAS.get(usize::from(u16_at(d, base + LEVELS + 4))) {
                used.insert(format!("/{s}"), *name);
            }
        }
        for (group, items) in ITEMS {
            for (rel, name) in *items {
                b.ranged(&[&s, "Items", group, name], base + rel, Kind::U16, 0, 99);
            }
        }
    }
    if b.is_empty() {
        return Err("no occupied save slot".into());
    }
    let mut doc = b.finish(KIND_P5S, Checksum::Touched(settle)).with_note(crate::i18n::tx("Money, items, the party's levels and skills, and the Personas you carry, for each save slot."));
    let original = doc.editable.keys().filter(|p| p.ends_with("/Level") || p.ends_with("/Experience")).filter_map(|p| Some((p.clone(), doc.view.pointer(p)?.clone()))).collect();
    doc.rule(Arc::new(Links { used, original }));
    Ok(doc)
}

/// Keeps levels with their experience, the carried Personas without gaps and skills known once.
#[derive(Debug)]
struct Links {
    /// The Persona the protagonist uses, by save slot (pointer).
    used: HashMap<String, &'static str>,
    /// The levels and experience in the file.
    original: HashMap<String, Value>,
}

/// The carried Personas of the slot at `list`, empty places left out.
fn names<'v>(view: &'v Value, list: &str) -> Vec<&'v str> {
    view.pointer(list).and_then(Value::as_object).into_iter().flat_map(|m| m.values()).filter_map(Value::as_str).filter(|n| *n != NONE).collect()
}

/// Splits "/Save slot 1/Carried/Persona 02" into "/Save slot 1" and "/Save slot 1/Carried".
fn carried_list(ptr: &str) -> Option<(&str, &str)> {
    let list = ptr.rsplit_once('/')?.0;
    Some((list.strip_suffix("/Carried")?, list))
}

impl Rules for Links {
    fn derived(&self, ptr: &str, view: &Value) -> Vec<(String, Value)> {
        if let Some((slot, list)) = carried_list(ptr) {
            let held = names(view, list);
            let keys = view.pointer(list).and_then(Value::as_object).map(|m| m.keys()).into_iter().flatten();
            let mut out: Vec<(String, Value)> = keys.enumerate().map(|(i, k)| (format!("{list}/{k}"), Value::from(held.get(i).copied().unwrap_or(NONE)))).collect();
            if let Some(name) = view.pointer(ptr).and_then(Value::as_str).filter(|n| *n != NONE) {
                out.push((format!("{slot}/Compendium/{}", crate::tree::esc(name)), true.into()));
            }
            return out;
        }
        let Some(base) = ptr.strip_suffix("/Level") else { return vec![] };
        let exp = format!("{base}/Experience");
        let now = view.pointer(ptr);
        if self.original.get(ptr) == now {
            return self.original.get(&exp).map_or(vec![], |v| vec![(exp, v.clone())]);
        }
        let curve = if base.contains("/Party/") { party_exp } else { persona_exp };
        now.and_then(Value::as_i64).map_or(vec![], |l| vec![(exp, curve(l).into())])
    }

    fn check(&self, ptr: &str, v: &Value, view: &Value) -> Result<(), String> {
        let new = v.as_str().unwrap_or(NONE);
        let old = view.pointer(ptr).and_then(Value::as_str).unwrap_or(NONE);
        if new == old {
            return Ok(());
        }
        if let Some((slot, list)) = carried_list(ptr) {
            if self.used.get(slot) == Some(&old) {
                return Err("The Persona in use has to stay. Switch to another one in the game first".into());
            }
            if new != NONE && names(view, list).contains(&new) {
                return Err("This Persona is already in another slot".into());
            }
            return Ok(());
        }
        let Some((base, i)) = ptr.rsplit_once("/Skill ").and_then(|(b, i)| Some((b, i.parse::<usize>().ok()?))) else { return Ok(()) };
        let skill = |i: usize| view.pointer(&format!("{base}/Skill {i}")).and_then(Value::as_str).unwrap_or(NONE);
        if new == NONE {
            // The game keeps the skills without gaps.
            return if i == 1 || skill(i + 1) != NONE { Err("Only the last skill can be removed".into()) } else { Ok(()) };
        }
        if (1..=8).any(|k| k != i && skill(k) == new) {
            return Err("This Persona already has that skill".into());
        }
        if i > 1 && skill(i - 1) == NONE {
            return Err("Fill the skill slot before this one first".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A file with one save slot: records in place, everyone at level 1, Arsene in use.
    fn sample() -> Vec<u8> {
        let mut d = vec![0u8; P5S_SIZE];
        d[..4].copy_from_slice(&[0x00, 0x20, 0x01, 0x20]);
        let base = HEADER + SLOT;
        d[base] = 1;
        for name in [NAME, NAME + 33] {
            d[base + name..base + name + 6].copy_from_slice(b"Player");
        }
        for n in 0..2 * PERSONAS.len() {
            let at = base + RECORDS + RECORD * n;
            d[at + LEVEL] = 1;
            d[at + SKILL..at + ID].fill(0xff);
            d[at + SKILL..at + SKILL + 2].copy_from_slice(&100u16.to_le_bytes());
            d[at + ID] = (n / 2) as u8;
        }
        for c in 0..16 {
            let at = base + LEVELS + CHARACTER * c;
            d[at] = 1;
            d[at + 2] = c as u8;
            d[at + 4] = c as u8;
        }
        d[base + STOCK..base + STOCK + 2 * STOCK_SLOTS].fill(0xff);
        d[base + STOCK..base + STOCK + 4].copy_from_slice(&[12, 0, 0, 0]);
        d[base + STOCK + 22..base + STOCK + 24].copy_from_slice(&[1, 8]);
        p5s_fix(&mut d);
        d
    }

    #[test]
    fn personas_are_added_and_removed_without_gaps() {
        let d = sample();
        let base = HEADER + SLOT;
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Save slot 1"]["Carried"].as_object().unwrap().len(), 8);
        let slot = |n: u8| format!("/Save slot 1/Carried/Persona {n:02}");
        assert!(t.set(&slot(3), json!("Pixie")).is_err());
        assert!(t.set(&slot(2), json!("Thor")).is_err());
        assert!(t.set(&slot(2), json!("None")).is_err());
        // Placed in the last slot, it moves up to the first empty one and is registered.
        t.set(&slot(8), json!("Thor")).unwrap();
        assert_eq!(t.view.pointer(&slot(3)), Some(&json!("Thor")));
        assert_eq!(t.view.pointer(&slot(8)), Some(&json!("None")));
        assert_eq!(t.view["Save slot 1"]["Compendium"]["Thor"], true);
        // Without the first one, Arsene is still the one in use.
        t.set(&slot(1), json!("None")).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(out[base + STOCK..base + STOCK + 6], [0, 0, 50, 0, 0xff, 0xff]);
        assert_eq!(out[base + STOCK + 22..base + STOCK + 24], [0, 8]);
        assert_eq!(registered_at(base, 50).map(|at| out[at]), [1, 1]);
        assert_eq!(parse(&out).unwrap().view, t.view);
    }

    #[test]
    fn levels_skills_and_items_are_set() {
        let d = sample();
        let base = HEADER + SLOT;
        let mut t = parse(&d).unwrap();
        let at = |p: &str| format!("/Save slot 1/{p}");
        assert!(t.view["Save slot 1"]["Party"].get("Futaba").is_none());
        t.set(&at("Party/Protagonist/Level"), json!(60)).unwrap();
        t.set(&at("Party/Ryuji/Level"), json!(50)).unwrap();
        t.set(&at("Personas/Pixie/Level"), json!(20)).unwrap();
        assert!(t.set(&at("Personas/Pixie/Skill 3"), json!("Dia")).is_err());
        assert!(t.set(&at("Personas/Pixie/Skill 2"), json!("Agi")).is_err());
        assert!(t.set(&at("Personas/Pixie/Skill 1"), json!("None")).is_err());
        t.set(&at("Personas/Pixie/Skill 2"), json!("Dia")).unwrap();
        t.set(&at("Party/Ryuji/Skill 2"), json!("Zio")).unwrap();
        t.set(&at("Items/Consumables/Soma"), json!(99)).unwrap();
        assert!(t.set(&at("Items/Consumables/Soma"), json!(100)).is_err());
        let out = t.to_bytes().unwrap();
        for c in [0, 7, 10, 15] {
            assert_eq!(out[base + LEVELS + CHARACTER * c], 60);
        }
        let record = |id: usize| base + RECORDS + 2 * RECORD * id;
        assert_eq!([record(7), record(1), record(12)].map(|r| out[r + LEVEL]), [60, 50, 20]);
        assert_eq!(out[record(1) + EXP..record(1) + EXP + 8], out[base + LEVELS + CHARACTER - 8..base + LEVELS + CHARACTER]);
        assert_eq!(u16_at(&out, record(12) + SKILL + 2), 300);
        assert_eq!(out[base + 0x869F6], 99);
        assert_eq!(parse(&out).unwrap().view, t.view);
        // The file's own level brings back its own experience.
        for who in ["Party/Protagonist", "Party/Ryuji", "Personas/Pixie"] {
            t.set(&at(&format!("{who}/Level")), json!(1)).unwrap();
        }
        assert_eq!(t.view["Save slot 1"]["Party"], {
            let mut p = parse(&d).unwrap().view["Save slot 1"]["Party"].clone();
            p["Ryuji"]["Skill 2"] = json!("Zio");
            p
        });
    }

    /// Damaged records or an unusual list of Personas are left alone.
    #[test]
    fn unexpected_data_is_not_offered() {
        let base = HEADER + SLOT;
        let mut d = sample();
        d[base + STOCK + 2] = 12;
        assert!(parse(&d).unwrap().view["Save slot 1"].get("Carried").is_none());
        let mut d = sample();
        d[base + RECORDS + ID] = 9;
        let t = parse(&d).unwrap();
        assert!(t.view["Save slot 1"].get("Party").is_none());
        assert!(t.view["Save slot 1"].get("Items").is_some());
    }

    #[test]
    fn experience_fits_the_level() {
        const KNOWN: [(i64, i64); 24] = [
            (2, 200), (10, 5_976), (13, 10_136), (16, 15_900), (18, 20_846), (19, 23_698), (21, 30_240), (25, 47_146), (30, 76_818), (35, 117_924), (40, 172_546), (45, 242_768),
            (50, 330_674), (55, 438_346), (60, 567_868), (63, 656_936), (66, 755_070), (67, 789_874), (69, 862_720), (72, 980_336), (75, 1_108_368), (78, 1_247_266), (80, 1_346_124), (90, 1_920_518),
        ];
        for (level, exp) in KNOWN {
            assert!((0..=8).contains(&(persona_exp(level) - exp)), "{level}: {}", persona_exp(level));
        }
        assert!((1..99).all(|l| persona_exp(l) < persona_exp(l + 1) && party_exp(l) < party_exp(l + 1)));
        // The most seen at one level is less than the next one starts at.
        assert!(party_exp(94) > 1_094_984 && party_exp(93) <= 1_081_265 && party_exp(87) <= 877_418 && party_exp(60) <= 284_602);
    }

    #[test]
    fn names_are_unique() {
        for (group, items) in ITEMS {
            let n: std::collections::HashSet<_> = items.iter().map(|i| i.1).collect();
            assert_eq!(n.len(), items.len(), "{group}");
        }
        let n: std::collections::HashSet<_> = SKILLS.iter().map(|s| s.1).chain([NONE]).collect();
        assert_eq!(n.len(), SKILLS.len() + 1);
    }

    #[test]
    #[ignore]
    fn real_saves() {
        for (n, f) in std::env::var("P5S_SAVES").unwrap().split(',').enumerate() {
            let raw = std::fs::read(f).unwrap();
            let (wrap, d) = super::super::koei::unpack(&raw).unwrap();
            let start = std::time::Instant::now();
            let mut t = parse(&d).unwrap();
            println!("{f}: {} values, {:?}", t.editable.len(), start.elapsed());
            assert_eq!(super::super::koei::pack(&wrap, &t.to_bytes().unwrap()).unwrap(), raw);
            let s = t.view.as_object().unwrap().keys().nth(1).unwrap().clone();
            println!("{s}: {} {}", t.view[&s]["Carried"], t.view[&s]["Party"]);
            assert!(t.view.as_object().unwrap().values().all(|s| s.get("Carried").is_some() && s.get("Party").is_some()));
            let free = PERSONAS.iter().enumerate().find(|(i, p)| carried(*i) && !t.view[&s]["Carried"].as_object().unwrap().values().any(|v| v == *p)).unwrap().1;
            let first = t.view[&s]["Carried"].as_object().unwrap().iter().find(|(k, _)| t.clone().set(&format!("/{s}/Carried/{k}"), json!("None")).is_ok()).unwrap().0.clone();
            t.set(&format!("/{s}/Carried/{first}"), json!("None")).unwrap();
            t.set(&format!("/{s}/Carried/Persona 10"), json!(free)).unwrap();
            t.set(&format!("/{s}/Personas/{free}/Level"), json!(44)).unwrap();
            t.set(&format!("/{s}/Party/Protagonist/Level"), json!(70)).unwrap();
            t.set(&format!("/{s}/Party/Sophia/Level"), json!(71)).unwrap();
            t.set(&format!("/{s}/Items/Weapons/Paradise Lost S"), json!(1)).unwrap();
            let out = t.to_bytes().unwrap();
            assert_eq!(parse(&out).unwrap().view, t.view);
            if let Ok(to) = std::env::var("P5S_OUT") {
                std::fs::write(format!("{to}/{n}.dec"), &out).unwrap();
                std::fs::write(format!("{to}/{n}.orig"), &d).unwrap();
                std::fs::write(format!("{to}/{n}.bin"), super::super::koei::pack(&wrap, &out).unwrap()).unwrap();
            }
        }
    }
}
