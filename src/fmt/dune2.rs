//! Dune II saves (`_SAVE000.DAT`): an IFF file with big-endian sizes and little-endian content.
//! INFO holds the state of the game and PLYR one record of 66 bytes for each house.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Dune II save";
const HOUSES: [&str; 6] = ["Harkonnen", "Atreides", "Ordos", "Fremen", "Sardaukar", tx("Mercenaries")];
const HOUSE: usize = 66;
/// In the flags of a house: the player leads it.
const PLAYER: u16 = 2;
/// Within a house.
const FLAGS: usize = 4;
const CREDITS: usize = 18;
const STORAGE: usize = 20;
/// In INFO: the credits that are kept without silos, 1,500 or so at the start of a mission.
const KEPT: usize = 0xE6;
const MOST: i64 = 32_000;

/// The start and the size of a part.
fn part(d: &[u8], name: &[u8; 4]) -> Option<(usize, usize)> {
    let mut at = 12;
    while let Some(head) = d.get(at..at + 8) {
        let size = u32::from_be_bytes(head[4..].try_into().ok()?) as usize;
        let end = (at + 8).checked_add(size).filter(|end| *end <= d.len())?;
        if head[..4] == *name {
            return Some((at + 8, size));
        }
        at = end + size % 2;
    }
    None
}

fn u16_at(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

/// Where INFO starts, and the record of the house the player leads.
fn places(d: &[u8]) -> Option<(usize, usize)> {
    let (info, _) = part(d, b"INFO").filter(|p| p.1 > KEPT + 2)?;
    let (first, size) = part(d, b"PLYR").filter(|p| p.1 % HOUSE == 0)?;
    let at = (first..first + size).step_by(HOUSE).find(|at| u16_at(d, at + FLAGS) & PLAYER != 0)?;
    Some((info, at))
}

/// Credits above both the room in the silos and what is kept without them are lost at once, so
/// the second number rises with the credits.
fn put(outer: &[u8], new: &[u8]) -> Vec<u8> {
    let mut d = new.to_vec();
    if let (true, Some((info, at))) = (new != outer, places(new)) {
        let credits = u16_at(new, at + CREDITS);
        if credits > u16_at(new, at + STORAGE).max(u16_at(new, info + KEPT)) {
            d[info + KEPT..][..2].copy_from_slice(&credits.to_le_bytes());
        }
    }
    d
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"FORM") && d.get(8..16) == Some(b"SCENNAME")
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let refused = "This Dune II save is laid out in a way this editor does not know.";
    let (_, at) = places(d).ok_or(refused)?;
    let name = HOUSES.get(usize::from(u16_at(d, at))).ok_or(refused)?;
    let mut b = Builder::new(d);
    b.info(&["Player", "House"], *name);
    let now = i64::from(u16_at(d, at + CREDITS));
    b.ranged(&["Player", "Credits"], at + CREDITS, Kind::U16, 0, MOST.max(now));
    b.inside(d, put);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = b"FORM\0\0\0\0SCENNAME".to_vec();
        let mut info = vec![0; 330];
        info[KEPT..KEPT + 2].copy_from_slice(&1500u16.to_le_bytes());
        let mut houses = vec![0; 2 * HOUSE];
        for (at, house, flags, credits, storage) in [(0, 1u16, 1u16, 300u16, 3005u16), (HOUSE, 2, 3, 1400, 2000)] {
            for (place, n) in [(0, house), (FLAGS, flags), (CREDITS, credits), (STORAGE, storage)] {
                houses[at + place..][..2].copy_from_slice(&n.to_le_bytes());
            }
        }
        for (i, part) in [b"Desert\0".to_vec(), info, houses].into_iter().enumerate() {
            if i > 0 {
                d.extend([b"INFO", b"PLYR"][i - 1]);
            }
            d.extend((part.len() as u32).to_be_bytes());
            d.extend(&part);
            d.extend(vec![0; part.len() % 2]);
        }
        let size = (d.len() as u32 - 8).to_be_bytes();
        d[4..8].copy_from_slice(&size);
        d
    }

    #[test]
    fn credits_are_kept() {
        let d = sample();
        let mut doc = crate::fmt::parse_binary(&d).unwrap();
        assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (KIND, d.clone()));
        assert_eq!((&doc.view["Player"]["House"], &doc.view["Player"]["Credits"]), (&"Ordos".into(), &1400.into()));
        doc.set("/Player/Credits", 2000.into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap().iter().zip(&d).filter(|(a, b)| a != b).count(), 2);
        doc.set("/Player/Credits", 30000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let (info, _) = places(&out).unwrap();
        assert_eq!(u16_at(&out, info + KEPT), 30000);
        assert_eq!(parse(&out).unwrap().view["Player"]["Credits"], 30000);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("_SAVE000.DAT", &sample(), 20);
    }
}
