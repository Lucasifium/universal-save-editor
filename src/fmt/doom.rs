//! Doom and Doom II saves (`doomsav<number>.dsg`): a description, the version, the map and then the
//! game's own records in memory order. The player comes first; the marine standing in the level
//! further on has the same health again, and the game takes damage off both.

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

fn le(d: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// Where the map's number and the player's record stand. Classic releases have 24 bytes of
/// description; the ones with Doom 3 have 64, and one more byte before the map.
fn head(d: &[u8]) -> Option<(usize, usize)> {
    let (_, map) = [(24, 42), (64, 83)].into_iter().find(|(at, _)| d.get(*at..at + 9) == Some(b"version 1"))?;
    // One player, the others empty; then the time in three bytes, and the record on a full word.
    (d.get(map + 1..map + 5)? == [1, 0, 0, 0]).then_some(())?;
    let at = (map + 8).next_multiple_of(4);
    let flags = |from: usize, n: usize| (0..n).all(|i| matches!(le(d, at + from + 4 * i), Some(0 | 1)));
    let ammo = (0..4).all(|i| le(d, at + HAS_AMMO + 4 * i).zip(le(d, at + MOST_AMMO + 4 * i)).is_some_and(|(n, most)| (0..=most).contains(&n) && most <= 600));
    (d.len() > at + PLAYER && (1..=200).contains(&le(d, at + HEALTH)?) && flags(HAS_KEYS, 6) && flags(OWNED, 9) && ammo).then_some((map, at))
}

/// Where the marine's own health stands: the one thing of that size that belongs to the player.
fn marine(d: &[u8], player: usize) -> Option<usize> {
    let size = [0, 0, 16, 0, 0, 0, 56, 0];
    let health = le(d, player + HEALTH)?;
    let mut found = memchr::memmem::find_iter(&d[player + PLAYER..], &size)
        .filter_map(|at| (player + PLAYER + at).checked_sub(RADIUS))
        .filter(|at| at + THING <= d.len() && le(d, at + THING_PLAYER) == Some(1) && le(d, at + THING_HEALTH) == Some(health));
    let first = found.next()?;
    found.next().is_none().then_some(first + THING_HEALTH)
}

pub fn looks(d: &[u8]) -> bool {
    head(d).is_some_and(|(_, at)| marine(d, at).is_some())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = "This Doom save is laid out in a way this editor does not know.";
    let (map, at) = head(d).ok_or(bad)?;
    let marine = marine(d, at).ok_or(bad)?;
    let mut b = Builder::new(d);
    b.ranged(&["Marine", "Health"], at + HEALTH, Kind::U32, 1, 200);
    b.mirror(&["Marine", "Health"], marine);
    b.ranged(&["Marine", "Armor"], at + ARMOR_POINTS, Kind::U32, 0, 200);
    b.pick(&["Marine", "Armor type"], at + ARMOR_KIND, Kind::U32, &ARMOR.map(|(n, v)| (n.to_string(), v)));
    b.info(&["Marine", "Backpack"], le(d, at + BACKPACK) == Some(1));
    for (name, i) in AMMO {
        let most = le(d, at + MOST_AMMO + 4 * i).unwrap_or_default();
        b.ranged(&["Ammo", name], at + HAS_AMMO + 4 * i, Kind::U32, 0, most.into());
    }
    for (name, i) in WEAPONS {
        b.tick(&["Weapons", name, "Owned"], at + OWNED + 4 * i, Kind::U32, 0);
    }
    for (i, name) in KEYS.into_iter().enumerate() {
        b.tick(&["Keys", name, "Owned"], at + HAS_KEYS + 4 * i, Kind::U32, 0);
    }
    b.info(&["Save", "Map"], d[map]);
    for (i, name) in ["Kills", "Items", "Secrets"].into_iter().enumerate() {
        b.info(&["Save", name], le(d, at + KILLS + 4 * i).unwrap_or_default());
    }
    let title = d[..24].split(|b| *b == 0).next().unwrap_or_default();
    b.info(&["Save", "Title"], String::from_utf8_lossy(title).trim());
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
        let mut put = |d: &mut Vec<u8>, at: usize, v: i32| d[at..at + 4].copy_from_slice(&v.to_le_bytes());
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
