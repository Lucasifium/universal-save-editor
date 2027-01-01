//! Heretic II saves: `game.ssv` holds the player between levels, exactly as the game keeps it in
//! memory. The level files next to it hold the rest, health among it.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Heretic II save";
/// The build of the game that writes this layout.
const BUILD: &[u8] = b"May  4 1999\0";
const SMALLEST: usize = 0x2b30;
/// A count for every item, in the order of the list in the level files (`.sv2`).
const ITEMS: usize = 0x22e0;

const WEAPONS: [(&str, usize); 8] = [
    (tx("Wizard staff"), 3),
    (tx("Flying Fist"), 4),
    (tx("Hellstaff"), 5),
    (tx("Magic missiles"), 6),
    (tx("Storm Bow"), 7),
    (tx("Firewall"), 8),
    (tx("Phoenix Bow"), 9),
    (tx("Sphere of Annihilation"), 10),
];
const SPELLS: [(&str, usize); 7] = [
    (tx("Iron Doom"), 11),
    (tx("Tome of Power"), 12),
    (tx("Ring of Repulsion"), 13),
    (tx("Lightning Shield"), 14),
    (tx("Teleport"), 15),
    (tx("Morph Ovum"), 16),
    (tx("Meteor Swarm"), 17),
];
const SUPPLIES: [(&str, usize, i64); 5] = [
    (tx("Offensive mana"), 18, 100),
    (tx("Defensive mana"), 20, 100),
    (tx("Storm Bow arrows"), 24, 30),
    (tx("Phoenix Bow arrows"), 25, 20),
    (tx("Hellstaff ammo"), 26, 200),
];

fn le(d: &[u8], at: usize) -> i64 {
    i32::from_le_bytes(d[at..at + 4].try_into().expect("four bytes")).into()
}

fn item(i: usize) -> usize {
    ITEMS + 4 * i
}

pub fn looks(d: &[u8]) -> bool {
    d.len() >= SMALLEST
        && d.starts_with(BUILD)
        && WEAPONS.iter().chain(&SPELLS).all(|(_, i)| (0..=1).contains(&le(d, item(*i))))
        && SUPPLIES.iter().all(|(_, i, most)| (0..=*most).contains(&le(d, item(*i))))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(Layout, "This Heretic II save is laid out in a way this editor does not know").into());
    }
    let mut b = Builder::new(d);
    for (name, i, most) in SUPPLIES {
        b.ranged(&["Mana and ammo", name], item(i), Kind::I32, 0, most);
    }
    for (group, list) in [("Weapons", &WEAPONS[..]), ("Spells", &SPELLS[..])] {
        for (name, i) in list {
            b.tick(&[group, name, "Owned"], item(*i), Kind::U32, 0);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; 124_444];
        d[..BUILD.len()].copy_from_slice(BUILD);
        d[item(3)] = 1;
        d[item(18)] = 50;
        d
    }

    #[test]
    fn mana_ammo_and_spells_change() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Mana and ammo/Offensive mana", 100.into()).unwrap();
        doc.set("/Mana and ammo/Hellstaff ammo", 200.into()).unwrap();
        assert!(doc.set("/Mana and ammo/Phoenix Bow arrows", 21.into()).is_err());
        doc.set("/Spells/Meteor Swarm/Owned", true.into()).unwrap();
        doc.set("/Weapons/Wizard staff/Owned", false.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!((new[0x2328], new[0x2348], new[0x2324], new[item(3)]), (100, 200, 1, 0));
        assert!(!looks(&d[1..]));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("game.ssv", &sample(), 30);
    }
}
