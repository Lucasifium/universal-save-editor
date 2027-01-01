//! Ultima IV: Quest of the Avatar, `PARTY.SAV` of the PC version and the slots of ScummVM, which hold
//! the same bytes up to the quest items (packed with gzip, undone before this). Places as described by the u4ed project.

use super::fields::{unique, Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Ultima IV save";
const LEN: usize = 502;
const PEOPLE: usize = 8;
const FIRST: usize = 8;
const RECORD: usize = 39;
/// Up to here both kinds of save are the same.
const SAME: usize = 0x1D2;

const MOST: i64 = 9999;
const FEW: i64 = 99;
const HIT_POINTS_MOST: i64 = 999;

const CLASSES: [&str; 8] = ["Mage", "Bard", "Fighter", "Druid", "Tinker", "Paladin", "Ranger", "Shepherd"];
const VIRTUES: [&str; 8] = ["Honesty", "Compassion", "Valor", "Justice", "Sacrifice", "Honor", "Spirituality", "Humility"];
const WEAPONS: [&str; 16] = [
    "Hands", "Staff", "Dagger", "Sling", "Mace", "Axe", "Sword", "Bow", "Crossbow", "Flaming Oil", "Halberd", "Magic Axe", "Magic Sword", "Magic Bow",
    "Magic Wand", "Mystic Sword",
];
const ARMOR: [&str; 8] = ["Skin", "Cloth", "Leather", "Chain Mail", "Plate Mail", "Magic Chain", "Magic Plate", "Mystic Robe"];
const REAGENTS: [&str; 8] = ["Sulfurous Ash", "Ginseng", "Garlic", "Spider Silk", "Blood Moss", "Black Pearl", "Nightshade", "Mandrake Root"];
const SPELLS: [&str; 26] = [
    "Awaken", "Blink", "Cure", "Dispel", "Energy Field", "Fireball", "Gate Travel", "Heal", "Iceball", "Jinx", "Kill", "Light", "Magic Missile", "Negate",
    "Open", "Protection", "Quickness", "Resurrect", "Sleep", "Tremor", "Undead", "View", "Winds", "X-it", "Y-up", "Z-down",
];
const ITEMS: [(&str, u32); 9] = [
    ("Skull of Mondain", 0), ("Candle of Love", 2), ("Book of Truth", 3), ("Bell of Courage", 4), ("Key of Courage", 5), ("Key of Love", 6),
    ("Key of Truth", 7), ("Silver Horn", 8), ("Wheel of H.M.S. Cape", 9),
];

fn name(d: &[u8], i: usize) -> &[u8] {
    let at = FIRST + i * RECORD + 20;
    d[at..at + 16].split(|b| *b == 0).next().unwrap_or_default()
}

/// Do the eight characters make sense?
fn people(d: &[u8]) -> bool {
    d.len() >= SAME
        && !name(d, 0).is_empty()
        && (0..PEOPLE).filter(|i| !name(d, *i).is_empty()).all(|i| {
            let r = &d[FIRST + i * RECORD..FIRST + (i + 1) * RECORD];
            name(d, i).iter().all(|b| (0x20..0x7F).contains(b)) && matches!(r[36], 0x0B | 0x0C) && r[37] < 8 && matches!(r[38], b'G' | b'P' | b'S' | b'D') && r[16] < 16 && r[17] == 0 && r[18] < 8 && r[19] == 0
        })
}

/// Where the quest items are, with the stones and runes behind them.
fn quest(d: &[u8]) -> Option<[usize; 3]> {
    if d.len() == LEN {
        return Some([0x1D2, 0x1D6, 0x1D7]);
    }
    // First the places the party is in, one inside the other, then which way it faces.
    let items = SAME + 1 + 4 * usize::from(*d.get(SAME)?) + 2;
    (d.get(items + 26..items + 30) == Some(b"MONS")).then_some([items, items + 2, items + 3])
}

pub fn looks(d: &[u8]) -> bool {
    people(d) && quest(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let [items, stones, runes] = Some(d).filter(|d| people(d)).and_then(quest).ok_or(problem!(OtherFile, "This is not an Ultima IV save"))?;
    let mut b = Builder::new(d);
    let sexes = [("Male".to_string(), 0x0B), ("Female".to_string(), 0x0C)];
    let states = [("Good", b'G'), ("Poisoned", b'P'), ("Sleeping", b'S'), ("Dead", b'D')].map(|(n, l)| (n.to_string(), u64::from(l)));
    let mut seen = Vec::new();
    for i in 0..PEOPLE {
        let text = String::from_utf8_lossy(name(d, i)).trim_end().to_string();
        if text.is_empty() {
            continue;
        }
        let at = FIRST + i * RECORD;
        // Only the player picks a name, which may be one of the companions'.
        let who = unique(&mut seen, &text);
        b.named(&["Characters", &who, "Class"], at + 37, Kind::U8, &CLASSES);
        b.pick(&["Characters", &who, "Sex"], at + 36, Kind::U8, &sexes);
        b.pick(&["Characters", &who, "Status"], at + 38, Kind::U8, &states);
        b.ranged(&["Characters", &who, "Hit points"], at, Kind::U16, 0, HIT_POINTS_MOST);
        b.ranged(&["Characters", &who, "Max hit points"], at + 2, Kind::U16, 1, HIT_POINTS_MOST);
        b.ranged(&["Characters", &who, "Experience"], at + 4, Kind::U16, 0, MOST);
        for (n, o) in [("Strength", 6), ("Dexterity", 8), ("Intelligence", 10), ("Magic points", 12)] {
            b.ranged(&["Attributes", &who, n], at + o, Kind::U16, 0, FEW);
        }
        b.named(&["Equipment", &who, "Weapon"], at + 16, Kind::U16, &WEAPONS);
        b.named(&["Equipment", &who, "Armor"], at + 18, Kind::U16, &ARMOR);
    }
    // Food is kept in hundredths.
    b.ranged(&["Party", "Food"], 0x140, Kind::PartsI32(100), 0, MOST);
    b.ranged(&["Party", "Gold"], 0x144, Kind::U16, 0, MOST);
    for (n, at) in [("Torches", 0x156), ("Gems", 0x158), ("Keys", 0x15A), ("Sextants", 0x15C)] {
        b.ranged(&["Party", n], at, Kind::U16, 0, FEW);
    }
    let mut row = |group: &str, names: &[&str], at: usize| {
        for (i, n) in names.iter().enumerate() {
            b.ranged(&[group, n], at + 2 * i, Kind::U16, 0, FEW);
        }
    };
    row("Virtues", &VIRTUES, 0x146);
    row("Armor", &ARMOR[1..], 0x160);
    row("Weapons", &WEAPONS[1..], 0x170);
    row("Reagents", &REAGENTS, 0x18E);
    row("Spells", &SPELLS, 0x19E);
    for i in 0..8 {
        b.tick(&["Runes and stones", VIRTUES[i], "Rune"], runes, Kind::U8, i as u32);
        b.tick(&["Runes and stones", VIRTUES[i], "Stone"], stones, Kind::U8, i as u32);
    }
    for (n, bit) in ITEMS {
        b.tick(&["Quest items", n], items, Kind::U16, bit);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn party() -> Vec<u8> {
        let mut d = vec![0; LEN];
        for (i, own, class) in [(0usize, "Alda", 5u8), (1, "Iolo", 1)] {
            let at = FIRST + i * RECORD;
            d[at..at + 14].copy_from_slice(&[0x2C, 1, 0x2C, 1, 0x45, 1, 21, 0, 17, 0, 19, 0, 4, 0]);
            (d[at + 16], d[at + 18]) = (6, 3);
            d[at + 20..at + 24].copy_from_slice(own.as_bytes());
            d[at + 36..at + 39].copy_from_slice(&[0x0B, class, b'G']);
        }
        d[0x140..0x146].copy_from_slice(&[0xF3, 0x75, 0, 0, 0xC8, 0]);
        (d[0x146], d[0x18E], d[0x19E + 14]) = (50, 3, 4);
        (d[0x1D2], d[0x1D6], d[0x1D7]) = (0b1001, 0b10, 1);
        d
    }

    /// The same as a slot of ScummVM: in a town, so with two places.
    fn slot() -> Vec<u8> {
        let p = party();
        let mut d = p[..SAME].to_vec();
        d.extend([2, 10, 10, 0, 0, 5, 5, 0, 7, 1, 0]);
        d.extend([p[0x1D2], p[0x1D3], p[0x1D6], p[0x1D7]]);
        d.extend([0; 22]);
        d.extend(b"MONS");
        d.resize(d.len() + 256, 7);
        d
    }

    #[test]
    fn both_kinds_of_save_change() {
        for mut d in [party(), slot()] {
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            let v = |p: &str| doc.view.pointer(p).unwrap().clone();
            assert_eq!(v("/Characters/Alda/Class"), "Paladin");
            assert_eq!(v("/Party/Food"), 301.95);
            assert_eq!(v("/Spells/Heal"), 4);
            assert_eq!(v("/Quest items/Book of Truth"), true);
            assert_eq!(v("/Runes and stones/Compassion/Stone"), true);
            assert!(doc.set("/Party/Gold", 10_000.into()).is_err());
            doc.set("/Party/Gold", 9999.into()).unwrap();
            doc.set("/Runes and stones/Valor/Rune", true.into()).unwrap();
            d[0x144..0x146].copy_from_slice(&9999u16.to_le_bytes());
            let [_, _, runes] = quest(&d).unwrap();
            d[runes] = 0b101;
            assert_eq!(doc.to_bytes().unwrap(), d);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("party", &party(), 30);
        crate::edit_fuzz::edits_hold("slot", &slot(), 20);
    }
}
