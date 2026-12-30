//! Hardwar: the save begins with its version, and says how many moths, hangars and pilots follow,
//! where each list is and where the list of their addresses in memory is. The size of a record
//! depends on the version.
//!
//! The first release's "F2.0" was read from a save, with the order of the values from
//! HardWar-SaveEdit's notes on the last patch, "UIM.06".

use super::super::bytes::u32_at;
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::tree::TreeDoc;

const KIND: &str = "Hardwar save";
/// Shields and the state of every system go up to this.
const FULL: i64 = 0x4000;
const MOTHS: &[(&str, u64)] =
    &[("Moon Moth", 1), ("Silver Y", 2), ("Neo Tiger", 3), ("Hawk", 4), ("Death's Head", 5), ("Police", 6), ("Alien", 7), ("Swallow", 8)];
const PLAYER: u32 = 1;

struct Version {
    mark: &'static [u8],
    /// Where the number of pilots is; their list and their addresses are named right after it.
    pilots: usize,
    pilot: usize,
    name: usize,
    /// The address of the moth a pilot sits in, the money and the kind of pilot.
    place: usize,
    cash: usize,
    kind: usize,
    moth: usize,
    shields: usize,
}

const MOTH_LIST: usize = 0xDD0;
const MOTH_KIND: usize = 0x1DC;
const VERSIONS: [Version; 2] = [
    Version { mark: b"F2.0\0\0", pilots: 0xDE8, pilot: 0x324, name: 0, place: 0x18, cash: 0x24, kind: 0x28, moth: 0x3E8, shields: 0x254 },
    Version { mark: b"UIM.06", pilots: 0xDF4, pilot: 0x37C, name: 4, place: 0x30, cash: 0x3C, kind: 0x40, moth: 0x448, shields: 0x294 },
];

/// A list of records as large as `size`: how many, where they start and where their addresses are.
fn list(d: &[u8], at: usize, size: usize) -> Option<(usize, usize, usize)> {
    let [many, first, addresses] = [0, 4, 8].map(|i| u32_at(d, at + i).map(|v| v as usize));
    let (many, first, addresses) = (many?, first?, addresses?);
    let inside = |from: usize, size: usize| from.checked_add(many * size).is_some_and(|end| end <= d.len());
    let fits = many < 10_000 && first >= MOTH_LIST && inside(first, size) && inside(addresses, 4);
    fits.then_some((many, first, addresses))
}

fn version(d: &[u8]) -> Option<&'static Version> {
    VERSIONS.iter().find(|v| d.starts_with(v.mark) && list(d, MOTH_LIST, v.moth).is_some() && list(d, v.pilots, v.pilot).is_some())
}

pub fn looks(d: &[u8]) -> bool {
    version(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let v = version(d).ok_or(ODD)?;
    let (pilots, first, _) = list(d, v.pilots, v.pilot).ok_or(ODD)?;
    let you = (0..pilots).map(|i| first + i * v.pilot).find(|at| u32_at(d, at + v.kind) == Some(PLAYER)).ok_or(ODD)?;
    let mut b = Builder::new(d);
    let name = d[you + v.name..].iter().take(20).take_while(|c| c.is_ascii_graphic() || **c == b' ').map(|c| char::from(*c));
    b.info(&["Pilot", "Name"], name.collect::<String>());
    // The highest in public saves.
    b.ranged(&["Pilot", "Money"], you + v.cash, Kind::I32, 0, 16_781_865);
    let (moths, first, addresses) = list(d, MOTH_LIST, v.moth).ok_or(ODD)?;
    let sits_in = u32_at(d, you + v.place);
    if let Some(i) = (0..moths).find(|i| u32_at(d, addresses + i * 4) == sits_in) {
        let at = first + i * v.moth;
        if let Some((name, _)) = MOTHS.iter().find(|m| u32_at(d, at + MOTH_KIND).map(u64::from) == Some(m.1)) {
            b.info(&["Moth", "Type"], *name);
        }
        for (i, what) in ["Shields", "Engine damage", "Structure damage", "Computer damage", "Power damage", "Weapons damage"].into_iter().enumerate() {
            b.ranged(&["Moth", what], at + v.shields + i * 4, Kind::I32, 0, FULL);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::bytes::put32;

    fn a_save(v: &Version) -> Vec<u8> {
        let mut d = vec![0; 0xE00];
        d[..6].copy_from_slice(v.mark);
        let mut add = |at: usize, size: usize| {
            let (first, addresses) = (d.len(), d.len() + 2 * size);
            d.resize(addresses, 0);
            d.extend([0x1000u32 + at as u32, 0x2000 + at as u32].iter().flat_map(|a| a.to_le_bytes()));
            for (i, value) in [2, first, addresses].into_iter().enumerate() {
                put32(&mut d, at + i * 4, value as u32);
            }
            first
        };
        let (moth, pilot) = (add(MOTH_LIST, v.moth) + v.moth, add(v.pilots, v.pilot) + v.pilot);
        put32(&mut d, moth + MOTH_KIND, 2);
        put32(&mut d, moth + v.shields, 11_702);
        d[pilot + v.name..pilot + v.name + 5].copy_from_slice(b"Pilot");
        put32(&mut d, pilot + v.place, 0x2000 + MOTH_LIST as u32);
        put32(&mut d, pilot + v.cash, 2500);
        put32(&mut d, pilot + v.kind, PLAYER);
        d
    }

    #[test]
    fn both_versions_open_and_save() {
        for v in &VERSIONS {
            let d = a_save(v);
            assert!(looks(&d) && !looks(&d[..0xE00]));
            let doc = parse(&d).unwrap();
            assert_eq!(doc.view["Pilot"]["Name"], "Pilot");
            assert_eq!(doc.view["Pilot"]["Money"], 2500);
            assert_eq!(doc.view["Moth"]["Type"], "Silver Y");
            assert_eq!(doc.view["Moth"]["Shields"], 11_702);
            assert_eq!(doc.to_bytes().unwrap(), d);
            crate::edit_fuzz::edits_hold(KIND, &d, 30);
        }
    }
}
