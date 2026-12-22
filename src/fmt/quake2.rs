//! Quake II saves: `game.ssv` holds the player between levels, exactly as the game keeps it in
//! memory. The level files next to it hold the rest, health among it.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Quake II save";
const SIZE: usize = 5384;
/// The build of the game that writes this layout.
const BUILD: &[u8] = b"Oct 16 1998\0";

const MOST_HEALTH: usize = 2308;
/// A count for every item, in the order of the game's own list.
const ITEMS: usize = 2320;
/// The most ammunition: bullets, shells, rockets, grenades, cells, slugs.
const LIMITS: usize = 3344;

const WEAPONS: [(&str, usize); 10] = [
    ("Shotgun", 8),
    ("Super Shotgun", 9),
    ("Machinegun", 10),
    ("Chaingun", 11),
    ("Grenade Launcher", 13),
    ("Rocket Launcher", 14),
    ("HyperBlaster", 15),
    ("Railgun", 16),
    ("BFG10K", 17),
    ("Blaster", 7),
];
/// The item, and which of the limits is its own.
const AMMO: [(&str, usize, usize); 6] = [("Shells", 18, 1), ("Bullets", 19, 0), ("Grenades", 12, 3), ("Rockets", 21, 2), ("Cells", 20, 4), ("Slugs", 22, 5)];
/// Body, combat and jacket armour, with the most each protects.
const ARMOR: [(&str, usize, i64); 3] = [("Jacket Armor", 3, 50), ("Combat Armor", 2, 100), ("Body Armor", 1, 200)];
const CARRIED: [(&str, usize); 5] = [("Quad Damage", 23), ("Invulnerability", 24), ("Silencer", 25), ("Rebreather", 26), ("Environment Suit", 27)];

fn le(d: &[u8], at: usize) -> i64 {
    i32::from_le_bytes(d[at..at + 4].try_into().expect("four bytes")).into()
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d.starts_with(BUILD) && AMMO.iter().all(|(_, item, limit)| (0..=le(d, LIMITS + 4 * limit)).contains(&le(d, ITEMS + 4 * item)) && le(d, LIMITS + 4 * limit) <= 300)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("This Quake II save is laid out in a way this editor does not know.".into());
    }
    let mut b = Builder::new(d);
    let item = |i: usize| ITEMS + 4 * i;
    b.info(&["Player", "Maximum health"], le(d, MOST_HEALTH));
    for (name, i, most) in ARMOR {
        // Only one kind is worn at a time. Shards can take it over what a full suit gives.
        if le(d, item(i)) > 0 {
            b.ranged(&["Armor", name], item(i), Kind::U32, 1, most.max(le(d, item(i))));
        }
    }
    for (name, i, limit) in AMMO {
        b.ranged(&["Ammo", name], item(i), Kind::U32, 0, le(d, LIMITS + 4 * limit));
    }
    for (name, i) in WEAPONS {
        // Picking up the same weapon again counts up, so an owned one keeps its number.
        let owned = le(d, item(i)).max(1) as u64;
        b.pick(&["Weapons", name, "Owned"], item(i), Kind::U32, &[("Not found".into(), 0), ("Owned".into(), owned)]);
    }
    for (name, i) in CARRIED {
        b.info(&["Carried", name], le(d, item(i)));
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ammo_and_weapons_change() {
        let mut d = vec![0; SIZE];
        d[..BUILD.len()].copy_from_slice(BUILD);
        let mut put = |at: usize, v: u8| d[at] = v;
        for (i, v) in [200, 100, 50, 50, 200, 50].into_iter().enumerate() {
            put(LIMITS + 4 * i, v);
        }
        put(ITEMS + 28, 1);
        put(ITEMS + 32, 4);
        put(ITEMS + 72, 40);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.view.pointer("/Armor/Body Armor").is_none());
        assert!(doc.set("/Ammo/Shells", 101.into()).is_err());
        doc.set("/Ammo/Shells", 100.into()).unwrap();
        doc.set("/Weapons/Railgun/Owned", "Owned".into()).unwrap();
        doc.set("/Weapons/Shotgun/Owned", "Not found".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let changed: Vec<_> = (0..SIZE).filter(|&i| out[i] != d[i]).map(|i| (i - ITEMS, out[i])).collect();
        assert_eq!(changed, [(32, 0), (64, 1), (72, 100)]);
    }
}
