//! Dungeon Rats (`.sav`): everyone in the dungeon, one after the other. A record starts with the
//! name, has the stats and skills at fixed places after it, and then the bare hands every fighter
//! has, which is how the records are found. Fighters who died have no health left.
//!
//! The number twelve bytes after the health is the action points of the moment: dexterity and 2
//! more, less for armour, and 0 for a fighter who isn't in a fight, a companion left behind
//! included. The game has no character levels.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;
use memchr::memmem;
use std::collections::HashMap;

const PARTY: &[u8] = b"\x08PC_party";
/// Ten action points, then one pair of bare hands (item 10500).
const HANDS: [u8; 12] = [10, 0, 0, 0, 0x04, 0x29, 0, 0, 1, 0, 0, 0];
/// The stats stand this far before the bare hands, the name this far before the stats.
const STATS: usize = 100;
const NAME: usize = 64;

const STAT_NAMES: [&str; 6] = ["Strength", "Dexterity", "Constitution", "Perception", "Intelligence", "Charisma"];
/// Kept as one less than the game shows.
const SKILLS: [&str; 13] = [
    "Dagger", "Sword", "Axe", "Hammer", "Spear", "Bow", "Crossbow", "Throwing", "Dodge", "Block", "Critical strike", "Crafting", "Alchemy",
];
const HEALTH: usize = 76;
const POINTS: usize = 96;

fn whole(d: &[u8], at: usize) -> Option<i64> {
    Some(i64::from(i32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?)))
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 0x1000 && d[1..4] == [0; 3] && d[6..8] == [0; 2] && memmem::find(d, PARTY).is_some()
}

/// The text that ends at `end`, with its length in the byte before it.
fn name(d: &[u8], end: usize) -> Option<String> {
    let len = (1..=40).find(|&n| end > n && usize::from(d[end - n - 1]) == n)?;
    let text = std::str::from_utf8(&d[end - len..end]).ok()?;
    (!text.contains(char::is_control)).then(|| text.to_string())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Dungeon Rats save").into());
    }
    let mut b = Builder::new(d);
    let mut names: HashMap<String, usize> = HashMap::new();
    for hands in memmem::find_iter(d, &HANDS) {
        let Some(at) = hands.checked_sub(STATS).filter(|at| *at > NAME) else { continue };
        let Some(text) = name(d, at - NAME) else { continue };
        let read = |place: usize| whole(d, at + place).unwrap_or(-1);
        let fits = (0..6).all(|i| (1..=10).contains(&read(i * 4))) && (6..19).all(|i| (0..=9).contains(&read(i * 4)));
        // The dead are left out.
        if !fits || read(HEALTH) <= 0 {
            continue;
        }
        let copies = names.entry(text.clone()).and_modify(|n| *n += 1).or_insert(1);
        let who = if *copies == 1 { text } else { format!("{text} ({copies})") };
        // 10, and 5 more for each point of constitution.
        let most = (10 + 5 * read(8)).max(read(HEALTH));
        b.ranged(&["Fighters", &who, "Health"], at + HEALTH, Kind::I32, 1, most);
        b.ranged(&["Fighters", &who, "Skill points"], at + POINTS, Kind::I32, 0, OPEN);
        for (i, stat) in STAT_NAMES.iter().enumerate() {
            b.ranged(&["Stats", &who, stat], at + i * 4, Kind::I32, 1, 10);
        }
        for (i, skill) in SKILLS.iter().enumerate() {
            b.bits(&["Skills", &who, skill], at + 24 + i * 4, Kind::U32, 0, 32, 1, 1, 10);
        }
    }
    if names.is_empty() {
        return Err(problem!(Missing, "no fighters in this save").into());
    }
    Ok(b.finish("Dungeon Rats save", Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fighter(name: &str, health: i32, action: i32, points: i32) -> Vec<u8> {
        let mut d = vec![name.len() as u8];
        d.extend(name.as_bytes());
        d.extend([1, 0, 0, 0]);
        d.extend([0; 60]);
        let numbers = [4, 10, 8, 6, 4, 8, 6, 0, 0, 2, 0, 0, 0, 0, 6, 1, 5, 2, 4, health, 0, 0, action, 0, points, 10, 10500, 1];
        d.extend(numbers.iter().flat_map(|n: &i32| n.to_le_bytes()));
        d.extend([0; 900]);
        d
    }

    #[test]
    fn the_living_can_be_changed() {
        let mut d = vec![220, 0, 0, 0, 0xF1, 2, 0, 0, 0, 0, 0, 0];
        d.extend(fighter("Guard", 20, 5, 0));
        d.extend(fighter("Guard", -4, 5, 0));
        d.extend(PARTY);
        d.extend([0; 40]);
        d.extend(fighter("Player", 50, 1, 24));
        d.extend(fighter("Guard", 30, 6, 0));
        // A companion left behind has no action points; a prisoner has no skills either. Both are
        // listed, so that skills can all be put at their lowest.
        d.extend(fighter("Friend", 40, 0, 5));
        let mut prisoner = fighter("Prisoner", 30, 0, 0);
        let skills = prisoner.len() - 900 - 28 * 4 + 6 * 4;
        prisoner[skills..skills + 13 * 4].fill(0);
        d.extend(prisoner);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Fighters").unwrap().as_object().unwrap().len(), 5);
        assert!(doc.view.pointer("/Fighters/Friend/Level").is_none() && doc.view.pointer("/Fighters/Prisoner").is_some());
        assert_eq!(doc.view.pointer("/Fighters/Guard (2)/Health").unwrap(), 30);
        assert_eq!(doc.view.pointer("/Skills/Player/Critical strike").unwrap(), 6);
        doc.set("/Skills/Player/Critical strike", 10.into()).unwrap();
        doc.set("/Stats/Player/Strength", 9.into()).unwrap();
        doc.set("/Fighters/Player/Skill points", 99.into()).unwrap();
        assert!(doc.set("/Fighters/Player/Health", 51.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 3);
        assert_eq!(parse(&out).unwrap().view.pointer("/Skills/Player/Critical strike").unwrap(), 10);
        for skill in SKILLS {
            doc.set(&format!("/Skills/Friend/{skill}"), 1.into()).unwrap();
        }
        assert_eq!(*parse(&doc.to_bytes().unwrap()).unwrap().view, *doc.view);
        for end in 0..d.len() {
            let _ = looks(&d[..end]);
            let _ = parse(&d[..end]);
        }
    }
}
