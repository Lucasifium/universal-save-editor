//! Heroes of Might and Magic, the first one (`*.CGM`): one table of fixed size with four
//! players, the map and 36 heroes. No checksum.

use super::super::bytes::{le16, le32};
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Heroes of Might and Magic save";
const LEN: usize = 77_663;
/// Four players, each starting with the name; the resources follow it.
const PLAYERS: usize = 0xF2;
const PLAYER: usize = 0xBD;
const RESOURCES: [&str; 7] = ["Wood", "Mercury", "Ore", "Sulfur", "Crystal", "Gems", "Gold"];
const STOCK: usize = 0x99;
/// Heroes: a number, the owner (0xFF without one), then the name.
const HEROES: usize = 0xCE67;
const HERO: usize = 0xB6;
const HERO_COUNT: usize = 36;
const SKILLS: [&str; 4] = ["Attack", "Defense", "Spell power", "Knowledge"];
/// The game counts in 32 bits, but its boxes show no more than six digits.
const MOST_RESOURCES: i64 = 999_999;
const MOST_EXPERIENCE: i64 = 9_999_999;
const MOST_SKILL: i64 = 99;
const MOST_TROOPS: i64 = 9_999;

fn text(d: &[u8], at: usize, n: usize) -> Option<&str> {
    let t = d.get(at..at + n)?.split(|b| *b == 0).next()?;
    (!t.is_empty() && t.iter().all(|b| (0x20..0x7F).contains(b))).then(|| std::str::from_utf8(t).ok())?
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == LEN
        && (0..4).all(|i| text(d, PLAYERS + i * PLAYER, 16).is_some() && (0..RESOURCES.len()).all(|r| le32(d, PLAYERS + i * PLAYER + STOCK + 4 * r) <= i32::MAX as u32))
        && (0..HERO_COUNT).all(|i| {
            let h = HEROES + i * HERO;
            matches!(d[h + 1], 0..=3 | 0xFF) && text(d, h + 2, 17).is_some() && (1..=99).contains(&le16(d, h + 0x2E))
        })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(ODD.into());
    }
    let mut b = Builder::new(d);
    let mut who = vec![];
    for i in 0..4 {
        let at = PLAYERS + i * PLAYER;
        let own = text(d, at, 16).unwrap_or_default();
        let name = if own == format!("Player {}", i + 1) { own.to_string() } else { format!("Player {} ({own})", i + 1) };
        for (r, resource) in RESOURCES.iter().enumerate() {
            b.ranged(&["Players", &name, resource], at + STOCK + 4 * r, Kind::I32, 0, MOST_RESOURCES);
        }
        who.push(name);
    }
    for i in 0..HERO_COUNT {
        let at = HEROES + i * HERO;
        let (Some(owner), Some(name)) = (who.get(usize::from(d[at + 1])), text(d, at + 2, 17)) else { continue };
        b.info(&["Heroes", name, "Owner"], owner.as_str());
        b.info(&["Heroes", name, tx("Level")], le16(d, at + 0x2E));
        b.ranged(&["Heroes", name, tx("Experience")], at + 0x29, Kind::U32, 0, MOST_EXPERIENCE.max(le32(d, at + 0x29).into()));
        for (s, skill) in SKILLS.iter().enumerate() {
            b.ranged(&["Heroes", name, skill], at + 0x30 + s, Kind::U8, 0, MOST_SKILL);
        }
        // Five places for troops: the kinds, then how many of each.
        for t in 0..5 {
            if d[at + 0x57 + t] != 0xFF {
                b.ranged(&["Armies", name, &format!("Troop {}", t + 1)], at + 0x5C + 2 * t, Kind::U16, 1, MOST_TROOPS);
            }
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; LEN];
        for i in 0..4 {
            let at = PLAYERS + i * PLAYER;
            d[at..at + 8].copy_from_slice(format!("Player {}", i + 1).as_bytes());
            d[at + STOCK + 24..at + STOCK + 28].copy_from_slice(&7500u32.to_le_bytes());
        }
        for i in 0..HERO_COUNT {
            let at = HEROES + i * HERO;
            (d[at], d[at + 1], d[at + 0x2E]) = (i as u8, if i == 1 { 0 } else { 0xFF }, 1);
            let name = format!("Hero {i}");
            d[at + 2..at + 2 + name.len()].copy_from_slice(name.as_bytes());
            d[at + 0x57..at + 0x5C].copy_from_slice(&[1, 0xFF, 0xFF, 0xFF, 0xFF]);
            d[at + 0x5C] = 12;
        }
        d
    }

    #[test]
    fn gold_and_heroes_change() {
        let mut d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Players"]["Player 2"]["Gold"], 7500);
        assert_eq!(doc.view["Heroes"].as_object().unwrap().len(), 1);
        doc.set("/Players/Player 1/Gold", 90_000.into()).unwrap();
        doc.set("/Armies/Hero 1/Troop 1", 300.into()).unwrap();
        d[PLAYERS + STOCK + 24..PLAYERS + STOCK + 28].copy_from_slice(&90_000u32.to_le_bytes());
        let troop = HEROES + HERO + 0x5C;
        d[troop..troop + 2].copy_from_slice(&300u16.to_le_bytes());
        assert_eq!(doc.to_bytes().unwrap(), d);
        d.pop();
        assert!(!looks(&d));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
