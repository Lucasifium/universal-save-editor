//! The Godfather: The Game (2006, PC) saves: an "MC02" container (the one Dead Space and Need for
//! Speed use) with a header of 0x160 bytes and 128 KiB of body, both summed. The body holds
//! blocks of `id, 0, size, data`. One keeps the books: money spent, how many bookings follow,
//! money earned, and the money in hand, which is what was earned less what was spent.
//! Saves changed with a trainer hold three that disagree, so only the money is written.

use super::deadspace2::mc02_sum;
use super::fields::{Builder, Checksum, Kind, OPEN};
use super::unreal_package::u32_at;
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "The Godfather save";
const HEAD: usize = 0x1C;
const BODY: usize = HEAD + 0x160;
const SIZE: usize = BODY + 0x20000;
const NAME: usize = 0x1D;
/// The body starts with this version, then the first block.
const VERSION: u32 = 7;
const FIRST: u32 = 0x76B9_A55F;
const BOOKS: u32 = 0x6E72_5EF1;
const DATE: u32 = 0xA889_6ED8;
const MOST: i64 = OPEN;

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d.starts_with(b"20CM") && [(4, SIZE as u32), (8, 0x160), (12, 0x20000), (BODY, VERSION), (BODY + 4, FIRST)].iter().all(|(at, v)| u32_at(d, *at) == Some(*v)) && block(d, BOOKS).is_some()
}

/// Where the data of a block starts, and its size.
fn block(d: &[u8], id: u32) -> Option<(usize, usize)> {
    let mut at = BODY + 4;
    while let (Some(found @ 1..), Some(0), Some(size)) = (u32_at(d, at), u32_at(d, at + 4), u32_at(d, at + 8)) {
        let Some(next) = (at + 12).checked_add(size as usize).filter(|n| *n <= d.len()) else { break };
        if found == id {
            return Some((at + 12, size as usize));
        }
        at = next;
    }
    None
}

fn sums(d: &mut Vec<u8>) {
    let (head, body) = (mc02_sum(&d[HEAD..BODY]), mc02_sum(&d[BODY..]));
    d[16..20].copy_from_slice(&head.to_le_bytes());
    d[20..24].copy_from_slice(&body.to_le_bytes());
    let all = mc02_sum(&d[..24]);
    d[24..28].copy_from_slice(&all.to_le_bytes());
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (books, size) = block(d, BOOKS).filter(|b| b.1 >= 16 && looks(d)).ok_or(problem!(OtherFile, "This is not a save of The Godfather: The Game"))?;
    if u64::from(u32_at(d, books + 4).unwrap_or(0)) * 12 + 28 != size as u64 {
        return Err(problem!(Layout, "The money records of this save are laid out in a way this editor doesn't know").into());
    }
    let mut whole = d.to_vec();
    sums(&mut whole);
    if whole != d {
        return Err(problem!(Checksum, "The checksums of this save don't match, so it may be damaged").into());
    }
    let mut b = Builder::new(d);
    let name: Vec<u8> = d[NAME..NAME + 0x3F].iter().copied().take_while(|c| *c != 0).collect();
    b.info(&["Player", "Name"], String::from_utf8_lossy(&name).into_owned());
    if let Some(year) = block(d, DATE).and_then(|(at, _)| u32_at(d, at)) {
        b.info(&["Player", "Year"], year);
    }
    b.ranged(&["Player", "Money"], books + 12, Kind::U32, 0, i64::from(u32_at(d, books + 12).unwrap_or(0)).max(MOST));
    b.info(&["Player", tx("Money earned")], u32_at(d, books + 8));
    b.info(&["Player", tx("Money spent")], u32_at(d, books));
    Ok(b.finish(KIND, Checksum::Custom(sums)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[..4].copy_from_slice(b"20CM");
        for (at, v) in [(4, SIZE as u32), (8, 0x160), (12, 0x20000), (BODY, VERSION)] {
            d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        d[NAME..NAME + 4].copy_from_slice(b"Aldo");
        let books = [52_000, 1, 60_000, 8000, 1035, 680, 800, 0x6A7C_6723, 682, 513];
        let mut at = BODY + 4;
        for (id, data) in [(FIRST, &[1u32, 2][..]), (DATE, &[1950, 14, 9, 51, 4]), (BOOKS, &books)] {
            for v in [id, 0, 4 * data.len() as u32].iter().chain(data) {
                d[at..at + 4].copy_from_slice(&v.to_le_bytes());
                at += 4;
            }
        }
        sums(&mut d);
        d
    }

    #[test]
    fn money_changes_and_the_sums_follow() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Player/Money").unwrap(), 8000);
        assert_eq!(doc.view.pointer("/Player/Year").unwrap(), 1950);
        assert!(doc.set("/Player/Money", (MOST + 1).into()).is_err());
        doc.set("/Player/Money", 500_000.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!(parse(&new).unwrap().view.pointer("/Player/Money").unwrap(), 500_000);
        assert_ne!(new[16..28], d[16..28]);
        let mut bad = d;
        bad[BODY + 0x9000] = 1;
        assert!(parse(&bad).is_err());
    }

    /// Runs of edits save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("20060327214843", &sample(), 6);
    }
}
