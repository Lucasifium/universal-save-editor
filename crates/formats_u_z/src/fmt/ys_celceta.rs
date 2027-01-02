//! Ys: Memories of Celceta saves (`savedata.dat` in a slot's folder): 819,200 bytes, with the
//! party at the start and an older copy of the whole state in the second half. The last eight
//! bytes hold the sum of the file's 32-bit words and the sum of their complements.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Ys: Memories of Celceta save";
const SIZE: usize = 819_200;
const MARK: [u8; 4] = 0x900u32.to_le_bytes();
const SUMS: usize = SIZE - 8;
const PARTY: usize = 4;
const RECORD: usize = 0x28;
const GOLD: usize = 0x1064;
/// Adol and the six who join him.
const MEMBERS: usize = 7;

/// The sum of the words, and that of the words turned over.
pub(super) fn word_sums(d: &[u8]) -> [u8; 8] {
    let (mut plain, mut turned) = (0u32, 0u32);
    for word in d.chunks_exact(4) {
        let v = u32::from_le_bytes([word[0], word[1], word[2], word[3]]);
        plain = plain.wrapping_add(v);
        turned = turned.wrapping_add(!v);
    }
    let mut out = [0; 8];
    out[..4].copy_from_slice(&plain.to_le_bytes());
    out[4..].copy_from_slice(&turned.to_le_bytes());
    out
}

fn fix(d: &mut Vec<u8>) {
    if d.len() == SIZE {
        let s = word_sums(&d[..SUMS]);
        d[SUMS..].copy_from_slice(&s);
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d[..4] == MARK && (1..=60).contains(&d[PARTY]) && d[PARTY + 1..PARTY + 4] == [0; 3] && d[SUMS..] == word_sums(&d[..SUMS])
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "Not a Ys: Memories of Celceta save").into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Party", "Gold"], GOLD, Kind::U32, 0, 9_999_999);
    for i in 0..MEMBERS {
        let at = PARTY + i * RECORD;
        let name = if i == 0 { "Adol".to_string() } else { format!("Member {}", i + 1) };
        b.ranged(&["Members", &name, "Level"], at, Kind::U32, 1, 60);
        b.ranged(&["Members", &name, "Experience"], at + 20, Kind::F32, 0, 9_999_999);
        b.ranged(&["Members", &name, "HP"], at + 8, Kind::F32, 1, 9999);
        b.ranged(&["Members", &name, tx("Max HP")], at + 4, Kind::F32, 1, 9999);
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[..4].copy_from_slice(&MARK);
        for i in 0..10 {
            let at = PARTY + i * RECORD;
            d[at] = 10 + i as u8;
            for (k, v) in [150.5f32, 140.0, 20.0, 10.0, 1234.5].into_iter().enumerate() {
                d[at + 4 + 4 * k..at + 8 + 4 * k].copy_from_slice(&v.to_le_bytes());
            }
        }
        d[GOLD..GOLD + 4].copy_from_slice(&4321u32.to_le_bytes());
        fix(&mut d);
        d
    }

    #[test]
    fn the_party_opens_and_the_sums_follow() {
        let raw = sample();
        let mut doc = reader::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.view["Members"]["Adol"]["Level"], json!(10));
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/Party/Gold", json!(9_999_999)).unwrap();
        doc.set("/Members/Member 3/Level", json!(60)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        assert_eq!(out[PARTY + 2 * RECORD], 60);
        assert!(doc.set("/Members/Adol/Level", json!(61)).is_err());
    }

    #[test]
    fn a_wrong_sum_is_refused() {
        let mut d = sample();
        d[0x5000] ^= 1;
        assert!(!looks(&d));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("savedata.dat", &sample(), 10);
    }
}
