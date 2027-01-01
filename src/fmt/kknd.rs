//! KKnD saves (`KKNDLEVS\SURVIVER` and `EVOLVED`, `GAME<n>.SAV`): the side played (1 Survivors,
//! 2 Evolved), a zero and the oil credits of both sides in that order. From 0x20 on, seven
//! records of 32 bytes start with a 1, and the first six are empty otherwise.

use super::bytes::u32_at;
use super::fields::{open_to, Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "KKnD save";
/// More than a game reaches. The game's own limit isn't known.
const OIL_MOST: i64 = 0xFF_FFFF;
const RECORDS: std::ops::Range<usize> = 0x20..0xE4;

pub fn looks(d: &[u8]) -> bool {
    let record = |(i, &b): (usize, &u8)| b == u8::from(i % 32 == 0);
    matches!(d.first(), Some(1 | 2))
        && d.get(1..8) == Some(&[0; 7])
        && d.get(RECORDS).is_some_and(|r| r.iter().enumerate().all(record))
        && [8, 12].iter().all(|&at| u32_at(d, at).is_some_and(|n| i64::from(n) <= OIL_MOST))
        && d.len() > 0x1000
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a KKnD save").into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Oil credits", "Survivors"], 8, Kind::U32, 0, open_to(OIL_MOST));
    b.ranged(&["Oil credits", "Evolved"], 12, Kind::U32, 0, open_to(OIL_MOST));
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn oil_credits_change() {
        let mut d = vec![0; 0x2000];
        d[0] = 2;
        d[8..12].copy_from_slice(&234u32.to_le_bytes());
        d[12..16].copy_from_slice(&5000u32.to_le_bytes());
        (0..7).for_each(|i| d[0x20 + i * 32] = 1);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view, json!({"Oil credits": {"Survivors": 234, "Evolved": 5000}}));
        doc.set("/Oil credits/Evolved", json!(OIL_MOST)).unwrap();
        assert!(doc.set("/Oil credits/Survivors", json!(OIL_MOST + 1)).is_err());
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
        crate::edit_fuzz::edits_hold("GAME0.SAV", &d, 20);
        d[0x40] = 0;
        assert!(!looks(&d));
        assert!(!looks(&d[..0x40]));
    }
}
