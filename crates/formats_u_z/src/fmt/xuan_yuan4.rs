//! Xuan-Yuan Sword 4: the unpacked length, the length of the rest and one LZO1X stream. The
//! unpacked save opens with the time of the save and the places of its ten parts; the fourth part
//! holds the party in records of 1444 bytes.

use super::bytes::{le32_or_0, put32, size_at, u32_at};
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Xuan-Yuan Sword 4 save";
const PARTS: usize = 0x1C;
const FIRST_PART: usize = 0xAA4;
const MONEY: usize = 0xE8;
const PARTY: usize = 0x4C0;
const RECORD: usize = 0x5A4;

fn open(d: &[u8]) -> Option<Vec<u8>> {
    let size = size_at(d, 0).filter(|n| (0x10000..0x100000).contains(n))?;
    if size_at(d, 4)? != d.len() - 8 {
        return None;
    }
    let raw = super::lzo1x::decompress(&d[8..], size)?;
    let parts: Option<Vec<usize>> = (0..10).map(|i| size_at(&raw, PARTS + 4 * i)).collect();
    let parts = parts?;
    let party = parts[3] + PARTY;
    (parts[0] == FIRST_PART && parts.windows(2).all(|p| p[0] < p[1]) && parts[9] < size && party + 3 * RECORD <= parts[4] && u32_at(&raw, party + 0x1C)? == 1).then_some(raw)
}

fn close(_: &[u8], raw: &[u8]) -> Vec<u8> {
    let packed = lzokay_native::compress(raw).unwrap_or_default();
    let mut out = vec![0; 8];
    put32(&mut out, 0, raw.len() as u32);
    put32(&mut out, 4, packed.len() as u32);
    out.extend(packed);
    out
}

pub fn looks(d: &[u8]) -> bool {
    size_at(d, 4).is_some_and(|n| n + 8 == d.len()) && open(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let raw = open(d).ok_or(problem!(OtherFile, "Not a Xuan-Yuan Sword 4 save"))?;
    let mut b = Builder::new(&raw);
    b.inside(d, close);
    let seconds = le32_or_0(&raw, 0x10);
    b.info(&["Game", tx("Play time")], format!("{}:{:02}", seconds / 3600, seconds / 60 % 60));
    // Public saves hold more than each of these limits.
    b.ranged(&["Game", "Money"], MONEY, Kind::U32, 0, 9_999_999);
    for i in 0..3 {
        let at = size_at(&raw, PARTS + 12).unwrap_or(0) + PARTY + i * RECORD;
        let name = format!("Character {}", i + 1);
        b.ranged(&["Characters", &name, "Level"], at + 0x9A, Kind::U16, 1, 99);
        b.ranged(&["Characters", &name, "Experience"], at + 4, Kind::U32, 0, 99_999_999);
        for (label, field, kind, least) in [("HP", 0x20, Kind::U32, 1), (tx("Max HP"), 0x24, Kind::U32, 1), ("MP", 0x2C, Kind::U16, 0), (tx("Max MP"), 0x2E, Kind::U16, 1), ("SP", 0x30, Kind::U16, 0), (tx("Max SP"), 0x32, Kind::U16, 1)] {
            b.ranged(&["Characters", &name, label], at + field, kind, least, 9999);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::bytes::put16;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut raw = vec![0; 0x20000];
        put32(&mut raw, 0x10, 7794);
        put32(&mut raw, MONEY, 3830);
        for (i, at) in [FIRST_PART, 0x3000, 0x4000, 0x5000, 0x7000, 0x8000, 0x9000, 0xA000, 0xB000, 0xC000].into_iter().enumerate() {
            put32(&mut raw, PARTS + 4 * i, at as u32);
        }
        for (i, id) in [1, 2, 4].into_iter().enumerate() {
            let at = 0x5000 + PARTY + i * RECORD;
            for (k, v) in [(4, 3167), (0x1C, id), (0x20, 131), (0x24, 147)] {
                put32(&mut raw, at + k, v);
            }
            for (k, v) in [(0x2C, 60), (0x2E, 62), (0x30, 82), (0x32, 102), (0x9A, 5)] {
                put16(&mut raw, at + k, v);
            }
        }
        close(&[], &raw)
    }

    #[test]
    fn money_and_party_change() {
        let raw = sample();
        let mut doc = reader::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.view["Game"], json!({"Play time": "2:09", "Money": 3830}));
        assert_eq!(doc.view["Characters"]["Character 3"], json!({"Level": 5, "Experience": 3167, "HP": 131, "Max HP": 147, "MP": 60, "Max MP": 62, "SP": 82, "Max SP": 102}));
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/Characters/Character 2/Level", json!(60)).unwrap();
        doc.set("/Game/Money", json!(500_000)).unwrap();
        let again = reader::fmt::parse_binary(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view, doc.view);
    }

    #[test]
    fn other_files_are_refused() {
        let mut d = sample();
        d.push(0);
        assert!(!looks(&d));
        assert!(!looks(&vec![0; 0x2000]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save.sav", &sample(), 10);
    }
}
