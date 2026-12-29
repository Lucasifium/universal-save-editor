//! Doom and Doom II saves (`doomsav<number>.dsg`), from the first release on: a description, the version, the map and then the
//! game's own records in memory order. The player comes first; the marine standing in the level
//! further on has the same health again, and the game takes damage off both.

use super::bytes::i32_at;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Doom save";

const WEAPONS: [(&str, usize); 7] =
    [("Shotgun", 2), ("Super shotgun", 8), ("Chaingun", 3), ("Rocket launcher", 4), ("Plasma rifle", 5), ("BFG 9000", 6), ("Chainsaw", 7)];
const AMMO: [(&str, usize); 4] = [("Bullets", 0), ("Shells", 1), ("Rockets", 3), ("Cells", 2)];
const KEYS: [&str; 6] = ["Blue keycard", "Yellow keycard", "Red keycard", "Blue skull key", "Yellow skull key", "Red skull key"];
const ARMOR: [(&str, u64); 3] = [("No armor", 0), ("Green armor", 1), ("Blue armor", 2)];

// Inside the player's record.
const HEALTH: usize = 32;
const ARMOR_POINTS: usize = 36;
const ARMOR_KIND: usize = 40;
const HAS_KEYS: usize = 68;
const BACKPACK: usize = 92;
const OWNED: usize = 120;
const HAS_AMMO: usize = 156;
const MOST_AMMO: usize = 172;
const KILLS: usize = 204;
const PLAYER: usize = 280;
// Inside the record of a thing in the level.
const RADIUS: usize = 64;
const THING_HEALTH: usize = 108;
const THING_PLAYER: usize = 132;
const THING: usize = 156;

/// Where the parts of a save stand.
struct Head {
    title: usize,
    map: usize,
    /// The player's record. `first` counts for the releases before 1.3, whose record starts a
    /// little earlier or later but is the same from the health on.
    at: usize,
    /// Doom before the super shotgun: one weapon fewer, so everything behind them is closer.
    first: bool,
}

impl Head {
    fn weapons(&self) -> usize {
        if self.first { 8 } else { 9 }
    }

    /// The place of a field that comes after the weapons.
    fn late(&self, field: usize) -> usize {
        self.at + field - 4 * (9 - self.weapons())
    }
}

/// Classic releases have 24 bytes of description, a version and the skill, episode and map; the
/// ones with Doom 3 have 64, and one more byte before the map. Versions 1.1 and 1.2 pack their
/// records differently, and the first release has 16 bytes of description and no version.
fn head(d: &[u8]) -> Option<Head> {
    let classic = |at: usize, v: &[u8]| d.get(at..at + v.len()) == Some(v);
    let h = if classic(24, b"version 101\0") {
        Head { title: 24, map: 42, at: 60, first: true }
    } else if classic(24, b"version 102\0") {
        Head { title: 24, map: 42, at: 50, first: true }
    } else if classic(24, b"version 1") {
        Head { title: 24, map: 42, at: 52, first: false }
    } else if classic(64, b"version 1") {
        Head { title: 24, map: 83, at: 92, first: false }
    } else if matches!(d.get(16..19)?, [0..=4, 1..=3, 1..=9]) {
        Head { title: 16, map: 18, at: 54, first: true }
    } else {
        return None;
    };
    // One player, the others empty.
    (d.get(h.map + 1..h.map + 5)? == [1, 0, 0, 0]).then_some(())?;
    let flags = |from: usize, n: usize| (0..n).all(|i| matches!(i32_at(d, h.at + from + 4 * i), Some(0 | 1)));
    let ammo = (0..4).all(|i| {
        let (held, most) = (i32_at(d, h.late(HAS_AMMO) + 4 * i), i32_at(d, h.late(MOST_AMMO) + 4 * i));
        held.zip(most).is_some_and(|(n, most)| (0..=most).contains(&n) && most <= 65_535)
    });
    (d.len() > h.at + PLAYER && (1..=200).contains(&i32_at(d, h.at + HEALTH)?) && flags(HAS_KEYS, 6) && flags(OWNED, h.weapons()) && ammo).then_some(h)
}

/// Where the marine's own health stands: the one thing of that size that belongs to the player.
fn marine(d: &[u8], player: usize) -> Option<usize> {
    let size = [0, 0, 16, 0, 0, 0, 56, 0];
    let health = i32_at(d, player + HEALTH)?;
    let mut found = memchr::memmem::find_iter(&d[player + PLAYER..], &size)
        .filter_map(|at| (player + PLAYER + at).checked_sub(RADIUS))
        .filter(|at| at + THING <= d.len() && i32_at(d, at + THING_PLAYER) == Some(1) && i32_at(d, at + THING_HEALTH) == Some(health));
    let first = found.next()?;
    found.next().is_none().then_some(first + THING_HEALTH)
}

pub fn looks(d: &[u8]) -> bool {
    head(d).is_some_and(|h| marine(d, h.at).is_some())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = "This Doom save is laid out in a way this editor does not know.";
    let h = head(d).ok_or(bad)?;
    let at = h.at;
    let marine = marine(d, at).ok_or(bad)?;
    let mut b = Builder::new(d);
    b.ranged(&["Marine", "Health"], at + HEALTH, Kind::U32, 1, 200);
    b.mirror(&["Marine", "Health"], marine);
    b.ranged(&["Marine", "Armor"], at + ARMOR_POINTS, Kind::U32, 0, 200);
    b.pick(&["Marine", "Armor type"], at + ARMOR_KIND, Kind::U32, &ARMOR.map(|(n, v)| (n.to_string(), v)));
    b.info(&["Marine", "Backpack"], i32_at(d, at + BACKPACK) == Some(1));
    for (name, i) in AMMO {
        let most = i32_at(d, h.late(MOST_AMMO) + 4 * i).unwrap_or_default();
        b.ranged(&["Ammo", name], h.late(HAS_AMMO) + 4 * i, Kind::U32, 0, most.into());
    }
    for (name, i) in WEAPONS.into_iter().filter(|w| w.1 < h.weapons()) {
        b.tick(&["Weapons", name, "Owned"], at + OWNED + 4 * i, Kind::U32, 0);
    }
    for (i, name) in KEYS.into_iter().enumerate() {
        b.tick(&["Keys", name, "Owned"], at + HAS_KEYS + 4 * i, Kind::U32, 0);
    }
    b.info(&["Save", "Map"], d[h.map]);
    for (i, name) in ["Kills", "Items", "Secrets"].into_iter().enumerate() {
        b.info(&["Save", name], i32_at(d, h.late(KILLS) + 4 * i).unwrap_or_default());
    }
    // The first releases mark a capital letter with a byte that isn't a letter.
    let title: String = d[..h.title].iter().take_while(|b| **b != 0).filter(|b| (32..127).contains(*b)).map(|b| char::from(*b)).collect();
    b.info(&["Save", "Title"], title.trim());
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(classic: bool) -> Vec<u8> {
        let mut d = b"10: Refueling Base".to_vec();
        d.resize(if classic { 24 } else { 64 }, 0);
        d.extend(b"version 109\0\0\0\0\0");
        d.extend(if classic { &[3u8, 1, 10][..] } else { &[3, 2, 1, 10] });
        d.extend([1, 0, 0, 0, 0, 180, 166]);
        d.resize(d.len().next_multiple_of(4), 0);
        let at = d.len();
        d.resize(at + PLAYER + 40, 0);
        let put = |d: &mut Vec<u8>, at: usize, v: i32| d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        for (o, v) in [(HEALTH, 44), (ARMOR_POINTS, 80), (ARMOR_KIND, 1), (OWNED, 1), (OWNED + 4, 1), (HAS_AMMO, 150), (HAS_AMMO + 4, 5)] {
            put(&mut d, at + o, v);
        }
        for (i, v) in [200, 50, 300, 50].into_iter().enumerate() {
            put(&mut d, at + MOST_AMMO + 4 * i, v);
        }
        let thing = d.len();
        d.resize(thing + THING + 9, 0);
        for (o, v) in [(RADIUS, 16 << 16), (RADIUS + 4, 56 << 16), (THING_HEALTH, 44), (THING_PLAYER, 1)] {
            put(&mut d, thing + o, v);
        }
        d
    }

    /// A save of a release before 1.3: no super shotgun, and the record in another place.
    fn first_release(version: &[u8], map: usize, at: usize) -> Vec<u8> {
        let mut d = vec![0u8; at + PLAYER + 40 + THING + 9];
        d[..7].copy_from_slice(b"\xB6HANGAR");
        if !version.is_empty() {
            d[24..24 + version.len()].copy_from_slice(version);
        }
        d[map - 2..map + 2].copy_from_slice(&[3, 1, 7, 1]);
        let thing = at + PLAYER + 40;
        let put = |d: &mut Vec<u8>, at: usize, v: i32| d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        for (o, v) in [(HEALTH, 53), (ARMOR_POINTS, 99), (ARMOR_KIND, 1), (OWNED, 1), (OWNED + 28, 1), (152, 50), (156, 14), (168, 200), (172, 50), (176, 300), (180, 50), (200, 15)] {
            put(&mut d, at + o, v);
        }
        for (o, v) in [(RADIUS, 16 << 16), (RADIUS + 4, 56 << 16), (THING_HEALTH, 53), (THING_PLAYER, 1)] {
            put(&mut d, thing + o, v);
        }
        d
    }

    #[test]
    fn the_first_releases_open() {
        for (version, map, at) in [(&b"version 101"[..], 42, 60), (b"version 102", 42, 50), (b"", 18, 54)] {
            let d = first_release(version, map, at);
            assert!(looks(&d), "{at}");
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            let read = |p: &str| doc.view.pointer(p).cloned().unwrap_or_default();
            assert_eq!((read("/Ammo/Bullets"), read("/Ammo/Shells"), read("/Save/Kills")), (50.into(), 14.into(), 15.into()));
            assert_eq!((read("/Save/Title"), read("/Weapons/Chainsaw/Owned")), ("HANGAR".into(), true.into()));
            assert!(doc.view.pointer("/Weapons/Super shotgun").is_none());
            doc.set("/Marine/Health", 200.into()).unwrap();
            doc.set("/Ammo/Cells", 300.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(out[at + HEALTH], 200);
            assert_eq!(out[at + 160..at + 162], 300u16.to_le_bytes());
            assert!(looks(&out));
            for n in 0..d.len() {
                looks(&d[..n]);
            }
        }
    }

    #[test]
    fn the_marine_in_the_level_gets_the_same_health() {
        for classic in [true, false] {
            let d = sample(classic);
            assert!(looks(&d), "classic: {classic}");
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view.pointer("/Save/Map").unwrap(), 10);
            assert!(doc.set("/Ammo/Bullets", 201.into()).is_err());
            doc.set("/Marine/Health", 200.into()).unwrap();
            doc.set("/Weapons/BFG 9000/Owned", true.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 3);
            assert!(looks(&out));
            for n in 0..d.len() {
                looks(&d[..n]);
            }
        }
    }
}
