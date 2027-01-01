//! Legacy of Ys: Books I & II on the DS. The first half of the file belongs to Ys I and the second
//! to Ys II. Each has its saves first and, at 0x1800, a record of the last one used; all of them
//! start with "DSYS". There is no checksum.

use super::bytes::{le16, le32};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Legacy of Ys: Books I & II save";
const MARK: &[u8] = b"DSYS";
const BOOKS: [(&str, usize); 2] = [("Ys I", 0), ("Ys II", 0x8000)];
const LAST_USED: usize = 0x1800;
const STEP: usize = 0x100;
const EXPERIENCE: usize = 0x64;
const HP: usize = 0x68;

/// The saves of a book. One that was never written is blank.
fn slots(d: &[u8], book: usize) -> impl Iterator<Item = usize> + '_ {
    (book..book + LAST_USED).step_by(STEP).filter(|&at| d[at..].starts_with(MARK) && le16(d, at + HP + 2) != 0 && le16(d, at + 4) != 0)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() >= 0x10000 && BOOKS.iter().all(|(_, at)| d[at + LAST_USED..].starts_with(MARK) && d[at + LAST_USED + 0x25..].starts_with(&[0xFF; 3])) && BOOKS.iter().any(|(_, at)| slots(d, *at).next().is_some())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "This is not a Legacy of Ys save").into());
    }
    let mut b = Builder::new(d);
    for (book, start) in BOOKS {
        for at in slots(d, start) {
            let slot = format!("Slot {}", (at - start) / STEP + 1);
            let gold = at + if start == 0 { 0x70 } else { 0x74 };
            b.ranged(&[book, &slot, "Gold"], gold, Kind::U32, 0, 999_999.max(le32(d, gold).into()));
            b.ranged(&[book, &slot, "Experience"], at + EXPERIENCE, Kind::U32, 0, 500_000.max(le32(d, at + EXPERIENCE).into()));
            let stats: &[&str] = if start == 0 { &["HP", "Max HP", "Attack", "Defense"] } else { &["HP", "Max HP", "MP", "Max MP"] };
            for (n, stat) in stats.iter().enumerate() {
                let at = at + HP + 2 * n;
                b.ranged(&[book, &slot, stat], at, Kind::U16, i64::from(*stat == "Max HP"), 255.max(le16(d, at).into()));
            }
        }
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the emulator first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::bytes::{put16, put32};

    #[test]
    fn both_books_are_edited() {
        let mut d = vec![0xFF; 0x40000];
        for (at, gold) in [(0, 0x70), (0x8000, 0x74)] {
            d[at..at + 0x400].fill(0);
            d[at..at + 6].copy_from_slice(b"DSYS\x7D\0");
            put32(&mut d, at + gold, 99_999);
            put16(&mut d, at + HP, 200);
            put16(&mut d, at + HP + 2, 256);
            d[at + LAST_USED..at + LAST_USED + 4].copy_from_slice(MARK);
        }
        let mut doc = crate::fmt::parse_binary(&d).unwrap();
        assert_eq!((doc.kind_name.as_str(), &doc.view["Ys I"]["Slot 1"]["Gold"], &doc.view["Ys II"]["Slot 1"]["Max HP"]), (KIND, &99_999.into(), &256.into()));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Ys II/Slot 1/Gold", 5.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((le32(&out, 0x70), le32(&out, 0x8074)), (99_999, 5));
        crate::edit_fuzz::edits_hold("ys.sav", &d, 20);
        d[..0x100].fill(0xFF);
        d[0x8000..0x8100].fill(0xFF);
        assert!(!looks(&d) && !looks(&d[..0x9000]));
    }
}
