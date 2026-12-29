//! Moria for DOS, the version whose `.SAV` holds the game as it is in memory: the name, race, sex,
//! title and class in boxes of 80 letters, then the numbers. No checksum. What the values mean
//! follows the umoria project.

use super::super::bytes::{le16, le32};
use super::super::fields::{Builder, Checksum, Kind};
use super::{dos_text, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Moria save";
const LEN: usize = 91_154;
const BOX: usize = 80;
const NAME: usize = 8;
const RACE: usize = 0x58;
const SEX: usize = 0xA8;
const TITLE: usize = 0xF8;
const CLASS: usize = 0x148;
const MOST_EXPERIENCE: usize = 0x198;
const EXPERIENCE: usize = 0x19C;
const GOLD: usize = 0x1A0;
const LEVEL: usize = 0x1AA;
const MANA: usize = 0x1DC;
const HEALTH: usize = 0x1E4;
/// Six stats as they are, then as they return to. From 18 on, each step of the game is one
/// hundredth: 118 is 18/100.
const STATS: usize = 0x37C;
const STAT_NAMES: [&str; 6] = ["Strength", "Intelligence", "Wisdom", "Dexterity", "Constitution", "Charisma"];

pub fn looks(d: &[u8]) -> bool {
    let word = |at: usize| dos_text(&d[at..at + BOX]).is_some_and(|t| t.starts_with(|c: char| c.is_ascii_uppercase()));
    d.len() == LEN
        && [RACE, SEX, TITLE, CLASS].into_iter().all(word)
        && [&b"Male\0"[..], b"Female\0"].iter().any(|s| d[SEX..].starts_with(s))
        && (1..=40).contains(&le16(d, LEVEL))
        && d[STATS..STATS + 12].iter().all(|s| (3..=118).contains(s))
        && le32(d, GOLD) <= i32::MAX as u32
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(ODD.into());
    }
    let mut b = Builder::new(d);
    for (name, at) in [(tx("Name"), NAME), ("Race", RACE), ("Class", CLASS), ("Title", TITLE)] {
        b.info(&["Character", name], dos_text(&d[at..at + BOX]).unwrap_or_default());
    }
    b.info(&["Character", tx("Level")], le16(d, LEVEL));
    b.ranged(&["Character", tx("Gold")], GOLD, Kind::I32, 0, 99_999_999);
    let experience = ["Character", tx("Experience")];
    b.ranged(&experience, EXPERIENCE, Kind::I32, 0, 9_999_999);
    // The game lowers what it shows to the highest ever reached, so both move together.
    if le32(d, EXPERIENCE) == le32(d, MOST_EXPERIENCE) {
        b.mirror(&experience, MOST_EXPERIENCE);
    }
    b.ranged(&["Character", tx("Hit points")], HEALTH, Kind::F64Int, 1, 32_000);
    b.ranged(&["Character", tx("Mana")], MANA, Kind::F64Int, 0, 32_000);
    for (i, stat) in STAT_NAMES.into_iter().enumerate() {
        b.ranged(&["Stats", stat], STATS + 6 + i, Kind::U8, 3, 118);
        b.mirror(&["Stats", stat], STATS + i);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; LEN];
        for (at, text) in [(NAME, "Alda"), (RACE, "Human"), (SEX, "Female"), (TITLE, "Novice"), (CLASS, "Mage")] {
            d[at..at + text.len()].copy_from_slice(text.as_bytes());
        }
        (d[LEVEL], d[GOLD + 1], d[EXPERIENCE], d[MOST_EXPERIENCE]) = (3, 2, 40, 40);
        d[HEALTH..HEALTH + 8].copy_from_slice(&21f64.to_le_bytes());
        d[MANA..MANA + 8].copy_from_slice(&4f64.to_le_bytes());
        d[STATS..STATS + 12].fill(16);
        d
    }

    #[test]
    fn character_changes() {
        let mut d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Character"]["Hit points"], 21);
        doc.set("/Character/Experience", 90.into()).unwrap();
        doc.set("/Character/Hit points", 30.into()).unwrap();
        doc.set("/Stats/Wisdom", 18.into()).unwrap();
        (d[EXPERIENCE], d[MOST_EXPERIENCE], d[STATS + 2], d[STATS + 8]) = (90, 90, 18, 18);
        d[HEALTH..HEALTH + 8].copy_from_slice(&30f64.to_le_bytes());
        assert_eq!(doc.to_bytes().unwrap(), d);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
