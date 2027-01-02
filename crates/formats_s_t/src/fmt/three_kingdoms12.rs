//! Romance of the Three Kingdoms XII's file of made officers (`MakeData.s12`): "SAN12MAKE", then
//! records of 264 bytes: the given name, the family name, their readings, a portrait and the four
//! abilities, with the officer's number near the end. No checksum.

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Romance of the Three Kingdoms XII officers";
const MARK: &[u8] = b"SAN12MAKE      \0";
const FIRST: usize = 0x18;
const RECORD: usize = 264;
const FIRST_NUMBER: u32 = 1001;
/// Han Xin's family name in the Japanese game; other languages draw their own letters.
const HAN_XIN: (usize, [u8; 2]) = (154, [0x8A, 0xD8]);

fn record(d: &[u8], i: usize) -> Option<&[u8]> {
    let r = d.get(FIRST + i * RECORD..FIRST + (i + 1) * RECORD)?;
    (u32_at(r, 0x104) == Some(FIRST_NUMBER + i as u32)).then_some(r)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MARK) && u32_at(d, 0x10) == Some(1) && record(d, 0).is_some() && record(d, 1).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "Not a file of made officers").into());
    }
    let japanese = record(d, HAN_XIN.0).is_some_and(|r| r[5..7] == HAN_XIN.1);
    let mut b = Builder::new(d);
    for i in 0.. {
        let Some(r) = record(d, i) else { break };
        // A free place has no portrait.
        if u32_at(r, 0x38) == Some(0) || r[0x40..0x44].iter().any(|n| !(1..=100).contains(n)) {
            continue;
        }
        let row = format!("Officer {}", i + 1);
        if japanese {
            let words = |s: &[u8]| encoding_rs::SHIFT_JIS.decode(s.split(|&b| b == 0).next().unwrap_or(s)).0.to_string();
            b.info(&["Officers", &row, "Name"], words(&r[5..10]) + &words(&r[..5]));
        }
        for (label, field) in [(tx("Leadership"), 0x40), (tx("War"), 0x41), (tx("Intelligence"), 0x42), (tx("Politics"), 0x43)] {
            b.ranged(&["Officers", &row, label], FIRST + i * RECORD + field, Kind::U8, 1, 100);
        }
    }
    let doc = b.finish(KIND, Checksum::None);
    if doc.view.get("Officers").is_none() {
        return Err(problem!(Missing, "No officer has been made in this file yet").into());
    }
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::bytes::put32;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = MARK.to_vec();
        d.resize(FIRST + 170 * RECORD + 0x400, 0);
        put32(&mut d, 0x10, 1);
        put32(&mut d, 0x14, 1000);
        for i in 0..170 {
            put32(&mut d, FIRST + i * RECORD + 0x104, FIRST_NUMBER + i as u32);
        }
        for (i, given, family, stats) in [(0, &[0x94, 0xF2][..], &[0x8A, 0x78][..], [99, 91, 86, 31]), (154, &[0x90, 0x4D][..], &HAN_XIN.1[..], [100, 73, 93, 73])] {
            let at = FIRST + i * RECORD;
            d[at..at + 2].copy_from_slice(given);
            d[at + 5..at + 7].copy_from_slice(family);
            put32(&mut d, at + 0x38, 3616);
            d[at + 0x40..at + 0x44].copy_from_slice(&stats);
        }
        d
    }

    #[test]
    fn abilities_change() {
        let raw = sample();
        let mut doc = reader::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.view["Officers"], json!({
            "Officer 1": {"Name": "岳飛", "Leadership": 99, "War": 91, "Intelligence": 86, "Politics": 31},
            "Officer 155": {"Name": "韓信", "Leadership": 100, "War": 73, "Intelligence": 93, "Politics": 73},
        }));
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/Officers/Officer 1/Politics", json!(100)).unwrap();
        let again = reader::fmt::parse_binary(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view, doc.view);
    }

    #[test]
    fn other_files_are_refused() {
        assert!(!looks(MARK));
        let mut d = sample();
        d[0x10] = 2;
        assert!(!looks(&d));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("MakeData.s12", &sample(), 20);
    }
}
