//! Risen 3, ELEX and ELEX II saves (`*.save`): the sections of Risen 2, newer and nested, with
//! every name kept as its hash. The hero has a section of talents, which a body taken over for a
//! while has as well. The bag is the last one in front of it, in ELEX II the first one behind it.
//! A stack in a bag is `GEC2` and its name, without the name in front that other sections have.

use super::bytes::{u16_at, u32_at};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const RISEN3: &str = "Risen 3 save";
pub const ELEX: &str = "ELEX save";
pub const ELEX2: &str = "ELEX II save";

const GOLD: [u8; 16] = [0x0B, 0x59, 0x55, 0xB4, 0x88, 0xD3, 0x7C, 0x48, 0xBA, 0xF5, 0xBE, 0xA5, 0x0A, 0x14, 0x92, 0xC9];
const BAG: u32 = 0x6AFE_E755;
const TALENTS: u32 = 0x4254_3946;
const STACK: u32 = 0x2590_F0E9;
const TEMPLATE: u32 = 0xCAD5_B895;
/// Only keeps a number inside its field: the games have no such limit.
const MOST: i64 = 999_999_999;
/// The hash of the text in front of an attribute's name, and in front of the other values'.
const ATTRIBUTE: u32 = 0x4FB6_7C94;
const VALUE: u32 = 0x130A_282F;
/// The names of three values of Risen 3 as they are in the save.
const DEXTERITY: u32 = 0xECE2_3B17;
const HEALTH: u32 = 0xA8FB_7085;
const MOST_HEALTH: u32 = 0x4A2D_0E9F;
/// A section's head: its name, `GEC2`, its name again, a version, the size and one more number.
const HEAD: usize = 18;

/// The engine's hash of a name, going on from what stands in front of it.
const fn hash(before: u32, name: &str) -> u32 {
    let (b, mut h, mut i) = (name.as_bytes(), before, 0);
    while i < b.len() {
        h = h.wrapping_mul(33).wrapping_add(b[i] as u32);
        i += 1;
    }
    h
}

/// The start of a section, up to its version.
fn heading(name: u32) -> [u8; 12] {
    let n = name.to_le_bytes();
    let mut h = *b"\0\0\0\0GEC2\0\0\0\0";
    h[..4].copy_from_slice(&n);
    h[8..].copy_from_slice(&n);
    h
}

/// The version of the section at `at` and where what it holds ends, when it repeats its name inside.
fn section(d: &[u8], at: usize, name: u32) -> Option<(u16, usize)> {
    (d.get(at..at + 12)? == heading(name)).then_some(())?;
    let end = (at + HEAD).checked_add(u32_at(d, at + 14)? as usize)?;
    (u32_at(d, at + 22)? == name && end <= d.len()).then_some((u16_at(d, at + 12)?, end))
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 256 && d.starts_with(b"GAR5") && d[8..16] == *b"GSG3GEC2"
}

/// Where the hero's coins are counted, if there is exactly one stack of them.
fn gold(d: &[u8], from: usize, end: usize) -> Option<usize> {
    let mut found = None;
    let head = [&b"GEC2"[..], &STACK.to_le_bytes()].concat();
    for at in memchr::memmem::find_iter(&d[from..end], &head).map(|at| from + at) {
        // The amount comes first in the stack's own section, the item last.
        let size = u32_at(d, at + 24)? as usize;
        (u32_at(d, at + 18)? == STACK && size <= 64).then_some(())?;
        let (amount, item) = (at + 28, at + 28 + size);
        (u32_at(d, item)? == TEMPLATE).then_some(())?;
        if d.get(item + 10..item + 26)? == GOLD && found.replace(amount).is_some() {
            return None;
        }
    }
    found
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = || "This save is laid out in a way this editor does not know.".to_string();
    if !looks(d) {
        return Err(bad());
    }
    let head = heading(TALENTS);
    let mut heroes: Vec<usize> = memchr::memmem::find_iter(d, &head[..]).collect();
    if heroes.len() > 1 {
        heroes.retain(|&at| memchr::memmem::find(&d[at.saturating_sub(256)..at], b"\x06\0Player\x01").is_some());
    }
    let [hero] = heroes[..] else { return Err(bad()) };
    let (_, end) = section(d, hero, TALENTS).ok_or_else(bad)?;
    let bag = memchr::memmem::rfind(&d[..hero], &heading(BAG)).ok_or_else(bad)?;
    let (version, bag_end) = section(d, bag, BAG).ok_or_else(bad)?;
    let kind = match version {
        4 => RISEN3,
        5 => ELEX,
        6 => ELEX2,
        _ => return Err(bad()),
    };
    // A count, then for each value its name, what it is without its bonus, and the bonus.
    let list = hero + HEAD + 14;
    let count = u32_at(d, list).ok_or_else(bad)? as usize;
    let rows = list + 4;
    if count > 1024 || rows + count * 12 > end {
        return Err(bad());
    }
    let place = |id: u32| (0..count).map(|i| rows + i * 12).find(|&at| u32_at(d, at) == Some(id)).map(|at| at + 4);

    let attributes: &[(&str, &str)] = match kind {
        RISEN3 => &[
            ("Melee", "Melee"), ("Ranged", "Ranged weapons"), ("Influence", "Influence"), ("Toughness", "Toughness"),
            ("Deceit", "Cunning"), ("Magic", "Magic"), ("Spirit", "Spirit"),
        ],
        _ => &[("Strength", "Strength"), ("Toughness", "Constitution"), ("Dexterity", "Dexterity"), ("Intelligence", "Intelligence"), ("Cunning", "Cunning")],
    };
    let values: &[(&str, &str, i64)] = match kind {
        RISEN3 => &[("Glory", "Glory", MOST), ("Soul", "Soul", 100)],
        _ => &[
            ("XP", "Experience", MOST), ("AttributePoints", "Attribute points", MOST), ("LearnPoints", "Learning points", MOST), ("Soul", "Cold", 100),
        ],
    };
    // ELEX II writes the hero's bag behind the talents; the one in front is another body's.
    let carried = match kind {
        ELEX2 => memchr::memmem::find(&d[end..(end + 1024).min(d.len())], &heading(BAG)).and_then(|at| Some((end + at, section(d, end + at, BAG)?.1))),
        _ => Some((bag, bag_end)),
    };
    let mut b = Builder::new(d);
    if let Some(at) = carried.and_then(|(bag, bag_end)| gold(d, bag + HEAD, bag_end)) {
        b.ranged(&["Hero", if kind == RISEN3 { "Gold" } else { "Elexit" }], at, Kind::I32, 1, MOST);
    }
    for &(name, label, most) in values {
        b.ranged(&["Hero", label], place(hash(VALUE, name)).ok_or_else(bad)?, Kind::I32, 0, most);
    }
    for (name, label) in attributes {
        b.ranged(&["Attributes", label], place(hash(ATTRIBUTE, name)).ok_or_else(bad)?, Kind::I32, 0, MOST);
    }
    if kind == RISEN3 {
        // Two more places, known from the PlayStation 3 cheat codes in apollo-patches.
        if let Some(at) = place(DEXTERITY) {
            b.ranged(&["Attributes", "Dexterity"], at, Kind::I32, 0, MOST);
        }
        if let (Some(at), Some(most)) = (place(HEALTH), place(MOST_HEALTH).and_then(|at| u32_at(d, at)?.checked_add(u32_at(d, at + 4)?))) {
            b.ranged(&["Hero", "Health"], at, Kind::I32, 1, i64::from(most));
            b.info(&["Hero", "Maximum health"], most);
        }
    }
    Ok(b.finish(kind, Checksum::None))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn nested(name: u32, version: u16, body: &[u8]) -> Vec<u8> {
        let (v, n) = (version.to_le_bytes(), body.len() as u32);
        [&heading(name)[..], &v, &(n + 14).to_le_bytes(), &1u32.to_le_bytes()[..], &name.to_le_bytes(), &v, &n.to_le_bytes(), body].concat()
    }

    fn stack(amount: i32, item: &[u8; 16]) -> Vec<u8> {
        let own = [&amount.to_le_bytes()[..], &[0xFF; 4], &[0; 24]].concat();
        let template = [&TEMPLATE.to_le_bytes()[..], &[3, 0], &20u32.to_le_bytes(), item, &[0; 4]].concat();
        let body = [&STACK.to_le_bytes()[..], &[5, 0], &(own.len() as u32).to_le_bytes(), &own, &template].concat();
        [&[0; 4][..], b"GEC2", &STACK.to_le_bytes(), &[5, 0], &(body.len() as u32).to_le_bytes(), &2u32.to_le_bytes(), &body].concat()
    }

    pub fn sample(version: u16) -> Vec<u8> {
        let mut d = b"GAR5\0\0\0\0GSG3GEC2".to_vec();
        d.resize(300, 0);
        let bag = nested(BAG, version, &[&[0; 24][..], &2u32.to_le_bytes(), &stack(1, &[7; 16]), &stack(500, &GOLD)].concat());
        // ELEX II has the hero's bag behind the talents and an empty one in front of them.
        d.extend(if version == 6 { nested(BAG, version, &[0; 28]) } else { bag.clone() });
        let names = |before, list: &[&str]| list.iter().map(|n| hash(before, n)).collect::<Vec<_>>();
        let ids = [
            vec![1],
            names(ATTRIBUTE, &["Melee", "Ranged", "Influence", "Toughness", "Deceit", "Magic", "Spirit", "Strength", "Dexterity", "Intelligence", "Cunning"]),
            names(VALUE, &["Glory", "Soul", "XP", "AttributePoints", "LearnPoints"]),
        ]
        .concat();
        let rows: Vec<u8> = ids.iter().enumerate().flat_map(|(i, id)| [id.to_le_bytes(), (i as i32 * 3).to_le_bytes(), [0; 4]].concat()).collect();
        d.extend(nested(TALENTS, 10, &[&(ids.len() as u32).to_le_bytes(), &rows[..], &[0; 40]].concat()));
        if version == 6 {
            d.extend(bag);
        }
        d.extend([0; 60]);
        d
    }

    #[test]
    fn reads_each_game() {
        let t = parse(&sample(4)).unwrap();
        assert_eq!((t.kind_name.as_str(), &t.view["Hero"]), (RISEN3, &serde_json::json!({"Gold": 500, "Glory": 36, "Soul": 39})));
        assert_eq!(t.view["Attributes"]["Spirit"], 21);
        let t = parse(&sample(5)).unwrap();
        assert_eq!((t.kind_name.as_str(), &t.view["Hero"]["Elexit"], &t.view["Hero"]["Cold"]), (ELEX, &500.into(), &39.into()));
        assert_eq!(t.view["Attributes"]["Constitution"], 12);
        let t = parse(&sample(6)).unwrap();
        assert_eq!((t.kind_name.as_str(), &t.view["Hero"]["Elexit"]), (ELEX2, &500.into()));
        assert!(parse(&sample(7)).is_err());
        // A second body with talents of its own: the hero is the one with the name.
        let (one, head) = (sample(4), heading(TALENTS));
        let at = memchr::memmem::find(&one, &head).unwrap();
        let two = [&one[..at], b"\x06\0Player\x01\0", &one[at..], &one[at..]].concat();
        assert_eq!(parse(&two).unwrap().view, parse(&one).unwrap().view);
        assert!(parse(&[&one[..], &one[at..]].concat()).is_err());
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = sample(5);
        for end in 0..d.len() - 60 {
            assert!(parse(&d[..end]).is_err());
        }
        for at in 0..d.len() {
            let mut d = d.clone();
            d[at] ^= 0xFF;
            let _ = parse(&d);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        for version in [4, 5, 6] {
            crate::edit_fuzz::edits_hold("sample", &sample(version), 30);
        }
    }
}
