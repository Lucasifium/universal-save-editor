//! Virus: The Game (1997): the level as text ("Level 7"), then the same number.

use super::super::fields::{Builder, Checksum, Kind};
use super::{Walk, ODD};
use crate::tree::TreeDoc;

const MOST: u32 = 15;

/// Where the number is.
fn number(d: &[u8]) -> Option<usize> {
    let mut w = Walk::new(d);
    let shown = w.long_text()?.strip_prefix("Level ")?;
    let at = w.at;
    let level = w.u32().filter(|n| (1..=MOST).contains(n))?;
    (at + 4 == d.len() && shown == level.to_string()).then_some(at)
}

pub fn looks(d: &[u8]) -> bool {
    number(d).is_some()
}

fn settle(d: &mut Vec<u8>) {
    let Some(level) = d.last_chunk::<4>().copied() else { return };
    let text = format!("Level {}", u32::from_le_bytes(level));
    *d = [&(text.len() as u32).to_le_bytes()[..], text.as_bytes(), &level].concat();
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let at = number(d).ok_or(ODD)?;
    let mut b = Builder::new(d);
    b.ranged(&["Game", "Level"], at, Kind::U32, 1, MOST.into());
    Ok(b.finish("Virus: The Game save", Checksum::Custom(settle)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &[u8] = b"\x07\0\0\0Level 9\x09\0\0\0";

    #[test]
    fn the_level_changes_with_its_text() {
        let mut doc = parse(SAMPLE).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), SAMPLE);
        doc.set("/Game/Level", 12.into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), b"\x08\0\0\0Level 12\x0c\0\0\0");
        for bad in [&b"\x07\0\0\0Level 9\x08\0\0\0"[..], b"\x07\0\0\0Level 9\x09\0\0\0\0", b"\x07\0\0\0Level", b""] {
            assert!(!looks(bad));
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("game9.sav", SAMPLE, 30);
    }
}
