//! Binary Domain saves (`playdata00.pp` and the like): a header with a CRC-32, the state of the
//! game now, and a copy of that state from the start of each chapter.

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Binary Domain save";
const MAGIC: &[u8] = b"SVPGD-\x01\0";
const SUM: usize = 8;
/// The length of the header and the state, and the first byte under the checksum.
const END: usize = 16;
const ACT: usize = 24;
const CREDITS: usize = 0x93c;
const SECONDS: usize = 0x9bc;
/// The weapon upgrades of the seven characters, a byte each, 16 bytes a character.
const UPGRADES: usize = 0xc04;
const UPGRADE: usize = 16;
/// The highest level of the magazine size, power, range, accuracy and fire rate, and for Dan also of the
/// burst and charge shots. The PlayStation 3 saves have the same bytes at the same places.
const LEVELS: [&str; 7] = ["Magazine size", "Power", "Range", "Accuracy", "Fire rate", "Burst shot", "Charge shot"];
const HEROES: [(&str, &[i64]); 7] = [
    ("Dan", &[5, 7, 5, 5, 5, 4, 5]),
    ("Big Bo", &[5, 5, 3, 3, 3]),
    ("Charlie", &[5, 3, 3, 3, 5]),
    ("Rachael", &[5, 5, 3, 3, 3]),
    ("Faye", &[3, 5, 3, 5, 3]),
    ("Cain", &[5, 5, 3, 3, 3]),
    ("Shindo", &[5, 5, 3, 3, 3]),
];
/// Five digits, in steps of ten.
const MOST: i64 = OPEN;

fn sum(d: &[u8]) -> Option<u32> {
    let end = u32_at(d, END)? as usize;
    let mut sum = flate2::Crc::new();
    sum.update(d.get(END..end)?);
    Some(sum.sum())
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MAGIC) && d.len() > UPGRADES + 7 * UPGRADE && u32_at(d, END).is_some_and(|n| n as usize > UPGRADES + 7 * UPGRADE) && sum(d) == u32_at(d, SUM)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "This is not a Binary Domain save, or it is damaged").into());
    }
    let mut b = Builder::new(d);
    let act = std::str::from_utf8(&d[ACT..ACT + 5]).ok().and_then(|a| a.strip_prefix("act")?.parse::<u8>().ok());
    if let Some(act) = act {
        b.info(&["Dan", "Chapter"], act);
    }
    b.info(&["Dan", tx("Minutes played")], u32_at(d, SECONDS).unwrap_or(0) / 60);
    b.ranged(&["Dan", "Credits"], CREDITS, Kind::I32, 0, MOST);
    for (i, (name, most)) in HEROES.iter().enumerate() {
        for (k, most) in most.iter().enumerate() {
            b.ranged(&["Weapon upgrades", name, LEVELS[k]], UPGRADES + i * UPGRADE + k, Kind::U8, 0, *most);
        }
    }
    Ok(b.finish(
        KIND,
        Checksum::Custom(|d| {
            if let Some(sum) = sum(d) {
                d[SUM..SUM + 4].copy_from_slice(&sum.to_le_bytes());
            }
        }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = MAGIC.to_vec();
        d.resize(0x1000, 0);
        d[END..END + 4].copy_from_slice(&0xd00u32.to_le_bytes());
        d[ACT..ACT + 5].copy_from_slice(b"act06");
        d[CREDITS..CREDITS + 4].copy_from_slice(&8_160u32.to_le_bytes());
        d[SECONDS..SECONDS + 4].copy_from_slice(&8_529u32.to_le_bytes());
        assert!(parse(&d).is_err());
        let now = sum(&d).unwrap().to_le_bytes();
        d[SUM..SUM + 4].copy_from_slice(&now);
        d
    }

    #[test]
    fn credits_change_with_the_checksum() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((doc.view.pointer("/Dan/Chapter").unwrap(), doc.view.pointer("/Dan/Minutes played").unwrap()), (&6.into(), &142.into()));
        assert!(doc.set("/Dan/Credits", 5_000_000_000i64.into()).is_err());
        doc.set("/Dan/Credits", 99_990.into()).unwrap();
        doc.set("/Weapon upgrades/Faye/Accuracy", 5.into()).unwrap();
        assert!(doc.set("/Weapon upgrades/Cain/Accuracy", 5.into()).is_err());
        let new = doc.to_bytes().unwrap();
        assert!(looks(&new));
        assert_eq!(new[0xc47], 5);
        assert_eq!(parse(&new).unwrap().view.pointer("/Dan/Credits").unwrap(), 99_990);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("playdata00.pp", &sample(), 30);
    }
}
