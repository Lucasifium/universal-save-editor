//! Tales of Vesperia: Definitive Edition (PC): `TLSaveData0_NN`, 838,872 bytes. A 0x228-byte menu header (what the
//! save list shows), then a `TO8SAVE` file of named sections (`PARTY_DATA`, `PC_STATUS1` … `PC_STATUS9`, …).
//!
//! The section table and the field positions follow AdmiralCurtiss/HyoutaTools (MIT; see THIRD_PARTY_NOTICES.md),
//! including the 3072 item counts (u32 each) at 0x38 in `PARTY_DATA`, indexed by item id.

use super::bytes::{le32, size_at};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Tales of Vesperia save";
const SIZE: usize = 838_872;
const BASE: usize = 0x228;
const NAMES: [&str; 9] = ["Yuri", "Estelle", "Karol", "Rita", "Raven", "Judith", "Repede", "Flynn", "Patty"];

/// (name, offset in the file, size) of every section.
fn sections(d: &[u8]) -> Option<Vec<(String, usize, usize)>> {
    if d.len() != SIZE || &d[BASE..BASE + 8] != b"TO8SAVE\0" {
        return None;
    }
    let (meta, count, data, strs) = (size_at(d, BASE + 0x20)?, size_at(d, BASE + 0x24)?, size_at(d, BASE + 0x28)?, size_at(d, BASE + 0x2c)?);
    let mut v = vec![];
    for i in 0..count.min(64) {
        let h = BASE + meta + i * 0x20;
        let (name_at, off, size) = (BASE + strs + size_at(d, h)?, BASE + data + size_at(d, h + 4)?, size_at(d, h + 8)?);
        let end = d.get(name_at..)?.iter().position(|&c| c == 0)? + name_at;
        v.push((String::from_utf8_lossy(&d[name_at..end]).into_owned(), off, size));
    }
    v.iter().all(|s| s.1 + s.2 <= d.len()).then_some(v)
}

pub fn looks(d: &[u8]) -> bool {
    sections(d).is_some_and(|s| s.iter().any(|x| x.0 == "PARTY_DATA" && x.2 >= 0x34))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let secs = sections(d).ok_or(problem!(OtherFile, "not a Tales of Vesperia save"))?;
    let party = secs.iter().find(|s| s.0 == "PARTY_DATA").ok_or(problem!(Missing, "no party data"))?.1;
    let mut b = Builder::new(d);
    let g = "Party";
    b.ranged(&[g, "Gald"], party + 0x30, Kind::U32, 0, 999_999_999);
    // The save list shows the same number.
    b.mirror(&[g, "Gald"], 0x20);
    b.info(&[g, "Play time (hours)"], format!("{:.1}", f64::from(u32::from_le_bytes(d[party + 0x2c..party + 0x30].try_into().unwrap())) / 216_000.0));
    // Item counts by id. Only the usable items, food and synthesis materials are offered; gear,
    // key items and titles keep their counts in the Advanced tab.
    for (group, list) in [("Items", &super::tov_items::USABLE[..]), ("Food", &super::tov_items::FOOD[..]), ("Synthesis materials", &super::tov_items::MATERIALS[..])] {
        for (id, name) in list {
            b.ranged(&[group, name], party + 0x38 + id * 4, Kind::U32, 0, 99);
        }
    }
    for (name, at, size) in &secs {
        let Some(n) = name.strip_prefix("PC_STATUS").and_then(|n| n.parse::<usize>().ok()) else { continue };
        if !(1..=9).contains(&n) || *size < 0x90 {
            continue;
        }
        let who = NAMES[n - 1];
        for (label, off, hi) in [
            ("Level", 0x48, 200),
            ("HP", 0x4c, 99_999),
            ("TP", 0x50, 9_999),
            ("Max HP", 0x54, 99_999),
            ("Max TP", 0x58, 9_999),
            ("Experience", 0x60, 999_999_999),
            ("Attack", 0x6c, 99_999),
            ("Magic attack", 0x70, 99_999),
            ("Defense", 0x74, 99_999),
            ("Magic defense", 0x78, 99_999),
            ("Agility", 0x80, 99_999),
            ("Luck", 0x84, 99_999),
        ] {
            b.ranged(&["Characters", who, label], at + off, Kind::U32, 0, hi);
        }
        // The record holds the two maximums a second time, after the experience.
        b.mirror(&["Characters", who, "Max HP"], at + 0x64);
        b.mirror(&["Characters", who, "Max TP"], at + 0x68);
        // The save list's copy of the four in the party: number, level, HP, max HP, TP, max TP.
        if let Some(head) = (0..4).map(|i| 0x144 + i * 0x38).find(|&h| le32(d, h) as usize == n) {
            for (label, off) in [("Level", 4), ("HP", 8), ("Max HP", 12), ("TP", 16), ("Max TP", 20)] {
                b.mirror(&["Characters", who, label], head + off);
            }
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_round_trips_and_edits() {
        let Ok(dir) = std::env::var("TOV_SAMPLES") else { return };
        for f in std::fs::read_dir(dir).unwrap().flatten() {
            let d = std::fs::read(f.path()).unwrap();
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            doc.set("/Party/Gald", 5_000_000.into()).unwrap();
            doc.set("/Characters/Yuri/Level", 99.into()).unwrap();
            doc.set("/Characters/Yuri/HP", 1234.into()).unwrap();
            doc.set("/Items/Apple Gel", 12.into()).unwrap();
            doc.set("/Synthesis materials/Aphid", 0.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            let again = parse(&out).unwrap();
            assert_eq!(again.view.pointer("/Party/Gald"), Some(&serde_json::Value::from(5_000_000)));
            assert_eq!(u32::from_le_bytes(out[0x20..0x24].try_into().unwrap()), 5_000_000);
            assert_eq!(again.view.pointer("/Characters/Yuri/Level"), Some(&serde_json::Value::from(99)));
            for head in (0..4).map(|i| 0x144 + i * 0x38).filter(|&h| le32(&out, h) == 1) {
                assert_eq!((le32(&out, head + 4), le32(&out, head + 8)), (99, 1234));
            }
            let party = sections(&out).unwrap().into_iter().find(|s| s.0 == "PARTY_DATA").unwrap().1;
            doc.set("/Characters/Yuri/Max HP", 4321.into()).unwrap();
            let twice = doc.to_bytes().unwrap();
            let yuri = sections(&twice).unwrap().into_iter().find(|s| s.0 == "PC_STATUS1").unwrap().1;
            assert_eq!((le32(&twice, yuri + 0x54), le32(&twice, yuri + 0x64)), (4321, 4321));
            assert_eq!(u32::from_le_bytes(out[party + 0x38 + 4..party + 0x3c + 4].try_into().unwrap()), 12);
            assert_eq!(again.view.pointer("/Items/Apple Gel"), Some(&serde_json::Value::from(12)));
            assert_eq!(again.view.pointer("/Synthesis materials/Aphid"), Some(&serde_json::Value::from(0)));
        }
    }
}
