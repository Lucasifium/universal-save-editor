//! Kingpin: Life of Crime saves: `game.ssv` holds the player between levels, exactly as the game
//! keeps it in memory. The level files next to it hold the rest, health among it.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Kingpin: Life of Crime save";
const SIZE: usize = 6396;
/// The build of the game that writes this layout.
const BUILD: &[u8] = b"Sep  8 1999\0";
/// A count for every item, in the order of the list in the level files (`.sv2`).
const ITEMS: usize = 0xb5c;
/// The most of each kind of ammunition, higher once the larger ammo pack is found.
const LIMITS: usize = 0xf5c;
const CASH: usize = 0xf88;
const MOST_CASH: i64 = OPEN;

const WEAPONS: [(&str, usize); 9] = [
    (tx("Pipe"), 7),
    (tx("Crowbar"), 8),
    (tx("Pistol"), 9),
    (tx("Shotgun"), 11),
    (tx("Tommy gun"), 12),
    (tx("Heavy machine gun"), 13),
    (tx("Grenade launcher"), 14),
    (tx("Bazooka"), 15),
    (tx("Flamethrower"), 16),
];
/// The item, and which of the limits is its own.
const AMMO: [(&str, usize, usize); 6] = [("Bullets", 19, 0), ("Shells", 18, 1), ("Rockets", 20, 2), ("Grenades", 17, 3), (tx("Gas"), 23, 4), (tx(".308 rounds"), 21, 5)];
const ARMOR: [(&str, usize); 6] = [(tx("Helmet"), 1), (tx("Jacket"), 2), (tx("Leg armor"), 3), (tx("Heavy helmet"), 4), (tx("Heavy jacket"), 5), (tx("Heavy leg armor"), 6)];

fn le(d: &[u8], at: usize) -> i64 {
    i32::from_le_bytes(d[at..at + 4].try_into().expect("four bytes")).into()
}

fn item(i: usize) -> usize {
    ITEMS + 4 * i
}

fn limit(i: usize) -> usize {
    LIMITS + 4 * i
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d.starts_with(BUILD) && AMMO.iter().all(|(_, i, l)| le(d, limit(*l)) <= 300 && (0..=le(d, limit(*l))).contains(&le(d, item(*i))))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(Layout, "This Kingpin save is laid out in a way this editor does not know").into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Player", "Cash"], CASH, Kind::I32, 0, MOST_CASH);
    for (name, i, l) in AMMO {
        b.ranged(&["Ammo", name], item(i), Kind::I32, 0, le(d, limit(l)));
    }
    for (name, i) in ARMOR {
        // A piece that is worn loses protection when hit and can be mended.
        if (1..=100).contains(&le(d, item(i))) {
            b.ranged(&["Armor", name], item(i), Kind::I32, 1, 100);
        }
    }
    for (name, i) in WEAPONS {
        // Picking up the same weapon again counts up, so an owned one keeps its number.
        let owned = le(d, item(i)).max(1) as u64;
        b.pick(&["Weapons", name, "Owned"], item(i), Kind::U32, &[("Not found".into(), 0), ("Owned".into(), owned)]);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[..BUILD.len()].copy_from_slice(BUILD);
        for (i, v) in [200, 100, 25, 12, 200, 90].into_iter().enumerate() {
            d[limit(i)] = v;
        }
        d[item(19)] = 71;
        d[item(5)] = 12;
        d
    }

    #[test]
    fn cash_ammo_and_weapons_change() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.view.pointer("/Armor/Helmet").is_none());
        assert!(doc.set("/Ammo/Rockets", 26.into()).is_err());
        doc.set("/Ammo/Bullets", 200.into()).unwrap();
        doc.set("/Armor/Heavy jacket", 100.into()).unwrap();
        doc.set("/Player/Cash", 9_999.into()).unwrap();
        doc.set("/Weapons/Tommy gun/Owned", "Owned".into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!((new[item(19)], new[item(5)], le(&new, CASH), new[item(12)]), (200, 100, 9_999, 1));
        assert!(!looks(&d[1..]));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("game.ssv", &sample(), 30);
    }
}
