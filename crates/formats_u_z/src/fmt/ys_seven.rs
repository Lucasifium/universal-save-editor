//! Ys Seven (PC) saves (`savedata.dat` in a slot's folder): 163,840 bytes, with the party at the
//! start and an older copy of the whole state after it. The last eight bytes hold the sum of the
//! file's 32-bit words and the sum of their complements, as in Ys: Memories of Celceta.

use super::bytes::le32;
use super::fields::{Builder, Checksum, Kind, OPEN};
use super::ys_celceta::word_sums;
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Ys Seven save";
const SIZE: usize = 163_840;
const MARK: u32 = 0x1500;
const SUMS: usize = SIZE - 8;
/// Adol and the six who join him, in the order the game keeps them.
const NAMES: [&str; MEMBERS] = ["Adol", tx("Member 2"), tx("Member 3"), tx("Member 4"), tx("Member 5"), tx("Member 6"), tx("Member 7")];
const MEMBERS: usize = 7;
/// A member's level, two health values, strength, defense, dexterity, agility and experience.
const PARTY: usize = 4;
const RECORD: usize = 0x30;
/// A member's thirteen skills: id (32 more for each next member), level and experience.
const SKILLS: usize = 0x3C4;
const SKILL_SET: usize = 0x140;
const SKILL_COUNT: usize = 13;
const GOLD: usize = 0x113C;
const SP: usize = 0x1140;

fn skill(member: usize, n: usize) -> usize {
    SKILLS + member * SKILL_SET + n * 12
}

fn fix(d: &mut Vec<u8>) {
    if d.len() == SIZE {
        let s = word_sums(&d[..SUMS]);
        d[SUMS..].copy_from_slice(&s);
    }
}

pub fn looks(d: &[u8]) -> bool {
    let ids = |d: &[u8]| (0..MEMBERS).all(|m| (0..SKILL_COUNT).all(|n| le32(d, skill(m, n)) as usize == m * 32 + n + 1));
    d.len() == SIZE && le32(d, 0) == MARK && ids(d) && d[SUMS..] == word_sums(&d[..SUMS])
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "Not a Ys Seven save").into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Party", "Gold"], GOLD, Kind::U32, 0, OPEN);
    b.ranged(&["Party", "SP"], SP, Kind::U32, 0, 10_000);
    for (m, name) in NAMES.into_iter().enumerate() {
        let at = PARTY + m * RECORD;
        b.info(&["Members", name, "Level"], le32(d, at));
        for (label, off) in [(tx("Strength"), 12), (tx("Defense"), 16), (tx("Dexterity"), 20), (tx("Agility"), 24)] {
            b.open(&["Members", name, label], at + off, Kind::F32);
        }
        for n in 0..SKILL_COUNT {
            // A skill that hasn't been learned has no level to change.
            if le32(d, skill(m, n) + 4) > 0 {
                b.ranged(&["Skills", name, &format!("Skill {}", n + 1)], skill(m, n) + 4, Kind::U32, 1, 10); // i18n-ok
            }
        }
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::bytes::put32;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        put32(&mut d, 0, MARK);
        for m in 0..MEMBERS {
            put32(&mut d, PARTY + m * RECORD, 10);
            for k in 1..8 {
                put32(&mut d, PARTY + m * RECORD + 4 * k, 150.5f32.to_bits());
            }
            for n in 0..SKILL_COUNT {
                put32(&mut d, skill(m, n), (m * 32 + n + 1) as u32);
                put32(&mut d, skill(m, n) + 4, (n % 3) as u32);
            }
        }
        put32(&mut d, GOLD, 4321);
        put32(&mut d, SP, 200);
        fix(&mut d);
        d
    }

    #[test]
    fn the_party_opens_and_the_sums_follow() {
        let raw = sample();
        let mut doc = reader::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.view["Party"], json!({"Gold": 4321, "SP": 200}));
        assert_eq!(doc.to_bytes().unwrap(), raw);
        // The first of every three isn't learned.
        assert_eq!(doc.view["Skills"]["Adol"].as_object().unwrap().len(), 8);
        doc.set("/Party/Gold", json!(99_999_999)).unwrap();
        doc.set("/Skills/Member 3/Skill 2", json!(10)).unwrap();
        assert!(doc.set("/Party/SP", json!(10_001)).is_err());
        assert!(!doc.editable.contains_key("/Members/Adol/Level"));
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        assert_eq!(le32(&out, skill(2, 1) + 4), 10);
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
