//! Saves of Thief: The Dark Project, Thief Gold and Thief II: The Metal Age (`game0001.sav`),
//! written by the Dark Engine. The file is a row of named blocks with a table of them at the
//! end. The blocks starting with `P$` hold one property each: an object's number, a size and
//! the value. The blocks starting with `L$` hold links between two objects: what an object is
//! (`MetaProp`) and what it carries (`Contains`). Classes have negative numbers, and `OBJ_MAP`
//! has the name of each.
//!
//! An object that keeps its class's own value isn't listed under that property: Garrett's
//! health is there once he has been hurt.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

pub const ONE: &str = "Thief: The Dark Project save";
pub const TWO: &str = "Thief II: The Metal Age save";

const HEAD: usize = 268;
const MARK: &[u8] = b"\xde\xad\xbe\xefSAVEDESC\0";
/// Name, two version numbers and a spare one, in front of every block.
const BLOCK_HEAD: usize = 24;
/// The game counts the health of a fresh Garrett from at least this much.
const HEALTH: i64 = 10;
const MOST: i64 = 999;

/// The class of each thing that comes in stacks, and what the game calls it.
const ITEMS: [(&str, &str); 21] = [
    ("broadhead", tx("Broadhead arrows")),
    ("water", tx("Water arrows")),
    ("firearr", tx("Fire arrows")),
    ("EarthArrow", tx("Moss arrows")),
    ("GasArrow", tx("Gas arrows")),
    ("RopeArrow", tx("Rope arrows")),
    ("VineArrow", tx("Vine arrows")),
    ("noise", tx("Noisemaker arrows")),
    ("HealingPotion", "Healing potions"),
    ("SpeedPotion", tx("Speed potions")),
    ("AirPotion", tx("Breath potions")),
    ("InvisiPotion", tx("Invisibility potions")),
    ("SlowFallPotion", tx("Slow-fall potions")),
    ("HolyH2O", tx("Holy water")),
    ("Flashbomb", tx("Flash bombs")),
    ("FlashMine", tx("Flash mines")),
    ("Mine", tx("Explosive mines")),
    ("GasMine", tx("Gas mines")),
    ("Flare", "Flares"),
    ("CameraGrenade", tx("Scouting orbs")),
    ("FrogEgg", tx("Frogbeast eggs")),
];

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn i32_at(d: &[u8], at: usize) -> Option<i32> {
    u32_at(d, at).map(|v| v as i32)
}

fn text(d: &[u8]) -> String {
    let end = d.iter().position(|&b| b == 0).unwrap_or(d.len());
    super::bethesda::legacy_text(&d[..end])
}

struct Save<'a> {
    d: &'a [u8],
    blocks: HashMap<&'a [u8], Range<usize>>,
}

impl<'a> Save<'a> {
    fn open(d: &'a [u8]) -> Option<Self> {
        let table = u32_at(d, 0)? as usize;
        let count = u32_at(d, table)? as usize;
        let rows = d.get(table + 4..)?.chunks_exact(20);
        if count > rows.len() {
            return None;
        }
        let mut blocks = HashMap::with_capacity(count);
        for row in rows.take(count) {
            let name = row[..12].split(|&b| b == 0).next()?;
            let from = (u32_at(row, 12)? as usize).checked_add(BLOCK_HEAD)?;
            let to = from.checked_add(u32_at(row, 16)? as usize)?;
            if to > table || d.get(from - BLOCK_HEAD..)?.get(..name.len()) != Some(name) {
                return None;
            }
            blocks.insert(name, from..to);
        }
        Some(Save { d, blocks })
    }

    fn block(&self, name: &str) -> Range<usize> {
        self.blocks.get(name.as_bytes()).cloned().unwrap_or(0..0)
    }

    /// Where the value of one property is, for every object that has its own.
    fn property(&self, name: &str) -> Option<HashMap<i32, Range<usize>>> {
        let Range { start: mut at, end } = self.block(name);
        let mut found = HashMap::new();
        while at < end {
            let from = at + 8;
            let to = from.checked_add(u32_at(self.d, at + 4)? as usize).filter(|&to| to <= end)?;
            found.insert(i32_at(self.d, at)?, from..to);
            at = to;
        }
        Some(found)
    }

    /// The pairs of objects joined by one kind of link.
    fn links(&self, name: &str) -> Vec<(i32, i32)> {
        self.d[self.block(name)].chunks_exact(14).filter_map(|c| Some((i32_at(c, 4)?, i32_at(c, 8)?))).collect()
    }

    /// The mission's or the campaign's numbers by name.
    fn numbers(&self, name: &str) -> HashMap<String, i32> {
        let Range { start: mut at, end } = self.block(name);
        let mut found = HashMap::new();
        while at < end {
            let Some(to) = u32_at(self.d, at).and_then(|n| (at + 4).checked_add(n as usize)).filter(|to| to + 4 <= end) else { break };
            found.insert(text(&self.d[at + 4..to]), i32_at(self.d, to).unwrap_or(0));
            at = to + 4;
        }
        found
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.get(HEAD..HEAD + MARK.len()) == Some(MARK)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = "This Thief save is cut short or damaged.";
    let save = Save::open(d).ok_or(bad)?;
    let names: HashMap<i32, &[u8]> = save.property("OBJ_MAP").ok_or(bad)?.into_iter().map(|(object, at)| (object, d[at].split(|&b| b == 0).next().unwrap_or_default())).collect();
    let mut classes: HashMap<i32, Vec<&[u8]>> = HashMap::new();
    for (object, class) in save.links("L$MetaProp") {
        classes.entry(object).or_default().extend(names.get(&class));
    }
    let mut us = classes.iter().filter(|(object, of)| **object > 0 && of.contains(&&b"Garrett"[..])).map(|(object, _)| *object);
    let (Some(garrett), None) = (us.next(), us.next()) else { return Err("Garrett isn't in this save.".into()) };
    let second = names.values().any(|n| *n == b"VineArrow");

    let mut b = Builder::new(d);
    b.info(&["Garrett", "Save"], text(&d[save.block("SAVEDESC")]));
    if let Some(at) = save.property("P$HitPoints").ok_or(bad)?.get(&garrett).filter(|at| at.len() == 4) {
        let now = i64::from(i32_at(d, at.start).ok_or(bad)?);
        b.ranged(&["Garrett", "Health"], at.start, Kind::I32, 1, HEALTH.max(now));
    }
    let campaign = save.numbers("QUEST_CMP");
    for (name, label) in [("DrSCmLoot", tx("Loot from finished missions")), ("DrSCmKills", tx("Kills in finished missions"))] {
        if let Some(n) = campaign.get(name) {
            b.info(&["Garrett", label], *n);
        }
    }

    let stacks = save.property("P$StackCoun").ok_or(bad)?;
    let carried: HashSet<i32> = save.links("L$Contains").into_iter().filter(|(who, _)| *who == garrett).map(|(_, what)| what).collect();
    for (class, label) in ITEMS {
        let mut same = carried.iter().filter(|what| classes.get(what).is_some_and(|of| of.contains(&class.as_bytes())));
        let (Some(what), None) = (same.next(), same.next()) else { continue };
        if let Some(at) = stacks.get(what).filter(|at| at.len() == 4) {
            b.ranged(&["Items", label], at.start, Kind::I32, 1, MOST);
        }
    }
    Ok(b.finish(if second { TWO } else { ONE }, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numbers(all: &[i32]) -> Vec<u8> {
        all.iter().flat_map(|n| n.to_le_bytes()).collect()
    }

    fn named(object: i32, name: &str) -> Vec<u8> {
        [&numbers(&[object, name.len() as i32 + 1])[..], name.as_bytes(), &[0]].concat()
    }

    fn sample(second: bool) -> Vec<u8> {
        let link = |from, to| [numbers(&[0x21_0000, from, to]), vec![2, 0]].concat();
        let mut desc = b"The Sword 0:12:00".to_vec();
        desc.resize(64, 0);
        let mut names = [named(-1, "Object"), named(-2, "Garrett"), named(-3, "broadhead"), named(-4, "Mine"), named(-5, "Key1")].concat();
        if second {
            names.extend(named(-6, "VineArrow"));
        }
        let blocks = [
            ("SAVEDESC", desc),
            ("QUEST_CMP", [numbers(&[10]), b"DrSCmLoot\0".to_vec(), numbers(&[5312])].concat()),
            ("OBJ_MAP", names),
            ("P$HitPoints", numbers(&[128, 4, 10, 700, 4, 7])),
            ("P$StackCoun", numbers(&[701, 4, 30, 702, 4, 2, 703, 4, 3, 704, 4, 12])),
            ("L$MetaProp", [link(700, -2), link(701, -3), link(702, -4), link(703, -5), link(704, -3)].concat()),
            ("L$Contains", [link(700, 701), link(700, 702), link(700, 703), link(9, 704)].concat()),
        ];
        let mut d = numbers(&[0, 0, 1]);
        d.resize(HEAD, 0);
        d.extend(&MARK[..4]);
        let mut table = numbers(&[blocks.len() as i32]);
        for (name, body) in blocks {
            let mut name = name.as_bytes().to_vec();
            name.resize(12, 0);
            table.extend([&name[..], &numbers(&[d.len() as i32, body.len() as i32])].concat());
            d.extend([&name[..], &numbers(&[3, 3, 0]), &body].concat());
        }
        let at = d.len() as u32;
        d[..4].copy_from_slice(&at.to_le_bytes());
        [d, table].concat()
    }

    #[test]
    fn health_and_items_round_trip() {
        let d = sample(false);
        let mut doc = crate::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, ONE);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Garrett"], serde_json::json!({ "Save": "The Sword 0:12:00", "Health": 7, "Loot from finished missions": 5312 }));
        assert_eq!(doc.view["Items"], serde_json::json!({ "Broadhead arrows": 30, "Explosive mines": 2 }));
        doc.set("/Garrett/Health", 10.into()).unwrap();
        doc.set("/Items/Broadhead arrows", 60.into()).unwrap();
        let again = crate::fmt::parse_binary(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((&again.view["Garrett"]["Health"], &again.view["Items"]["Broadhead arrows"]), (&10.into(), &60.into()));
        assert_eq!(crate::fmt::parse_binary(&sample(true)).unwrap().kind_name, TWO);
    }

    #[test]
    fn a_damaged_save_is_refused() {
        let d = sample(false);
        assert!(parse(&d[..d.len() - 30]).is_err());
        let mut far = d.clone();
        far[..4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(parse(&far).is_err());
        assert!(!looks(&d[..200]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("game0001.sav", &sample(false), 20);
    }
}
