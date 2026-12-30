//! Demon's Souls on PlayStation 5: a decrypted `USR-DATA`. A header of 16 bytes (7, a checksum, the
//! length of the rest, 1), then records: the FNV-1a hash of a field's name, a type and the value.
//!
//! The layout follows des-save-editor by jsribeiro (MIT; see THIRD_PARTY_NOTICES.md).

use std::collections::HashMap;

use super::borderlands::pb::varint;
use super::bytes::{size_at, u32_at};
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Demon's Souls (PS5) save";

const HEAD: usize = 16;
const U32: u8 = 8;
const BOOL: u8 = 12;
const ATTRIBUTES: [(&str, &str); 8] = [
    ("Vitality", "VITALITY"),
    ("Intelligence", "INTELLIGENCE"),
    ("Endurance", "ENDURANCE"),
    ("Strength", "STRENGTH"),
    ("Dexterity", "DEXTERITY"),
    ("Magic", "MAGIC"),
    ("Faith", "FAITH"),
    ("Luck", "LUCK"),
];

fn hash(d: &[u8]) -> u32 {
    d.iter().fold(0x811C_9DC5, |h, b| (h ^ u32::from(*b)).wrapping_mul(0x0100_0193))
}

/// Where the value of every field is, with its type, by the hash of its name.
fn records(d: &[u8]) -> Option<HashMap<u32, (u8, usize)>> {
    let (mut out, mut at) = (HashMap::new(), HEAD);
    while at < d.len() {
        let (key, kind) = (u32_at(d, at)?, *d.get(at + 4)?);
        at += 5;
        let mut start = at;
        let size = match kind {
            2 | 6 | BOOL => 1,
            3 | 7 => 2,
            4 | U32 | 10 => 4,
            5 | 9 | 11 => 8,
            15 => 16,
            13 | 14 => usize::try_from(varint(d, &mut start)?).ok()?,
            _ => return None,
        };
        at = start.checked_add(size).filter(|end| *end <= d.len())?;
        out.entry(key).or_insert((kind, start));
    }
    Some(out)
}

fn place(fields: &HashMap<u32, (u8, usize)>, name: &str, kind: u8) -> Option<usize> {
    fields.get(&hash(name.as_bytes())).filter(|x| x.0 == kind).map(|x| x.1)
}

/// The sum of the attributes, and where the save keeps it.
fn total(d: &[u8]) -> Option<(u32, usize)> {
    let fields = records(d)?;
    let sum = ATTRIBUTES.iter().map(|(_, name)| u32_at(d, place(&fields, &format!("PLAYER_BASE{name}"), U32)?)).sum::<Option<u32>>()?;
    Some((sum, place(&fields, "PLAYER_TOTALADDPARAM", U32)?))
}

/// The game works out the soul level from the sum of the attributes, which goes along with them.
fn fix(d: &mut Vec<u8>, before: &[u8]) {
    if let Some((sum, at)) = total(d).filter(|_| total(before).is_some_and(|(sum, at)| u32_at(before, at) == Some(sum))) {
        d[at..at + 4].copy_from_slice(&sum.to_le_bytes());
    }
    let sum = hash(&d[HEAD..]);
    d[4..8].copy_from_slice(&sum.to_le_bytes());
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if u32_at(d, 0)? != 7 || size_at(d, 8)? != d.len().checked_sub(HEAD)? || u32_at(d, 12)? != 1 || u32_at(d, 4)? != hash(&d[HEAD..]) {
        return None;
    }
    let fields = records(d)?;
    let souls = place(&fields, "PLAYER_SOULS", U32)?;
    let mut b = Builder::new(d);
    b.ranged(&["Character", "Souls"], souls, Kind::U32, 0, u32::MAX.into());
    if let Some(at) = place(&fields, "PLAYER_CUMULATIVESOULS", U32) {
        b.ranged(&["Character", "Souls ever gained"], at, Kind::U32, 0, u32::MAX.into());
    }
    if let Some(at) = place(&fields, "PLAYER_ARCHETYPE", U32) {
        let classes = ["Soldier", "Knight", "Hunter", "Priest", "Magician", "Wanderer", "Barbarian", "Thief", "Temple Knight", "Royalty"];
        b.named(&["Character", "Class"], at, Kind::U32, &classes);
    }
    if let Some(at) = place(&fields, "CLEARCOUNT", U32) {
        b.ranged(&["Character", "Playthroughs finished"], at, Kind::U32, 0, u32::MAX.into());
    }
    for (label, name) in ATTRIBUTES {
        let Some(at) = place(&fields, &format!("PLAYER_BASE{name}"), U32) else { continue };
        b.ranged(&["Attributes", label], at, Kind::U32, 1, 99);
        // The attribute with what the equipment adds.
        if let Some(now) = place(&fields, &format!("PLAYER_CURRENT{name}"), U32) {
            let less = i64::from(u32_at(d, at)?) - i64::from(u32_at(d, now)?);
            b.mirror_less(&["Attributes", label], now, less);
        }
    }
    for (label, name) in [("HP", "HP"), ("MP", "MP"), ("Stamina", "SP")] {
        let [now, most] = ["PLAYER_CURRENT", "PLAYER_CURRENTMAX"].map(|n| place(&fields, &format!("{n}{name}"), U32));
        if let (Some(at), Some(max)) = (now, most.and_then(|at| u32_at(d, at))) {
            b.ranged(&["Health", label], at, Kind::U32, 0, max.into());
        }
    }
    Some(b.finish(KIND, Checksum::Against(fix)).with_note(tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn save() -> Vec<u8> {
        let mut rest = vec![];
        let mut add = |name: &str, kind: u8, value: &[u8]| {
            rest.extend(hash(name.as_bytes()).to_le_bytes());
            rest.push(kind);
            rest.extend(value);
        };
        add("PLAYER_NAME", 13, b"\x06Player");
        add("PLAYER_SOULS", U32, &4450u32.to_le_bytes());
        add("PLAYER_ARCHETYPE", U32, &1u32.to_le_bytes());
        for (_, name) in ATTRIBUTES {
            add(&format!("PLAYER_BASE{name}"), U32, &10u32.to_le_bytes());
            add(&format!("PLAYER_CURRENT{name}"), U32, &12u32.to_le_bytes());
        }
        add("PLAYER_TOTALADDPARAM", U32, &80u32.to_le_bytes());
        let head = [7, hash(&rest), rest.len() as u32, 1].map(u32::to_le_bytes);
        [head.concat(), rest].concat()
    }

    #[test]
    fn changes_the_character() {
        assert_eq!(hash(b"PLAYER_SOULS"), 0x76FD_62AF);
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Character"], json!({"Souls": 4450, "Class": "Knight"}));
        doc.set("/Character/Souls", json!(99_999)).unwrap();
        doc.set("/Attributes/Luck", json!(50)).unwrap();
        let out = doc.to_bytes().unwrap();
        let again = parse(&out).unwrap();
        assert_eq!((&again.view["Character"]["Souls"], &again.view["Attributes"]["Luck"]), (&json!(99_999), &json!(50)));
        let fields = records(&out).unwrap();
        let number = |name| u32_at(&out, place(&fields, name, U32).unwrap()).unwrap();
        assert_eq!((number("PLAYER_CURRENTLUCK"), number("PLAYER_TOTALADDPARAM")), (52, 120));
    }

    #[test]
    fn leaves_other_files_alone() {
        let mut d = save();
        d[4] ^= 1;
        assert!(parse(&d).is_none());
        assert!(parse(&[]).is_none() && parse(&[7; 40]).is_none());
    }
}
