//! Icewind Dale II saves (`ICEWIND2.GAM`, GAM V2.2) and exported characters (`.CHR` V2.2). The
//! party's creatures are CRE V2.2, in their third edition layout: one level per class, skills
//! from 0 up, and ability scores that stop at 40. Offsets as described by the IESDP.

use super::bytes::{size_at, u32_at};
use super::fields::{unique, Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Icewind Dale II save";
pub const KIND_CHR: &str = "Icewind Dale II character";

/// One party member in the save: where the creature is and how long, and the name, at these places.
const MEMBER: usize = 0x340;
const MEMBER_NAME: usize = 0x1BE;
const CREATURE_MIN: usize = 0x62E;
const CLASSES: [&str; 11] = ["Barbarian", "Bard", "Cleric", "Druid", "Fighter", "Monk", "Paladin", "Ranger", "Rogue", "Sorcerer", "Wizard"];
const SKILLS: [&str; 16] = [
    "Alchemy", "Animal empathy", "Bluff", "Concentration", "Diplomacy", "Disable device", "Hide", "Intimidate", "Knowledge (arcana)", "Move silently", "Open lock", "Pick pocket", "Search",
    "Spellcraft", "Use magic device", "Wilderness lore",
];
const ABILITIES: [&str; 6] = ["Strength", "Intelligence", "Wisdom", "Dexterity", "Constitution", "Charisma"];

fn text(d: &[u8], at: usize) -> String {
    let s = d.get(at..at + 32).unwrap_or_default();
    s.iter().take_while(|b| **b != 0).map(|b| super::bethesda::cp1252(*b)).collect()
}

/// The creature a pair of place and length points to.
fn creature(d: &[u8], at: usize) -> Option<usize> {
    let (from, len) = (size_at(d, at)?, size_at(d, at + 4)?);
    let c = d.get(from..from.checked_add(len)?)?;
    (len >= CREATURE_MIN && c.starts_with(b"CRE V2.2")).then_some(from)
}

/// Every party member: name and creature.
fn party(d: &[u8]) -> Option<Vec<(String, usize)>> {
    if d.starts_with(b"CHR V2.2") {
        return Some(vec![(text(d, 8), creature(d, 0x28)?)]);
    }
    let (from, count) = (size_at(d, 0x20)?, size_at(d, 0x24)?);
    if !d.starts_with(b"GAMEV2.2") || !(1..=6).contains(&count) || d.len() < from.checked_add(count * MEMBER)? {
        return None;
    }
    (0..count).map(|i| from + i * MEMBER).map(|at| Some((text(d, at + MEMBER_NAME), creature(d, at + 4)?))).collect()
}

pub fn looks(d: &[u8]) -> bool {
    party(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let party = party(d).ok_or("not an Icewind Dale II save")?;
    let saved = d.starts_with(b"GAME");
    let mut b = Builder::new(d);
    if saved {
        b.ranged(&["Party", "Gold"], 0x18, Kind::U32, 0, 999_999_999);
        let mut steps: Vec<(String, u64)> = (1..=20).map(|n| (n.to_string(), n * 10)).collect();
        if let Some(now) = u32_at(d, 0x54).filter(|n| n % 10 != 0 || !(10..=200).contains(n)) {
            steps.push((format!("{}.{}", now / 10, now % 10), now.into()));
        }
        b.pick(&["Party", "Reputation"], 0x54, Kind::U32, &steps);
    }
    let mut seen = vec![];
    for (i, (name, c)) in party.iter().enumerate() {
        let who = if name.is_empty() { format!("Character {}", i + 1) } else { name.clone() };
        let who = unique(&mut seen, &who);
        let u8_at = |at: usize| i64::from(d[c + at]);
        let levels: Vec<String> = CLASSES.iter().enumerate().filter(|(i, _)| d[c + 0x8B + i] > 0).map(|(i, n)| format!("{n} {}", d[c + 0x8B + i])).collect();
        b.info(&["Characters", &who, "Class"], levels.join(", "));
        b.ranged(&["Characters", &who, "Experience"], c + 0x18, Kind::U32, 0, 999_999_999);
        b.ranged(&["Characters", &who, "Hit points"], c + 0x24, Kind::U16, 0, 9999);
        b.ranged(&["Characters", &who, "Max hit points"], c + 0x26, Kind::U16, 1, 9999);
        b.ranged(&["Characters", &who, "Unspent skill points"], c + 0x307, Kind::U8, 0, 99.max(u8_at(0x307)));
        for (i, n) in ABILITIES.iter().enumerate() {
            b.ranged(&["Characters", &who, "Abilities", n], c + 0x266 + i, Kind::U8, 1.min(u8_at(0x266 + i)), 40.max(u8_at(0x266 + i)));
        }
        for (i, n) in SKILLS.iter().enumerate() {
            // A class skill goes to three above the level, and levels stop at 30.
            b.ranged(&["Characters", &who, "Skills", n], c + 0x218 + i, Kind::U8, 0, 33.max(u8_at(0x218 + i)));
        }
    }
    Ok(b.finish(if saved { KIND } else { KIND_CHR }, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn hero() -> Vec<u8> {
        let mut c = b"CRE V2.2".to_vec();
        c.resize(CREATURE_MIN, 0);
        c[0x18..0x1C].copy_from_slice(&5000u32.to_le_bytes());
        c[0x24..0x28].copy_from_slice(&[8, 0, 10, 0]);
        (c[0x8A], c[0x8D], c[0x8F]) = (3, 2, 1);
        c[0x218 + 3] = 4;
        c[0x266..0x26C].copy_from_slice(&[14, 12, 18, 12, 10, 14]);
        c
    }

    fn sample() -> Vec<u8> {
        let mut d = b"GAMEV2.2".to_vec();
        d.resize(0xB4 + 2 * MEMBER, 0);
        d[0x18] = 140;
        d[0x20] = 0xB4;
        d[0x24] = 2;
        d[0x54] = 110;
        for (i, name) in [&b"Ranul"[..], b"Nevae"].into_iter().enumerate() {
            let at = 0xB4 + i * MEMBER;
            let from = d.len() as u32;
            d[at + 4..at + 8].copy_from_slice(&from.to_le_bytes());
            d[at + 8..at + 12].copy_from_slice(&(CREATURE_MIN as u32).to_le_bytes());
            d[at + MEMBER_NAME..at + MEMBER_NAME + name.len()].copy_from_slice(name);
            d.extend(hero());
        }
        d
    }

    #[test]
    fn reads_and_edits_in_place() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Party"], json!({"Gold": 140, "Reputation": "11"}));
        let hero = &doc.view["Characters"]["Ranul"];
        assert_eq!((&hero["Class"], &hero["Abilities"]["Wisdom"], &hero["Skills"]["Concentration"]), (&json!("Cleric 2, Fighter 1"), &json!(18), &json!(4)));
        doc.set("/Characters/Nevae/Abilities/Charisma", 20.into()).unwrap();
        doc.set("/Characters/Nevae/Experience", 9000.into()).unwrap();
        doc.set("/Party/Reputation", "20".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn an_exported_character_opens() {
        let mut d = b"CHR V2.2".to_vec();
        d.resize(0x400, 0);
        d[8..13].copy_from_slice(b"Mazzy");
        d[0x28..0x30].copy_from_slice(&[0, 4, 0, 0, 0x2E, 6, 0, 0]);
        d.extend(hero());
        let doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, KIND_CHR);
        assert_eq!(doc.view["Characters"]["Mazzy"]["Experience"], 5000);
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = sample();
        for at in (0..d.len()).step_by(7).chain(0..0x140) {
            let _ = parse(&d[..at]);
            let mut d = d.clone();
            d[at] ^= 0xFF;
            let _ = parse(&d);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
