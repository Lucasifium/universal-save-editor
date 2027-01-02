//! Disney Bolt saves (`Saved Game`, `Saved Game1`...): a header, then what the levels remember
//! as records of 64 bytes, each with a name, the name of the object it is about, the level and a
//! number. No checksum.
//!
//! The three upgrade counters add up to the pickups marked as taken in every save looked at, and
//! all three stand at 27 once every pickup is found.

use super::fields::{Builder, Checksum, Kind};
use super::uprops::u32_at;
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Disney Bolt save";
const START: &[u8] = b"\x20\0\xff\xff";
/// The first section with its version and empty numbers.
const ACTORS: usize = 0x164;
const ACTORS_NAME: &[u8] = b"CActorSaveData\0";
const RECORDS_NAME: usize = 0x19D;
const RECORDS: &[u8] = b"PersistentData\0\0\x01";
const COUNT: usize = RECORDS_NAME + RECORDS.len();
const FIRST: usize = COUNT + 4;
const RECORD: usize = 64;
const VALUE: usize = 60;
const MOST: i64 = 27;

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(START) && d.get(ACTORS..).is_some_and(|r| r.starts_with(ACTORS_NAME)) && d.get(RECORDS_NAME..).is_some_and(|r| r.starts_with(RECORDS))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = || String::from("Not a Disney Bolt save, or it is damaged.");
    if !looks(d) {
        return Err(bad());
    }
    let n = u32_at(d, COUNT).ok_or_else(bad)?;
    let end = n.checked_mul(RECORD).and_then(|l| l.checked_add(FIRST)).ok_or_else(bad)?;
    let records = d.get(FIRST..end).ok_or_else(bad)?;
    let mut b = Builder::new(d);
    let mut games = Vec::new();
    let mut counters = Vec::new();
    for (i, r) in records.chunks_exact(RECORD).enumerate() {
        let name = r[..24].split(|c| *c == 0).next().unwrap_or(&[]);
        let at = FIRST + i * RECORD + VALUE;
        if name.starts_with(b"Num") || name.starts_with(b"MiniGameUnlock_") {
            counters.push(name);
        }
        match name {
            b"NumHealthEnlarge" => {
                b.ranged(&["Upgrades", tx("Health upgrades")], at, Kind::U32, 0, MOST);
            }
            b"NumBoltPowerEnlarge" => {
                b.ranged(&["Upgrades", tx("Power upgrades (Bolt)")], at, Kind::U32, 0, MOST);
            }
            b"NumPennyPowerEnlarge" => {
                b.ranged(&["Upgrades", tx("Power upgrades (Penny)")], at, Kind::U32, 0, MOST);
            }
            b"HenchmenDead" => {
                b.info(&["Upgrades", tx("Enemies defeated")], u32_at(d, at));
            }
            _ => {
                let number = name.strip_prefix(b"MiniGameUnlock_").and_then(|n| std::str::from_utf8(n).ok()?.parse::<u8>().ok());
                games.extend(number.map(|n| (n, at)));
            }
        }
    }
    let all = counters.len();
    counters.sort_unstable();
    counters.dedup();
    if counters.len() != all {
        return Err("This save holds a counter twice, so changes are not safe.".into());
    }
    games.sort_unstable();
    for (n, at) in games {
        b.tick(&["Mini-games", &format!("{n:02}"), "Unlocked"], at, Kind::U32, 0);
    }
    if b.is_empty() {
        return Err(problem!(Nothing, "This save is from before the first upgrade, so there is nothing to change yet").into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; FIRST];
        d[..4].copy_from_slice(START);
        d[ACTORS..ACTORS + ACTORS_NAME.len()].copy_from_slice(ACTORS_NAME);
        d[RECORDS_NAME..COUNT].copy_from_slice(RECORDS);
        let records =
            [("startpos0", 0u32), ("NumHealthEnlarge", 4), ("NumPennyPowerEnlarge", 5), ("HenchmenDead", 120), ("MiniGameUnlock_2", 0), ("MiniGameUnlock_1", 1), ("NumBoltPowerEnlarge", 3)];
        d[COUNT..FIRST].copy_from_slice(&(records.len() as u32).to_le_bytes());
        for (name, v) in records {
            let mut r = [0; RECORD];
            r[..name.len()].copy_from_slice(name.as_bytes());
            r[56..60].fill(0xFF);
            r[VALUE..].copy_from_slice(&v.to_le_bytes());
            d.extend(r);
        }
        d.extend(b"CGameProgress\0\0\x02");
        d
    }

    #[test]
    fn upgrades_and_mini_games_change() {
        let raw = sample();
        let mut doc = reader::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.view["Upgrades"], json!({"Health upgrades": 4, "Power upgrades (Penny)": 5, "Enemies defeated": 120, "Power upgrades (Bolt)": 3}));
        assert_eq!(doc.view["Mini-games"], json!({"01": {"Unlocked": true}, "02": {"Unlocked": false}}));
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/Upgrades/Health upgrades", json!(27)).unwrap();
        doc.set("/Mini-games/02/Unlocked", json!(true)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.iter().zip(&raw).filter(|(a, b)| a != b).count(), 2);
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn broken_files_are_refused() {
        let raw = sample();
        for n in [0, 4, FIRST - 2, FIRST + 100] {
            assert!(parse(&raw[..n]).is_err());
        }
        let mut twice = raw.clone();
        twice.copy_within(FIRST + RECORD..FIRST + 2 * RECORD, FIRST);
        assert!(parse(&twice).is_err());
        let mut many = raw;
        many[COUNT..FIRST].fill(0xFF);
        assert!(parse(&many).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("Saved Game1", &sample(), 20);
    }
}
