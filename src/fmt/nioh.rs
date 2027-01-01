//! Nioh: Complete Edition (`SAVEDATA.BIN`, 2,042,960 bytes once `katana` has decrypted it and
//! taken off the 0x148-byte header).
//!
//! Offsets, item names and the game's own stack limits follow lousuan's Nioh-Save-Editor (MIT).
//! Seven bytes tell the game which hashes to check when it loads the save; they are cleared
//! in a changed save, as that editor does.

use super::bytes::{le16, le32, le32_or_0, le64};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::collections::HashMap;

pub const KIND: &str = "Nioh save";

const HEADER: usize = 0x148;
const LEN: usize = 0x1F_2D98 - HEADER;
const AMRITA: usize = 0x160 - HEADER;
const GOLD: usize = 0x168 - HEADER;
const LEVEL: usize = 0xA_E71C - HEADER;
const ATTRS: usize = 0xA_E720 - HEADER;
/// The limits the game itself puts on gold and amrita.
const MAX_GOLD: i64 = 9_999_999_999;
const MAX_AMRITA: i64 = 9_999_999_999_999;
/// The highest level a piece of gear can have, and the most of an item in the storehouse.
const MAX_GEAR: i64 = 320;
const MAX_STORED: i64 = 9_999;
const CHECKED: [usize; 7] = [0x16_938D, 0x16_934C, 0x16_9390, 0x16_93B4, 0x16_93BF, 0x17_CE54, 0x1D_E8DC];
const ATTR_NAMES: [&str; 8] = ["Body", "Heart", "Stamina", "Strength", "Skill", "Dexterity", "Magic", "Spirit"];

/// The item lists: where, how many slots, how long each is, and whether it is the storehouse.
const LISTS: [(usize, usize, usize, bool); 4] = [(0x368, 700, 208, false), (0x2_3C28, 400, 200, false), (0x4_10E8, 2000, 200, true), (0x17_CE58, 2000, 200, true)];

struct Item {
    name: &'static str,
    kind: u8,
    cap: i64,
}

fn items() -> HashMap<u32, Item> {
    crate::packed_text!("fmt/data/nioh-items.txt")
        .lines()
        .filter_map(|l| {
            let mut c = l.split('\t');
            let id = u32::from_str_radix(c.next()?, 16).ok()?;
            Some((id, Item { name: c.next()?, kind: c.next()?.parse().ok()?, cap: c.next()?.parse().ok()? }))
        })
        .collect()
}

/// How many more of an item can be carried: titles and clan bonuses raise the limit of the
/// elixir, the ammunition and Sacred Water.
fn bonus(d: &[u8], id: u32) -> i64 {
    let at = match id {
        0x05E7 | 0xD58D => 0,
        0x4784 | 0x9C9C => 1,
        0xBD77 | 0x5A62 => 2,
        0x03E8 | 0x6BD5 => 3,
        0x9FC0 | 0xF71A => 4,
        0xAFD0 => 5,
        _ => return 0,
    };
    i64::from(le32(d, 0xA_E5A4 + 0x158 - HEADER + 4 * at).min(99))
}

fn no_checks(d: &mut Vec<u8>) {
    for at in CHECKED {
        d[at - HEADER] = 0;
    }
}

fn gear_group(kind: u8) -> Option<&'static str> {
    Some(match kind {
        9..=15 => "Weapons",
        18..=20 => "Ranged weapons",
        23..=27 => "Armour",
        28 => "Accessories",
        _ => return None,
    })
}

fn stack_group(kind: u8, stored: bool) -> Option<&'static str> {
    Some(match (kind, stored) {
        (33, _) => "Materials",
        (3, _) => "Key items",
        (1, false) => "Consumables",
        (4..=6, false) => "Ammunition",
        (1 | 4..=6, true) => "Storehouse",
        _ => return None,
    })
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == LEN
        && (1..=750).contains(&le32(d, LEVEL))
        && (0..8).all(|i| (1..=999).contains(&le32(d, ATTRS + 4 * i)))
        && CHECKED.iter().all(|at| d[at - HEADER] < 2)
        && le64(d, GOLD) <= MAX_AMRITA as u64
        && le64(d, AMRITA) <= MAX_AMRITA as u64
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Nioh save").into());
    }
    let mut b = Builder::new(d);
    for (name, at, most) in [("Gold", GOLD, MAX_GOLD), ("Amrita", AMRITA, MAX_AMRITA)] {
        b.ranged(&["Character", name], at, Kind::U64, 0, most);
    }
    b.info(&["Character", "Level"], le32(d, LEVEL));
    for (i, name) in ATTR_NAMES.iter().enumerate() {
        b.info(&["Attributes", name], le32(d, ATTRS + 4 * i));
    }
    let known = items();
    let mut seen: HashMap<(&str, &str), usize> = HashMap::new();
    for (from, slots, size, stored) in LISTS {
        for o in (0..slots).map(|s| from - HEADER + s * size) {
            let id = le32_or_0(d, o);
            let Some(item) = known.get(&id).filter(|_| id != 0 && id == le32_or_0(d, o + 4)) else { continue };
            let (count, level) = (i64::from(le16(d, o + 8)), i64::from(le16(d, o + 10)));
            let mut label = |group| {
                let n = seen.entry((group, item.name)).or_default();
                *n += 1;
                if *n > 1 { format!("{} ({n})", item.name) } else { item.name.to_string() }
            };
            if let Some(group) = gear_group(item.kind) {
                if count == 1 && level > 0 {
                    let path = ["Gear", group, &label(group), "Level"];
                    if level <= MAX_GEAR {
                        b.ranged(&path, o + 10, Kind::U16, 1, MAX_GEAR);
                    } else {
                        b.info(&path, level);
                    }
                }
            } else if let Some(group) = stack_group(item.kind, stored).filter(|_| level == 0 && le32(d, o + 12) == 0) {
                let path = ["Items", group, &label(group)];
                let most = if stored { MAX_STORED } else { item.cap + bonus(d, id) };
                if item.kind != 3 && item.cap > 0 && (1..=most).contains(&count) {
                    b.ranged(&path, o + 8, Kind::U16, 1, most);
                } else {
                    b.info(&path, count);
                }
            }
        }
    }
    Ok(b.finish(KIND, Checksum::Custom(no_checks)).with_note(crate::i18n::tx("Close the game first. The save is decrypted and encrypted again for you.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0u8; LEN];
        d[LEVEL] = 20;
        for i in 0..8 {
            d[ATTRS + 4 * i] = 8;
        }
        d[GOLD..GOLD + 2].copy_from_slice(&[0x88, 0x13]);
        for at in CHECKED {
            d[at - HEADER] = 1;
        }
        let mut put = |list: usize, slot: usize, id: u16, count: u16, level: u16| {
            let o = LISTS[list].0 - HEADER + slot * LISTS[list].2;
            for at in [o, o + 4] {
                d[at..at + 2].copy_from_slice(&id.to_le_bytes());
            }
            d[o + 8..o + 10].copy_from_slice(&count.to_le_bytes());
            d[o + 10..o + 12].copy_from_slice(&level.to_le_bytes());
        };
        put(0, 0, 0x05E7, 5, 0);
        put(1, 0, 0x4737, 169, 0);
        put(1, 1, 0xA918, 1, 0);
        put(2, 3, 0x11F8, 131, 0);
        let sword = items().into_iter().filter(|(_, i)| i.kind == 9).map(|(id, _)| id).min().unwrap();
        put(0, 1, sword as u16, 1, 150);
        put(0, 2, sword as u16, 1, 90);
        d[0xA_E5A4 + 0x158 - HEADER] = 3;
        d
    }

    #[test]
    fn money_items_and_gear_open_and_save() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Character"]["Gold"], 5000);
        assert_eq!(doc.view["Items"]["Consumables"]["Elixir"], 5);
        assert_eq!(doc.view["Items"]["Storehouse"]["Stone"], 131);
        assert_eq!(doc.view["Gear"]["Weapons"].as_object().unwrap().len(), 2);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/Items/Consumables/Elixir", 12.into()).is_err());
        assert!(!doc.editable.contains_key("/Items/Key items/Flint"));
        doc.set("/Items/Consumables/Elixir", 11.into()).unwrap();
        doc.set("/Items/Materials/Highest Quality Wood", 9_999.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(CHECKED.iter().all(|at| out[at - HEADER] == 0));
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &sample(), 30);
    }
}
