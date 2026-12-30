//! Sword and Fairy 3 (`palNN.arc`): a table of where the parts are, the party's money, a record
//! of 1,408 bytes for each of the five heroes, then the bag. A hero has three sets of numbers:
//! their own, those with what they wear, and those of the moment.

use super::bytes::{i32_at, size_at, u32_at};
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Sword and Fairy 3 save";
const PARTS: usize = 0x98;
const MONEY: usize = 0xDC;
const HEROES: usize = 0x2AC;
const LEVEL: usize = 664;
const HERO: usize = 1408;
const NAMES: [&str; 5] = ["Jing Tian", "Xuejian", "Long Kui", "Zixuan", "Changqing"];
const EXPERIENCE: usize = 108;
const WORN: usize = 292;
const NOW: usize = 340;
const BAG: usize = HEROES + 7077;

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"PAL\0\x01\0\0\0")
        && (size_at(d, PARTS), size_at(d, PARTS + 4)) == (Some(MONEY), Some(HEROES))
        && size_at(d, BAG).is_some_and(|n| n < 1000 && BAG + 4 + 12 * n <= d.len())
        && (0..NAMES.len()).all(|i| u32_at(d, HEROES + LEVEL + i * HERO).is_some_and(|n| n < 200))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("Not a Sword and Fairy 3 save.".into());
    }
    let mut b = Builder::new(d);
    if let Some(seconds) = d.get(0x48..0x4C).map(|s| f32::from_le_bytes([s[0], s[1], s[2], s[3]])).filter(|s| (0.0..1e8).contains(s)) {
        b.info(&["Game", tx("Play time")], format!("{}:{:02}", seconds as u64 / 3600, seconds as u64 / 60 % 60));
    }
    // The highest in public saves.
    b.ranged(&["Game", "Money"], MONEY, Kind::I32, 0, 3_682_417);
    for (i, name) in NAMES.iter().enumerate() {
        let at = HEROES + LEVEL + i * HERO;
        if !u32_at(d, at).is_some_and(|n| (1..=99).contains(&n)) {
            continue;
        }
        b.ranged(&["Heroes", name, "Level"], at, Kind::I32, 1, 99);
        b.ranged(&["Heroes", name, "Experience"], at + EXPERIENCE, Kind::I32, 0, 3_006_785);
        for (k, label) in ["HP", tx("Qi"), "MP"].into_iter().enumerate() {
            b.ranged(&["Heroes", name, label], at + NOW + 4 * k, Kind::I32, i64::from(k == 0), 99_999);
        }
        for (k, label) in [tx("Max HP"), tx("Max qi"), tx("Max MP"), "Attack", "Defense", "Speed", "Luck"].into_iter().enumerate() {
            let place = at + 4 + 4 * k;
            let Some(own) = i32_at(d, place) else { continue };
            let path = ["Heroes", name, label];
            b.ranged(&path, place, Kind::I32, i64::from(k == 0), 99_999);
            // What is worn adds to the hero's own numbers, and the sets are kept side by side.
            for set in if k < 3 { &[WORN][..] } else { &[WORN, NOW][..] } {
                if let Some(total) = i32_at(d, at + set + 4 * k) {
                    b.mirror_less(&path, at + set + 4 * k, i64::from(own) - i64::from(total));
                }
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    for i in 0..size_at(d, BAG).unwrap_or(0) {
        let at = BAG + 4 + 12 * i;
        if let Some(id) = u32_at(d, at).filter(|&id| seen.insert(id)) {
            b.ranged(&["Items", &format!("Item {id}")], at + 4, Kind::U32, 1, 99);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::bytes::put32;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; 0x3000];
        d[..8].copy_from_slice(b"PAL\0\x01\0\0\0");
        d[0x48..0x4C].copy_from_slice(&7260f32.to_le_bytes());
        put32(&mut d, PARTS, MONEY as u32);
        put32(&mut d, PARTS + 4, HEROES as u32);
        put32(&mut d, MONEY, 3000);
        for i in 0..2 {
            let at = HEROES + LEVEL + i * HERO;
            put32(&mut d, at, 30);
            put32(&mut d, at + EXPERIENCE, 5000);
            for (k, (own, worn, now)) in [(500, 540, 300), (100, 100, 80), (200, 200, 90), (90, 150, 150), (80, 120, 120), (9, 8, 8), (7, 7, 7)].into_iter().enumerate() {
                put32(&mut d, at + 4 + 4 * k, own);
                put32(&mut d, at + WORN + 4 * k, worn);
                put32(&mut d, at + NOW + 4 * k, now);
            }
        }
        put32(&mut d, BAG, 2);
        for (i, (id, n)) in [(6201, 12), (6306, 1)].into_iter().enumerate() {
            put32(&mut d, BAG + 4 + 12 * i, id);
            put32(&mut d, BAG + 8 + 12 * i, n);
        }
        d
    }

    #[test]
    fn heroes_change_with_what_they_wear() {
        let raw = sample();
        let mut doc = crate::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.view["Game"], json!({"Play time": "2:01", "Money": 3000}));
        assert_eq!(doc.view["Heroes"].as_object().unwrap().len(), 2);
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/Heroes/Xuejian/Attack", json!(190)).unwrap();
        doc.set("/Heroes/Xuejian/Max HP", json!(600)).unwrap();
        doc.set("/Items/Item 6201", json!(99)).unwrap();
        let out = doc.to_bytes().unwrap();
        let at = HEROES + LEVEL + HERO;
        assert_eq!([4, 16, WORN, WORN + 12, NOW, NOW + 12].map(|p| u32_at(&out, at + p)), [600, 190, 640, 250, 300, 250].map(Some));
        assert_eq!(crate::fmt::parse_binary(&out).unwrap().view, doc.view);
    }

    #[test]
    fn other_files_are_refused() {
        let d = sample();
        assert!(!looks(&d[..0x1E00]));
        assert!(!looks(b"PAL\0\x01\0\0\0"));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("pal11.arc", &sample(), 30);
    }
}
