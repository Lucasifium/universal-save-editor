//! Saves in which every value stands behind its own name, so that a value can be found by it.
//!
//! - Recompile: a length byte, the name, then one byte for a tick or four for a number.
//! - Itorah: a length, the name, a length and a .NET message that holds the one value.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const RECOMPILE: &str = "Recompile save";
pub const ITORAH: &str = "Itorah save";

/// The label, the game's own name, and the highest number (0 for a tick).
const RECOMPILE_VALUES: [(&str, &str, &str, i64); 16] = [
    ("Player", "Bits", "bitsCollected", OPEN),
    ("Player", "Jumps in the air", "jumpCount", 999),
    ("Player", "Dashes in the air", "dashCount", 999),
    ("Abilities", "Air jump", "airJump", 0),
    ("Abilities", "Dash", "dash", 0),
    ("Abilities", "Glide", "glide", 0),
    ("Abilities", "Fly", "fly", 0),
    ("Abilities", "Slow time", "slo", 0),
    ("Abilities", "Bond", "bond", 0),
    ("Abilities", "Block", "block", 0),
    ("Abilities", "Respawn", "respawn", 0),
    ("Abilities", "Recompile", "recompile", 0),
    ("Weapons", "Rifle", "rifle", 0),
    ("Weapons", "Shotgun", "shotgun", 0),
    ("Weapons", "Grenade", "grenade", 0),
    ("Weapons", "Megabeam", "megabeam", 0),
];

const ITORAH_VALUES: [(&str, &str, Kind, i64); 7] = [
    ("Life", "CurrentLifePoints", Kind::F32Int, 999),
    ("Most life", "MaximumLifePoints", Kind::F32Int, 999),
    ("Stamina", "CurrentStamina", Kind::F32Int, 999),
    ("Most stamina", "MaximumStamina", Kind::F32Int, 999),
    ("Life restored by a heal", "CurrentHealAmount", Kind::F32Int, 999),
    ("Heals left", "CurrentHealCharges", Kind::I32, OPEN),
    ("Most heals", "MaximumHealCharges", Kind::I32, OPEN),
];

/// Where the value behind this name starts: the only place the name is at.
fn only(d: &[u8], name: &[u8]) -> Option<usize> {
    let mut all = memchr::memmem::find_iter(d, name);
    let at = all.next()? + name.len();
    all.next().is_none().then_some(at)
}

fn recompile_looks(d: &[u8]) -> bool {
    d.starts_with(b"\x02\0\0\0\x18\x0EshowFpsCounter")
}

fn itorah_looks(d: &[u8]) -> bool {
    d.get(4..6) == Some(&[0xFF, 1]) && memchr::memmem::find(&d[..d.len().min(4096)], b"\x11\0\0\0CurrentLifePoints7\0\0\0").is_some()
}

pub fn looks(d: &[u8]) -> bool {
    recompile_looks(d) || itorah_looks(d)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let recompile = recompile_looks(d);
    let b = if recompile { read_recompile(d) } else { read_itorah(d) };
    if b.is_empty() {
        return Err(problem!(Missing, "the values were not found").into());
    }
    let kind = if recompile { RECOMPILE } else { ITORAH };
    Ok(b.finish(kind, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

fn read_recompile(d: &[u8]) -> Builder<'_> {
    let mut b = Builder::new(d);
    for (group, label, name, most) in RECOMPILE_VALUES {
        let Some(at) = only(d, &[&[name.len() as u8], name.as_bytes()].concat()) else { continue };
        if most > 0 {
            b.ranged(&[group, label], at, Kind::I32, 0, most);
        } else if matches!(d.get(at), Some(0 | 1)) {
            b.tick(&[group, label], at, Kind::U8, 0);
        }
    }
    b
}

/// What the game calls its money in the list of items.
const MONEY: &[u8] = b"d67c9ac2-5622-4e80-9c57-1dc281e09277";

/// The start of a .NET message and, in one that holds a single number, what is in front of it.
const NET: &[u8] = b"\0\x01\0\0\0\xFF\xFF\xFF\xFF\x01\0\0\0\0\0\0\0";

fn read_itorah(d: &[u8]) -> Builder<'_> {
    let mut b = Builder::new(d);
    let long = |n: usize| (n as u32).to_le_bytes();
    for (label, name, kind, most) in ITORAH_VALUES {
        let (of, code) = if kind == Kind::I32 { ("System.Int32", 8) } else { ("System.Single", 11) };
        let inside = [NET, b"\x04\x01\0\0\0", &[of.len() as u8], of.as_bytes(), b"\x01\0\0\0\x07m_value\0", &[code]].concat();
        let front = [&long(name.len()), name.as_bytes(), &long(inside.len() + 5), &inside].concat();
        if let Some(at) = only(d, &front).filter(|at| d.get(at + 4) == Some(&11)) {
            b.ranged(&["Player", label], at, kind, 0, most);
        }
    }
    // Two lists side by side say what is carried and how many. The amounts are numbers of 32 bits.
    let list = |name: &str, of: u8| {
        let at = only(d, &[&long(name.len())[..], name.as_bytes()].concat())? + 4;
        d.get(at..)?.strip_prefix(NET)?.starts_with(&[of]).then_some(at + NET.len() + 1)
    };
    if let (Some(ids), Some(amounts)) = (list("ItemGuids", 0x11), list("ItemAmounts", 0x0F)) {
        let count = |at: usize| super::spans::u32_at(d, at + 4);
        let money = d.get(ids + 8 + 6..).is_some_and(|x| x.starts_with(MONEY));
        if money && count(ids) == count(amounts) && d.get(amounts + 8) == Some(&8) {
            b.ranged(&["Player", "Money"], amounts + 9, Kind::I32, 0, OPEN);
        }
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn edits_recompile() {
        let mut d = b"\x02\0\0\0\x18\x0EshowFpsCounter\0\x07airJump\0\x04dash\x01\x09dashCount\x02\0\0\0\x0DbitsCollected".to_vec();
        d.extend(300i32.to_le_bytes());
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view, json!({"Player": {"Bits": 300, "Dashes in the air": 2}, "Abilities": {"Air jump": false, "Dash": true}}));
        t.set("/Player/Bits", json!(999)).unwrap();
        t.set("/Abilities/Air jump", json!(true)).unwrap();
        assert!(t.set("/Player/Dashes in the air", json!(1000)).is_err());
        let new = t.to_bytes().unwrap();
        let end = d.len() - 4;
        assert_eq!(new[end..], 999i32.to_le_bytes());
        assert_eq!(parse(&new).unwrap().view["Abilities"]["Air jump"], true);
        assert_eq!(new.len(), d.len());
    }

    fn record(name: &str, body: &[u8]) -> Vec<u8> {
        let body = [NET, body, &[11]].concat();
        [&(name.len() as u32).to_le_bytes(), name.as_bytes(), &(body.len() as u32).to_le_bytes(), &body].concat()
    }

    #[test]
    fn edits_itorah() {
        let single = |v: f32| [&b"\x04\x01\0\0\0\x0DSystem.Single\x01\0\0\0\x07m_value\0\x0B"[..], &v.to_le_bytes()].concat();
        let ids = [b"\x11\x01\0\0\0\x01\0\0\0\x06\x02\0\0\0$", MONEY].concat();
        let amounts = [&b"\x0F\x01\0\0\0\x01\0\0\0\x08"[..], &40_000i32.to_le_bytes()].concat();
        let d = [
            b"\x20\0\0\0\xFF\x01".to_vec(),
            record("CurrentLifePoints", &single(70.0)),
            record("ItemGuids", &ids),
            record("ItemAmounts", &amounts),
            record("EquippedItemGuids", b"\x11"),
        ]
        .concat();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view, json!({"Player": {"Life": 70, "Money": 40000}}));
        t.set("/Player/Life", json!(120)).unwrap();
        t.set("/Player/Money", json!(5)).unwrap();
        let new = t.to_bytes().unwrap();
        assert_eq!(parse(&new).unwrap().view, json!({"Player": {"Life": 120, "Money": 5}}));
        assert_eq!(new.len(), d.len());
    }
}
