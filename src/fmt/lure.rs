//! Lure of the Temptress, saved by ScummVM (`lure.001`): a gzip stream around `lure`, the
//! language, the version of the layout and the name of the save, then everything in the game that
//! can be looked at or used with the room it is in, what moves in the rooms nearby, and the
//! player's own values. The layout is ScummVM's (`engines/lure`, GPL-3.0, see
//! THIRD_PARTY_NOTICES.md); the names are the game's own, now freeware.

use super::bytes::{i16_at, u16_at};
use super::fields::{Builder, Checksum, Choices, Kind, OPEN};
use crate::tree::TreeDoc;
use std::collections::HashSet;

pub const KIND: &str = "Lure of the Temptress save";
const VERSION: u8 = 33;
/// The room number of things the player carries is the player's own id.
const CARRIED: u64 = 0x3E8;
/// The room number of things that are nowhere yet or no longer.
const NOWHERE: u64 = 0xFFFF;
/// One thing: its id, then its names, actions, place, size and what it is doing.
const THING: usize = 76;
const ROOM: usize = 19;
/// The grid a moving thing finds its way on.
const GRID: usize = 42 * 26 * 2;
const ITEMS: [(u16, &str); 17] = [
    (0x2710, "Bottle"),
    (0x2713, "Knife"),
    (0x271B, "Lockpick"),
    (0x271C, "Tinderbox"),
    (0x271D, "Flask"),
    (0x2723, "Book"),
    (0x2724, "Diary"),
    (0x2727, "Statue"),
    (0x2728, "Potion"),
    (0x2730, "Metal bar"),
    (0x2731, "Gem"),
    (0x2732, "Cowbane"),
    (0x2734, "Sprig"),
    (0x2735, "Fat"),
    (0x2736, "Tongs"),
    (0x2737, "Eye of Gethryn"),
    (0x2738, "Axe"),
];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"lure\0") && d.get(6) == Some(&VERSION)
}

/// Past a list of planned actions, ended by 255.
fn actions(d: &[u8], mut at: usize) -> Option<usize> {
    while *d.get(at)? != 0xFF {
        at += match (d.get(at + 3)?, d.get(at + 4)?) {
            (0, _) => 4,
            (_, 0) => 7,
            _ => 8 + 2 * usize::try_from(i16_at(d, at + 6)?).ok()?,
        };
    }
    Some(at + 1)
}

struct Places {
    /// The id of each thing and where its record begins.
    things: Vec<(u16, usize)>,
    /// The things in the rooms nearby, which are drawn from a second record.
    nearby: HashSet<u16>,
    money: usize,
}

fn places(d: &[u8]) -> Option<Places> {
    // The name of the save, then who is talking.
    let mut at = 7 + memchr::memchr(0, d.get(7..)?)? + 1 + 2;
    while u16_at(d, at)? != 0xFFFF {
        at = actions(d, at + 2)?;
    }
    at += 2;
    let mut things = vec![];
    while u16_at(d, at)? != 0 {
        things.push((u16_at(d, at)?, at));
        at += THING;
    }
    at += 2;
    let mut nearby = HashSet::new();
    while u16_at(d, at)? != 0 {
        nearby.insert(u16_at(d, at)?);
        at = actions(d, at + 5)?;
        at += if *d.get(at)? == 0 {
            1
        } else {
            let mut step = at + 1 + GRID;
            while *d.get(step)? != 0xFF {
                step += 3;
            }
            step + 3 - at
        };
        at += 57;
    }
    Some(Places { things, nearby, money: at + 2 })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let p = Some(d).filter(|d| looks(d)).and_then(places).ok_or(problem!(OtherFile, "not a Lure of the Temptress save"))?;
    let mut b = Builder::new(d);
    b.ranged(&["Diermot", "Groats"], p.money, Kind::U16, 0, OPEN).ok_or(problem!(CutOff, "the save ends before the money"))?;
    for (id, name) in ITEMS {
        let Some(&(_, at)) = p.things.iter().find(|t| t.0 == id) else { continue };
        let room = u64::from(u16_at(d, at + ROOM).unwrap_or(0));
        if p.nearby.contains(&id) {
            continue;
        }
        let away = if room == CARRIED { NOWHERE } else { room };
        let both = Choices::new(&[("Yes".to_string(), CARRIED), ("No".to_string(), away)]);
        b.pick_from(&["Items", name, "Carried"], at + ROOM, Kind::U16, &both);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let mut d = [&b"lure\0\x03\x21Town\0"[..], &[0, 0, 0xEA, 3, 1, 5, 0, 1, 1, 9, 1, 0, 7, 0, 0xFF, 0xFF, 0xFF]].concat();
        for (id, room) in [(0x3E8u16, 4u16), (0x2710, 0x3E8), (0x2713, 2), (0x271C, 4)] {
            let mut thing = [0; THING];
            thing[..2].copy_from_slice(&id.to_le_bytes());
            thing[ROOM..ROOM + 2].copy_from_slice(&room.to_le_bytes());
            d.extend(thing);
        }
        d.extend([0, 0]);
        // The player walking, and the tinderbox on the floor of the same room.
        d.extend([0xE8, 3, 0, 0, 0, 2, 5, 0, 1, 0, 7, 0, 0xFF, 1]);
        d.extend([0; GRID]);
        d.extend([2, 8, 0, 0xFF, 1, 0]);
        d.extend([0; 57]);
        d.extend([0x1C, 0x27, 0, 0, 0, 0xFF, 0]);
        d.extend([0; 57]);
        d.extend([0, 0, 8, 0]);
        d.extend([0; 187]);
        d
    }

    #[test]
    fn money_and_items_change_in_place() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Diermot"]["Groats"], 8);
        assert_eq!(doc.view["Items"]["Bottle"]["Carried"], "Yes");
        assert!(doc.view["Items"].get("Tinderbox").is_none());
        doc.set("/Diermot/Groats", 99.into()).unwrap();
        doc.set("/Items/Knife/Carried", "Yes".into()).unwrap();
        doc.set("/Items/Bottle/Carried", "No".into()).unwrap();
        let out = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(out.view["Diermot"]["Groats"], 99);
        assert_eq!((&out.view["Items"]["Knife"]["Carried"], &out.view["Items"]["Bottle"]["Carried"]), (&"Yes".into(), &"No".into()));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("lure.001", &sample(), 30);
    }
}
