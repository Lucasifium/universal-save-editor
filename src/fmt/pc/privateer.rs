//! Wing Commander: Privateer (`*.SAV`): the size of the file, where each part starts, then the
//! parts, each a four-letter mark, a size with the high byte first, and its values.
//! `CRGI` starts with the credits, `SCOR` is what nine groups think of the player and `KILL` how
//! many of their ships were shot down, in the same order.

use super::super::bytes::{be32, le16, le32};
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Wing Commander: Privateer save";
/// The highest in public saves.
const MOST_CREDITS: i64 = 2_149_299;
const REPUTATION: std::ops::RangeInclusive<i64> = -1000..=1000;
/// The groups with a name; the seventh is a single ship and the eighth is not used.
const GROUPS: [(usize, &str); 7] = [(0, "Merchants"), (1, "Bounty hunters"), (2, "Confederation"), (3, "Kilrathi"), (4, "Militia"), (5, "Pirates"), (8, "Retros")];

/// Where the values of the part with this mark start, when it has at least `size` bytes and there
/// is just one.
fn part(d: &[u8], mark: &[u8; 4], size: usize) -> Option<usize> {
    let mut found = memchr::memmem::find_iter(d, mark);
    let at = found.next().filter(|_| found.next().is_none())? + 8;
    let len = be32(d.get(at - 4..at)?, 0) as usize;
    (len >= size && at.checked_add(len)? <= d.len()).then_some(at)
}

fn parts(d: &[u8]) -> Option<[usize; 3]> {
    if !(200..20_000).contains(&d.len()) || le32(d, 0) as usize != d.len() || d[7] != 0xE0 || d[11] != 0xE0 || le16(d, 4) as usize >= d.len() {
        return None;
    }
    let credits = part(d, b"CRGI", 4).filter(|at| le32(d, *at) < 1 << 30)?;
    Some([credits, part(d, b"SCOR", 18)?, part(d, b"KILL", 18)?])
}

pub fn looks(d: &[u8]) -> bool {
    parts(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let [credits, scores, kills] = parts(d).ok_or(ODD)?;
    let mut b = Builder::new(d);
    b.ranged(&["Player", tx("Credits")], credits, Kind::U32, 0, MOST_CREDITS);
    for (i, name) in GROUPS {
        b.ranged(&["Reputation", name], scores + 2 * i, Kind::I16, *REPUTATION.start(), *REPUTATION.end());
        b.info(&["Kills", name], le16(d, kills + 2 * i));
    }
    Ok(b.finish(KIND, Checksum::None).with_note(tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::super::super::bytes::put32;
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0, 0, 0, 0, 0x28, 0, 0, 0xE0, 0x31, 0, 0, 0xE0];
        d.resize(200, 0);
        for (mark, values) in [(b"CRGI", vec![0x23, 0x49, 1, 0, 0x64, 0, 1, 0]), (b"SCOR", [170u8, 0].repeat(9)), (b"KILL", [3u8, 0].repeat(9))] {
            d.extend(mark);
            d.extend((values.len() as u32).to_be_bytes());
            d.extend(values);
        }
        let size = d.len() as u32;
        put32(&mut d, 0, size);
        d
    }

    #[test]
    fn credits_and_reputation() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Player"]["Credits"], &doc.view["Kills"]["Retros"]), (&84_259.into(), &3.into()));
        doc.set("/Player/Credits", MOST_CREDITS.into()).unwrap();
        doc.set("/Reputation/Militia", (-1000).into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let again = parse(&out).unwrap();
        assert_eq!((&again.view["Player"]["Credits"], &again.view["Reputation"]["Militia"]), (&MOST_CREDITS.into(), &(-1000).into()));
        assert!(!looks(&d[..d.len() - 1]) && !looks(&[]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save.sav", &sample(), 30);
    }
}
