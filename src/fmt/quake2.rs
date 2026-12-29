//! Quake II saves, also of The Reckoning, Ground Zero and Zaero: `game.ssv` holds the player
//! between levels, exactly as the game keeps it in memory. The level files next to it hold the
//! rest, health among it.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Quake II save";

/// One game built from the same source, told apart by the size and the day it was built.
struct Game {
    kind: &'static str,
    size: usize,
    build: &'static [u8],
    /// The most health, the counts of every item in the order of the game's own list, and the
    /// most ammunition of each kind.
    health: usize,
    items: usize,
    limits: usize,
    weapons: &'static [(&'static str, usize)],
    /// The item, and which of the limits is its own.
    ammo: &'static [(&'static str, usize, usize)],
    carried: &'static [(&'static str, usize)],
}

const GAMES: [Game; 4] = [
    Game {
        kind: KIND,
        size: 5384,
        build: b"Oct 16 1998\0",
        health: 2308,
        items: 2320,
        limits: 3344,
        weapons: &[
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
        ],
        ammo: &[("Shells", 18, 1), ("Bullets", 19, 0), ("Grenades", 12, 3), ("Rockets", 21, 2), ("Cells", 20, 4), ("Slugs", 22, 5)],
        carried: &[("Quad Damage", 23), ("Invulnerability", 24), ("Silencer", 25), ("Rebreather", 26), ("Environment Suit", 27)],
    },
    Game {
        kind: "Quake II: The Reckoning save",
        size: 5392,
        build: b"May 16 1998\0",
        health: 2308,
        items: 2320,
        limits: 3344,
        weapons: &[
            ("Shotgun", 8),
            ("Super Shotgun", 9),
            ("Machinegun", 10),
            ("Chaingun", 11),
            ("Grenade Launcher", 14),
            ("Rocket Launcher", 15),
            ("HyperBlaster", 16),
            ("Ionripper", 17),
            ("Railgun", 18),
            ("Phalanx", 19),
            ("BFG10K", 20),
            ("Blaster", 7),
        ],
        ammo: &[("Shells", 21, 1), ("Bullets", 22, 0), ("Grenades", 12, 3), ("Traps", 13, 7), ("Rockets", 24, 2), ("Cells", 23, 4), ("Slugs", 25, 5), ("Mag Slugs", 26, 6)],
        carried: &[("Quad Damage", 27), ("DualFire Damage", 28), ("Invulnerability", 29), ("Silencer", 30), ("Rebreather", 31), ("Environment Suit", 32)],
    },
    Game {
        kind: "Quake II: Ground Zero save",
        size: 5436,
        build: b"Sep  1 1998\0",
        health: 2308,
        items: 2320,
        limits: 3344,
        weapons: &[
            ("Chainfist", 21),
            ("Shotgun", 8),
            ("Super Shotgun", 9),
            ("Machinegun", 10),
            ("Chaingun", 11),
            ("ETF Rifle", 12),
            ("Grenade Launcher", 14),
            ("Prox Launcher", 15),
            ("Rocket Launcher", 16),
            ("HyperBlaster", 17),
            ("Plasma Beam", 18),
            ("Railgun", 19),
            ("BFG10K", 20),
            ("Disruptor", 22),
            ("Blaster", 7),
        ],
        ammo: &[
            ("Shells", 23, 1),
            ("Bullets", 24, 0),
            ("Grenades", 13, 3),
            ("Rockets", 26, 2),
            ("Cells", 25, 4),
            ("Slugs", 27, 5),
            ("Flechettes", 28, 16),
            ("Prox", 29, 14),
            ("Tesla", 30, 13),
            ("Rounds", 32, 17),
        ],
        carried: &[],
    },
    Game {
        kind: "Zaero save",
        size: 5428,
        build: b"Aug  4 1998\0",
        health: 2312,
        items: 2324,
        limits: 3348,
        weapons: &[
            ("Flare Gun", 8),
            ("Shotgun", 10),
            ("Super Shotgun", 11),
            ("Machinegun", 12),
            ("Chaingun", 13),
            ("Grenade Launcher", 16),
            ("Rocket Launcher", 17),
            ("HyperBlaster", 18),
            ("Railgun", 19),
            ("Sniper Rifle", 20),
            ("BFG10K", 21),
            ("Sonic Cannon", 22),
            ("Blaster", 9),
        ],
        ammo: &[
            ("Shells", 25, 1),
            ("Bullets", 26, 0),
            ("Flares", 24, 3),
            ("Grenades", 14, 4),
            ("Laser Trip Bombs", 15, 7),
            ("Rockets", 28, 2),
            ("Cells", 27, 5),
            ("Slugs", 29, 6),
            ("A2K", 23, 8),
            ("EMP Nuke", 30, 9),
        ],
        carried: &[],
    },
];
/// Body, combat and jacket armour, with the most each protects.
const ARMOR: [(&str, usize, i64); 3] = [("Jacket Armor", 3, 50), ("Combat Armor", 2, 100), ("Body Armor", 1, 200)];

fn le(d: &[u8], at: usize) -> i64 {
    i32::from_le_bytes(d[at..at + 4].try_into().expect("four bytes")).into()
}

fn game(d: &[u8]) -> Option<&'static Game> {
    GAMES.iter().find(|g| {
        let limit = |i: usize| le(d, g.limits + 4 * i);
        d.len() == g.size && d.starts_with(g.build) && g.ammo.iter().all(|&(_, item, i)| limit(i) <= 300 && (0..=limit(i)).contains(&le(d, g.items + 4 * item)))
    })
}

pub fn looks(d: &[u8]) -> bool {
    game(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let g = game(d).ok_or("This Quake II save is laid out in a way this editor does not know.")?;
    let mut b = Builder::new(d);
    let item = |i: usize| g.items + 4 * i;
    b.info(&["Player", "Maximum health"], le(d, g.health));
    for (name, i, most) in ARMOR {
        // Only one kind is worn at a time. Shards can take it over what a full suit gives.
        if le(d, item(i)) > 0 {
            b.ranged(&["Armor", name], item(i), Kind::U32, 1, most.max(le(d, item(i))));
        }
    }
    for &(name, i, limit) in g.ammo {
        b.ranged(&["Ammo", name], item(i), Kind::U32, 0, le(d, g.limits + 4 * limit));
    }
    for &(name, i) in g.weapons {
        // Picking up the same weapon again counts up, so an owned one keeps its number.
        let owned = le(d, item(i)).max(1) as u64;
        b.pick(&["Weapons", name, "Owned"], item(i), Kind::U32, &[("Not found".into(), 0), ("Owned".into(), owned)]);
    }
    for &(name, i) in g.carried {
        b.info(&["Carried", name], le(d, item(i)));
    }
    Ok(b.finish(g.kind, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ammo_and_weapons_change() {
        let Game { size, build, items, limits, .. } = GAMES[0];
        let mut d = vec![0; size];
        d[..build.len()].copy_from_slice(build);
        let mut put = |at: usize, v: u8| d[at] = v;
        for (i, v) in [200, 100, 50, 50, 200, 50].into_iter().enumerate() {
            put(limits + 4 * i, v);
        }
        put(items + 28, 1);
        put(items + 32, 4);
        put(items + 72, 40);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.view.pointer("/Armor/Body Armor").is_none());
        assert!(doc.set("/Ammo/Shells", 101.into()).is_err());
        doc.set("/Ammo/Shells", 100.into()).unwrap();
        doc.set("/Weapons/Railgun/Owned", "Owned".into()).unwrap();
        doc.set("/Weapons/Shotgun/Owned", "Not found".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let changed: Vec<_> = (0..size).filter(|&i| out[i] != d[i]).map(|i| (i - items, out[i])).collect();
        assert_eq!(changed, [(32, 0), (64, 1), (72, 100)]);
    }

    /// A save of each game with all ammunition at half of what fits.
    fn blank(g: &Game) -> Vec<u8> {
        let mut d = vec![0; g.size];
        d[..g.build.len()].copy_from_slice(g.build);
        let mut put = |at: usize, v: u8| d[at] = v;
        put(g.items + 4 * g.weapons[0].1, 1);
        for (_, item, limit) in g.ammo {
            put(g.items + 4 * item, 25);
            put(g.limits + 4 * limit, 50);
        }
        d
    }

    #[test]
    fn the_mission_packs_open() {
        for g in &GAMES {
            let d = blank(g);
            let mut doc = parse(&d).unwrap();
            assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (g.kind, d.clone()));
            for (name, ..) in g.ammo {
                assert_eq!(doc.view["Ammo"][name], 25, "{name}");
                assert!(doc.set(&format!("/Ammo/{name}"), 51.into()).is_err());
            }
            doc.set(&format!("/Weapons/{}/Owned", g.weapons[1].0), "Owned".into()).unwrap();
            assert_eq!(doc.to_bytes().unwrap()[g.items + 4 * g.weapons[1].1], 1);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        for g in &GAMES {
            crate::edit_fuzz::edits_hold("game.ssv", &blank(g), 10);
        }
    }
}
