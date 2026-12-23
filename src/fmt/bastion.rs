//! Bastion `Profile1.sav`: an Adler-32, then lists written by .NET's BinaryWriter in a file padded
//! to a fixed size. The counters sit in named groups; each is a name, a number and a date.

use super::fields::{Builder, Checksum, Kind};
use super::luabins::adler32;
use crate::tree::TreeDoc;

pub const KIND: &str = "Bastion save";
const VERSION: &[u8] = &[2, 0, 0, 0];
const GENERAL: &[u8] = b"\x07GENERAL";
const MOST_GROUPS: usize = 64;
const MOST_COUNTERS: usize = 4096;
/// After a counter's number: the date it last changed.
const DATE: usize = 8;

const MOST_FRAGMENTS: i64 = 99_999;
/// A weapon is upgraded five times, with one item each time.
const MOST_MATERIALS: i64 = 5;
const WEAPONS: [(&str, &str); 11] = [
    ("Hammer", "Cael Hammer"),
    ("Repeater", "Fang Repeater"),
    ("Longbow", "Breaker's Bow"),
    ("Machete", "War Machete"),
    ("Shotgun", "Scrap Musket"),
    ("Revolvers", "Dueling Pistols"),
    ("Spear", "Brusher's Pike"),
    ("Flamethrower", "Flame Bellows"),
    ("Rifle", "Army Carbine"),
    ("Mortar", "Galleon Mortar"),
    ("Cannon", "Calamity Cannon"),
];
/// A building's level: 1 as first built, 2 in its true form.
const BUILDINGS: [(&str, &str); 6] = [
    ("UpgradeRack", "Forge"),
    ("WeaponRack", "Arsenal"),
    ("ItemPurchaseStructure", "Distillery"),
    ("EnemyUpgradeStructure", "Shrine"),
    ("QuestProgressStructure", "Memorial"),
    ("WeaponStore", "Lost-and-Found"),
];

struct Counter<'a> {
    group: &'a str,
    name: &'a str,
    at: usize,
    value: i64,
}

fn int(d: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn text<'a>(d: &'a [u8], at: &mut usize) -> Option<&'a str> {
    let mut len = 0usize;
    for shift in [0, 7, 14] {
        let b = *d.get(*at)?;
        *at += 1;
        len |= usize::from(b & 0x7F) << shift;
        if b < 0x80 {
            let s = std::str::from_utf8(d.get(*at..*at + len)?).ok()?;
            *at += len;
            return Some(s);
        }
    }
    None
}

fn size(d: &[u8], at: &mut usize, most: usize) -> Option<usize> {
    let n = usize::try_from(int(d, *at)?).ok().filter(|n| *n <= most)?;
    *at += 4;
    Some(n)
}

/// Every counter of every group, or nothing when the groups do not read to their end.
fn counters(d: &[u8]) -> Option<Vec<Counter<'_>>> {
    let general = d.windows(GENERAL.len()).position(|w| w == GENERAL)?;
    let mut at = general.checked_sub(4)?;
    let groups = size(d, &mut at, MOST_GROUPS)?;
    let mut all = vec![];
    for _ in 0..groups {
        let group = text(d, &mut at)?;
        for _ in 0..size(d, &mut at, MOST_COUNTERS)? {
            let name = text(d, &mut at)?;
            all.push(Counter { group, name, at, value: int(d, at)?.into() });
            at += 4 + DATE;
        }
    }
    (at <= d.len()).then_some(all)
}

fn seal(d: &mut Vec<u8>) {
    let sum = adler32(&d[4..]);
    d[..4].copy_from_slice(&sum.to_le_bytes());
}

pub fn looks(d: &[u8]) -> bool {
    d.get(4..8) == Some(VERSION) && d.windows(GENERAL.len()).any(|w| w == GENERAL) && int(d, 0) == Some(adler32(&d[4..]) as i32)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Bastion save".into());
    }
    let all = counters(d).ok_or("the save's counters could not be read")?;
    let find = |group: &str, name: &str| all.iter().find(|c| c.group == group && c.name == name);
    let money = find("GENERAL", "MONEY").ok_or("this save has no fragments in it yet")?;

    let mut b = Builder::new(d);
    b.ranged(&["The Kid", "Fragments"], money.at, Kind::I32, 0, MOST_FRAGMENTS);
    for (shown, name) in [("Level", "EXPERIENCE_LEVEL"), ("Fragments spent", "MONEY_SPENT")] {
        if let Some(c) = find("GENERAL", name) {
            b.info(&["The Kid", shown], c.value);
        }
    }
    for (id, shown) in WEAPONS {
        let held = find("SEEDS", &format!("{id}_Plant")).map(|c| (c.at, c.value)).filter(|c| (0..=MOST_MATERIALS).contains(&c.1));
        let Some((at, _)) = held else { continue };
        b.ranged(&["Weapons", shown, "Upgrade items"], at, Kind::I32, 0, MOST_MATERIALS);
        b.info(&["Weapons", shown, "Upgrades"], find("WEAPON_SEED_UPGRADES", id).map_or(0, |c| c.value));
    }
    for (id, shown) in BUILDINGS {
        if let Some(c) = find("STRUCTURE_RANKS", id).filter(|c| matches!(c.value, 1 | 2)) {
            b.ranged(&["Buildings", shown, "Level"], c.at, Kind::I32, 1, 2);
        }
    }
    Ok(b.finish(KIND, Checksum::Custom(seal)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn put(d: &mut Vec<u8>, name: &str, value: i32) {
        d.push(name.len() as u8);
        d.extend(name.as_bytes());
        d.extend(value.to_le_bytes());
    }

    fn sample() -> Vec<u8> {
        let mut d = vec![0; 4];
        d.extend(VERSION);
        d.extend(4i32.to_le_bytes());
        for (group, counters) in [
            ("GENERAL", vec![("EXPERIENCE_LEVEL", 3), ("MONEY", 560), ("MONEY_SPENT", 425)]),
            ("SEEDS", vec![("Longbow_Plant", 1), ("City_Plant02", 1)]),
            ("WEAPON_SEED_UPGRADES", vec![("Longbow", 2)]),
            ("STRUCTURE_RANKS", vec![("UpgradeRack", 1), ("WeaponRack", 2), ("WeaponStore", 0)]),
        ] {
            put(&mut d, group, counters.len() as i32);
            for (name, value) in counters {
                put(&mut d, name, value);
                d.extend([0xAA; DATE]);
            }
        }
        d.resize(4096, 0);
        seal(&mut d);
        d
    }

    #[test]
    fn fragments_and_upgrade_items_read_and_write() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["The Kid"], json!({"Fragments": 560, "Level": 3, "Fragments spent": 425}));
        assert_eq!(doc.view["Weapons"], json!({"Breaker's Bow": {"Upgrade items": 1, "Upgrades": 2}}));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/The Kid/Fragments", json!(20_000)).unwrap();
        doc.set("/Weapons/Breaker's Bow/Upgrade items", json!(5)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        let again = parse(&out).unwrap();
        assert_eq!(again.view["The Kid"]["Fragments"], 20_000);
        assert_eq!(again.view["Weapons"]["Breaker's Bow"]["Upgrade items"], 5);
        assert!(doc.set("/Weapons/Breaker's Bow/Upgrade items", json!(6)).is_err());
    }

    #[test]
    fn buildings_that_stand_take_their_true_form() {
        let mut doc = parse(&sample()).unwrap();
        assert_eq!(doc.view["Buildings"], json!({"Forge": {"Level": 1}, "Arsenal": {"Level": 2}}));
        doc.set("/Buildings/Forge/Level", json!(2)).unwrap();
        assert!(doc.set("/Buildings/Forge/Level", json!(3)).is_err());
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view["Buildings"]["Forge"]["Level"], 2);
    }

    #[test]
    fn damaged_saves_are_refused() {
        let d = sample();
        let mut bad = d.clone();
        bad[4000] = 1;
        assert!(parse(&bad).is_err());
        let general = d.windows(8).position(|w| w == GENERAL).unwrap();
        for cut in general..general + 230 {
            let mut short = d[..cut].to_vec();
            seal(&mut short);
            assert!(parse(&short).is_err());
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
