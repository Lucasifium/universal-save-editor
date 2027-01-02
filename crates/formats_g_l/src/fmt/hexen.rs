//! Hexen saves (`hex<slot>.hxs`): the state of the whole hub, with the player as the game keeps it
//! in memory. The maps are in files of their own (`hex<slot><map>.hxs`), which hold the hero's
//! health, so that one is not changed here.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Hexen save";
const VERSION: &[u8] = b"HXS Ver 2.37\0";
const SIZE: usize = 1217;
/// The first release: four players instead of eight. The record starts four bytes earlier, and the
/// list of kills in it is 16 bytes shorter.
const OLD_VERSION: &[u8] = b"HXS Ver 2.36\0";
const OLD_SIZE: usize = 1205;
const OLD_RECORD: usize = 4;
const OLD_KILLS: usize = 16;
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

/// How much nearer to the start the values are in this file: those before the list of kills, and
/// those after it.
fn earlier(d: &[u8]) -> Option<(usize, usize)> {
    match d.len() {
        SIZE if d[24..].starts_with(VERSION) => Some((0, 0)),
        OLD_SIZE if d[24..].starts_with(OLD_VERSION) => Some((OLD_RECORD, OLD_RECORD + OLD_KILLS)),
        _ => None,
    }
}

fn carried(d: &[u8], by: usize) -> i64 {
    (0..PLACES).map(|i| le(d, INVENTORY - by + 8 * i + 4)).sum()
}

/// Keeps the total in step with the counts, in a file where it matched them.
fn total(out: &mut Vec<u8>, before: &[u8]) {
    let Some((by, _)) = earlier(before) else { return };
    if le(before, CARRIED - by) == carried(before, by) {
        if let Ok(n) = i32::try_from(carried(out, by)) {
            out[CARRIED - by..CARRIED - by + 4].copy_from_slice(&n.to_le_bytes());
        }
    }
}

pub fn looks(d: &[u8]) -> bool {
    earlier(d).is_some_and(|(by, late)| {
        (0..3).contains(&le(d, CLASS - by))
            && (0..2).all(|i| (0..=MANA_MOST).contains(&le(d, MANA - late + 4 * i)))
            && (0..4).all(|i| matches!(le(d, OWNED - late + 4 * i), 0 | 1))
    })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (by, late) = earlier(d).filter(|_| looks(d)).ok_or(problem!(Layout, "This Hexen save is laid out in a way this editor does not know"))?;
    let (class, weapons) = CLASSES[le(d, CLASS - by) as usize];
    let mut b = Builder::new(d);
    b.info(&["Hero", "Class"], class);
    b.info(&["Hero", "Health"], le(d, HEALTH - by));
    b.ranged(&["Hero", "Blue mana"], MANA - late, Kind::U32, 0, MANA_MOST);
    b.ranged(&["Hero", "Green mana"], MANA - late + 4, Kind::U32, 0, MANA_MOST);
    b.info(&["Hero", "Weapon pieces"], le(d, PIECES - by).count_ones());
    for (i, name) in weapons.into_iter().enumerate() {
        b.tick(&["Weapons", name, "Owned"], OWNED - late + 4 * (i + 1), Kind::U32, 0);
    }
    for place in (0..PLACES).map(|i| INVENTORY - by + 8 * i) {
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

    #[test]
    fn first_release_for_four_players() {
        let mut d = vec![0; OLD_SIZE];
        d[24..24 + OLD_VERSION.len()].copy_from_slice(OLD_VERSION);
        for (at, v) in [(0x265, 84), (0x279, 2), (0x27D, 7), (0x385, 7), (0x3D1, 1), (0x3E1, 50)] {
            d[at] = v;
        }
        let mut doc = parse(&d).unwrap();
        assert_eq!((&doc.view["Hero"]["Health"], &doc.view["Hero"]["Blue mana"]), (&84.into(), &50.into()));
        doc.set("/Items/Quartz Flask", 25.into()).unwrap();
        doc.set("/Hero/Green mana", 200.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let changed: Vec<_> = (0..OLD_SIZE).filter(|&i| out[i] != d[i]).map(|i| (i, out[i])).collect();
        assert_eq!(changed, [(0x27D, 25), (0x385, 25), (0x3E5, 200)]);
        crate::edit_fuzz::edits_hold("HEX0.HXS", &d, 30);
    }
}
