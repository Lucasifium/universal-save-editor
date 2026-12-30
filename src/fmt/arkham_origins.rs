//! Batman: Arkham Origins (PC) saves (`SpSave_v2_*.sgd`, 294,912 bytes): the wrapper and LZO1X segments of Arkham
//! City (see arkhamcity.rs) with a wrapper four bytes longer. The first segment starts with the options, the third
//! word being the difficulty. The second ends with the WayneTech challenges and a block of a set length that
//! holds the upgrade points, the experience and the level.

use super::arkhamcity::{pack, unpack, Seg};
use super::bytes::u32_be_at;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Batman: Arkham Origins save";
const WRAPPER: (usize, u32) = (44, 5);
/// How far before the end of the second segment the experience is; the level follows it.
const XP: usize = 137;
/// How far ahead of the experience the upgrade points to spend are; those already spent follow.
const POINTS: usize = 44;
/// The most a published code sets.
const MOST_POINTS: i64 = 99;
const LAST_CHALLENGE: &[u8] = b"VoiceOfThePeople\0";

/// Where the experience is in the record.
fn xp_at(segs: &[Seg], rec: &[u8]) -> Option<usize> {
    if u32_be_at(rec, 0)? != 22 || u32_be_at(rec, 4)? != 13 || segs.len() < 2 {
        return None;
    }
    let end = segs[0].unc + segs[1].unc;
    let x = end.checked_sub(XP)?;
    // The last challenge ends in its two scores and state; then come the points earned, ten words on the experience.
    let name = x.checked_sub(44 + 12 + LAST_CHALLENGE.len())?;
    let level = u32_be_at(rec, x + 4)?;
    let whole = rec.get(name..)?.starts_with(LAST_CHALLENGE) && u32_be_at(rec, x + 12)? == 40 && (1..=99).contains(&level);
    whole.then_some(x)
}

pub fn looks(d: &[u8]) -> bool {
    unpack(d, WRAPPER).is_some_and(|(segs, rec)| xp_at(&segs, &rec).is_some())
}

fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    unpack(outer, WRAPPER).and_then(|(segs, _)| pack(outer, WRAPPER.0, &segs, inner)).unwrap_or_else(|| outer.to_vec())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = "not a Batman: Arkham Origins save";
    let (segs, rec) = unpack(d, WRAPPER).ok_or(bad)?;
    let x = xp_at(&segs, &rec).ok_or(bad)?;
    let mut b = Builder::new(&rec);
    b.big_endian = true;
    b.inside(d, put);
    b.named(&["Options", "Difficulty"], 8, Kind::U32, &["Easy", "Normal", "Hard"]);
    // The highest in public saves.
    b.ranged(&["Progress", "Experience"], x, Kind::U32, 0, 11_272_470);
    b.ranged(&["Progress", "Level"], x + 4, Kind::U32, 1, 40);
    b.ranged(&["Progress", "Upgrade points"], x - POINTS, Kind::U32, 0, MOST_POINTS);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A save of two segments: the options at the start, the experience near the end of the second.
    fn sample() -> Vec<u8> {
        let mut rec: Vec<u8> = [22u32, 13, 1].iter().flat_map(|n| n.to_be_bytes()).collect();
        rec.resize(3000, 7);
        let x = rec.len() - XP;
        for (at, v) in [(0, 2u32), (POINTS, 5250), (POINTS + 4, 9), (POINTS + 12, 40)] {
            rec[x - POINTS + at..x - POINTS + at + 4].copy_from_slice(&v.to_be_bytes());
        }
        let name = x - 44 - 12 - LAST_CHALLENGE.len();
        rec[name..name + LAST_CHALLENGE.len()].copy_from_slice(LAST_CHALLENGE);
        let mut out = vec![0u8; WRAPPER.0];
        let mut sizes = vec![];
        for part in rec.chunks(1500) {
            let c = lzokay_native::compress(part).unwrap();
            let start = out.len();
            out.extend([0x9e, 0x2a, 0x83, 0xc1]);
            out.extend([0x20000, c.len() as u32, part.len() as u32, c.len() as u32, part.len() as u32].iter().flat_map(|n| n.to_be_bytes()));
            out.extend(&c);
            sizes.push((out.len() - start) as u32);
        }
        for (at, n) in [(0, 3), (4, 1), (20, WRAPPER.1), (12, sizes[0]), (16, sizes[1])] {
            out[at..at + 4].copy_from_slice(&n.to_be_bytes());
        }
        out.resize(294_912, 0);
        out
    }

    #[test]
    fn a_save_opens_and_changes() {
        let d = sample();
        assert!(looks(&d) && !super::super::arkhamcity::looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Options"]["Difficulty"], &doc.view["Progress"]["Experience"], &doc.view["Progress"]["Level"]), (&"Normal".into(), &5250.into(), &9.into()));
        assert_eq!(doc.view["Progress"]["Upgrade points"], 2);
        doc.set("/Progress/Upgrade points", 99.into()).unwrap();
        doc.set("/Progress/Level", 40.into()).unwrap();
        doc.set("/Options/Difficulty", "Hard".into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SpSave_v2_0.sgd", &sample(), 30);
    }
}
