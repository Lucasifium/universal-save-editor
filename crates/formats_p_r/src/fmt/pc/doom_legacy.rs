//! Saves of Doom Legacy (`doomsav<number>.dsg`), a port that also runs Heretic: the level first, then the
//! player, where values that are zero are left out and flagged as such. The level follows.

use super::super::fields::{Builder, Checksum, Kind};
use super::{Walk, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const HERETIC: &str = "Heretic save";
const VERSIONS: [&[u8]; 2] = [b"version 132", b"version 142"];
/// The numbers of the weapon slots in the order they are picked, always there.
const FAVOURITES: &[u8] = b"014576328";

const WEAPONS: [(&str, u32); 7] =
    [("Shotgun", 2), ("Super shotgun", 8), ("Chaingun", 3), ("Rocket launcher", 4), ("Plasma rifle", 5), ("BFG 9000", 6), ("Chainsaw", 7)];
const HERETIC_WEAPONS: [(&str, u32); 6] = [
    (tx("Gauntlets of the Necromancer"), 7),
    (tx("Ethereal Crossbow"), 2),
    (tx("Dragon Claw"), 3),
    (tx("Hellstaff"), 4),
    (tx("Phoenix Rod"), 5),
    (tx("Firemace"), 6),
];
const AMMO: [(&str, usize); 4] = [("Bullets", 0), ("Shells", 1), ("Rockets", 3), ("Cells", 2)];
const HERETIC_AMMO: [&str; 6] =
    [tx("Wand crystals"), tx("Ethereal arrows"), tx("Claw orbs"), tx("Hellstaff runes"), tx("Flame orbs"), tx("Mace spheres")];
const KEYS: [&str; 6] = ["Blue keycard", "Yellow keycard", "Red keycard", "Blue skull key", "Yellow skull key", "Red skull key"];
const ARTIFACTS: [&str; 10] = [
    tx("Ring of Invincibility"),
    tx("Shadowsphere"),
    tx("Quartz Flask"),
    tx("Mystic Urn"),
    tx("Tome of Power"),
    tx("Torch"),
    tx("Time Bomb of the Ancients"),
    tx("Morph Ovum"),
    tx("Wings of Wrath"),
    tx("Chaos Device"),
];
/// The game carries no more than this many of one artifact.
const MOST_ARTIFACTS: i64 = 16;

/// Where the parts of a save stand.
struct Player {
    map: usize,
    health: usize,
    keys: usize,
    ammo: usize,
    /// Kills, items and secrets.
    done: [u32; 3],
    weapons: usize,
    /// Kind and count of each artifact, in Heretic.
    bag: Vec<usize>,
    heretic: bool,
}

/// Reads the player from the skill byte at `at` on.
fn player(d: &[u8], at: usize) -> Option<Player> {
    let mut w = Walk { d, at };
    let (skill, episode, map) = (w.u8()?, w.u8()?, w.u8()?);
    // One player, the others empty.
    (skill <= 4 && (1..=6).contains(&episode) && (1..=99).contains(&map) && w.u32()? == 1).then_some(())?;
    w.take(5)?;
    let kept = w.u32()?;
    (kept < 1 << 18).then_some(())?;
    w.take(4)?;
    let health = w.at;
    let head = w.take(5)?;
    ((1..=200).contains(&head[0]) && head[1] == 0 && head[2] <= 200 && head[3] == 0 && head[4] <= 2).then_some(())?;
    w.take(4 * (kept & 0xFF).count_ones() as usize)?;
    let keys = w.at;
    (w.u8()? < 0x40 && w.u8()? <= 8 && w.u8()? <= 10).then_some(())?;
    w.take(67)?;
    (w.take(9)? == FAVOURITES).then_some(())?;
    let ammo = w.at;
    let mut most = vec![];
    for pair in w.take(24)?.chunks(4) {
        let (held, max) = (u16::from_le_bytes([pair[0], pair[1]]), u16::from_le_bytes([pair[2], pair[3]]));
        (held <= max && max <= 600).then_some(())?;
        most.push(max);
    }
    let heretic = most[4] > 0;
    let mut done = [0; 3];
    for bit in 8..18 {
        if kept >> bit & 1 != 0 {
            let v = w.u32()?;
            if (9..12).contains(&bit) {
                done[bit - 9] = v;
            }
        }
    }
    w.take(1 + 28)?;
    let weapons = w.at;
    // The fist and the pistol, or their like, are never lost.
    (w.u8()? & 3 == 3).then_some(())?;
    w.u8()?;
    let mut bag = vec![];
    if heretic {
        for _ in 0..w.u8()? {
            bag.push(w.at);
            let a = w.take(2)?;
            ((1..=10).contains(&a[0]) && (1..=16).contains(&a[1])).then_some(())?;
        }
    }
    Some(Player { map: at + 1, health, keys, ammo, done, weapons, bag, heretic })
}

fn find(d: &[u8]) -> Option<Player> {
    let version = d.get(24..35)?;
    VERSIONS.contains(&version).then_some(())?;
    // What stands between the version and the level has another length in every release.
    let spot = memchr::memmem::find(d.get(..600.min(d.len()))?, FAVOURITES)?;
    (100..spot.saturating_sub(60)).find_map(|at| player(d, at).filter(|p| p.ammo == spot + FAVOURITES.len()))
}

pub fn looks(d: &[u8]) -> bool {
    find(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let p = find(d).ok_or(ODD)?;
    let u16_at = |at: usize| i64::from(u16::from_le_bytes([d[at], d[at + 1]]));
    let who = if p.heretic { "Corvus" } else { "Marine" };
    let mut b = Builder::new(d);
    // The level holds the health a second time, at a place of its own.
    b.info(&[who, "Health"], u16_at(p.health));
    b.ranged(&[who, "Armor"], p.health + 2, Kind::U16, 0, 200);
    if p.heretic {
        b.pick(&[who, "Armor type"], p.health + 4, Kind::U8, &[("No armor", 0), (tx("Silver Shield"), 1), (tx("Enchanted Shield"), 2)].map(|(n, v)| (n.into(), v)));
    } else {
        b.pick(&[who, "Armor type"], p.health + 4, Kind::U8, &[("No armor", 0), ("Green armor", 1), ("Blue armor", 2)].map(|(n, v)| (n.into(), v)));
        b.info(&[who, "Backpack"], d[p.weapons + 1] & 2 != 0);
    }
    let ammo: Vec<(&str, usize)> = if p.heretic { HERETIC_AMMO.into_iter().zip(0..).collect() } else { AMMO.to_vec() };
    for (name, i) in ammo {
        b.ranged(&["Ammo", name], p.ammo + 4 * i, Kind::U16, 0, u16_at(p.ammo + 4 * i + 2));
    }
    for &(name, bit) in if p.heretic { &HERETIC_WEAPONS[..] } else { &WEAPONS } {
        b.tick(&["Weapons", name, "Owned"], p.weapons, Kind::U16, bit);
    }
    if !p.heretic {
        for (bit, name) in (0..).zip(KEYS) {
            b.tick(&["Keys", name, "Owned"], p.keys, Kind::U8, bit);
        }
    }
    for at in p.bag {
        b.ranged(&["Artifacts", ARTIFACTS[usize::from(d[at]) - 1]], at + 1, Kind::U8, 1, MOST_ARTIFACTS);
    }
    b.info(&["Save", "Episode"], d[p.map]);
    b.info(&["Save", "Map"], d[p.map + 1]);
    for (name, n) in ["Kills", "Items", "Secrets"].into_iter().zip(p.done) {
        b.info(&["Save", name], n);
    }
    let title: String = d[..24].iter().take_while(|b| **b != 0).filter(|b| (32..127).contains(*b)).map(|b| char::from(*b)).collect();
    b.info(&["Save", "Title"], title.trim());
    Ok(b.finish(if p.heretic { HERETIC } else { super::super::doom::KIND }, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(heretic: bool) -> Vec<u8> {
        let mut d = b"LEVEL 5".to_vec();
        d.resize(24, 0);
        d.extend(b"version 132\0\0\0\0\0");
        d.resize(149, 7);
        d.extend([2, 1, 5, 1, 0, 0, 0, 30, 0, 0, 0, 9]);
        // Kept: one power and the kills.
        d.extend([0x02, 0x02, 0, 0, 0, 0, 0, 0]);
        d.extend([191, 0, 96, 0, 2]);
        d.extend([1, 0, 0, 0, 4, 2, 10]);
        d.extend([0; 67]);
        d.extend(FAVOURITES);
        for (n, most) in [(50u16, 100u16), (10, 50), (0, 200), (3, 200)] {
            d.extend(n.to_le_bytes());
            d.extend(most.to_le_bytes());
        }
        d.extend(if heretic { [0, 0, 20, 0, 0, 0, 150, 0] } else { [0; 8] });
        d.extend([54, 0, 0, 0]);
        d.extend([0; 29]);
        d.extend([0x9F, 0x01]);
        d.extend(if heretic { &[2, 3, 5, 10, 1][..] } else { &[][..] });
        d.extend([0x3E, 0, 0x30, 0x50]);
        d
    }

    #[test]
    fn the_marine_and_corvus_change() {
        for (heretic, armor, weapon, ammo) in [(false, "/Marine/Armor", "/Weapons/BFG 9000/Owned", "/Ammo/Shells"), (true, "/Corvus/Armor", "/Weapons/Firemace/Owned", "/Ammo/Ethereal arrows")] {
            let d = sample(heretic);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.kind_name, if heretic { "Heretic save" } else { "Doom save" });
            assert_eq!((&doc.view["Save"]["Kills"], &doc.view["Save"]["Map"]), (&54.into(), &5.into()));
            doc.set(armor, 200.into()).unwrap();
            doc.set(weapon, true.into()).unwrap();
            assert!(doc.set(ammo, 51.into()).is_err());
            doc.set(ammo, 50.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(parse(&out).unwrap().view, doc.view);
            assert_eq!((0..d.len()).filter(|&i| out[i] != d[i]).count(), 3);
        }
        assert_eq!(parse(&sample(true)).unwrap().view["Artifacts"]["Quartz Flask"], 5);
        assert_eq!(parse(&sample(false)).unwrap().view["Keys"]["Red keycard"]["Owned"], true);
    }

    #[test]
    fn a_cut_save_never_panics() {
        for d in [sample(false), sample(true)] {
            for n in 0..d.len() {
                let _ = parse(&d[..n]);
            }
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        for heretic in [false, true] {
            crate::edit_fuzz::edits_hold("doomsav0.dsg", &sample(heretic), 30);
        }
    }
}
