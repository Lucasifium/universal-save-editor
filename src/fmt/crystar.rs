//! CRYSTAR (PlayStation 4), the file `CRYSTAR`: "STLD", the four fighters, then everything carried
//! as records of 48 bytes that end at an empty one, and near the end the essence.
//!
//! Places, names and limits follow apollo-patches (GPL-3.0; see THIRD_PARTY_NOTICES.md).

use super::bytes::le32;
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "CRYSTAR save";
const SIZE: usize = 4_248_144;

const FIGHTERS: usize = 0x0C;
const FIGHTER: usize = 0x1E8;
const NAMES: [&str; 4] = ["Rei", "Kokoro", "Sen", "777"];
const STATS: [&str; 8] = ["HP", "SP", "Physical attack", "Physical defense", "Magic attack", "Magic defense", "Luck", "Mentality"];
const MOST_EXPERIENCE: i64 = 1_279_662;

const BAG: usize = 0x7AC;
const ITEM: usize = 48;
const PLACES: usize = 1024;
const ESSENCE: usize = SIZE - 0x28;

/// Item number, name and the most of it.
const FEELINGS: i64 = 999_999_999;
const MATERIALS: [(u32, &str); 15] = [
    (262, "Joy"), (263, "Anger"), (264, "Sorrow"), (265, "Humor"), (266, "Love"), (267, "Hate"), (268, "Sight"), (269, "Hearing"),
    (270, "Smell"), (271, "Taste"), (272, "Touch"), (273, "Mano"), (274, "Manas"), (275, "Alayas"), (276, "Void"),
];
const FOOD: [(u32, &str, i64); 12] = [
    (1, "Bitter Chocolate", 20), (2, "Sweet Chocolate", 10), (3, "Milk Chocolate", 5), (4, "White Chocolate", 2), (5, "Sablé", 10),
    (6, "Cat Tongue", 10), (7, "Shortbread", 10), (8, "Flapjack", 10), (9, "Biscotti", 10), (11, "Checkerboard Cookie", 5),
    (12, "Shortcake", 1), (15, "Paskha", 4),
];

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d.starts_with(b"STLD") && (0..4).all(|i| (1..=99).contains(&le32(d, FIGHTERS + i * FIGHTER)))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a CRYSTAR save".into());
    }
    let mut b = Builder::new(d);
    // The game itself can go past a limit: what the save has can stay.
    let most = |at: usize, limit: i64| limit.max(i64::from(le32(d, at)));
    b.ranged(&["Bag", "Essence"], ESSENCE, Kind::U32, 0, most(ESSENCE, 99_999_999));
    for (i, name) in NAMES.iter().enumerate() {
        let at = FIGHTERS + i * FIGHTER;
        b.ranged(&["Fighters", name, "Level"], at, Kind::U32, 1, 99);
        b.ranged(&["Fighters", name, "Experience"], at + 4, Kind::U32, 0, most(at + 4, MOST_EXPERIENCE));
        for (k, stat) in STATS.iter().enumerate() {
            let at = at + 8 + 4 * k;
            b.ranged(&["Fighters", name, stat], at, Kind::U32, 0, most(at, 9_999));
        }
    }
    for at in (0..PLACES).map(|i| BAG + i * ITEM).take_while(|&at| le32(d, at) != 0) {
        let (id, count) = (le32(d, at + 4), at + 8);
        if let Some((_, name)) = MATERIALS.iter().find(|m| m.0 == id) {
            b.ranged(&["Materials", name], count, Kind::U32, 0, FEELINGS);
        } else if let Some((_, name, limit)) = FOOD.iter().find(|f| f.0 == id) {
            b.ranged(&["Food", name], count, Kind::U32, 0, most(count, *limit));
        }
    }
    Ok(b.finish(KIND, Checksum::None).with_note(tx("Close the emulator first.")))
}

#[cfg(test)]
mod tests {
    use super::super::bytes::put32;
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[..4].copy_from_slice(b"STLD");
        for i in 0..4 {
            put32(&mut d, FIGHTERS + i * FIGHTER, 12 + i as u32);
            put32(&mut d, FIGHTERS + i * FIGHTER + 8, 900);
        }
        put32(&mut d, FIGHTERS + 4, 1_281_744);
        for (i, (id, n)) in [(303, 1), (264, 71), (1, 20)].into_iter().enumerate() {
            for (k, v) in [i as u32 + 1, id, n].into_iter().enumerate() {
                put32(&mut d, BAG + i * ITEM + 4 * k, v);
            }
        }
        put32(&mut d, ESSENCE, 15_215);
        d
    }

    #[test]
    fn fighters_and_the_bag_read_and_write() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Materials"], json!({"Sorrow": 71}));
        assert_eq!(doc.view["Food"], json!({"Bitter Chocolate": 20}));
        for (path, v) in [("/Fighters/Rei/Level", 99), ("/Fighters/777/HP", 9_999), ("/Materials/Sorrow", 999_999_999), ("/Bag/Essence", 99_999_999)] {
            doc.set(path, v.into()).unwrap();
        }
        assert!(doc.set("/Food/Bitter Chocolate", 21.into()).is_err());
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((&again.view["Fighters"]["777"]["HP"], &again.view["Fighters"]["Rei"]["Experience"]), (&json!(9_999), &json!(1_281_744)));
        assert_eq!((&again.view["Materials"]["Sorrow"], &again.view["Bag"]["Essence"]), (&json!(999_999_999), &json!(99_999_999)));
    }

    #[test]
    fn other_files_are_not_taken() {
        assert!(!looks(&vec![0; SIZE]) && !looks(&sample()[1..]) && !looks(b"STLD"));
        crate::edit_fuzz::edits_hold("sample", &sample(), 10);
    }
}
