//! Fan-made Sonic games on PC.
//! Sonic 3 A.I.R.: `persistentdata.bin`, "OXY.PDATA", a number of entries, each a key and its data
//! with their lengths in front; `SRAM_Saveslots` holds the eight save slots of the original game,
//! ten bytes each. Layout from the game's source and the save files.
//! Sonic Robo Blast 2: `srb2sav<n>.ssg`, a version text of 16 bytes, the map, the names of the
//! add-on, the skin and the partner, then lives, score and continues.

use super::bytes::size_at;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const SONIC3: &str = "Sonic 3 A.I.R. save slots";
pub const ROBO_BLAST: &str = "Sonic Robo Blast 2 save";

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    sonic3(d).or_else(|| robo_blast(d))
}

const SLOT: usize = 10;
const EMPTY: u8 = 0x80;

fn sonic3(d: &[u8]) -> Option<TreeDoc> {
    if !d.starts_with(b"OXY.PDATA\0\x01") {
        return None;
    }
    let mut at = 15usize;
    for _ in 0..size_at(d, 11).filter(|n| *n <= 1000)? {
        let key = at + 4..(at + 4).checked_add(size_at(d, at)?)?;
        let size = size_at(d, key.end)?;
        let data = key.end + 4..(key.end + 4).checked_add(size)?;
        if data.end > d.len() {
            return None;
        }
        at = data.end;
        if d[key] == *b"SRAM_Saveslots" && size == 8 * SLOT {
            return slots(d, data.start);
        }
    }
    None
}

fn slots(d: &[u8], first: usize) -> Option<TreeDoc> {
    let emeralds: Vec<(String, u64)> = [("None", 0), ("All seven Chaos Emeralds", 0x5554), ("All seven Super Emeralds", 0xFFFC)].map(|(n, v)| (n.to_string(), v)).into();
    let mut b = Builder::new(d);
    b.big_endian = true;
    for i in (0..8).filter(|i| d[first + i * SLOT] != EMPTY) {
        let at = first + i * SLOT;
        let row = format!("Slot {}", i + 1);
        b.ranged(&["Slots", &row, "Lives"], at + 8, Kind::U8, 0, 99)?;
        b.ranged(&["Slots", &row, "Continues"], at + 9, Kind::U8, 0, 99)?;
        b.pick(&["Slots", &row, "Emeralds"], at + 6, Kind::U16, &emeralds);
    }
    (!b.is_empty()).then(|| b.finish(SONIC3, Checksum::None))
}

fn robo_blast(d: &[u8]) -> Option<TreeDoc> {
    if d.len() > 300 || !d.starts_with(b"version 2") || d.get(11..16)? != [0; 5] || d.last() != Some(&0x1D) {
        return None;
    }
    let mut at = 20;
    let mut word = |gap: usize| {
        let from = at;
        let n = d.get(from..)?.iter().position(|b| *b == 0)?;
        at = from + n + 1 + gap;
        std::str::from_utf8(&d[from..from + n]).ok()
    };
    word(2)?;
    let skin = word(0)?;
    let partner = word(1)?;
    // Lives, score, continues and the end mark.
    if at + 10 != d.len() {
        return None;
    }
    let mut b = Builder::new(d);
    b.info(&["Character"], if partner.is_empty() { skin.to_string() } else { format!("{skin}, {partner}") });
    b.ranged(&["Lives"], at, Kind::U8, 1, 99)?;
    b.ranged(&["Score"], at + 1, Kind::U32, 0, 99_999_990)?;
    b.ranged(&["Continues"], at + 5, Kind::U32, 0, 99)?;
    Some(b.finish(ROBO_BLAST, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn air() -> Vec<u8> {
        let mut slots = [[EMPTY, 0, 0, 0, 0, 0, 0, 0, 3, 0]; 8];
        slots[0] = [3, 0, 0, 14, 0, 0, 0xFF, 0xFC, 3, 5];
        slots[2] = [2, 0, 0x20, 13, 0, 0, 0x40, 0, 7, 0];
        let mut d = b"OXY.PDATA\0\x01\x02\0\0\0".to_vec();
        for (key, data) in [(&b"Other"[..], vec![1, 2, 3]), (b"SRAM_Saveslots", slots.concat())] {
            d.extend((key.len() as u32).to_le_bytes());
            d.extend(key);
            d.extend((data.len() as u32).to_le_bytes());
            d.extend(data);
        }
        d
    }

    fn blast() -> Vec<u8> {
        let mut d = b"version 202\0\0\0\0\0\x01\x20\xE4\x01main\0\xFF\x7Fsonic\0tails\0\x04\x0C".to_vec();
        d.extend(13_500u32.to_le_bytes());
        d.extend([0, 0, 0, 0, 0x1D]);
        d
    }

    #[test]
    fn changes_the_slots_of_sonic_3() {
        let d = air();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Slots"]["Slot 1"], json!({"Lives": 3, "Continues": 5, "Emeralds": "All seven Super Emeralds"}));
        assert_eq!(doc.view["Slots"]["Slot 3"], json!({"Lives": 7, "Continues": 0}));
        doc.set("/Slots/Slot 1/Emeralds", json!("All seven Chaos Emeralds")).unwrap();
        doc.set("/Slots/Slot 3/Lives", json!(99)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 3);
    }

    #[test]
    fn changes_a_robo_blast_save() {
        let d = blast();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view, json!({"Character": "sonic, tails", "Lives": 12, "Score": 13_500, "Continues": 0}));
        doc.set("/Continues", json!(9)).unwrap();
        assert_eq!(doc.to_bytes().unwrap().iter().zip(&d).filter(|(a, b)| a != b).count(), 1);
    }

    #[test]
    fn leaves_other_files_alone() {
        assert!(parse(&air()[..60]).is_none());
        assert!(parse(&blast()[..40]).is_none());
        assert!(parse(b"version 2").is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("air", &air(), 20);
        crate::edit_fuzz::edits_hold("blast", &blast(), 20);
    }
}
