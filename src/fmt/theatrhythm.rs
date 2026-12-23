//! Theatrhythm Final Fantasy: Curtain Call (Nintendo 3DS): `savedata.bk`, two save slots without a
//! sum. Places and names from game-tools-collection (MIT).

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::sync::{Arc, OnceLock};

pub const KIND: &str = "Theatrhythm Final Fantasy: Curtain Call save";

const SIZE: usize = 0x7498;
const SLOT: usize = 0x3A48;
const CHARACTERS: usize = 65;
const CHARACTER: usize = 0x8E;
/// Marks a count whose item was found at some time.
const FOUND: u8 = 0x80;

struct Row {
    group: &'static str,
    at: usize,
    name: &'static str,
}

fn rows(what: &str) -> impl Iterator<Item = &'static Row> + '_ {
    static ALL: OnceLock<Vec<Row>> = OnceLock::new();
    ALL.get_or_init(|| {
        let line = |l: &'static str| {
            let mut p = l.split('\t');
            Some(Row { group: p.next()?, at: p.next()?.parse().ok()?, name: p.next()? })
        };
        include_str!("data/theatrhythm.tsv").lines().filter_map(line).collect()
    })
    .iter()
    .filter(move |r| r.group == what)
}

fn word(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

fn character(slot: usize, i: usize) -> usize {
    slot * SLOT + 0xD1C + i * CHARACTER
}

/// The slots in use: those with a name.
fn slots(d: &[u8]) -> Vec<usize> {
    if d.len() != SIZE {
        return vec![];
    }
    let fits = |s: usize| {
        let rhythmia = u32::from_le_bytes([d[s * SLOT + 0x2C], d[s * SLOT + 0x2D], d[s * SLOT + 0x2E], d[s * SLOT + 0x2F]]);
        let mut started = false;
        rhythmia <= 999_999
            && (0..CHARACTERS).all(|i| {
                let at = character(s, i);
                let abilities = (0..4).map(|n| word(d, at + 0x58 + n * 2));
                started |= d[at + 4] > 0;
                d[at + 4] <= 99 && d[at + 5] <= 99 && abilities.into_iter().all(|a| a < 0x200 || a == 0xFFFF)
            })
            && started
    };
    (0..2).filter(|&s| word(d, s * SLOT + 0x12) != 0 && fits(s)).collect()
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let slots = slots(d);
    if slots.is_empty() {
        return None;
    }
    let mut b = Builder::new(d);
    for s in slots {
        let base = s * SLOT;
        let slot = format!("Slot {}", s + 1);
        let name: Vec<u16> = (0..12).map(|i| word(d, base + 0x12 + i * 2)).take_while(|c| *c != 0).collect();
        b.info(&["Status", "Profile name", &slot], String::from_utf16_lossy(&name));
        b.ranged(&["Status", "Rhythmia", &slot], base + 0x2C, Kind::U32, 0, 999_999);

        let party = format!("{slot} characters");
        for r in rows("char") {
            let at = character(s, r.at);
            let row = [party.as_str(), r.name];
            // Who has joined stays, because the party may need them.
            if d[at] & 2 != 0 {
                b.info(&[row[0], row[1], "Unlocked"], true);
            } else {
                b.tick(&[row[0], row[1], "Unlocked"], at, Kind::U8, 1);
            }
            for (what, off, kind, lo, hi) in [
                ("Level", 4, Kind::U8, 1, 99),
                ("Resets", 5, Kind::U8, 0, 99),
                ("Bonus HP", 6, Kind::U16, 0, 9999),
                ("Bonus CP", 8, Kind::U16, 0, 99),
                ("Bonus Strength", 10, Kind::U16, 0, 999),
                ("Bonus Agility", 12, Kind::U16, 0, 999),
                ("Bonus Magic", 14, Kind::U16, 0, 999),
                ("Bonus Luck", 16, Kind::U16, 0, 999),
                ("Bonus Stamina", 18, Kind::U16, 0, 999),
                ("Bonus Spirit", 20, Kind::U16, 0, 999),
            ] {
                b.ranged(&[row[0], row[1], what], at + off, kind, lo, hi);
            }
        }
        let mut count = |path: &[&str], at: usize| {
            b.count(path, i64::from(d[at] & !FOUND), 0, 99, at.to_string());
        };
        for group in ["Items", "Shards", "Quest Medleys Items", "Quest Medleys Keys", "Quest Medleys Tickets", "Ability Scrolls"] {
            let tab = match group {
                "Items" | "Shards" | "Ability Scrolls" => group,
                _ => "Quest Medleys",
            };
            for r in rows(group) {
                count(&[tab, r.name, &slot], base + r.at);
            }
        }
        let cards = format!("{slot} cards");
        for r in rows("card") {
            for (i, rarity) in ["Normal", "Rare", "Premium"].into_iter().enumerate() {
                count(&[&cards, r.name, rarity], base + r.at + i);
            }
        }
    }
    Some(b.finish_with(KIND, Checksum::None, Some(post)).with_note(crate::i18n::tx("Close the emulator first.")))
}

fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    for (at, n) in changes {
        let n: u8 = n.parse().map_err(|_| "this must be a whole number".to_string())?;
        if let Some(b) = at.parse::<usize>().ok().and_then(|at| d.get_mut(at)) {
            *b = FOUND | n;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        for s in 0..2 {
            d[s * SLOT + 0x12] = b'A';
            for i in 0..CHARACTERS {
                let at = character(s, i);
                d[at] = if i < 4 { 3 } else { 1 };
                d[at + 4] = 1;
                d[at + 0x5A..at + 0x60].fill(0xFF);
            }
        }
        d
    }

    #[test]
    fn values_go_where_they_belong() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Status/Rhythmia/Slot 2", 5000.into()).unwrap();
        doc.set("/Items/Potion/Slot 1", 7.into()).unwrap();
        doc.set("/Slot 1 characters/Zack/Level", 50.into()).unwrap();
        doc.set("/Slot 1 characters/Zack/Unlocked", true.into()).unwrap();
        doc.set("/Slot 2 cards/162 King Behemoth/Premium", 3.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((word(&out, SLOT + 0x2C), out[0xCA0], out[character(0, 64) + 4], out[character(0, 64)], out[SLOT + 13948]), (5000, 0x87, 50, 3, 0x83));
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 6);
        assert!(doc.agrees_with(&parse(&out).unwrap()));
        assert!(doc.set("/Slot 1 characters/Zack/Level", 100.into()).is_err());
    }

    #[test]
    fn other_files_are_left_alone() {
        assert!(parse(&vec![0; SIZE]).is_none());
        assert!(parse(&vec![0xFF; SIZE]).is_none());
        assert!(parse(&sample()[1..]).is_none());
        let mut one = sample();
        one[SLOT + 0x12] = 0;
        assert!(parse(&one).unwrap().view.get("Slot 2 cards").is_none());
    }
}
