//! Cloudpunk saves (`Slot0.sav`, its `_backupN` copies and `temp.sav`): the game's own record
//! written field by field, starting with its version (12 for the main game), the play time and
//! the time of day as text. The credits sit 17 bytes before the first item id, a `$` and 36
//! letters of a GUID, behind three numbers and a zero byte. No checksum.

use super::fields::{open_to, Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Cloudpunk save";
const VERSION: u32 = 12;
const MOST: usize = 1 << 24;

fn guid_at(d: &[u8], at: usize) -> bool {
    let Some(g) = d.get(at + 1..at + 37) else { return false };
    d[at] == 36 && g.iter().enumerate().all(|(i, &c)| if [8, 13, 18, 23].contains(&i) { c == b'-' } else { c.is_ascii_hexdigit() && !c.is_ascii_uppercase() })
}

fn credits(d: &[u8]) -> Option<usize> {
    let first = (0x40..d.len().saturating_sub(37)).find(|&i| guid_at(d, i))?;
    let at = first.checked_sub(17)?;
    (d[first - 5] == 0 && super::bytes::u32_at(d, at)? <= 999_999_999).then_some(at)
}

pub fn looks(d: &[u8]) -> bool {
    // Version, a second number, the play time in seconds, then "HH:MM:SS" as a .NET string.
    d.len() > 0x100
        && d.len() < MOST
        && super::bytes::u32_at(d, 0) == Some(VERSION)
        && d[12] == 8
        && d[13..21].iter().enumerate().all(|(i, &c)| if i % 3 == 2 { c == b':' } else { c.is_ascii_digit() })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Cloudpunk save").into());
    }
    let at = credits(d).ok_or(problem!(Missing, "the credits weren't found in this save"))?;
    let mut b = Builder::new(d);
    b.ranged(&["Credits"], at, Kind::U32, 0, open_to(999_999_999));
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(money: u32) -> Vec<u8> {
        let mut d = [&12u32.to_le_bytes()[..], &11u32.to_le_bytes(), &45_000f32.to_le_bytes(), b"\x0812:36:56"].concat();
        d.resize(0x200, 1);
        d.extend(money.to_le_bytes());
        d.extend([0x6B, 0, 0, 0, 6, 0, 0, 0, 0, 0xEE, 7, 0, 0, 36]);
        d.extend(b"1f06681a-e262-47f8-9164-52504b4a22aa more");
        d
    }

    #[test]
    fn credits_are_read_and_written() {
        let d = sample(5_158);
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view["Credits"], 5_158);
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Credits", 999_999.into()).unwrap();
        assert_eq!(t.to_bytes().unwrap(), sample(999_999));
        assert!(t.set("/Credits", 5_000_000_000i64.into()).is_err());
    }

    #[test]
    fn other_files_are_refused() {
        let d = sample(5);
        let mut no_id = d.clone();
        let n = no_id.len();
        no_id[n - 10] = b'X';
        assert!(parse(&no_id).is_err());
        let mut v5 = d.clone();
        v5[0] = 5;
        assert!(!looks(&v5));
    }
}
