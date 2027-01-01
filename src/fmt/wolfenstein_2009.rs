//! Wolfenstein (2009, `FULLnn.SAV` and `PARTnn.SAV`): the objects of the level, each ended by the
//! same four bytes. B.J.'s own objects are the only ten in a row of these lengths; the first holds
//! his gold, the seventh the ammunition he carries.

use super::bytes::{le32_or_0, u32_at};
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Wolfenstein (2009) save";
const START: &[u8] = b"\xFF\xFF\xFF\xFF\x05\0\0\0Wolf2>";
const END: &[u8] = &[0xED, 0xC8, 0xFE, 0xDE];
const LENGTHS: [usize; 10] = [229, 4, 11, 4, 4, 20, 40, 199, 16, 24];
const GOLD: usize = 216;
/// The place of each kind of ammunition, and the most of it with every upgrade. Two more kinds
/// have the same limit, so which is which isn't known.
const AMMO: [(usize, &str, i64); 7] = [
    (1, tx("MP43 rounds"), 400),
    (2, tx("Panzerschreck rockets"), 12),
    (3, tx("Kar98 rounds"), 50),
    (5, "Grenades", 6),
    (6, "Flamethrower fuel", 60),
    (7, tx("Tesla gun charge"), 120),
    (8, tx("Leichenfaust 44 charge"), 20),
];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(START)
}

/// Where B.J.'s objects start.
fn player(d: &[u8]) -> Option<usize> {
    let ends: Vec<usize> = memchr::memmem::find_iter(d, END).collect();
    let mut found = ends.windows(LENGTHS.len() + 1).filter(|w| w.windows(2).map(|p| p[1] - p[0]).eq(LENGTHS));
    let start = found.next()?[0];
    found.next().is_none().then_some(start)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let start = player(d).filter(|_| looks(d)).ok_or(problem!(Missing, "B.J. isn't in this save"))?;
    let mut b = Builder::new(d);
    if le32_or_0(d, start + GOLD) <= 0x7FFF_FFFF {
        b.ranged(&["Player", "Gold"], start + GOLD, Kind::U32, 0, OPEN);
    }
    let carried = start + LENGTHS[..6].iter().sum::<usize>() + END.len();
    for (i, name, most) in AMMO {
        let at = carried + i * 4;
        if u32_at(d, at).is_some_and(|v| (0.0..=most as f32).contains(&f32::from_bits(v))) {
            b.ranged(&["Ammunition", name], at, Kind::F32Int, 0, most);
        }
    }
    if b.is_empty() {
        return Err(problem!(Missing, "B.J. isn't in this save").into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::fmt::bytes::put32;

    pub fn sample() -> Vec<u8> {
        let mut d = [START, &[7; 90]].concat();
        let start = d.len();
        for n in LENGTHS {
            d.extend(END);
            d.resize(d.len() + n - 4, 0);
        }
        d.extend(END);
        d.extend([1; 50]);
        put32(&mut d, start + GOLD, 9_700);
        for (i, v) in [200.0f32, 400.0, 6.0, 50.0, 200.0, 3.0, 0.0, 120.0, 0.0].into_iter().enumerate() {
            put32(&mut d, start + 272 + 4 + i * 4, v.to_bits());
        }
        d
    }

    #[test]
    fn gold_and_ammunition_round_trip() {
        let mut doc = parse(&sample()).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), sample());
        assert_eq!((&doc.view["Player"]["Gold"], &doc.view["Ammunition"]["Panzerschreck rockets"]), (&9_700.into(), &6.into()));
        doc.set("/Player/Gold", 500_000.into()).unwrap();
        doc.set("/Ammunition/Leichenfaust 44 charge", 20.into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
        assert!(parse(START).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("FULL00.SAV", &sample(), 30);
    }
}
