//! Tony Hawk's Pro Skater 2 career on PC: a block like on a PlayStation memory card (a title, a
//! palette and an icon in the first 512 bytes), then a record of 260 bytes for each skater. There
//! is no checksum.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Tony Hawk's Pro Skater 2 career";
const SIZE: usize = 8192;
const DATA: usize = 0x200;
/// What the PC version writes in front of the skaters.
const MARK: [u8; 4] = [0x00, 0x15, 0x10, 0x00];
const FIRST: usize = DATA + 4;
const SKATER: usize = 0x104;
const CASH: usize = 8;
const STATS: usize = 0x38;
const MOST_CASH: i64 = 500_000;

const SKATERS: [&str; 13] =
    ["Tony Hawk", "Bob Burnquist", "Steve Caballero", "Kareem Campbell", "Rune Glifberg", "Eric Koston", "Bucky Lasek", "Rodney Mullen", "Chad Muska", "Andrew Reynolds", "Geoff Rowley", "Elissa Steamer", "Jamie Thomas"];
const NAMES: [&str; 10] = [tx("Air"), tx("Hangtime"), tx("Ollie"), tx("Speed"), tx("Spins"), tx("Landing"), tx("Switch stance"), tx("Rail balance"), tx("Lip balance"), tx("Manuals")];

pub fn looks(d: &[u8]) -> bool {
    let stats = |n: usize| &d[FIRST + n * SKATER + STATS..][..NAMES.len()];
    d.len() == SIZE && d.starts_with(b"SC") && d[4..].starts_with(b"THPS2 CAREER") && d[DATA..].starts_with(&MARK) && (0..SKATERS.len()).all(|n| stats(n).iter().all(|s| *s <= 10))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "This isn't a career of the PC version of Tony Hawk's Pro Skater 2").into());
    }
    let mut b = Builder::new(d);
    for (n, name) in SKATERS.into_iter().enumerate() {
        let at = FIRST + n * SKATER;
        b.ranged(&["Skaters", name, tx("Cash")], at + CASH, Kind::I32, 0, MOST_CASH);
        for (k, stat) in NAMES.into_iter().enumerate() {
            b.ranged(&["Skaters", name, stat], at + STATS + k, Kind::U8, 0, 10);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[..2].copy_from_slice(b"SC");
        d[4..25].copy_from_slice(b"THPS2 CAREER - PLAYER");
        d[DATA..DATA + 4].copy_from_slice(&MARK);
        for n in 0..SKATERS.len() {
            let at = FIRST + n * SKATER;
            d[at + CASH..at + CASH + 4].copy_from_slice(&64_750u32.to_le_bytes());
            d[at + STATS..at + STATS + 10].copy_from_slice(&[7, 5, 2, 6, 8, 5, 3, 3, 6, 5]);
        }
        d
    }

    #[test]
    fn cash_and_stats_change_in_place() {
        let d = sample();
        let mut doc = reader::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Skaters"]["Jamie Thomas"]["Lip balance"], 6);
        doc.set("/Skaters/Bob Burnquist/Cash", 100_000.into()).unwrap();
        doc.set("/Skaters/Bob Burnquist/Manuals", 10.into()).unwrap();
        assert!(doc.set("/Skaters/Bob Burnquist/Air", 11.into()).is_err());
        let mut want = d.clone();
        want[FIRST + SKATER + CASH..][..4].copy_from_slice(&100_000u32.to_le_bytes());
        want[FIRST + SKATER + STATS + 9] = 10;
        assert_eq!(doc.to_bytes().unwrap(), want);
    }

    #[test]
    fn other_blocks_are_left_alone() {
        let d = sample();
        assert!(looks(&d) && !looks(&d[1..]) && !looks(&[]));
        for at in [4, DATA, FIRST + STATS] {
            let mut d = d.clone();
            d[at] = 99;
            assert!(!looks(&d));
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("THPS2 CAREER- PLAYER.SAV", &sample(), 20);
    }
}
