//! Ys VIII: Lacrimosa of DANA (PC `savedata.dat`, 819,200 bytes, the same layout as the Switch
//! version). The last eight bytes hold two checksums over every other 32-bit word: their sum
//! and the sum of their complements. Layout facts follow turtle-insect/YS8 (GPL-3.0) and
//! hsuanpai/Ys8SaveEditor; the strength, defense and experience fields were read off public saves.

use super::fields::{Builder, Checksum, Choices, Kind};
use super::ys8_items as items;
use crate::tree::TreeDoc;

pub const KIND: &str = "Ys VIII save";
const SIZE: usize = 819_200;
const ITEMS: usize = 0xB4EC;
const ITEM_SLOTS: usize = 1024;
/// Two bits per item: owned, and seen in the menu.
const OWNED: usize = 0xC0B4;
/// Per member: level, two health values, strength, defense, experience.
const STATS: usize = 0x44;
const STATS_STRIDE: usize = 40;
const EQUIP: usize = 0x7D0;
const EQUIP_STRIDE: usize = 412;

const NOTHING: u16 = 0xFFFF;
const BAIT: u16 = 628;

fn rd(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

fn sums(d: &[u8]) -> (u32, u32) {
    let (mut a, mut b) = (0u32, 0u32);
    for c in d[..d.len() - 8].chunks_exact(4) {
        let w = u32::from_le_bytes([c[0], c[1], c[2], c[3]]);
        a = a.wrapping_add(w);
        b = b.wrapping_add(!w);
    }
    (a, b)
}

pub fn looks(d: &[u8]) -> bool {
    // The place the game was saved at comes first. Ys: Memories of Celceta saves have the same size and checksums,
    // but not this.
    if d.len() != SIZE || &d[4..8] != b"map/" {
        return false;
    }
    let (a, b) = sums(d);
    let n = d.len();
    d[n - 8..n - 4] == a.to_le_bytes() && d[n - 4..] == b.to_le_bytes()
}

/// Marks a changed item as owned (the game hides one without the mark, whatever its count), then
/// writes both checksums.
fn fix(d: &mut Vec<u8>, touched: &[usize]) {
    for &at in touched {
        let equipped = (0..items::PARTY.len()).any(|i| (EQUIP + i * EQUIP_STRIDE..EQUIP + i * EQUIP_STRIDE + 10).contains(&at));
        let id = if equipped {
            rd(d, at)
        } else if (ITEMS..ITEMS + 2 * ITEM_SLOTS).contains(&at) && rd(d, at) > 0 {
            ((at - ITEMS) / 2) as u16
        } else {
            continue;
        };
        let id = usize::from(id);
        if id < ITEM_SLOTS {
            d[OWNED + id / 4] |= 1 << (id % 4 * 2);
        }
    }
    let (a, b) = sums(d);
    let n = d.len();
    d[n - 8..n - 4].copy_from_slice(&a.to_le_bytes());
    d[n - 4..].copy_from_slice(&b.to_le_bytes());
}

/// Every item with a count that can be changed: list, group, most.
const COUNTED: [(&str, &[(u16, &str)], i64); 9] = [
    ("Crafting materials", items::MATERIALS, 999),
    ("Medicine and food", items::MEDICINE, 99),
    ("Cooking ingredients", items::INGREDIENTS, 99),
    ("Fish and bait", items::FISH, 99),
    ("Fish and bait", &[(BAIT, "Bait")], 999),
    ("Armor and accessories", items::ARMOR, 99),
    ("Armor and accessories", items::ARMOR_MEN, 99),
    ("Armor and accessories", items::ARMOR_WOMEN, 99),
    ("Armor and accessories", items::ARMS, 99),
];

/// What `ids` are called, with an empty slot first when it may be empty.
fn choices(lists: &[&[(u16, &str)]], empty: bool) -> Choices {
    let mut out: Vec<(String, u64)> = lists.iter().flat_map(|l| l.iter()).map(|(id, n)| (n.to_string(), u64::from(*id))).collect();
    out.sort();
    if empty {
        out.insert(0, ("(none)".into(), u64::from(NOTHING)));
    }
    Choices::new(&out)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Ys VIII save".into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Play time (frames, 30 per second)"], 0x2844, Kind::U32, 0, u32::MAX as i64);
    let arms = choices(&[items::ARMS], true);
    let accessories = choices(&[items::ACCESSORIES], true);
    for (i, (who, weapons)) in items::PARTY.iter().enumerate() {
        let at = STATS + i * STATS_STRIDE;
        b.ranged(&["Party", who, "Level"], at, Kind::U32, 1, 99);
        b.ranged(&["Party", who, "Experience"], at + 20, Kind::F32, 0, 99_999_999);
        b.ranged(&["Party", who, "Strength"], at + 12, Kind::F32, 0, 9_999);
        b.ranged(&["Party", who, "Defense"], at + 16, Kind::F32, 0, 9_999);
        let own = if ["Laxia", "Ricotta", "Dana"].contains(who) { items::ARMOR_WOMEN } else { items::ARMOR_MEN };
        let (weapons, body) = (choices(&[weapons], true), choices(&[items::ARMOR, own], true));
        let at = EQUIP + i * EQUIP_STRIDE;
        for (k, (slot, from)) in [("Weapon", &weapons), ("Body", &body), ("Arms", &arms), ("Accessory 1", &accessories), ("Accessory 2", &accessories)].into_iter().enumerate() {
            if b.pick_from(&["Party", who, slot], at + 2 * k, Kind::U16, from).is_none() {
                b.info(&["Party", who, slot], rd(d, at + 2 * k));
            }
        }
    }
    for (group, list, most) in COUNTED.iter().copied().chain([("Armor and accessories", items::ACCESSORIES, 99)]) {
        for (id, name) in list {
            b.ranged(&["Items", group, name], ITEMS + 2 * usize::from(*id), Kind::U16, 0, most);
        }
    }
    Ok(b.finish(KIND, Checksum::Touched(fix)).with_note(crate::i18n::tr("Close the game first. The level, experience, strength and defense are saved apart, so change them together.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn added_items_are_marked_as_owned() {
        let mut d = vec![0u8; SIZE];
        d[4..8].copy_from_slice(b"map/");
        d[STATS..STATS + 4].copy_from_slice(&1u32.to_le_bytes());
        d[EQUIP..EQUIP + 10].fill(0xFF);
        fix(&mut d, &[]);
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view.pointer("/Party/Adol/Weapon").unwrap(), "(none)");
        t.set("/Items/Crafting materials/Sturdy Lumber", 999.into()).unwrap();
        t.set("/Party/Adol/Weapon", "Mistilteinn".into()).unwrap();
        t.set("/Party/Adol/Strength", 500.into()).unwrap();
        let out = t.to_bytes().unwrap();
        assert!(looks(&out));
        assert_eq!((rd(&out, ITEMS + 2 * 316), out[OWNED + 316 / 4] & 1), (999, 1));
        assert_eq!((rd(&out, EQUIP), out[OWNED + 2] & 0b1100), (9, 0b0100));
        assert_eq!(out[STATS + 12..STATS + 16], 500f32.to_le_bytes());
    }

    #[test]
    fn a_save_without_a_place_is_refused() {
        let mut d = vec![0u8; SIZE];
        d[1] = 9;
        fix(&mut d, &[]);
        assert!(!looks(&d), "Ys: Memories of Celceta");
    }

    /// `YS8_SAVES`: a folder of real saves. Every count and level goes to its limit.
    #[test]
    #[ignore]
    fn real_saves_keep_everything_else() {
        let Ok(dir) = std::env::var("YS8_SAVES") else { return };
        let mut n = 0;
        for f in std::fs::read_dir(dir).unwrap().flatten() {
            let d = std::fs::read(f.path()).unwrap();
            let mut t = parse(&d).unwrap();
            assert!(t.to_bytes().unwrap() == d);
            let named = t.view["Party"].as_object().unwrap().values().flat_map(|m| m.as_object().unwrap()).filter(|(k, _)| !["Level", "Experience", "Strength", "Defense"].contains(&k.as_str())).all(|(_, v)| v.is_string());
            assert!(named, "an item worn has no name");
            let all: Vec<String> = t.editable.keys().filter(|p| p.starts_with("/Items/")).map(|p| p.to_string()).collect();
            for p in &all {
                t.set(p, if p.contains("materials") { 999.into() } else { 99.into() }).unwrap();
            }
            let out = t.to_bytes().unwrap();
            assert!(looks(&out));
            let inside = |i: usize| (ITEMS..ITEMS + 2 * ITEM_SLOTS).contains(&i) || (OWNED..OWNED + ITEM_SLOTS / 4).contains(&i) || i >= SIZE - 8;
            assert!((0..d.len()).filter(|&i| d[i] != out[i]).all(inside));
            assert_eq!(parse(&out).unwrap().view["Items"]["Fish and bait"]["Sadina"], 99);
            n += 1;
        }
        assert!(n > 0);
        println!("{n} saves");
    }
}
