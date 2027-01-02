//! DuckTales: Remastered saves (`save0.sav`, 1,152 bytes): the game's name in 128 bytes, then
//! what the player has done at fixed places. No checksum.
//!
//! What was ever earned is what is left plus what the gallery took, in every save of a whole
//! playthrough that was looked at.

use super::fields::{Builder, Checksum, Kind, OPEN};
use super::uprops::u32_at;
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "DuckTales: Remastered save";
const NAME: &[u8] = b"DuckTales: Remastered\0";
const LEN: usize = 1152;
/// For each level: whether it was beaten, a zero and three numbers of its best run.
const LEVELS: usize = 0xA8;
const LEVEL: usize = 0x14;
const LEVEL_COUNT: usize = 6;
const PLAYED: usize = 0x128;
const MONEY: usize = 0x1C8;
const SPENT: usize = 0x1CC;
const EARNED: usize = 0x1F0;
/// A finished game with the whole gallery bought has earned 67 million.
const MOST: i64 = OPEN;

pub fn looks(d: &[u8]) -> bool {
    d.len() == LEN && d.starts_with(NAME)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "Not a DuckTales: Remastered save").into());
    }
    let word = |at| u32_at(d, at).unwrap_or(0);
    let mut b = Builder::new(d);
    b.ranged(&["Scrooge", "Money"], MONEY, Kind::U32, 0, MOST);
    b.info(&["Scrooge", tx("Money earned")], word(EARNED));
    b.info(&["Scrooge", tx("Money spent")], word(SPENT));
    let beaten = (0..LEVEL_COUNT).filter(|i| word(LEVELS + i * LEVEL) == 1).count();
    b.info(&["Scrooge", tx("Levels completed")], format!("{beaten} / {LEVEL_COUNT}"));
    let s = word(PLAYED);
    b.info(&["Scrooge", tx("Time played")], format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60));
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; LEN];
        d[..NAME.len()].copy_from_slice(NAME);
        for (at, v) in [(LEVELS, 1u32), (LEVELS + 3 * LEVEL, 1), (PLAYED, 4232), (MONEY, 295_400), (SPENT, 3_130_000), (EARNED, 3_425_400)] {
            d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        d
    }

    #[test]
    fn money_opens_and_changes() {
        let raw = sample();
        let mut doc = reader::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(
            doc.view["Scrooge"],
            json!({"Money": 295_400, "Money earned": 3_425_400, "Money spent": 3_130_000, "Levels completed": "2 / 6", "Time played": "1:10:32"})
        );
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/Scrooge/Money", json!(1_000_000)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(out.iter().zip(&raw).enumerate().all(|(i, (a, b))| a == b || (MONEY..MONEY + 4).contains(&i)));
        assert_eq!(parse(&out).unwrap().view["Scrooge"]["Money"], json!(1_000_000));
    }

    #[test]
    fn broken_files_are_refused() {
        let raw = sample();
        for n in [0, 22, 600, LEN - 1] {
            assert!(parse(&raw[..n]).is_err());
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save0.sav", &sample(), 20);
    }
}
