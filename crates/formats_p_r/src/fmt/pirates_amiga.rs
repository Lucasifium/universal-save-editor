//! Pirates! (Amiga) saved games (`<name>.pir`): `mPir`, the length of a title that ends in a zero
//! byte (the pirate, the place and the rank), the title, then the state of the game with numbers
//! high byte first. The gold is kept in tens, 0x76 bytes after the title. No checksum.

use super::bytes::be16_or_0;
use super::fields::{Builder, Checksum};
use crate::tree::TreeDoc;
use std::sync::Arc;

pub const KIND: &str = "Pirates! save";
const TITLE: usize = 6;
const GOLD: usize = 0x76;
const UNIT: i64 = 10;

fn gold(d: &[u8]) -> Option<usize> {
    let end = TITLE + usize::from(be16_or_0(d, 4));
    let title = d.get(TITLE..end)?;
    let ok = d.starts_with(b"mPir") && title.last() == Some(&0) && title.contains(&b'\r') && (0x700..0xa00).contains(&(d.len() - end));
    ok.then_some(end + GOLD)
}

pub fn looks(d: &[u8]) -> bool {
    gold(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let at = gold(d).ok_or(problem!(OtherFile, "not a Pirates! save"))?;
    let mut b = Builder::new(d);
    let title: String = d[TITLE..at - GOLD - 1].iter().map(|c| if c.is_ascii() { *c as char } else { '?' }).collect();
    let (who, rank) = title.split_once('\r').unwrap_or((&title, ""));
    b.info(&["Pirate", "Name"], who);
    b.info(&["Pirate", "Rank"], rank.split(';').next().unwrap_or(""));
    b.count(&["Pirate", "Gold"], i64::from(be16_or_0(d, at)) * UNIT, 0, i64::from(u16::MAX) * UNIT, "gold".into());
    Ok(b.finish_with(KIND, Checksum::None, Some(post)))
}

fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    let at = gold(d).ok_or(problem!(OtherFile, "not a Pirates! save"))?;
    for (_, v) in changes {
        let n: i64 = v.parse().map_err(|_| problem!(Whole))?;
        let tens = u16::try_from(n / UNIT).map_err(|_| problem!(Whole))?;
        d[at..at + 2].copy_from_slice(&tens.to_be_bytes());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gold_is_kept_in_tens() {
        let title = b"Anne in Barbados (1624)\rJourneyman; 470 gold pieces.\0";
        let mut d = b"mPir\0".to_vec();
        d.push(title.len() as u8);
        d.extend(title);
        d.resize(d.len() + 0x800, 0);
        let at = gold(&d).unwrap();
        d[at + 1] = 47;
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Pirate/Gold").unwrap(), 470);
        assert_eq!(doc.view.pointer("/Pirate/Rank").unwrap(), "Journeyman");
        doc.set("/Pirate/Gold", 12_345.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view.pointer("/Pirate/Gold").unwrap(), 12_340);
        assert!(!looks(b"mPir"));
        crate::edit_fuzz::edits_hold("captain.pir", &d, 20);
    }
}
