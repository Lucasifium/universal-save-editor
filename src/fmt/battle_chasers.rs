//! Battle Chasers: Nightwar on the Nintendo Switch (`Save00`, `Save01`..., 4 MB with nothing behind
//! the data). Texts have their length in one byte. The game's counters come first, by name. The bag
//! follows: the gold (u32), an empty u32, the number of kinds of items, and each kind as its name,
//! its tier, how many there are and five more numbers. Nothing is checksummed.

use super::bytes::{le32, u32_at};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Battle Chasers: Nightwar save";
const SIZE: usize = 4 << 20;
const COUNTER: &[u8] = b"\x0E|totalDungeons";

/// Where the entries of a bag that starts at `at` end, when it is one.
fn bag(d: &[u8], at: usize) -> Option<usize> {
    let kinds = u32_at(d, at + 8).filter(|n| (1..=5_000).contains(n) && le32(d, at + 4) == 0)?;
    let mut o = at + 12;
    for _ in 0..kinds {
        let len = usize::from(*d.get(o)?);
        let name = d.get(o + 1..o + 1 + len)?;
        if len < 3 || !name.iter().all(|c| c.is_ascii_graphic()) {
            return None;
        }
        o += 1 + len;
        let tier = u32_at(d, o)?;
        let count = u32_at(d, o + 4)?;
        if tier > 100 || !(1..=99_999).contains(&count) {
            return None;
        }
        o += 28;
    }
    (o <= d.len()).then_some(o)
}

fn locate(d: &[u8]) -> Option<usize> {
    if d.len() != SIZE || super::find_bytes(&d[..0x400], COUNTER).is_none() {
        return None;
    }
    (0x400..SIZE - 16).filter(|&at| d[at + 4..at + 8] == [0; 4] && d[at + 10..at + 12] == [0; 2] && d[at + 8..at + 10] != [0; 2] && d[at + 12] >= 3).find(|&at| bag(d, at).is_some())
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let at = locate(d)?;
    let mut b = Builder::new(d);
    b.ranged(&["Party", "Gold"], at, Kind::U32, 0, 99_999_999);
    Some(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save() -> Vec<u8> {
        let mut d = vec![0u8; SIZE];
        d[0x50..0x50 + COUNTER.len()].copy_from_slice(COUNTER);
        let item = |name: &[u8]| [&[name.len() as u8], name, &2u32.to_le_bytes(), &5u32.to_le_bytes(), &[0; 20]].concat();
        let bag = [&1_234u32.to_le_bytes()[..], &[0; 4], &2u32.to_le_bytes(), &item(b"mat-parts-t1"), &item(b"flask-mana-t1-01")].concat();
        d[0x10_0FC4..0x10_0FC4 + bag.len()].copy_from_slice(&bag);
        d
    }

    #[test]
    fn changes_the_gold() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Party"], serde_json::json!({"Gold": 1_234}));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Party/Gold", 99_999_999.into()).unwrap();
        assert!(doc.set("/Party/Gold", 100_000_000.into()).is_err());
        let new = doc.to_bytes().unwrap();
        assert_eq!(parse(&new).unwrap().view["Party"]["Gold"], 99_999_999);
        doc.set("/Party/Gold", 0.into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view["Party"]["Gold"], 0);
    }

    #[test]
    fn leaves_other_files_alone() {
        let mut d = save();
        assert!(parse(&d[1..]).is_none());
        d[0x10_0FCC] = 3;
        assert!(parse(&d).is_none());
        assert!(parse(&vec![0; SIZE]).is_none());
    }
}
