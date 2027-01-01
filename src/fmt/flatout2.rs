//! FlatOut 2 driver profiles (`player001.sav`, 16,384 bytes): the driver's name in UTF-16, twice,
//! then the money. No checksum. Where the money sits is in a tip on cyberly.org.

use super::fields::{Builder, Checksum, Kind, OPEN};
use super::unreal_package::u32_at;
use crate::tree::TreeDoc;

pub const KIND: &str = "FlatOut 2 save";
const SIZE: usize = 0x4000;
const VERSION: u32 = 146;
const NAME: usize = 0x64;
/// The same name, for the list of drivers.
const LISTED: usize = 4;
const NAME_LEN: usize = 32;
const MONEY: usize = 0x88;
const MOST: i64 = OPEN;

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && [(0, VERSION), (0x44, 0x0101_0000), (0x60, 24)].iter().all(|(at, v)| u32_at(d, *at) == Some(*v)) && name(d, NAME) == name(d, LISTED)
}

fn name(d: &[u8], at: usize) -> Vec<u16> {
    d[at..at + NAME_LEN].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "This is not a FlatOut 2 driver profile").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Player", "Name"], String::from_utf16_lossy(&name(d, NAME)));
    let now = u32_at(d, MONEY).map_or(0, i64::from);
    b.ranged(&["Player", "Money"], MONEY, Kind::U32, 0, now.max(MOST));
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        for (at, v) in [(0, VERSION), (0x44, 0x0101_0000), (0x60, 24), (MONEY, 60_400)] {
            d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        for (i, c) in "Frank".encode_utf16().enumerate() {
            for at in [LISTED, NAME] {
                d[at + 2 * i..][..2].copy_from_slice(&c.to_le_bytes());
            }
        }
        d
    }

    #[test]
    fn money_changes_in_place() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Player/Name").unwrap(), "Frank");
        assert!(doc.set("/Player/Money", (MOST + 1).into()).is_err());
        doc.set("/Player/Money", 250_000.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!(u32_at(&new, MONEY), Some(250_000));
        assert!(d.iter().zip(&new).enumerate().all(|(i, (a, b))| a == b || (MONEY..MONEY + 4).contains(&i)));
        let mut other = d;
        other[LISTED] = b'H';
        assert!(!looks(&other));
    }

    /// Runs of edits save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("player001.sav", &sample(), 20);
    }
}
