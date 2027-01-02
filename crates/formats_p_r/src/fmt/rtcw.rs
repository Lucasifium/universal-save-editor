//! Return to Castle Wolfenstein saves (`.svg`): the map, times and a few lines for the menu, then
//! every entity, the player's own record and the state of the other characters. Records are packed:
//! a count followed by that many bytes, or a count with its top bit set for as many zeros. The
//! health stands in the player's record and in the first entity.

use super::bytes::size_at;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "Return to Castle Wolfenstein save";

const VERSION: usize = 17;
/// The size of an entity and of the player's record once unpacked.
const ENTITY: usize = 1416;
const CLIENT: usize = 2096;
const ENTITY_HEALTH: usize = 4 * 246;

const HEALTH: usize = 4 * 52;
const ARMOR: usize = 4 * 54;
const MOST_HEALTH: usize = 4 * 58;
const AMMO: usize = 4 * 100;
const LOADED: usize = 4 * 164;
const OWNED: usize = 4 * 245;

/// Rounds carried apart from what is loaded, kept with the first weapon that fires them.
const ROUNDS: [(usize, &str, i64); 6] = [
    (2, "9 mm rounds", 300),
    (4, "7.92 mm rounds", 200),
    (11, ".45 rounds", 300),
    (13, "Snooper rounds", 10),
    (7, "Panzerfaust rockets", 5),
    (8, "Venom rounds", 1000),
];
/// Kept as if they were loaded, with nothing in reserve.
const IN_HAND: [(usize, &str, i64); 4] =
    [(6, "Stick grenades", 15), (14, "Pineapple grenades", 15), (9, "Flamethrower fuel", 150), (10, "Tesla charge", 300)];
const WEAPONS: [(u32, &str); 15] = [
    (2, "Luger"),
    (19, "Luger silencer"),
    (11, "Colt"),
    (20, "Second Colt"),
    (3, "MP40"),
    (12, "Thompson"),
    (18, "Sten"),
    (4, "Mauser"),
    (15, "Mauser scope"),
    (13, "Snooper rifle"),
    (5, "FG42"),
    (7, "Panzerfaust"),
    (8, "Venom gun"),
    (9, "Flamethrower"),
    (10, "Tesla gun"),
];

/// A packed record at `at`, its length first.
fn record(d: &[u8], at: usize, size: usize) -> Option<(Range<usize>, Vec<u8>)> {
    let start = at + 4;
    let raw = d.get(start..start.checked_add(size_at(d, at)?)?)?;
    let (mut out, mut i) = (Vec::with_capacity(size), 0);
    while let Some(&n) = raw.get(i) {
        let count = usize::from(n & 0x7f);
        i += 1;
        if n & 0x80 != 0 {
            out.resize(out.len() + count, 0);
        } else {
            out.extend_from_slice(raw.get(i..i + count)?);
            i += count;
        }
        if out.len() > size {
            return None;
        }
    }
    (out.len() == size).then_some((start..start + raw.len(), out))
}

fn pack(d: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    let mut rest = d;
    while let Some(first) = rest.first() {
        let count = rest.iter().take(127).take_while(|b| (**b == 0) == (*first == 0)).count();
        if *first == 0 {
            out.push(0x80 | count as u8);
        } else {
            out.push(count as u8);
            out.extend_from_slice(&rest[..count]);
        }
        rest = &rest[count..];
    }
    out
}

struct Save {
    /// The lines the menu shows: the map, the time and the health.
    about: Range<usize>,
    entity: (Range<usize>, Vec<u8>),
    client: (Range<usize>, Vec<u8>),
}

fn open(d: &[u8]) -> Option<Save> {
    if size_at(d, 0)? != VERSION {
        return None;
    }
    // The map, the times and the episode come first; after the lines the date and the music.
    let about = size_at(d, 80).filter(|n| *n < 1024)?;
    let fog_at = 84 + about + 36 + 64;
    // With no fog to save the text is `none`, though its length is zero.
    let fog = match size_at(d, fog_at)? {
        0 => 4,
        n if n < 1024 => n,
        _ => return None,
    };
    let at = fog_at + 4 + fog + 4;
    if size_at(d, at)? != ENTITY || size_at(d, at + 4)? != 0 {
        return None;
    }
    let entity = record(d, at + 8, ENTITY)?;
    // The end of the entities, the size of a client's record and the first client's number.
    let mut mark = vec![0xff; 4];
    mark.extend((CLIENT as u32).to_le_bytes());
    mark.extend([0; 4]);
    let from = entity.0.end;
    let mut found = memchr::memmem::find_iter(&d[from..], &mark).filter_map(|i| record(d, from + i + mark.len(), CLIENT));
    let client = found.next().filter(|_| found.next().is_none())?;
    let whole = size_at(&client.1, HEALTH)? as i32;
    let sound = (1..=200).contains(&whole)
        && size_at(&entity.1, ENTITY_HEALTH)? as i32 == whole
        && size_at(&client.1, ARMOR)? <= 200
        && ROUNDS.iter().all(|(i, _, most)| size_at(&client.1, AMMO + 4 * i).is_some_and(|n| n as i64 <= *most))
        && IN_HAND.iter().all(|(i, _, most)| size_at(&client.1, LOADED + 4 * i).is_some_and(|n| n as i64 <= *most));
    sound.then_some(Save { about: 84..84 + about, entity, client })
}

pub fn looks(d: &[u8]) -> bool {
    open(d).is_some()
}

fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    // An empty result is reported as a save that could not be written.
    let Some(save) = open(outer) else { return vec![] };
    let mut out = outer.to_vec();
    // Grenades are a weapon held only while there is at least one: the first one added needs
    // its weapon bit, or the game will not let it be chosen.
    let mut inner = inner.to_vec();
    for (i, ..) in &IN_HAND[..2] {
        let at = LOADED + 4 * i;
        if inner[at..at + 4] != save.client.1[at..at + 4] && inner[at..at + 4] != [0; 4] {
            inner[OWNED + i / 8] |= 1 << (i % 8);
        }
    }
    let inner = &inner[..];
    let mut body = save.entity.1.clone();
    body[ENTITY_HEALTH..ENTITY_HEALTH + 4].copy_from_slice(&inner[HEALTH..HEALTH + 4]);
    // The player's record is the later one, so the place of the entity still holds after it.
    for ((at, old), new) in [(&save.client, inner), (&save.entity, &body[..])] {
        if old != new {
            let packed = pack(new);
            out.splice(at.start - 4..at.end, (packed.len() as u32).to_le_bytes().into_iter().chain(packed));
        }
    }
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let save = open(d).ok_or(problem!(NoPlayer, "The player was not found in this Return to Castle Wolfenstein save"))?;
    let inner = &save.client.1;
    let now = |at: usize| size_at(inner, at).unwrap_or_default() as i64;
    let mut b = Builder::new(inner);
    b.inside(d, put);
    let map = d[4..68].split(|c| *c == 0).next().unwrap_or_default();
    b.info(&["Save", "Map"], String::from_utf8_lossy(map).into_owned());
    let lines = String::from_utf8_lossy(&d[save.about.clone()]).into_owned();
    if let Some(time) = lines.lines().nth(1).and_then(|l| l.split_once(": ")) {
        b.info(&["Save", "Time played"], time.1.trim());
    }
    b.ranged(&["Player", "Health"], HEALTH, Kind::U32, 1, now(HEALTH).max(now(MOST_HEALTH).min(100)));
    b.ranged(&["Player", "Armor"], ARMOR, Kind::U32, 0, now(ARMOR).max(100));
    for (i, name, most) in ROUNDS {
        b.ranged(&["Ammo", name], AMMO + 4 * i, Kind::U32, 0, most);
    }
    for (i, name, most) in IN_HAND {
        b.ranged(&["Ammo", name], LOADED + 4 * i, Kind::U32, 0, most);
    }
    for (bit, name) in WEAPONS {
        b.tick(&["Weapons", name, "Owned"], OWNED, Kind::U32, bit);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(health: u32) -> Vec<u8> {
        let mut d = (VERSION as u32).to_le_bytes().to_vec();
        d.extend(b"assault");
        d.resize(80, 0);
        let about = b"ASSAULT\nLeveltime:  0h12m09s\nHealth: 62";
        d.extend((about.len() as u32).to_le_bytes());
        d.extend(about);
        d.resize(d.len() + 36 + 64 + 4, 0);
        d.extend(b"none\x01\0\0\0");
        d.extend((ENTITY as u32).to_le_bytes());
        let mut entity = vec![0; ENTITY];
        entity[ENTITY_HEALTH..ENTITY_HEALTH + 4].copy_from_slice(&health.to_le_bytes());
        let mut client = vec![0; CLIENT];
        for (at, n) in [(HEALTH, health), (ARMOR, 40), (MOST_HEALTH, 100), (AMMO + 8, 214), (LOADED + 24, 4), (OWNED, 0x1e), (1500, 0x0101_0101)] {
            client[at..at + 4].copy_from_slice(&n.to_le_bytes());
        }
        for (mark, body) in [(&[][..], &entity), (&[&[0xff; 4][..], &(CLIENT as u32).to_le_bytes()].concat(), &client)] {
            d.extend(mark);
            d.extend([0; 4]);
            let packed = pack(body);
            d.extend((packed.len() as u32).to_le_bytes());
            d.extend(packed);
        }
        d.extend(b"the rest");
        d
    }

    #[test]
    fn health_ammo_and_weapons_change() {
        let d = sample(62);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Save/Time played").unwrap(), "0h12m09s");
        assert!(doc.set("/Ammo/9 mm rounds", 301.into()).is_err() && doc.set("/Player/Health", 101.into()).is_err());
        doc.set("/Player/Health", 100.into()).unwrap();
        doc.set("/Ammo/9 mm rounds", 300.into()).unwrap();
        doc.set("/Weapons/Tesla gun/Owned", true.into()).unwrap();
        doc.set("/Ammo/Pineapple grenades", 5.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        // The first pineapple grenade brings its weapon bit; the stick grenades were not touched.
        assert_eq!(size_at(&open(&out).unwrap().client.1, OWNED), Some(0x1e | 1 << 10 | 1 << 14));
        assert!(out.ends_with(b"the rest"));
        assert_eq!(parse(&out).unwrap().view, doc.view);
        assert_eq!(size_at(&open(&out).unwrap().entity.1, ENTITY_HEALTH), Some(100));
        assert!(!looks(&sample(0)) && !looks(&d[..d.len() - 40]));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(62), 30);
    }
}
