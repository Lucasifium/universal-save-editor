//! Hexen saves (`hex<slot>.hxs`): the state of the whole hub, with the player as the game keeps it
//! in memory. The maps are in files of their own (`hex<slot><map>.hxs`), which hold the hero's
//! health, so that one is not changed here.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Hexen save";
const VERSION: &[u8] = b"HXS Ver 2.37\0";
const SIZE: usize = 1217;
/// The player's record. The ones after it belong to other players.
const PLAYER: usize = 565;
const CLASS: usize = PLAYER + 20;
const HEALTH: usize = PLAYER + 52;
/// 33 places, each an item's number and how many there are.
const INVENTORY: usize = PLAYER + 72;
const PLACES: usize = 33;
/// How many artifacts are carried altogether, the sum of the counts in the places.
const CARRIED: usize = INVENTORY + 8 * PLACES + 4;
const PIECES: usize = PLAYER + 388;
const OWNED: usize = PLAYER + 432;
const MANA: usize = PLAYER + 448;

const ITEMS_MOST: i64 = 25;
const MANA_MOST: i64 = 200;
const ITEMS: [&str; 15] = [
    "Icon of the Defender",
    "Quartz Flask",
    "Mystic Urn",
    "Mystic Ambit Incant",
    "Dark Servant",
    "Torch",
    "Porkalator",
    "Wings of Wrath",
    "Disc of Repulsion",
    "Flechette",
    "Banishment Device",
    "Boots of Speed",
    "Krater of Might",
    "Dragonskin Bracers",
    "Chaos Device",
];
/// Each class, with its second and third weapon and the one put together from pieces.
const CLASSES: [(&str, [&str; 3]); 3] = [
    ("Fighter", ["Timon's Axe", "Hammer of Retribution", "Quietus"]),
    ("Cleric", ["Serpent Staff", "Firestorm", "Wraithverge"]),
    ("Mage", ["Frost Shards", "Arc of Death", "Bloodscourge"]),
];

fn le(d: &[u8], at: usize) -> i64 {
    i32::from_le_bytes(d[at..at + 4].try_into().expect("four bytes")).into()
}

fn carried(d: &[u8]) -> i64 {
    (0..PLACES).map(|i| le(d, INVENTORY + 8 * i + 4)).sum()
}

/// Keeps the total in step with the counts, in a file where it matched them.
fn total(out: &mut Vec<u8>, before: &[u8]) {
    if le(before, CARRIED) == carried(before) {
        if let Ok(n) = i32::try_from(carried(out)) {
            out[CARRIED..CARRIED + 4].copy_from_slice(&n.to_le_bytes());
        }
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE
        && d[24..].starts_with(VERSION)
        && (0..3).contains(&le(d, CLASS))
        && (0..2).all(|i| (0..=MANA_MOST).contains(&le(d, MANA + 4 * i)))
        && (0..4).all(|i| matches!(le(d, OWNED + 4 * i), 0 | 1))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("This Hexen save is laid out in a way this editor does not know.".into());
    }
    let (class, weapons) = CLASSES[le(d, CLASS) as usize];
    let mut b = Builder::new(d);
    b.info(&["Hero", "Class"], class);
    b.info(&["Hero", "Health"], le(d, HEALTH));
    b.ranged(&["Hero", "Blue mana"], MANA, Kind::U32, 0, MANA_MOST);
    b.ranged(&["Hero", "Green mana"], MANA + 4, Kind::U32, 0, MANA_MOST);
    b.info(&["Hero", "Weapon pieces"], le(d, PIECES).count_ones());
    for (i, name) in weapons.into_iter().enumerate() {
        b.tick(&["Weapons", name, "Owned"], OWNED + 4 * (i + 1), Kind::U32, 0);
    }
    for place in (0..PLACES).map(|i| INVENTORY + 8 * i) {
        // The numbers after these are the puzzle items.
        let item = usize::try_from(le(d, place) - 1).ok().and_then(|i| ITEMS.get(i));
        if let Some(name) = item.filter(|_| le(d, place + 4) > 0) {
            b.ranged(&["Items", name], place + 4, Kind::U32, 1, ITEMS_MOST);
        }
    }
    let map = d[..24].split(|b| *b == 0).next().unwrap_or_default();
    b.info(&["Save", "Title"], String::from_utf8_lossy(map).trim());
    Ok(b.finish(KIND, Checksum::Against(total)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mana_items_and_weapons_change() {
        let mut d = vec![0; SIZE];
        d[24..24 + VERSION.len()].copy_from_slice(VERSION);
        for (at, v) in [(CLASS, 1), (HEALTH, 84), (OWNED, 1), (MANA, 50), (INVENTORY, 2), (INVENTORY + 4, 7), (INVENTORY + 8, 28), (INVENTORY + 12, 1), (CARRIED, 8)] {
            d[at] = v;
        }
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Hero/Class").unwrap(), "Cleric");
        assert_eq!(doc.view["Items"].as_object().unwrap().len(), 1);
        assert!(doc.set("/Items/Quartz Flask", 26.into()).is_err());
        doc.set("/Items/Quartz Flask", 25.into()).unwrap();
        doc.set("/Hero/Green mana", 200.into()).unwrap();
        doc.set("/Weapons/Wraithverge/Owned", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let changed: Vec<_> = (0..SIZE).filter(|&i| out[i] != d[i]).map(|i| (i, out[i])).collect();
        assert_eq!(changed, [(INVENTORY + 4, 25), (CARRIED, 26), (OWNED + 12, 1), (MANA + 4, 200)]);
    }
}
