//! Secret of Mana (the 2018 remake): `slot_01.sav` and up, and `slot_auto.sav`. `MRDA`, a version and a count,
//! then that many named records: name (u32 length and text), size of the value (u32), version (u16), kind (u16)
//! and the value. Kind 0 is a number or, with a count in front, a group of named records; 1 is text; 2 is an
//! object, laid out as a group; 3 is a list of values without names. There is no checksum.
//!
//! `TPlayerSaveData` holds money, the 12 item counts, the forged level of the eight weapons (`weaponLevel`) and the
//! three heroes. A hero's weapon and magic skills are kept in hundredths of a level: a weapon's skill stops at the
//! weapon's own level, a spirit's at 8.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "Secret of Mana (2018) save";

const HEROES: [&str; 3] = ["Randi", "Primm", "Popoi"];
const WEAPONS: [&str; 8] = ["Gloves", "Sword", "Axe", "Spear", "Whip", "Bow", "Boomerang", "Javelin"];
const SPIRITS: [&str; 8] = ["Gnome", "Undine", "Salamando", "Sylphid", "Luna", "Dryad", "Shade", "Lumina"];
/// The items the bag holds several of, in the order of the save.
const ITEMS: [&str; 6] = ["Candy", "Chocolate", "Royal Jam", "Faerie Walnut", "Medical Herb", "Cup of Wishes"];
/// The most of one item the bag holds, unless the game's own option for more was used.
const CARRY: i64 = 4;

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}

/// The value at `at` (behind its size, version and kind).
fn value(d: &[u8], at: usize) -> Option<Range<usize>> {
    let size = u32_at(d, at)?;
    let end = (at + 8).checked_add(size)?;
    (end <= d.len()).then_some(at + 8..end)
}

/// The value of the record called `name` among the `count` records at `at`.
fn named(d: &[u8], mut at: usize, count: usize, name: &str) -> Option<Range<usize>> {
    for _ in 0..count {
        let start = at + 4;
        let end = start.checked_add(u32_at(d, at)?)?;
        let v = value(d, end)?;
        if d.get(start..end)? == name.as_bytes() {
            return Some(v);
        }
        at = v.end;
    }
    None
}

/// The value called `name` in the group at `g`.
fn member(d: &[u8], g: &Range<usize>, name: &str) -> Option<Range<usize>> {
    named(d, g.start + 4, u32_at(d, g.start)?, name)
}

/// The values of the list called `name` in the group at `g`, when it has `n` of them.
fn list(d: &[u8], g: &Range<usize>, name: &str, n: usize) -> Option<Vec<Range<usize>>> {
    let l = member(d, g, name)?;
    if u32_at(d, l.start)? != n {
        return None;
    }
    let mut at = l.start + 4;
    (0..n)
        .map(|_| {
            let v = value(d, at)?;
            at = v.end;
            Some(v)
        })
        .collect()
}

/// Where the whole numbers of a list are.
fn numbers(d: &[u8], g: &Range<usize>, name: &str, n: usize) -> Option<Vec<usize>> {
    list(d, g, name, n)?.into_iter().map(|v| (v.len() == 4).then_some(v.start)).collect()
}

fn player(d: &[u8]) -> Option<Range<usize>> {
    (d.starts_with(b"MRDA") && u32_at(d, 4)? == 1).then(|| named(d, 12, u32_at(d, 8)?, "TPlayerSaveData"))?
}

pub fn looks(d: &[u8]) -> bool {
    player(d).is_some_and(|p| member(d, &p, "money").is_some() && list(d, &p, "Characters", 3).is_some())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    build(d).ok_or_else(|| "not a Secret of Mana (2018) save".to_string())
}

fn build(d: &[u8]) -> Option<TreeDoc> {
    let p = player(d)?;
    let int = |at: usize| u32_at(d, at).map_or(0, |n| i64::from(n as i32));
    let number = |g: &Range<usize>, name: &str| member(d, g, name).filter(|v| v.len() == 4).map(|v| v.start);
    let mut b = Builder::new(d);
    b.ranged(&["Game", "Money"], number(&p, "money")?, Kind::I32, 0, 9_999_999);
    for (name, at) in ITEMS.iter().zip(numbers(d, &p, "Items", 12)?) {
        b.ranged(&["Items", name], at, Kind::I32, 0, CARRY.max(int(at)));
    }
    let forged = numbers(d, &p, "weaponLevel", 8)?;
    for (i, weapon) in WEAPONS.iter().enumerate() {
        b.info(&["Weapons", weapon, "Level"], int(forged[i]));
    }
    let joined = list(d, &p, "isJoinParty", 3)?;
    let spirits = numbers(d, &p, "magicPower", 8)?;
    for (h, c) in list(d, &p, "Characters", 3)?.iter().enumerate() {
        if d.get(joined[h].start) != Some(&1) {
            continue;
        }
        let who = HEROES[h];
        // Kept one below the level the game shows.
        b.info(&["Party", who, "Level"], int(number(c, "level")?) + 1);
        let (exp, next) = (number(c, "EXP")?, int(number(c, "nextEXP")?));
        // Up to the next level: the game works out one level at a time.
        b.ranged(&["Party", who, "Experience"], exp, Kind::I32, 0, next.max(int(exp)));
        b.ranged(&["Party", who, "HP"], number(c, "currentHP")?, Kind::I32, 1, 999);
        if h > 0 {
            b.ranged(&["Party", who, "MP"], number(c, "currentMP")?, Kind::I32, 0, 99);
        }
        for (i, at) in numbers(d, c, "weaponEXP", 8)?.into_iter().enumerate() {
            b.ranged(&["Weapons", WEAPONS[i], who], at, Kind::I32, 0, (int(forged[i]) * 100).max(int(at)));
        }
        if h > 0 {
            for (i, at) in numbers(d, c, "magicEXP", 8)?.into_iter().enumerate() {
                // Shade only works with Popoi and Lumina only with Primm.
                if int(spirits[i]) == 0 || (h, SPIRITS[i]) == (1, "Shade") || (h, SPIRITS[i]) == (2, "Lumina") {
                    continue;
                }
                b.ranged(&["Magic", SPIRITS[i], who], at, Kind::I32, 0, int(at).max(800));
            }
        }
    }
    Some(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn sized(kind: u8, v: &[u8]) -> Vec<u8> {
        [&(v.len() as u32).to_le_bytes()[..], &[1, 0, kind, 0], v].concat()
    }

    fn rec(name: &str, kind: u8, v: &[u8]) -> Vec<u8> {
        [&(name.len() as u32).to_le_bytes()[..], name.as_bytes(), &sized(kind, v)].concat()
    }

    fn int(name: &str, n: i32) -> Vec<u8> {
        rec(name, 0, &n.to_le_bytes())
    }

    /// A list of values, or a group of records.
    fn many(items: &[Vec<u8>]) -> Vec<u8> {
        [&(items.len() as u32).to_le_bytes()[..], &items.concat()].concat()
    }

    fn ints(name: &str, v: &[i32]) -> Vec<u8> {
        rec(name, 3, &many(&v.iter().map(|n| sized(0, &n.to_le_bytes())).collect::<Vec<_>>()))
    }

    fn sample() -> Vec<u8> {
        let hero = sized(
            2,
            &many(&[ints("magicEXP", &[100; 8]), ints("weaponEXP", &[250; 8]), int("nextEXP", 5000), int("EXP", 4000), int("currentMP", 10), int("currentHP", 200), int("level", 12)]),
        );
        let joined: Vec<Vec<u8>> = [1u8, 1, 0].iter().map(|j| sized(0, &[*j])).collect();
        let player = many(&[
            rec("isJoinParty", 3, &many(&joined)),
            ints("magicPower", &[1, 1, 1, 0, 0, 0, 1, 1]),
            ints("weaponLevel", &[3; 8]),
            ints("Items", &[1, 2, 0, 0, 6, 0, 1, 0, 0, 0, 1, 0]),
            rec("Characters", 3, &many(&[hero.clone(), hero.clone(), hero])),
            int("money", 300),
        ]);
        let mut d = b"MRDA\x01\0\0\0\x02\0\0\0".to_vec();
        d.extend(rec("TScriptData", 0, &many(&[int("StoryId", 3)])));
        d.extend(rec("TPlayerSaveData", 0, &player));
        d
    }

    #[test]
    fn values_are_read_and_set() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        for (p, n) in [("/Game/Money", 9_999_999), ("/Items/Candy", 4), ("/Party/Randi/Experience", 5000), ("/Weapons/Sword/Primm", 300), ("/Magic/Gnome/Primm", 800)] {
            doc.set(p, Value::from(n)).unwrap();
        }
        assert!(doc.set("/Items/Chocolate", Value::from(5)).is_err());
        assert!(doc.set("/Weapons/Sword/Randi", Value::from(400)).is_err(), "a skill stops at the weapon's level");
        assert_eq!(doc.range("/Items/Medical Herb").map(|r| r.1), Some(Value::from(6)), "more than usual is kept");
        for p in ["/Party/Popoi", "/Magic/Sylphid", "/Magic/Shade", "/Party/Randi/MP"] {
            assert!(doc.view.pointer(p).is_none(), "{p}");
        }
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(*parse(&out).unwrap().view, *doc.view);
    }

    #[test]
    fn broken_files_are_refused() {
        let d = sample();
        for n in 0..d.len() {
            assert!(parse(&d[..n]).is_err());
        }
        assert!(parse(b"MRDA").is_err());
    }

    #[test]
    fn public_sample_if_given() {
        let Ok(path) = std::env::var("SOM2018_SAMPLE") else { return };
        let d = std::fs::read(path).unwrap();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let all: Vec<String> = doc.editable.iter().map(|(p, _)| p.to_string()).collect();
        for p in &all {
            let most = doc.range(p).unwrap().1;
            doc.set(p, most).unwrap();
        }
        let out = doc.to_bytes().unwrap();
        assert_eq!(*parse(&out).unwrap().view, *doc.view);
        if let Ok(to) = std::env::var("SOM2018_OUT") {
            std::fs::write(to, out).unwrap();
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
