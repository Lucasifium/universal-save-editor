//! Agents of Mayhem saves (`aom_save.sf_pc`, 3 MB and mostly zeros): `evas`, a version and how many
//! sections follow, each a name hash, its size and its records. A record is its size, a mark, the
//! CRC-32 of its name without the usual complements, 12 zero bytes, the name with its length, and
//! values that are each followed by a tag. Things in the inventory have how many were used up,
//! how many are there, and whether they are new. No checksum.

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Agents of Mayhem save";
const HEADER: usize = 12;
const SECTION: u32 = 0xE4C7_BBD7;
/// A record's mark. The bits in the middle differ from save to save.
const RECORD: u32 = 0x0100_0000;
const RECORD_MASK: u32 = 0xFF00_0FFF;
const USED: u32 = 0x0800_0000;
const HAVE: u32 = 0x0800_1000;

/// What the save calls it, its group and name on the screen, and the most that can be set.
const THINGS: [(&str, &str, &str, i64); 8] = [
    ("cash", "Agency", tx("Cash"), OPEN),
    ("intel", "Agency", tx("Intel"), OPEN),
    ("dark_matter_core", "Agency", tx("Dark matter cores"), OPEN),
    ("dark_matter_shard", "Agency", tx("Dark matter shards"), OPEN),
    ("tech_common", "Tech", tx("Common tech"), OPEN),
    ("tech_rare_a", "Tech", tx("Rare tech A"), OPEN),
    ("tech_rare_b", "Tech", tx("Rare tech B"), OPEN),
    ("tech_rare_c", "Tech", tx("Rare tech C"), OPEN),
];

/// Where a record of this name has its count.
fn owned(d: &[u8], name: &str) -> Option<usize> {
    let mut head = Vec::with_capacity(48);
    for v in [super::crc32_raw(0, name.as_bytes()), 0, 0, 0, name.len() as u32 + 1] {
        head.extend(v.to_le_bytes());
    }
    head.extend(name.as_bytes());
    head.push(0);
    let marked = |at: &usize| at.checked_sub(4).and_then(|at| u32_at(d, at)).is_some_and(|mark| mark & RECORD_MASK == RECORD);
    let mut places = memchr::memmem::find_iter(d, &head).filter(marked);
    let end = places.next()? + head.len();
    if places.next().is_some() {
        return None;
    }
    let first = end.next_multiple_of(4);
    [first, first + 4].into_iter().find(|&at| u32_at(d, at + 4) == Some(USED) && u32_at(d, at + 12) == Some(HAVE)).map(|at| at + 8)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"evas\x01\0\0\0") && u32_at(d, HEADER + 8) == Some(SECTION)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "Not an Agents of Mayhem save").into());
    }
    let mut b = Builder::new(d);
    // Saints Row has the same layout and its cash too, but none of the rest.
    let mut found = false;
    for (name, group, shown, most) in THINGS {
        if let Some(at) = owned(d, name) {
            found |= name != "cash";
            b.ranged(&[group, shown], at, Kind::U32, 0, most.max(i64::from(u32_at(d, at).unwrap_or(0))));
        }
    }
    if !found {
        return Err(problem!(Missing, "This Agents of Mayhem save has no inventory").into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn put(d: &mut Vec<u8>, name: &str, used: u32, have: u32) {
        let start = d.len();
        d.extend([0; 4]);
        for v in [RECORD, crate::fmt::crc32_raw(0, name.as_bytes()), 0, 0, 0, name.len() as u32 + 1] {
            d.extend(v.to_le_bytes());
        }
        d.extend(name.as_bytes());
        d.push(0);
        d.resize(d.len().next_multiple_of(8), 0);
        for v in [used, USED, have, HAVE, 0, 0x0200_2000] {
            d.extend(v.to_le_bytes());
        }
        let size = (d.len() - start) as u32;
        d[start..start + 4].copy_from_slice(&size.to_le_bytes());
    }

    fn sample() -> Vec<u8> {
        let mut d = b"evas\x01\0\0\0\x01\0\0\0".to_vec();
        for v in [0xAD18_2D1A, 0, SECTION, 11, 0] {
            d.extend(v.to_le_bytes());
        }
        put(&mut d, "tech_common", 54_740, 11_265);
        put(&mut d, "cash", 2_136_750, 418_040);
        put(&mut d, "dark_matter_core", 99, 60);
        d.resize(6000, 0);
        d
    }

    #[test]
    fn what_is_left_opens_not_what_was_used() {
        let raw = sample();
        let mut doc = reader::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.view["Agency"], json!({"Cash": 418_040, "Dark matter cores": 60}));
        assert_eq!(doc.view["Tech"], json!({"Common tech": 11_265}));
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/Agency/Cash", json!(900_000)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.iter().zip(&raw).filter(|(a, b)| a != b).count(), 3);
        assert_eq!(reader::fmt::parse_binary(&out).unwrap().view["Agency"]["Cash"], json!(900_000));
    }

    #[test]
    fn a_record_opens_whatever_the_middle_of_its_mark_says() {
        let mut raw = sample();
        // Past the headers, where the records are.
        let marks: Vec<usize> = memchr::memmem::find_iter(&raw[32..], &RECORD.to_le_bytes()).map(|at| at + 32).collect();
        for at in marks {
            raw[at..at + 4].copy_from_slice(&0x0100_2000u32.to_le_bytes());
        }
        let doc = parse(&raw).unwrap();
        assert_eq!(doc.view["Agency"], json!({"Cash": 418_040, "Dark matter cores": 60}));
    }

    #[test]
    fn cash_alone_is_not_enough() {
        let mut d = sample()[..32].to_vec();
        put(&mut d, "cash", 1, 2);
        assert!(parse(&d).is_err());
    }

    #[test]
    fn broken_files_are_refused() {
        let raw = sample();
        for n in [0, 8, 20, 60, 80] {
            assert!(parse(&raw[..n]).is_err());
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("aom_save.sf_pc", &sample(), 20);
    }
}
