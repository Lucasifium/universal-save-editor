//! The Summoning (SSI): notices, the save's name, the levels visited (each with its number, its size
//! and 0x49E2 bytes more), 0x54F7 bytes and at the end the character and 10,000 bytes of objects.
//!
//! The layout is from the notes of dispersing by Matthew Turk (BSD).

use super::super::bytes::{u16_at, u32_at};
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::tree::TreeDoc;

const KIND: &str = "The Summoning save";
const NAME: usize = 0x100;
const LEVELS: usize = 0x132;
const LEVEL: usize = 6 + 0x49E2;
/// The mark after the last level, and what stands before the character.
const BETWEEN: usize = 2 + 0x54F7;
const CHARACTER: usize = 0x326;
const OBJECTS: usize = 10_000;
const MAGIC: [&str; 4] = ["Wizardry", "Sorcery", "Enchantment", "Healing"];
const WEAPONS: [&str; 4] = ["Long-edged", "Hacking", "Polearms", "Projectile"];
const STATS: [&str; 6] = ["Strength", "Agility", "Endurance", "Accuracy", "Talent", "Power"];

/// Where the character is.
fn character(d: &[u8]) -> Option<usize> {
    let after = LEVELS + 2 + usize::from(u16_at(d, LEVELS)?).checked_sub(1)? * LEVEL;
    let at = after + BETWEEN;
    (at + CHARACTER + OBJECTS == d.len() && u16_at(d, after) == Some(0xFFFF)).then_some(at)
}

pub fn looks(d: &[u8]) -> bool {
    character(d).is_some()
}

fn text(d: &[u8], at: usize, len: usize) -> String {
    d[at..at + len].iter().take_while(|c| **c != 0).map(|c| char::from(*c)).collect()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let at = character(d).ok_or(ODD)?;
    let mut b = Builder::new(d);
    b.info(&["Character", "Save name"], text(d, NAME, LEVELS - NAME));
    b.info(&["Character", "Name"], text(d, at, 30));
    b.shown(&["Character", "Level"], at + 38, Kind::U8);
    // The highest in public saves.
    b.ranged(&["Character", "Experience"], at + 71, Kind::U32, 0, 77_753);
    b.info(&["Character", "Next level at"], u32_at(d, at + 75).ok_or(ODD)?);
    for (name, from) in [("Health", 79), ("Magic points", 83)] {
        b.shown(&["Character", name], at + from, Kind::U16);
        b.shown(&["Character", &format!("Max {}", name.to_lowercase())], at + from + 2, Kind::U16);
    }
    for (i, name) in STATS.iter().enumerate() {
        b.shown(&["Attributes", name, "Now"], at + 89 + i, Kind::U8);
        b.shown(&["Attributes", name, "Full"], at + 95 + i, Kind::U8);
    }
    for (i, name) in MAGIC.iter().chain(&WEAPONS).enumerate() {
        // The two sets of levels stand side by side, but each has all its points before the next.
        let points = at + 39 + i / 4 * 16 + i % 4 * 2;
        b.shown(&["Skills", name, "Level"], at + 30 + i, Kind::U8);
        b.shown(&["Skills", name, "Experience"], points, Kind::U16);
        b.info(&["Skills", name, "Next level at"], u16_at(d, points + 8).ok_or(ODD)?);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_character_opens_and_saves() {
        let mut d = vec![0; LEVELS + 2 + 2 * LEVEL + BETWEEN + CHARACTER + OBJECTS];
        d[LEVELS] = 3;
        let after = LEVELS + 2 + 2 * LEVEL;
        d[after..after + 2].fill(0xFF);
        let at = after + BETWEEN;
        d[at..at + 4].copy_from_slice(b"Hero");
        d[at + 30..at + 39].copy_from_slice(&[3, 1, 0, 0, 2, 1, 0, 0, 2]);
        d[at + 39] = 15;
        d[at + 47] = 40;
        d[at + 71..at + 73].copy_from_slice(&1815u16.to_le_bytes());
        assert!(looks(&d) && !looks(&d[1..]));
        let doc = parse(&d).unwrap();
        assert_eq!(doc.view["Character"]["Experience"], 1815);
        assert_eq!(doc.view["Skills"]["Wizardry"], serde_json::json!({"Level": 3, "Experience": 15, "Next level at": 40}));
        assert_eq!(doc.to_bytes().unwrap(), d);
        crate::edit_fuzz::edits_hold(KIND, &d, 30);
    }
}
